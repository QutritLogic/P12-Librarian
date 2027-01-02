//! Everything that touches the synth or the files of patches. Programs live
//! here; the UI only sees `Patch` summaries and refers to programs by id.
//!
//! MIDI calls block, so the UI runs every call that talks to the synth on a
//! worker thread (see `App::run`); progress is shared through `progress`.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use p12_core::param::Layer;
use p12_core::sysex::{
    GLOBAL_MIDI_CHANNEL, GLOBAL_PARAM_RECEIVE, GLOBAL_PARAM_SEND, GLOBAL_PROGRAM_CHANGE,
    PARAM_NRPN, global_parameter, os_version_text,
};
use p12_core::syx::{self, Entry};
use p12_core::{Location, Message, Program, arp, channel, global, name, nrpn, parse_selection};
use p12_midi::{FromSynth, Synth};

use crate::play::{Play, Source};
use crate::settings::Audition;
use crate::{files, paths};

/// Pause after each write so the synth can store the program (tested with OS 1.x).
const WRITE_SETTLE: Duration = Duration::from_millis(150);

/// Pause between loading a patch into the edit buffer and playing the
/// audition note, so the note sounds with the new patch.
const AUDITION_LOAD_SETTLE: Duration = Duration::from_millis(50);
const AUDITION_VELOCITY: u8 = 100;
/// Pause between selecting a program and loading a sound over it, so that the
/// program's own doesn't land on top.
const SELECT_SETTLE: Duration = Duration::from_millis(100);

pub type CmdResult<T> = Result<T, String>;

trait StrErr<T> {
    fn str_err(self) -> CmdResult<T>;
}

impl<T, E: Display> StrErr<T> for Result<T, E> {
    fn str_err(self) -> CmdResult<T> {
        self.map_err(|e| e.to_string())
    }
}

pub struct Backend {
    /// Woken when progress changes.
    ctx: egui::Context,
    /// The progress of the operation running now.
    progress: Mutex<Option<Progress>>,
    synth: Mutex<Option<Synth>>,
    /// What the synth has reported, until the app has shown it.
    reports: Arc<Mutex<Reports>>,
    /// Parameter changes waiting to be sent.
    outbox: Arc<Mutex<Outbox>>,
    /// The synth's MIDI settings, from its Global parameters.
    setup: Arc<Mutex<MidiSetup>>,
    library: Mutex<Library>,
    /// What is being played. Not behind the synth's lock, so that it can be
    /// played while it is read or written.
    play: Arc<Mutex<Play>>,
    /// The keyboard plugged into the computer that is listened to.
    keyboard: Mutex<Option<p12_midi::Keyboard>>,
    cancel: AtomicBool,
    /// The audition note that is still sounding, if any.
    sounding: Mutex<Option<SoundingNote>>,
    /// Counts audition notes, so a timer only stops the note it started.
    note_generation: AtomicU64,
    /// A `poll_sound` is reading.
    polling: AtomicBool,
}

/// What was done on the synth's panel since the app last looked.
#[derive(Default)]
struct Reports {
    selected: Option<Location>,
    /// The program that last took over the edit buffer, if it was selected on
    /// the synth's panel. Unlike `selected` it stays once asked for.
    on_panel: Option<Location>,
    /// The edit buffer, as last read for the Controls page.
    /// The sound read, or `None` if it couldn't be.
    sound: Option<Option<Program>>,
    /// The Global parameter dump, read along with it.
    globals: Option<Vec<u8>>,
    /// How many times another program has taken over the edit buffer.
    generation: u64,
    /// Another program took over the edit buffer.
    replaced: bool,
    /// The edit buffer, as read again by `poll_sound`.
    polled: Option<Program>,
    /// The edit buffer, as read by `check_sound`, or `None` if it couldn't be.
    checked: Option<Option<Program>>,
    /// The sound being edited, as first read or last sent.
    first: Option<Program>,
    /// The slot last selected, unless something else was loaded since.
    at: Option<Location>,
    /// What the synth reports while the sound is being replaced.
    late: Option<Vec<nrpn::Change>>,
    /// The names of sounds kept that had changes the app may not know of.
    kept: Vec<String>,
    /// Why a program wasn't selected.
    refused: Option<String>,
    /// Why a copy couldn't be kept of a sound already replaced.
    not_kept: Option<String>,
    /// Programs read from their slots by `read_slot`, or `None` for a slot that
    /// couldn't be read.
    slots: Vec<(Location, Option<Program>)>,
    changes: Vec<nrpn::Change>,
    /// Those made before the sound was replaced.
    before: Vec<nrpn::Change>,
}

/// Another program took over the edit buffer: `selected` on the synth's panel,
/// or `None` for one selected from here.
fn sound_replaced(outbox: &Mutex<Outbox>, reports: &Mutex<Reports>, selected: Option<Location>) {
    lock(outbox).clear();
    report_replaced(reports, selected);
}

/// `sound_replaced` when the outbox has been dealt with.
fn report_replaced(reports: &Mutex<Reports>, selected: Option<Location>) {
    let mut reports = lock(reports);
    // What was changed just before belongs to the sound being replaced.
    let changes = std::mem::take(&mut reports.changes);
    if !reports.replaced {
        reports.before = changes;
    }
    reports.selected = selected;
    reports.on_panel = selected;
    reports.replaced = true;
    reports.generation += 1;
    reports.sound = None;
    reports.polled = None;
    reports.first = None;
    reports.at = selected;
    if let Some(late) = &mut reports.late {
        late.clear();
    }
}

/// Parameter changes to send: only the latest value of each.
#[derive(Default)]
struct Outbox {
    queued: BTreeMap<u16, u16>,
    /// Arpeggiator patterns with another number of steps, for Layer A and B.
    patterns: [Option<arp::Pattern>; 2],
    /// A program to select on the synth.
    select: Option<Location>,
    /// A slot to read, for finding where the sound being edited is stored. What
    /// is in it doesn't depend on that sound, so `clear` leaves it.
    read: Option<Location>,
    /// A thread is sending them.
    sending: bool,
    /// How many times what was for a replaced sound has been dropped, for
    /// telling whether a change taken from here before that is for it too.
    cleared: u64,
}

/// What the sender does next.
enum Outgoing {
    Parameter(u16, u16),
    Pattern(Layer, arp::Pattern),
    Select(Location),
    Read(Location),
}

impl Outbox {
    /// Makes the changes still waiting to `sound`, which has been replaced, and
    /// drops them.
    fn finish(&mut self, sound: &mut Program) {
        for (layer, pattern) in [Layer::A, Layer::B].into_iter().zip(&self.patterns) {
            if let Some(pattern) = pattern {
                sound.set_arp_pattern(layer, pattern);
            }
        }
        for (&number, &value) in self.queued.range(..global::NRPN) {
            sound.apply_nrpn(number, value);
        }
        self.clear();
    }

    /// Drops what was for a sound that has been replaced.
    fn clear(&mut self) {
        // Global settings aren't part of the sound.
        self.queued.retain(|&n, _| n >= global::NRPN);
        self.patterns = Default::default();
        self.cleared += 1;
    }

    /// Queues a value. A note or velocity of a pattern that is itself still
    /// waiting goes into that, as `next` drops those queued before it.
    fn set(&mut self, number: u16, value: u16) {
        if let Some(place) = arp::place(number)
            && let Some(pattern) = &mut self.patterns[place.layer as usize]
        {
            if let (Some(step), Ok(value)) =
                (pattern.steps.get_mut(place.step), u8::try_from(value))
            {
                *step = if place.velocity {
                    arp::Step::from_bytes(step.note_byte(), value)
                } else {
                    arp::Step::from_bytes(value, step.velocity)
                };
            }
            return;
        }
        self.queued.insert(number, value);
    }

    fn next(&mut self) -> Option<Outgoing> {
        if let Some(location) = self.select.take() {
            return Some(Outgoing::Select(location));
        }
        for (i, layer) in [Layer::A, Layer::B].into_iter().enumerate() {
            if let Some(pattern) = self.patterns[i].take() {
                // Notes queued for the old steps would land in the wrong ones.
                self.queued
                    .retain(|&n, _| arp::place(n).is_none_or(|p| p.layer != layer));
                return Some(Outgoing::Pattern(layer, pattern));
            }
        }
        if let Some((number, value)) = self.queued.pop_first() {
            return Some(Outgoing::Parameter(number, value));
        }
        self.read.take().map(Outgoing::Read)
    }
}

/// How the synth takes and gives parameter changes.
#[derive(Clone, Copy)]
pub struct MidiSetup {
    /// 1-16.
    pub channel: u8,
    /// MIDI Param Send and Receive are on NRPN; true when not known.
    pub sends_nrpn: bool,
    pub receives_nrpn: bool,
    /// MIDI Program Change is on; true when not known.
    pub takes_program_change: bool,
}

impl Default for MidiSetup {
    fn default() -> Self {
        Self {
            channel: 1,
            sends_nrpn: true,
            receives_nrpn: true,
            takes_program_change: true,
        }
    }
}

impl MidiSetup {
    /// Takes in a Global parameter; `index` as in the Global parameter dump.
    fn set(&mut self, index: usize, value: u16) {
        match index {
            GLOBAL_MIDI_CHANNEL => {
                self.channel = u8::try_from(value)
                    .ok()
                    .filter(|c| (1..=16).contains(c))
                    .unwrap_or(1)
            }
            GLOBAL_PARAM_SEND => self.sends_nrpn = value == u16::from(PARAM_NRPN),
            GLOBAL_PARAM_RECEIVE => self.receives_nrpn = value == u16::from(PARAM_NRPN),
            GLOBAL_PROGRAM_CHANGE => self.takes_program_change = value != 0,
            _ => {}
        }
    }
}

#[derive(Clone, Copy)]
struct SoundingNote {
    generation: u64,
    channel: u8,
    note: u8,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Origin {
    Synth,
    File,
}

struct Stored {
    origin: Origin,
    location: Option<Location>,
    program: Program,
}

#[derive(Default)]
struct Library {
    next_id: u32,
    patches: HashMap<u32, Stored>,
}

impl Library {
    /// Stores a program. A synth program replaces any earlier copy of the same slot.
    fn insert(&mut self, origin: Origin, location: Option<Location>, program: Program) -> Patch {
        if origin == Origin::Synth {
            self.patches
                .retain(|_, p| !(p.origin == Origin::Synth && p.location == location));
        }
        let id = self.next_id;
        self.next_id += 1;
        let summary = Patch::new(id, location, &program);
        self.patches.insert(
            id,
            Stored {
                origin,
                location,
                program,
            },
        );
        summary
    }

    fn get(&self, id: u32) -> CmdResult<&Stored> {
        self.patches
            .get(&id)
            .ok_or_else(|| format!("Unknown patch id {id}"))
    }

    fn messages(&self, ids: &[u32]) -> CmdResult<Vec<Message>> {
        ids.iter()
            .map(|&id| {
                let stored = self.get(id)?;
                let program = stored.program.clone();
                Ok(match stored.location {
                    Some(location) => Message::ProgramDump { location, program },
                    None => Message::EditBufferDump(program),
                })
            })
            .collect()
    }
}

/// A patch as the UI sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Patch {
    pub id: u32,
    /// `U1:05` style, or None for an edit buffer dump.
    pub location: Option<String>,
    pub name: String,
    pub layer_b: String,
    /// Identifies the sound, for tags and favourites (see tags.rs).
    pub fingerprint: String,
}

impl Patch {
    fn new(id: u32, location: Option<Location>, program: &Program) -> Self {
        Self {
            id,
            location: location.map(|l| l.to_string()),
            name: program.name(),
            layer_b: program.layer_b_name(),
            fingerprint: program.fingerprint(),
        }
    }

    /// The slot, for patches read from the synth (which always have one).
    pub fn slot(&self) -> &str {
        self.location.as_deref().unwrap_or("")
    }
}

/// How far an operation has got, for the status bar.
#[derive(Clone, Debug)]
pub struct Progress {
    pub label: String,
    pub done: usize,
    pub total: usize,
}

pub struct Ports {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
}

/// The result of opening or adding a .syx file.
pub struct OpenedFile {
    pub patches: Vec<Patch>,
    /// SysEx messages in the file that aren't Prophet 12 programs.
    pub skipped: usize,
}

pub struct WriteReport {
    pub backup_path: String,
    /// The written slots as read back from the synth.
    pub written: Vec<Patch>,
    /// Slots that couldn't be read back, so what they hold isn't known.
    pub unread: Vec<String>,
    /// The sound being edited had no edits and was in one of the slots, whose
    /// new program has taken its place.
    pub loaded: bool,
    /// What to tell the user when the change didn't go through as asked. The
    /// synth may have changed all the same, so this isn't an `Err`.
    pub failure: Option<String>,
}

pub struct RenameReport {
    /// Set when patches on the synth were renamed.
    pub backup_path: Option<String>,
    pub patches: Vec<Patch>,
    /// As in `WriteReport`.
    pub unread: Vec<String>,
    /// As in `WriteReport`.
    pub failure: Option<String>,
}

/// An automatic backup made before a change on the synth.
#[derive(Clone, Debug)]
pub struct RestorePoint {
    pub path: String,
    /// What was about to be done, e.g. "Rename".
    pub kind: &'static str,
    /// When, as "2026-10-08 21:18:58" in local time.
    pub time: String,
    /// The slots it holds, with the names they had then.
    pub slots: Vec<RestoreSlot>,
    /// Part of the file can't be read, so it holds more slots than `slots`.
    pub damaged: bool,
}

#[derive(Clone, Debug)]
pub struct RestoreSlot {
    pub location: String,
    pub name: String,
}

/// How long `finish_sending` waits for changes on their way to the synth.
const CHECK_WAIT: Duration = Duration::from_secs(1);
/// The folder in the backup folder for copies of sounds replaced unsaved.
const RECOVERED_DIR: &str = "Recovered sounds";
/// How many of them are kept: about a megabyte.
const RECOVERED_KEPT: usize = 1000;
/// How long the synth's reports of changes made just before the sound was
/// replaced may take to arrive.
const LATE_REPORTS: Duration = Duration::from_millis(20);

/// Saves a copy of a sound that was replaced before it was stored.
pub fn keep_recovered(program: &Program) -> CmdResult<()> {
    keep_in(
        &paths::backup_dir()?.join(RECOVERED_DIR),
        program,
        &timestamp(),
        RECOVERED_KEPT,
    )
}

/// Whether two programs are the same sound, but for the byte that slots don't
/// keep, whichever of them came from a slot.
pub fn same_sound(a: &Program, b: &Program) -> bool {
    a.is_stored_as(b) || b.is_stored_as(a)
}

/// `sound` with `late` changes made to it.
fn with_changes(sound: &Program, late: &[nrpn::Change]) -> Program {
    let mut changed = sound.clone();
    for change in late {
        changed.apply_nrpn(change.number, change.value);
    }
    changed
}

/// `keep_recovered` in `dir`, removing all but the `most` newest copies there.
fn keep_in(dir: &Path, program: &Program, stamp: &str, most: usize) -> CmdResult<()> {
    let name = syx::file_name(None, program);
    let name = name.strip_prefix("edit ").unwrap_or(&name);
    let message = Message::EditBufferDump(program.clone());
    let data = syx::encode([&message]);
    let path = split_path(dir, &format!("{stamp} {name}"), &data, &BTreeSet::new());
    write_syx(&path, &[message])?;

    let entries = fs::read_dir(dir).map_err(|e| format!("Reading {}: {e}", dir.display()))?;
    let mut copies = Vec::new();
    let found = entries.flatten().map(|entry| entry.path()).filter(|path| {
        path.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(is_copy)
    });
    let remove =
        |old: &Path| fs::remove_file(old).map_err(|e| format!("Deleting {}: {e}", old.display()));
    for old in found {
        // The same sound again, brought back and left once more, is kept once.
        if old != path && fs::read(&old).is_ok_and(|held| held == data) {
            remove(&old)?;
        } else {
            copies.push(old);
        }
    }
    copies.sort();
    for old in copies.iter().rev().skip(most) {
        remove(old)?;
    }
    Ok(())
}

/// Whether a file is named as `keep_in` names them, `YYYYMMDD-HHMMSS ….syx`,
/// so nothing else put in the folder is removed.
fn is_copy(name: &str) -> bool {
    let stamped = name.len() > 16
        && name.bytes().take(16).enumerate().all(|(i, b)| match i {
            8 => b == b'-',
            15 => b == b' ',
            _ => b.is_ascii_digit(),
        });
    stamped && name.ends_with(".syx")
}

/// Programs read from a .syx file, with their slots (None for an edit buffer dump).
type FilePrograms = Vec<(Option<Location>, Program)>;

fn timestamp() -> String {
    chrono::Local::now().format("%Y%m%d-%H%M%S").to_string()
}

fn write_syx(path: &Path, messages: &[Message]) -> CmdResult<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|e| format!("Creating {}: {e}", dir.display()))?;
    }
    files::write(path, &syx::encode(messages))
        .map_err(|e| format!("Writing {}: {e}", path.display()))
}

/// Where to save `data` as `name` in `dir`: `name` itself, else with `(2)`,
/// `(3)`… added. A file is only reused when it already holds `data` and wasn't
/// `saved` just now, so every patch saved gets a file of its own.
fn split_path(dir: &Path, name: &str, data: &[u8], saved: &BTreeSet<PathBuf>) -> PathBuf {
    let stem = name.strip_suffix(".syx").unwrap_or(name);
    let mut path = dir.join(name);
    let mut n = 2;
    while saved.contains(&path) || (path.exists() && fs::read(&path).ok().as_deref() != Some(data))
    {
        path = dir.join(format!("{stem} ({n}).syx"));
        n += 1;
    }
    path
}

/// A new backup file name, `<prefix>-<YYYYMMDD-HHMMSS>.syx`, with `-2`, `-3`…
/// added if a backup was already made in the same second. The numbers run
/// across all kinds of backup, so they give the order within that second.
fn unique_backup_file(dir: &Path, prefix: &str) -> PathBuf {
    backup_file(dir, prefix, &timestamp())
}

fn backup_file(dir: &Path, prefix: &str, stamp: &str) -> PathBuf {
    let last = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            name.contains(stamp).then(|| parse_backup_name(&name))?
        })
        .map(|(_, _, number)| number)
        .max();
    match last {
        Some(n) => dir.join(format!("{prefix}-{stamp}-{}.syx", n + 1)),
        None => dir.join(format!("{prefix}-{stamp}.syx")),
    }
}

/// The Prophet 12 programs in a .syx file, and how many other messages it has.
fn read_syx(path: &Path) -> CmdResult<(FilePrograms, usize)> {
    let bytes = fs::read(path).map_err(|e| format!("Reading {}: {e}", path.display()))?;
    let mut programs = Vec::new();
    let mut skipped = 0;
    for entry in syx::parse(&bytes) {
        match entry {
            Entry::Message(Message::ProgramDump { location, program }) => {
                programs.push((Some(location), program))
            }
            Entry::Message(Message::EditBufferDump(program)) => programs.push((None, program)),
            _ => skipped += 1,
        }
    }
    if programs.is_empty() {
        return Err(format!(
            "No Prophet 12 programs found in {}",
            path.display()
        ));
    }
    Ok((programs, skipped))
}

fn read_only_error(location: Location) -> String {
    format!("{location} is in a Factory bank, which is read-only")
}

/// Name given to initialized slots.
const INIT_NAME: &str = "Init Patch";

fn init_template_path() -> CmdResult<PathBuf> {
    Ok(paths::data_dir()
        .ok_or("The app has no data folder")?
        .join("init-template.syx"))
}

/// The captured Basic Patch, if any.
fn load_init_template() -> CmdResult<Option<Program>> {
    let path = init_template_path()?;
    let Ok(bytes) = fs::read(&path) else {
        return Ok(None);
    };
    let program = syx::parse(&bytes)
        .into_iter()
        .find_map(|entry| match entry {
            Entry::Message(message) => message.program().cloned(),
            Entry::Unknown { .. } => None,
        });
    program.map(Some).ok_or_else(|| {
        format!(
            "{} doesn't contain a program; capture the template again",
            path.display()
        )
    })
}

impl Backend {
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            ctx,
            progress: Mutex::new(None),
            synth: Mutex::new(None),
            reports: Arc::default(),
            outbox: Arc::default(),
            setup: Arc::default(),
            library: Mutex::new(Library::default()),
            play: Arc::default(),
            keyboard: Mutex::new(None),
            cancel: AtomicBool::new(false),
            sounding: Mutex::new(None),
            note_generation: AtomicU64::new(0),
            polling: AtomicBool::new(false),
        }
    }

    /// The UI's context, to wake it or send it commands from anywhere.
    pub fn ctx(&self) -> &egui::Context {
        &self.ctx
    }

    /// The progress of the operation running now, if it reports any.
    pub fn progress(&self) -> Option<Progress> {
        lock(&self.progress).clone()
    }

    pub fn clear_progress(&self) {
        *lock(&self.progress) = None;
    }

    fn report(&self, label: String, done: usize, total: usize) {
        *lock(&self.progress) = Some(Progress { label, done, total });
        self.ctx.request_repaint();
    }

    /// Stops the audition note, if one is sounding. Called before every use of
    /// the synth so a note never hangs on through a read or write. Lock order:
    /// `synth`, then `sounding`.
    fn stop_note(&self, synth: &mut Synth) {
        if let Some(note) = lock(&self.sounding).take() {
            let _ = synth.note_off(note.channel, note.note);
        }
    }

    fn with_synth<T>(&self, job: impl FnOnce(&mut Synth) -> CmdResult<T>) -> CmdResult<T> {
        let mut guard = lock(&self.synth);
        let synth = guard.as_mut().ok_or("Not connected to a Prophet 12")?;
        self.stop_note(synth);
        job(synth)
    }

    /// Does what replaces the sound being edited. The sound is read right
    /// before, whatever the app knows of it, and a copy kept unless it is
    /// stored: in its slot or in a list. Changes that the synth reports
    /// meanwhile, and those made here that are still waiting to be sent, are in
    /// the copy. If the sound can't be read or the copy written, `send` isn't
    /// called and the sound stays.
    fn replacing<T>(
        &self,
        synth: &mut Synth,
        send: impl FnOnce(&mut Synth) -> CmdResult<T>,
    ) -> CmdResult<T> {
        lock(&self.reports).late = Some(Vec::new());
        let kept = self.keep_unstored(synth, &[]);
        let sent = kept.and_then(|sound| Ok((send(synth)?, sound)));
        if sent.is_ok() {
            thread::sleep(LATE_REPORTS);
        }
        let late = lock(&self.reports).late.take().unwrap_or_default();
        let (sent, (sound, copied)) = sent?;
        let mut changed = with_changes(&sound, &late);
        lock(&self.outbox).finish(&mut changed);
        if !same_sound(&changed, &sound) {
            self.keep_changed(&changed);
        }
        let mut reports = lock(&self.reports);
        // The synth alters some programs as it loads them. Those are kept, as
        // that can't be told from an edit, but nothing is said.
        let first = reports.first.take();
        if copied && first.is_some_and(|first| !same_sound(&first, &sound)) {
            reports.kept.push(sound.name());
        }
        reports.at = None;
        Ok(sent)
    }

    /// Reads the sound being edited and keeps a copy unless it is stored.
    /// Returns the sound and whether a copy was kept.
    fn keep_unstored(&self, synth: &mut Synth, known: &[&Program]) -> CmdResult<(Program, bool)> {
        let not_replaced = |e: String| format!("The sound on the synth wasn't replaced: {e}");
        let sound = synth.fetch_edit_buffer().str_err().map_err(not_replaced)?;
        let listed = known.iter().any(|p| same_sound(p, &sound))
            || lock(&self.library)
                .patches
                .values()
                .any(|p| same_sound(&p.program, &sound));
        let at = lock(&self.reports).at;
        let stored = listed
            || at.is_some_and(|slot| {
                synth
                    .fetch_program(slot)
                    .is_ok_and(|held| same_sound(&held, &sound))
            });
        if !stored {
            keep_recovered(&sound).map_err(not_replaced)?;
        }
        Ok((sound, !stored))
    }

    /// Keeps a copy of a sound that has been replaced, and says so.
    fn keep_changed(&self, sound: &Program) {
        let kept = keep_recovered(sound);
        let mut reports = lock(&self.reports);
        match kept {
            Ok(()) => reports.kept.push(sound.name()),
            Err(e) => reports.not_kept = Some(e),
        }
        self.ctx.request_repaint();
    }

    /// The names of sounds that copies were kept of, since this was last asked,
    /// because they had changes that the app may not know of.
    pub fn take_kept(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.reports).kept)
    }

    /// Why the program last asked for wasn't selected, if so, and the slot that
    /// is still selected, if known.
    pub fn take_refused(&self) -> Option<(String, Option<Location>)> {
        let mut reports = lock(&self.reports);
        reports.refused.take().map(|e| (e, reports.at))
    }

    /// Why a copy couldn't be kept of a sound already replaced, if so.
    pub fn take_not_kept(&self) -> Option<String> {
        lock(&self.reports).not_kept.take()
    }

    /// Closes the connection, stopping any audition note first.
    fn close_synth(&self) {
        lock(&self.play).disconnect();
        let mut guard = lock(&self.synth);
        if let Some(synth) = guard.as_mut() {
            self.stop_note(synth);
        }
        *guard = None;
        *lock(&self.reports) = Reports::default();
        lock(&self.outbox).clear();
    }

    /// Reads programs one by one, calling `each` as they arrive. Stops early if cancelled.
    fn fetch(
        &self,
        synth: &mut Synth,
        locations: &BTreeSet<Location>,
        verb: &str,
        mut each: impl FnMut(Location, Program),
    ) -> CmdResult<bool> {
        self.cancel.store(false, Ordering::Relaxed);
        for (i, &location) in locations.iter().enumerate() {
            if self.cancel.load(Ordering::Relaxed) {
                return Ok(false);
            }
            let program = synth.fetch_program(location).str_err()?;
            self.report(
                format!("{verb} {location} {}", program.name()),
                i + 1,
                locations.len(),
            );
            each(location, program);
        }
        Ok(true)
    }

    pub fn list_ports() -> CmdResult<Ports> {
        let ports = p12_midi::list_ports().str_err()?;
        Ok(Ports {
            inputs: ports.inputs,
            outputs: ports.outputs,
        })
    }

    /// Connects to the given port indices and checks that a Prophet 12 answers.
    /// Returns its OS version, e.g. "1.4.2".
    pub fn connect(&self, input: usize, output: usize) -> CmdResult<String> {
        self.close_synth(); // close any previous connection first
        let reports = Arc::clone(&self.reports);
        let outbox = Arc::clone(&self.outbox);
        let setup = Arc::clone(&self.setup);
        let play = Arc::clone(&self.play);
        let ctx = self.ctx.clone();
        let listener = move |event| {
            match event {
                FromSynth::Selected(location) => {
                    sound_replaced(&outbox, &reports, Some(location));
                }
                FromSynth::Changed(change) => {
                    if let Some(index) = change.number.checked_sub(global::NRPN) {
                        lock(&setup).set(index.into(), change.value);
                    }
                    let mut reports = lock(&reports);
                    if let Some(late) = &mut reports.late {
                        late.push(change);
                    }
                    reports.changes.push(change);
                }
                FromSynth::Played(played) => lock(&play).played(played),
            }
            ctx.request_repaint();
        };
        let mut synth = Synth::connect_following(&input.to_string(), &output.to_string(), listener)
            .str_err()?;
        let version = synth
            .identify()
            .map_err(|e| format!("The ports opened, but no Prophet 12 answered. {e}"))?;
        // Without them the usual settings are assumed.
        let mut setup = MidiSetup::default();
        if let Ok(globals) = synth.fetch_globals() {
            for index in [
                GLOBAL_MIDI_CHANNEL,
                GLOBAL_PARAM_SEND,
                GLOBAL_PARAM_RECEIVE,
                GLOBAL_PROGRAM_CHANGE,
            ] {
                if let Some(value) = global_parameter(&globals, index) {
                    setup.set(index, value.into());
                }
            }
        }
        *lock(&self.setup) = setup;
        let player = synth.player();
        lock(&self.play).connect(Box::new(move |message| {
            // A synth that has gone is noticed by the watch on its ports.
            let _ = player.send(message);
        }));
        *lock(&self.synth) = Some(synth);
        Ok(os_version_text(&version))
    }

    pub fn disconnect(&self) {
        self.close_synth();
    }

    /// Plays a message from the app's keyboard, on the synth's channel.
    pub fn play(&self, message: &[u8]) {
        let channel = lock(&self.setup).channel;
        lock(&self.play).send(Source::App, message, channel);
    }

    /// The notes being held, from the app, a keyboard or the synth's own keys.
    pub fn held_notes(&self) -> BTreeSet<u8> {
        lock(&self.play).notes()
    }

    /// Where the pitch bend and mod wheel are, as last moved from any of them.
    pub fn wheels(&self) -> (u16, u8) {
        lock(&self.play).wheels()
    }

    /// Lets go of everything being played, as when the app closes.
    pub fn stop_playing(&self) {
        lock(&self.play).stop();
    }

    /// Whether notes let go keep sounding.
    pub fn holding(&self) -> bool {
        lock(&self.play).holding()
    }

    pub fn set_hold(&self, on: bool) {
        lock(&self.play).set_hold(on);
    }

    /// Whether the clock of the keyboard listened to is passed on to the synth.
    pub fn pass_clock(&self, on: bool) {
        lock(&self.play).set_clock(on);
    }

    /// Passes what the MIDI input named `port` plays through to the synth, in
    /// place of the one listened to before.
    pub fn listen_to(&self, port: Option<&str>) -> CmdResult<()> {
        // Stopped before what it held is let go; its thread takes these locks.
        let before = lock(&self.keyboard).take();
        drop(before);
        lock(&self.play).release(Source::Keyboard);
        let Some(port) = port else {
            return Ok(());
        };
        let play = Arc::clone(&self.play);
        let setup = Arc::clone(&self.setup);
        let ctx = self.ctx.clone();
        let keyboard = p12_midi::listen(port, move |message| {
            // Many times a second, and shown nowhere: no reason to redraw.
            if channel::is_clock(message) {
                lock(&play).clock(message);
                return;
            }
            let channel = lock(&setup).channel;
            lock(&play).send(Source::Keyboard, message, channel);
            ctx.request_repaint();
        })
        .str_err()?;
        *lock(&self.keyboard) = Some(keyboard);
        Ok(())
    }

    /// The program selected on the synth since this was last asked, if any.
    pub fn take_selection(&self) -> Option<Location> {
        lock(&self.reports).selected.take()
    }

    /// The parameter changes made on the synth since this was last asked, and
    /// whether the sound was replaced. The first are those made before that,
    /// to the sound that was there; the last are to the one there now.
    pub fn take_changes(&self) -> (Vec<nrpn::Change>, bool, Vec<nrpn::Change>) {
        let mut reports = lock(&self.reports);
        (
            std::mem::take(&mut reports.before),
            std::mem::take(&mut reports.replaced),
            std::mem::take(&mut reports.changes),
        )
    }

    /// Reads the sound being edited on the synth and the Global settings, for
    /// `take_sound` and `take_globals`. Returns at once; an audition note keeps
    /// sounding.
    pub fn read_sound(self: &Arc<Self>) {
        let backend = Arc::clone(self);
        let generation = self.sound_generation();
        thread::spawn(move || {
            let (sound, globals) = match lock(&backend.synth).as_mut() {
                // Another program was selected while waiting, and is read in its turn.
                Some(_) if lock(&backend.reports).generation != generation => return,
                Some(synth) => (synth.fetch_edit_buffer().ok(), synth.fetch_globals().ok()),
                None => (None, None),
            };
            let mut reports = lock(&backend.reports);
            reports.globals = globals;
            // Not if another program was selected meanwhile.
            if reports.generation == generation {
                if reports.first.is_none() {
                    reports.first.clone_from(&sound);
                }
                reports.sound = Some(sound);
            }
            backend.ctx.request_repaint();
        });
    }

    /// The outcome of `read_sound` since this was last asked.
    pub fn take_sound(&self) -> Option<Option<Program>> {
        lock(&self.reports).sound.take()
    }

    /// Reads the sound again, for `take_polled`, to catch what the synth
    /// doesn't report, such as a basic patch loaded from its panel. Returns at
    /// once, and does nothing while the synth is busy or changes are waiting to
    /// be sent.
    pub fn poll_sound(self: &Arc<Self>) {
        if self.polling.swap(true, Ordering::Relaxed) {
            return;
        }
        let backend = Arc::clone(self);
        let generation = self.sound_generation();
        thread::spawn(move || {
            let idle = !lock(&backend.outbox).sending;
            let sound = backend
                .synth
                .try_lock()
                .ok()
                .filter(|_| idle)
                .and_then(|mut synth| synth.as_mut()?.fetch_edit_buffer().ok());
            let mut reports = lock(&backend.reports);
            if let Some(sound) = sound
                && reports.generation == generation
            {
                reports.polled = Some(sound);
                backend.ctx.request_repaint();
            }
            backend.polling.store(false, Ordering::Relaxed);
        });
    }

    pub fn take_polled(&self) -> Option<Program> {
        lock(&self.reports).polled.take()
    }

    /// Reads the sound for `take_checked`, before the app replaces it. Returns
    /// at once. Unlike `poll_sound` it waits for the synth and for changes on
    /// their way to it, and always has an outcome: `None` if the sound couldn't
    /// be read, or another program was selected meanwhile.
    pub fn check_sound(self: &Arc<Self>) {
        let backend = Arc::clone(self);
        thread::spawn(move || {
            backend.finish_sending();
            let mut synth = lock(&backend.synth);
            let generation = backend.sound_generation();
            let idle = !lock(&backend.outbox).sending;
            let sound = synth
                .as_mut()
                .filter(|_| idle)
                .and_then(|synth| synth.fetch_edit_buffer().ok());
            drop(synth);
            let mut reports = lock(&backend.reports);
            reports.checked = Some(sound.filter(|_| reports.generation == generation));
            backend.ctx.request_repaint();
        });
    }

    /// The outcome of `check_sound` since this was last asked.
    pub fn take_checked(&self) -> Option<Option<Program>> {
        lock(&self.reports).checked.take()
    }

    pub fn take_globals(&self) -> Option<Vec<u8>> {
        lock(&self.reports).globals.take()
    }

    pub fn midi_setup(&self) -> MidiSetup {
        *lock(&self.setup)
    }

    /// Changes a parameter, or a note or velocity of the arpeggiator's pattern,
    /// in the sound being edited on the synth; nothing is stored. Returns at
    /// once: a thread sends what is queued, when the synth is free, leaving out
    /// values already replaced by newer ones.
    pub fn set_parameter(self: &Arc<Self>, number: u16, value: u16) {
        lock(&self.outbox).set(number, value);
        self.send_queued();
    }

    /// Waits for the changes on their way to the synth, but not for long.
    pub fn finish_sending(&self) {
        let give_up = Instant::now() + CHECK_WAIT;
        while lock(&self.outbox).sending && Instant::now() < give_up {
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Gives the sound being edited a pattern with another number of steps.
    /// That number has no NRPN, so the sound is read, changed and sent back.
    pub fn set_pattern(self: &Arc<Self>, layer: Layer, pattern: arp::Pattern) {
        lock(&self.outbox).patterns[layer as usize] = Some(pattern);
        self.send_queued();
    }

    /// Selects a program on the synth, as from its panel. Returns at once;
    /// `take_changes` reports the sound as replaced when it has been sent.
    pub fn select_program(self: &Arc<Self>, location: Location) {
        lock(&self.outbox).select = Some(location);
        self.send_queued();
    }

    /// Reads the program stored in a slot, for `take_slots`. Returns at once;
    /// changes waiting to be sent go first, and a slot not yet asked for gives
    /// way to this one.
    pub fn read_slot(self: &Arc<Self>, location: Location) {
        lock(&self.outbox).read = Some(location);
        self.send_queued();
    }

    /// The slots `read_slot` has read since this was last asked; `None` for one
    /// the synth didn't answer for.
    pub fn take_slots(&self) -> Vec<(Location, Option<Program>)> {
        std::mem::take(&mut lock(&self.reports).slots)
    }

    /// Starts the sending thread, unless it is running.
    fn send_queued(self: &Arc<Self>) {
        if std::mem::replace(&mut lock(&self.outbox).sending, true) {
            return;
        }
        let backend = Arc::clone(self);
        thread::spawn(move || {
            loop {
                let (next, cleared) = {
                    let mut outbox = lock(&backend.outbox);
                    let next = outbox.next();
                    outbox.sending = next.is_some();
                    (next, outbox.cleared)
                };
                let Some(next) = next else { break };
                let channel = lock(&backend.setup).channel;
                // The audition note keeps sounding, so the change can be heard.
                let mut synth = lock(&backend.synth);
                let Some(synth) = synth.as_mut() else {
                    continue;
                };
                // The change taken was for a sound replaced since.
                let replaced = || lock(&backend.outbox).cleared != cleared;
                // A failure means the synth is gone, which the port watch reports.
                let _ = match next {
                    // It is in the page's copy.
                    Outgoing::Parameter(number, _) if number < global::NRPN && replaced() => Ok(()),
                    Outgoing::Parameter(number, value) => {
                        let sent = synth.send_nrpn(channel, number, value);
                        // Later changes go by the new channel or setting.
                        if let Some(index) = number.checked_sub(global::NRPN) {
                            lock(&backend.setup).set(index.into(), value);
                        }
                        sent
                    }
                    // Reported once sent, so the sound read next is the new one.
                    Outgoing::Select(location) => {
                        let sent = backend.replacing(synth, |synth| {
                            synth.select_program(channel, location).str_err()
                        });
                        match sent {
                            Ok(()) => {
                                report_replaced(&backend.reports, None);
                                lock(&backend.reports).at = Some(location);
                            }
                            Err(e) => lock(&backend.reports).refused = Some(e),
                        }
                        backend.ctx.request_repaint();
                        Ok(())
                    }
                    Outgoing::Read(location) => {
                        let read = synth.fetch_program(location).ok();
                        lock(&backend.reports).slots.push((location, read));
                        backend.ctx.request_repaint();
                        Ok(())
                    }
                    // Another program selected meanwhile keeps its own pattern.
                    Outgoing::Pattern(layer, pattern) => {
                        backend.edit_sound(synth, channel, replaced, |sound| {
                            sound.set_arp_pattern(layer, &pattern);
                        })
                    }
                };
            }
        });
    }

    /// Changes what has no NRPN in the sound being edited: reads it, makes the
    /// `edit` and sends it back, unless it has been `replaced` meanwhile.
    fn edit_sound(
        &self,
        synth: &mut Synth,
        channel: u8,
        replaced: impl Fn() -> bool,
        edit: impl FnOnce(&mut Program),
    ) -> p12_midi::Result<()> {
        lock(&self.reports).late = Some(Vec::new());
        let sent = synth.fetch_edit_buffer().and_then(|mut sound| {
            if replaced() {
                return Ok(());
            }
            edit(&mut sound);
            synth.send_edit_buffer(&sound)?;
            thread::sleep(LATE_REPORTS);
            // Knobs turned meanwhile were put back.
            let late = lock(&self.reports).late.take().unwrap_or_default();
            for change in late
                .iter()
                .filter(|c| c.number < global::NRPN && arp::place(c.number).is_none())
            {
                synth.send_nrpn(channel, change.number, change.value)?;
            }
            Ok(())
        });
        lock(&self.reports).late = None;
        sent
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// Reads a selection such as `U1` or `user`. If cancelled, returns what was
    /// read so far and false.
    pub fn read_programs(&self, selection: &str) -> CmdResult<(Vec<Patch>, bool)> {
        let locations = parse_selection(selection).str_err()?;
        self.with_synth(|synth| {
            let mut patches = Vec::new();
            let complete = self.fetch(synth, &locations, "Reading", |location, program| {
                patches.push(lock(&self.library).insert(Origin::Synth, Some(location), program));
            })?;
            Ok((patches, complete))
        })
    }

    /// Loads a .syx file into the File pane, replacing the list there. The old
    /// list is only dropped once the new file has been read.
    pub fn open_syx(&self, path: &Path) -> CmdResult<OpenedFile> {
        let (programs, skipped) = read_syx(path)?;
        let mut library = lock(&self.library);
        library.patches.retain(|_, p| p.origin != Origin::File);
        let patches = programs
            .into_iter()
            .map(|(location, program)| library.insert(Origin::File, location, program))
            .collect();
        Ok(OpenedFile { patches, skipped })
    }

    /// Adds the programs of a .syx file to the File pane's list.
    pub fn add_syx(&self, path: &Path) -> CmdResult<OpenedFile> {
        let (programs, skipped) = read_syx(path)?;
        let mut library = lock(&self.library);
        let patches = programs
            .into_iter()
            .map(|(location, program)| library.insert(Origin::File, location, program))
            .collect();
        Ok(OpenedFile { patches, skipped })
    }

    /// Empties the File pane's list, for a new one.
    pub fn close_file(&self) {
        lock(&self.library)
            .patches
            .retain(|_, p| p.origin != Origin::File);
    }

    /// Copies patches (from the synth or the list) into the File pane's list,
    /// keeping their slots.
    pub fn copy_to_file(&self, ids: &[u32]) -> CmdResult<Vec<Patch>> {
        let mut library = lock(&self.library);
        let sources = ids
            .iter()
            .map(|&id| library.get(id).map(|p| (p.location, p.program.clone())))
            .collect::<CmdResult<Vec<_>>>()?;
        Ok(sources
            .into_iter()
            .map(|(location, program)| library.insert(Origin::File, location, program))
            .collect())
    }

    /// Removes patches from the File pane's list. Nothing on disk changes.
    pub fn remove_from_file(&self, ids: &[u32]) {
        lock(&self.library)
            .patches
            .retain(|id, p| !(p.origin == Origin::File && ids.contains(id)));
    }

    /// Gives patches in the File pane's list new slots (Renumber), e.g. to plan a
    /// bank. Only the list changes; save it to keep the new numbers.
    pub fn set_file_locations(&self, changes: &[(u32, String)]) -> CmdResult<Vec<Patch>> {
        let mut library = lock(&self.library);
        let parsed = changes
            .iter()
            .map(|(id, location)| Ok((*id, location.parse::<Location>().str_err()?)))
            .collect::<CmdResult<Vec<_>>>()?;
        let mut updated = Vec::new();
        for (id, location) in parsed {
            let stored = library
                .patches
                .get_mut(&id)
                .filter(|p| p.origin == Origin::File)
                .ok_or_else(|| format!("Patch {id} is not in the File pane"))?;
            stored.location = Some(location);
            updated.push(Patch::new(id, Some(location), &stored.program));
        }
        Ok(updated)
    }

    /// Saves patches into one .syx file.
    pub fn save_syx(&self, ids: &[u32], path: &Path) -> CmdResult<()> {
        let messages = lock(&self.library).messages(ids)?;
        write_syx(path, &messages)
    }

    /// Saves each patch as its own .syx file in `dir`. No file is replaced by
    /// a different one: the new file gets a number instead.
    pub fn save_syx_split(&self, ids: &[u32], dir: &Path) -> CmdResult<()> {
        let mut saved = BTreeSet::new();
        for message in lock(&self.library).messages(ids)? {
            let location = match &message {
                Message::ProgramDump { location, .. } => Some(*location),
                _ => None,
            };
            let program = message.program().expect("library messages are dumps");
            let name = syx::file_name(location, program);
            let data = syx::encode(std::slice::from_ref(&message));
            let path = split_path(dir, &name, &data, &saved);
            write_syx(&path, std::slice::from_ref(&message))?;
            saved.insert(path);
        }
        Ok(())
    }

    /// Loads a patch into the edit buffer, nothing is stored on the synth, and
    /// plays a note with it if the audition settings ask for one.
    pub fn audition(self: &Arc<Self>, id: u32, settings: Audition) -> CmdResult<()> {
        let program = lock(&self.library).get(id)?.program.clone();
        let started = self.with_synth(|synth| {
            self.replacing(synth, |synth| synth.send_edit_buffer(&program).str_err())?;
            if !settings.play_note {
                return Ok(None);
            }
            let channel = match settings.channel {
                0 => synth_channel(synth),
                channel => channel,
            };
            thread::sleep(AUDITION_LOAD_SETTLE);
            synth
                .note_on(channel, settings.note, AUDITION_VELOCITY)
                .str_err()?;
            let note = SoundingNote {
                generation: self.note_generation.fetch_add(1, Ordering::SeqCst) + 1,
                channel,
                note: settings.note,
            };
            *lock(&self.sounding) = Some(note);
            Ok(Some(note.generation))
        })?;
        if let Some(generation) = started {
            let backend = Arc::clone(self);
            let length = Duration::from_millis(settings.length_ms.into());
            thread::spawn(move || {
                thread::sleep(length);
                let mut guard = lock(&backend.synth);
                let mut sounding = lock(&backend.sounding);
                // A newer audition, or any other use of the synth, has already stopped it.
                if sounding.is_some_and(|note| note.generation == generation)
                    && let (Some(note), Some(synth)) = (sounding.take(), guard.as_mut())
                {
                    let _ = synth.note_off(note.channel, note.note);
                }
            });
        }
        Ok(())
    }

    /// Puts a sound in the edit buffer, first selecting `slot` on the synth if
    /// given, so that its panel shows where the sound came from. Nothing is
    /// stored on the synth. Returns the slot's own sound, as the synth loaded
    /// it, if it could be read.
    pub fn load_sound(
        &self,
        program: &Program,
        slot: Option<Location>,
    ) -> CmdResult<Option<Program>> {
        self.with_synth(|synth| {
            let channel = slot.map(|_| synth_channel(synth));
            self.replacing(synth, |synth| {
                let mut stored = None;
                if let (Some(slot), Some(channel)) = (slot, channel) {
                    synth.select_program(channel, slot).str_err()?;
                    thread::sleep(SELECT_SETTLE);
                    stored = synth.fetch_edit_buffer().ok();
                }
                synth.send_edit_buffer(program).str_err()?;
                Ok(stored)
            })
        })
    }

    /// The one way programs get stored on the synth: reads the current contents
    /// of `targets` and saves them as a backup, writes `make(slot, current,
    /// all_current)` to each slot, then reads every slot back and checks it
    /// matches. `all_current` holds what was just read from every target.
    ///
    /// An `Err` means nothing was written. Once writing has started, what went
    /// wrong is in the report, with what the slots hold now and the backup.
    fn write_and_verify(
        &self,
        synth: &mut Synth,
        targets: &BTreeSet<Location>,
        (verb, backup_prefix): (&str, &str),
        make: impl Fn(Location, &Program, &BTreeMap<Location, Program>) -> CmdResult<Program>,
    ) -> CmdResult<WriteReport> {
        let mut current = Vec::new();
        let complete = self.fetch(synth, targets, "Backing up", |location, program| {
            current.push((location, program))
        })?;
        if !complete {
            return Err("Cancelled before anything was written".into());
        }
        let backup = unique_backup_file(&paths::backup_dir()?, backup_prefix);
        let previous: Vec<_> = current
            .iter()
            .map(|(location, program)| Message::ProgramDump {
                location: *location,
                program: program.clone(),
            })
            .collect();
        write_syx(&backup, &previous)?;
        let all_current: BTreeMap<Location, Program> = current.iter().cloned().collect();
        let plan = current
            .iter()
            .map(|(location, program)| Ok((*location, make(*location, program, &all_current)?)))
            .collect::<CmdResult<Vec<_>>>()?;
        // The synth loads every program it receives into the edit buffer. The
        // sound there is sent back afterwards; the copy is in case it can't be.
        let before = self.sound_generation();
        lock(&self.reports).late = Some(Vec::new());
        let known: Vec<&Program> = all_current.values().collect();
        let edited = match self.keep_unstored(synth, &known) {
            Ok((edited, _)) => edited,
            Err(e) => {
                lock(&self.reports).late = None;
                return Err(format!("{e} Nothing was written."));
            }
        };
        // From here on the synth may have changed, so carry on as far as
        // possible and keep the first thing that went wrong.
        let mut failure = None;
        for (i, (target, program)) in plan.iter().enumerate() {
            if let Err(e) = synth.write_program(*target, program, WRITE_SETTLE) {
                failure = Some(format!("Writing stopped at {target}: {e}."));
                break;
            }
            self.report(
                format!("{verb} {target} {}", program.name()),
                i + 1,
                plan.len(),
            );
        }
        let after = self.sound_generation();
        // Loaded by the last write, for telling whether it was edited since.
        let written_last = synth.fetch_edit_buffer().ok();

        let mut read_back = BTreeMap::new();
        let checked = self.fetch(synth, targets, "Verifying", |location, program| {
            read_back.insert(location, program);
        });
        let unread: Vec<String> = targets
            .iter()
            .filter(|location| !read_back.contains_key(location))
            .map(Location::to_string)
            .collect();
        if let Err(e) = checked {
            failure.get_or_insert(format!("The slots couldn't be checked after writing: {e}."));
        }
        let slots: Vec<_> = read_back
            .iter()
            .map(|(location, now)| (&all_current[location], now))
            .collect();
        let selected = lock(&self.reports).on_panel.filter(|_| after != before);
        let mut loaded = false;
        let still_loaded = self.sound_generation() != after;
        if !still_loaded
            && let Some(last) = written_last
            && let Ok(now) = synth.fetch_edit_buffer()
            && !same_sound(&last, &now)
        {
            self.keep_changed(&now);
        }
        let put_back = if still_loaded {
            // Selected on the synth since the last write, so still loaded.
            Ok(())
        } else if let Some(slot) = selected {
            // Selected between two writes, the second of which took its place.
            match read_back.get(&slot) {
                Some(program) => synth.send_edit_buffer(program),
                None => synth
                    .fetch_program(slot)
                    .and_then(|program| synth.send_edit_buffer(&program)),
            }
        } else {
            let next = edited.edit_buffer_after(&slots);
            loaded = !edited.is_stored_as(next);
            synth.send_edit_buffer(next)
        };
        loaded &= put_back.is_ok();
        if !still_loaded {
            thread::sleep(LATE_REPORTS);
        }
        let late = lock(&self.reports).late.take().unwrap_or_default();
        if !still_loaded && selected.is_none() {
            let changed = with_changes(&edited, &late);
            if !same_sound(&changed, &edited) {
                self.keep_changed(&changed);
            }
        }
        lock(&self.reports).first = None;

        let mut written = Vec::new();
        let mut mismatches = Vec::new();
        for (location, program) in read_back {
            if plan
                .iter()
                .any(|(t, p)| *t == location && !p.is_stored_as(&program))
            {
                mismatches.push(location.to_string());
            }
            written.push(lock(&self.library).insert(Origin::Synth, Some(location), program));
        }
        if !mismatches.is_empty() {
            failure.get_or_insert(format!(
                "Verification failed for {}.",
                mismatches.join(", ")
            ));
        }
        if let Err(e) = put_back {
            failure.get_or_insert(format!("The sound being edited couldn't be put back: {e}."));
        }
        Ok(WriteReport {
            failure: failure.map(|why| {
                format!(
                    "{why} The previous contents are saved in {}",
                    backup.display()
                )
            }),
            backup_path: backup.display().to_string(),
            written,
            unread,
            loaded,
        })
    }

    /// Writes patches to User slots, with backup and verification: (id, target slot) pairs.
    pub fn write_programs(&self, writes: &[(u32, String)]) -> CmdResult<WriteReport> {
        let mut plan = BTreeMap::new();
        {
            let library = lock(&self.library);
            for (id, target) in writes {
                let target: Location = target.parse().str_err()?;
                if !target.is_user() {
                    return Err(read_only_error(target));
                }
                plan.insert(target, library.get(*id)?.program.clone());
            }
        }
        if plan.len() != writes.len() {
            return Err("Several patches would be written to the same slot".into());
        }
        let targets: BTreeSet<Location> = plan.keys().copied().collect();
        self.with_synth(|synth| {
            self.write_and_verify(
                synth,
                &targets,
                ("Writing", "before-write"),
                |location, _, _| Ok(plan[&location].clone()),
            )
        })
    }

    /// The app is about to put another sound in the edit buffer: what is still
    /// being read is of the old one, and isn't reported.
    pub fn replacing_sound(&self) {
        let mut reports = lock(&self.reports);
        reports.generation += 1;
        reports.sound = None;
        reports.polled = None;
    }

    /// How many times another program has taken over the edit buffer.
    pub fn sound_generation(&self) -> u64 {
        lock(&self.reports).generation
    }

    /// Stores the sound being edited on the synth in a User slot under `name`,
    /// with backup and verification. `was` and `generation` are the sound's
    /// name and `sound_generation` when saving was asked for; nothing is
    /// written if another sound is on the synth by now. Also returns the sound
    /// as stored, which changes made meanwhile aren't in.
    pub fn save_sound(
        &self,
        target: Location,
        name: &str,
        (was, generation): (&str, u64),
    ) -> CmdResult<(WriteReport, Program)> {
        if !target.is_user() {
            return Err(read_only_error(target));
        }
        // Changes still on their way are part of the sound.
        while lock(&self.outbox).sending {
            thread::sleep(Duration::from_millis(5));
        }
        self.with_synth(|synth| {
            let mut sound = synth.fetch_edit_buffer().str_err()?;
            if sound.name() != was || self.sound_generation() != generation {
                return Err(
                    "Another sound is on the synth than when you chose Save. Nothing was written."
                        .into(),
                );
            }
            if name != was {
                sound.set_name(name).str_err()?;
            }
            let report = self.write_and_verify(
                synth,
                &BTreeSet::from([target]),
                ("Saving", "before-write"),
                |_, _, _| Ok(sound.clone()),
            )?;
            // So that the sound being edited carries the name it was saved under.
            // It is the same sound, so changes made since the save began stay.
            // It is stored by now, so a failure here isn't one of saving.
            if name != was && report.failure.is_none() {
                let replaced = || self.sound_generation() != generation;
                let channel = lock(&self.setup).channel;
                let _ = self.edit_sound(synth, channel, replaced, |edited| {
                    // Checked when it was stored.
                    let _ = edited.set_name(name);
                });
            }
            Ok((report, sound))
        })
    }

    /// Renames patches: (id, new name) pairs. Patches read from the synth are
    /// renamed on the synth: each slot is read again and only the name in that
    /// fresh copy changes, so edits made on the synth since it was read aren't
    /// lost. Patches from a file are renamed in the app only.
    pub fn rename_programs(&self, renames: &[(u32, String)]) -> CmdResult<RenameReport> {
        let mut on_synth = BTreeMap::new();
        let mut in_app = Vec::new();
        {
            let library = lock(&self.library);
            for (id, new_name) in renames {
                name::validate(new_name).str_err()?;
                let stored = library.get(*id)?;
                match (stored.origin, stored.location) {
                    (Origin::Synth, Some(location)) if !location.is_user() => {
                        return Err(format!(
                            "{}. Copy the patch to a User slot to rename it.",
                            read_only_error(location)
                        ));
                    }
                    (Origin::Synth, Some(location)) => {
                        on_synth.insert(location, new_name.clone());
                    }
                    _ => in_app.push((*id, new_name)),
                }
            }
        }

        // The synth first: if renaming there fails outright, no name has
        // changed in the app either.
        let mut patches = Vec::new();
        let (mut backup_path, mut unread, mut failure) = (None, Vec::new(), None);
        if !on_synth.is_empty() {
            let targets: BTreeSet<Location> = on_synth.keys().copied().collect();
            let report = self.with_synth(|synth| {
                self.write_and_verify(
                    synth,
                    &targets,
                    ("Renaming", "before-rename"),
                    |location, current, _| {
                        let mut program = current.clone();
                        program.set_name(&on_synth[&location]).str_err()?;
                        Ok(program)
                    },
                )
            })?;
            backup_path = Some(report.backup_path);
            patches.extend(report.written);
            (unread, failure) = (report.unread, report.failure);
        }
        {
            let mut library = lock(&self.library);
            for (id, new_name) in in_app {
                let stored = library.patches.get_mut(&id).expect("checked above");
                stored.program.set_name(new_name).str_err()?;
                patches.push(Patch::new(id, stored.location, &stored.program));
            }
        }

        Ok(RenameReport {
            backup_path,
            patches,
            unread,
            failure,
        })
    }

    /// Copies a patch's Layer A (sound and name) into Layer B of a User slot.
    /// The slot is read again first, so its Layer A is kept exactly as it is on
    /// the synth; then the usual backup, write and verify follow.
    pub fn copy_to_layer_b(&self, id: u32, target: &str) -> CmdResult<WriteReport> {
        let source = lock(&self.library).get(id)?.program.clone();
        let target: Location = target.parse().str_err()?;
        if !target.is_user() {
            return Err(read_only_error(target));
        }
        self.with_synth(|synth| {
            self.write_and_verify(
                synth,
                &BTreeSet::from([target]),
                ("Writing Layer B of", "before-layer-b"),
                |_, current, _| Ok(current.with_layer_b_from(&source)),
            )
        })
    }

    /// Whether an init template has been captured.
    pub fn has_init_template() -> CmdResult<bool> {
        Ok(load_init_template()?.is_some())
    }

    /// Reads the edit buffer and keeps it as the init template. The user loads
    /// the synth's Basic Patch into the edit buffer first (Global → Basic Patch
    /// → Write Now).
    pub fn capture_init_template(&self) -> CmdResult<String> {
        let program = self.with_synth(|synth| synth.fetch_edit_buffer().str_err())?;
        write_syx(
            &init_template_path()?,
            &[Message::EditBufferDump(program.clone())],
        )?;
        Ok(program.name())
    }

    /// The init template under the name initialized sounds and slots get.
    fn init_sound_template() -> CmdResult<Program> {
        let mut template = load_init_template()?.ok_or("No init template has been captured yet")?;
        template.set_name(INIT_NAME).str_err()?;
        Ok(template)
    }

    /// Starts a new sound: puts the init template in the edit buffer. Nothing
    /// is stored on the synth.
    pub fn init_sound(&self) -> CmdResult<()> {
        self.load_sound(&Self::init_sound_template()?, None)?;
        Ok(())
    }

    /// Writes the init template, named "Init Patch", to User slots, with backup
    /// and verification.
    pub fn init_programs(&self, locations: &[String]) -> CmdResult<WriteReport> {
        let template = Self::init_sound_template()?;
        let mut targets = BTreeSet::new();
        for location in locations {
            let target: Location = location.parse().str_err()?;
            if !target.is_user() {
                return Err(read_only_error(target));
            }
            targets.insert(target);
        }
        self.with_synth(|synth| {
            self.write_and_verify(
                synth,
                &targets,
                ("Initializing", "before-init"),
                |_, _, _| Ok(template.clone()),
            )
        })
    }

    /// Swaps the programs in each pair of slots. The swap uses what is on the
    /// synth when it starts, read during the backup, and is verified like any
    /// other write.
    pub fn swap_programs(&self, pairs: &[(String, String)]) -> CmdResult<WriteReport> {
        let partners = swap_partners(pairs)?;
        let targets: BTreeSet<Location> = partners.keys().copied().collect();
        self.with_synth(|synth| {
            self.write_and_verify(
                synth,
                &targets,
                ("Swapping", "before-swap"),
                |location, _, current| Ok(current[&partners[&location]].clone()),
            )
        })
    }

    /// Moves programs between User slots: each (from, to) pair writes the program
    /// in `from` to `to`. Used to move patches and shift the ones in between. Like
    /// a swap, it uses what is on the synth when it starts and is verified.
    pub fn move_programs(&self, moves: &[(String, String)]) -> CmdResult<WriteReport> {
        let sources = move_sources(moves)?;
        let targets: BTreeSet<Location> = sources.keys().copied().collect();
        self.with_synth(|synth| {
            self.write_and_verify(
                synth,
                &targets,
                ("Moving", "before-move"),
                |location, _, current| Ok(current[&sources[&location]].clone()),
            )
        })
    }

    /// Writes a restore point's programs back to their slots. Goes through the
    /// usual backup and verification, so a restore can itself be undone.
    pub fn restore(&self, path: &str) -> CmdResult<WriteReport> {
        let (programs, damaged) = backup_programs(&restore_point_file(path)?)?;
        if damaged {
            return Err(
                "This restore point is damaged, so nothing was written. Open it in the File \
                 pane to write back the patches that can still be read."
                    .into(),
            );
        }
        let programs: BTreeMap<_, _> = programs
            .into_iter()
            .filter(|(location, _)| location.is_user())
            .collect();
        if programs.is_empty() {
            return Err("This restore point holds no User programs".into());
        }
        let targets: BTreeSet<Location> = programs.keys().copied().collect();
        self.with_synth(|synth| {
            self.write_and_verify(
                synth,
                &targets,
                ("Restoring", "before-restore"),
                |location, _, _| Ok(programs[&location].clone()),
            )
        })
    }
}

/// Suggested tidy versions of the given names (see `p12_core::name::cleanify`).
pub fn cleanify_names(names: &[String]) -> Vec<String> {
    names.iter().map(|n| name::cleanify(n)).collect()
}

/// The channel the synth receives on, from its Global parameters: channel 1
/// when it is set to All or can't be asked.
fn synth_channel(synth: &mut Synth) -> u8 {
    synth
        .fetch_globals()
        .ok()
        .and_then(|globals| global_parameter(&globals, GLOBAL_MIDI_CHANNEL))
        .filter(|channel| (1..=16).contains(channel))
        .unwrap_or(1)
}

// ───────────────────────────── Swapping ─────────────────────────────

/// Pairs each slot with the one it swaps with, in both directions. Every slot
/// must be a User slot and appear only once.
fn swap_partners(pairs: &[(String, String)]) -> CmdResult<BTreeMap<Location, Location>> {
    let mut partners = BTreeMap::new();
    for (a, b) in pairs {
        let (a, b): (Location, Location) = (a.parse().str_err()?, b.parse().str_err()?);
        for slot in [a, b] {
            if !slot.is_user() {
                return Err(read_only_error(slot));
            }
            if partners.contains_key(&slot) {
                return Err(format!("{slot} can only take part in one swap at a time"));
            }
        }
        if a == b {
            return Err(format!("{a} can't be swapped with itself"));
        }
        partners.insert(a, b);
        partners.insert(b, a);
    }
    if partners.is_empty() {
        return Err("Nothing to swap".into());
    }
    Ok(partners)
}

// ───────────────────────────── Moving ─────────────────────────────

/// Maps each slot to the slot whose program it receives, from (from, to)
/// pairs. The pairs must rearrange a set of User slots among themselves, so
/// that no program is lost: every slot written to is also moved away from.
fn move_sources(moves: &[(String, String)]) -> CmdResult<BTreeMap<Location, Location>> {
    let mut sources = BTreeMap::new();
    let mut from_slots = BTreeSet::new();
    for (from, to) in moves {
        let (from, to): (Location, Location) = (from.parse().str_err()?, to.parse().str_err()?);
        for slot in [from, to] {
            if !slot.is_user() {
                return Err(read_only_error(slot));
            }
        }
        if !from_slots.insert(from) {
            return Err(format!("{from} can only be moved to one slot"));
        }
        if sources.insert(to, from).is_some() {
            return Err(format!("Several patches would be moved to {to}"));
        }
    }
    if sources.is_empty() {
        return Err("Nothing to move".into());
    }
    if sources.keys().ne(from_slots.iter()) {
        return Err("Those moves would overwrite patches that aren't moved anywhere".into());
    }
    Ok(sources)
}

// ───────────────────────────── Restore points ─────────────────────────────

/// The automatic backups made before each kind of change, by file name prefix.
const BACKUP_KINDS: [(&str, &str); 7] = [
    ("before-write", "Write"),
    ("before-swap", "Swap"),
    ("before-move", "Move"),
    ("before-rename", "Rename"),
    ("before-init", "Initialize"),
    ("before-layer-b", "Layer B copy"),
    ("before-restore", "Restore"),
];

/// The kind, time and number within that second of a backup from its file
/// name, or None if the file isn't an automatic backup.
fn parse_backup_name(file_name: &str) -> Option<(&'static str, String, u32)> {
    let stem = file_name.strip_suffix(".syx")?;
    let (kind, rest) = BACKUP_KINDS.iter().find_map(|(prefix, kind)| {
        let rest = stem.strip_prefix(prefix)?.strip_prefix('-')?;
        // "before-layer-b-…" must not count as some shorter prefix plus "-b-…".
        rest.starts_with(|c: char| c.is_ascii_digit())
            .then_some((*kind, rest))
    })?;
    let (date, time) = (rest.get(0..8)?, rest.get(9..15)?);
    let digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if !digits(date) || !digits(time) || rest.as_bytes().get(8) != Some(&b'-') {
        return None;
    }
    let number = rest
        .get(15..)
        .and_then(|s| s.strip_prefix('-')?.parse().ok())
        .unwrap_or(1);
    Some((
        kind,
        format!(
            "{}-{}-{} {}:{}:{}",
            &date[0..4],
            &date[4..6],
            &date[6..8],
            &time[0..2],
            &time[2..4],
            &time[4..6]
        ),
        number,
    ))
}

/// The programs a backup file holds, by slot, and whether the file is damaged:
/// a backup is program dumps back to back and nothing else, so anything that
/// doesn't read back as that has lost something.
fn backup_programs(path: &Path) -> CmdResult<(BTreeMap<Location, Program>, bool)> {
    let bytes = fs::read(path).map_err(|e| format!("Reading {}: {e}", path.display()))?;
    let dumps: Vec<Message> = syx::parse(&bytes)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Message(message @ Message::ProgramDump { .. }) => Some(message),
            _ => None,
        })
        .collect();
    let damaged = syx::encode(&dumps) != bytes;
    let programs = dumps
        .into_iter()
        .filter_map(|message| match message {
            Message::ProgramDump { location, program } => Some((location, program)),
            _ => None,
        })
        .collect();
    Ok((programs, damaged))
}

/// The automatic backups, newest first.
pub fn list_restore_points() -> CmdResult<Vec<RestorePoint>> {
    let dir = paths::backup_dir()?;
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(Vec::new()); // no backups made yet
    };
    let mut points: Vec<_> = entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let (kind, time, number) = parse_backup_name(path.file_name()?.to_str()?)?;
            // Tells apart backups of different kinds that 2.2.0 and earlier
            // made in the same second, which share a number.
            let modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
            let (programs, damaged) = backup_programs(&path).ok()?;
            let point = RestorePoint {
                path: path.display().to_string(),
                kind,
                time,
                slots: programs
                    .iter()
                    .map(|(location, program)| RestoreSlot {
                        location: location.to_string(),
                        name: program.name(),
                    })
                    .collect(),
                damaged,
            };
            (!programs.is_empty()).then_some(((point.time.clone(), number, modified), point))
        })
        .collect();
    points.sort_by(|(a, x), (b, y)| (b, &y.path).cmp(&(a, &x.path)));
    Ok(points.into_iter().map(|(_, point)| point).collect())
}

/// Checks that `path` is an automatic backup in the backup folder, so nothing
/// else can be restored from or deleted.
fn restore_point_file(path: &str) -> CmdResult<PathBuf> {
    let dir = paths::backup_dir()?.canonicalize().str_err()?;
    let file = Path::new(path)
        .canonicalize()
        .map_err(|e| format!("{path}: {e}"))?;
    let is_backup = file.parent() == Some(dir.as_path())
        && file
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(parse_backup_name)
            .is_some();
    if is_backup {
        Ok(file)
    } else {
        Err(format!("{path} is not a restore point"))
    }
}

pub fn delete_restore_point(path: &str) -> CmdResult<()> {
    let file = restore_point_file(path)?;
    fs::remove_file(&file).map_err(|e| format!("Deleting {}: {e}", file.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_selection_goes_first_and_reading_slots_last() {
        let at = |slot: &str| slot.parse::<Location>().unwrap();
        let mut outbox = Outbox {
            read: Some(at("U1:01")),
            ..Default::default()
        };
        // A newer slot takes the place of one still waiting.
        outbox.read = Some(at("U1:02"));
        outbox.queued.insert(20, 1);
        outbox.select = Some(at("U1:03"));
        assert!(matches!(outbox.next(), Some(Outgoing::Select(l)) if l == at("U1:03")));
        // Another program takes over: the changes to the old sound go, the reading doesn't.
        let before = outbox.cleared;
        outbox.clear();
        assert_ne!(outbox.cleared, before);
        assert!(matches!(outbox.next(), Some(Outgoing::Read(l)) if l == at("U1:02")));
        assert!(outbox.next().is_none());
    }
    use p12_core::pack::PROGRAM_SIZE;

    #[test]
    fn notes_drawn_in_a_waiting_pattern_are_sent_with_it() {
        let number = |step, velocity| {
            let layer = Layer::A;
            let place = arp::Place {
                layer,
                step,
                velocity,
            };
            place.number()
        };
        let mut outbox = Outbox::default();
        // For the old steps, so not to be sent after the new ones.
        outbox.set(number(0, false), 40);
        let steps = vec![arp::Step::new(60, 100); 3];
        outbox.patterns[0] = Some(arp::Pattern { steps });
        outbox.set(number(1, false), 48);
        outbox.set(number(2, true), 30);
        let Some(Outgoing::Pattern(Layer::A, sent)) = outbox.next() else {
            panic!("the pattern goes first");
        };
        assert_eq!(sent.steps[0], arp::Step::new(60, 100));
        assert_eq!(sent.steps[1], arp::Step::new(48, 100));
        assert_eq!(sent.steps[2], arp::Step::new(60, 30));
        assert!(outbox.next().is_none());
        // Once it is on its way, they follow it.
        outbox.set(number(1, false), 50);
        assert!(matches!(outbox.next(), Some(Outgoing::Parameter(_, 50))));
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect()
    }

    #[test]
    fn only_the_newest_recovered_sounds_are_kept() {
        let dir = std::env::temp_dir().join(format!("p12-recovered-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("my own.syx"), "").unwrap();
        let mut program = Program::from_bytes(&[0; 1024]).unwrap();
        for second in 10..22 {
            program.set_value(90, second);
            keep_in(&dir, &program, &format!("20261230-1200{second}"), 10).unwrap();
        }
        // The same sound again takes the place of its earlier copy.
        keep_in(&dir, &program, "20261230-120030", 10).unwrap();
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        fs::remove_dir_all(&dir).unwrap();
        assert_eq!(names.len(), 11);
        assert!(names[0].starts_with("20261230-120012"));
        assert!(names[9].starts_with("20261230-120030"));
        assert!(!names.iter().any(|n| n.starts_with("20261230-120021")));
        assert_eq!(names.last().unwrap(), "my own.syx");
    }

    #[test]
    fn changes_still_waiting_are_in_the_copy() {
        let mut outbox = Outbox::default();
        let pattern = arp::Pattern {
            steps: vec![arp::Step::new(60, 100); 3],
        };
        outbox.patterns[1] = Some(pattern.clone());
        outbox.set(90, 33);
        outbox.set(global::NRPN, 1);
        let mut sound = Program::from_bytes(&[0; 1024]).unwrap();
        outbox.finish(&mut sound);
        assert_eq!(sound.value(90), Some(33));
        assert_eq!(sound.arp_pattern(Layer::B), pattern);
        // Global settings aren't part of the sound, and are still sent.
        assert!(matches!(
            outbox.next(),
            Some(Outgoing::Parameter(global::NRPN, 1))
        ));
        assert!(outbox.next().is_none());
    }

    #[test]
    fn late_changes_are_in_the_copy() {
        let sound = Program::from_bytes(&[0; 1024]).unwrap();
        assert!(same_sound(&with_changes(&sound, &[]), &sound));
        let turned = nrpn::Change {
            channel: 0,
            number: 90,
            value: 33,
        };
        let changed = with_changes(&sound, &[turned]);
        assert_eq!(changed.value(90), Some(33));
        assert!(!same_sound(&changed, &sound));
        // The byte that slots don't keep, whichever way round.
        let mut data = [0; 1024];
        data[440] = 127;
        let held = Program::from_bytes(&data).unwrap();
        assert!(same_sound(&held, &sound) && same_sound(&sound, &held));
    }

    #[test]
    fn separate_files_never_replace_others() {
        let dir = files::test_dir("split");
        let mut saved = BTreeSet::new();
        let save = |data: &[u8], saved: &mut BTreeSet<PathBuf>| {
            let path = split_path(&dir, "U1-01 A.syx", data, saved);
            fs::write(&path, data).unwrap();
            saved.insert(path.clone());
            path.file_name().unwrap().to_str().unwrap().to_string()
        };
        assert_eq!(save(b"one", &mut saved), "U1-01 A.syx");
        assert_eq!(save(b"two", &mut saved), "U1-01 A (2).syx");
        // The same patch twice in one save still gets two files.
        assert_eq!(save(b"two", &mut saved), "U1-01 A (3).syx");
        // Saving again later reuses the file that already holds it.
        assert_eq!(save(b"two", &mut BTreeSet::new()), "U1-01 A (2).syx");
        assert_eq!(fs::read(dir.join("U1-01 A.syx")).unwrap(), b"one");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pairs_swap_partners() {
        let partners = swap_partners(&pairs(&[("U1:04", "U4:50"), ("U1:05", "U4:51")])).unwrap();
        assert_eq!(partners.len(), 4);
        assert_eq!(
            partners[&"U4:50".parse().unwrap()],
            "U1:04".parse().unwrap()
        );
        assert!(swap_partners(&pairs(&[("U1:04", "U1:04")])).is_err());
        assert!(swap_partners(&pairs(&[("U1:04", "U1:05"), ("U1:05", "U1:06")])).is_err());
        assert!(swap_partners(&pairs(&[("U1:04", "F1:01")])).is_err());
        assert!(swap_partners(&[]).is_err());
    }

    #[test]
    fn move_sources_rearrange_slots_among_themselves() {
        // U1:03 moves to U1:01; U1:01 and U1:02 shift down one place.
        let moves = pairs(&[("U1:03", "U1:01"), ("U1:01", "U1:02"), ("U1:02", "U1:03")]);
        let sources = move_sources(&moves).unwrap();
        assert_eq!(sources[&"U1:01".parse().unwrap()], "U1:03".parse().unwrap());
        // Across banks.
        assert!(move_sources(&pairs(&[("U1:99", "U2:01"), ("U2:01", "U1:99")])).is_ok());
        // U1:02 would be overwritten without going anywhere.
        assert!(move_sources(&pairs(&[("U1:01", "U1:02")])).is_err());
        assert!(move_sources(&pairs(&[("U1:01", "U1:02"), ("U1:01", "U1:03")])).is_err());
        assert!(move_sources(&pairs(&[("U1:01", "U1:02"), ("U1:03", "U1:02")])).is_err());
        assert!(move_sources(&pairs(&[("F1:01", "U1:01"), ("U1:01", "F1:01")])).is_err());
        assert!(move_sources(&[]).is_err());
    }

    #[test]
    fn parses_backup_names() {
        assert_eq!(
            parse_backup_name("before-rename-20261008-210232.syx"),
            Some(("Rename", "2026-10-08 21:02:32".to_string(), 1))
        );
        assert_eq!(
            parse_backup_name("before-layer-b-20261008-213831-2.syx"),
            Some(("Layer B copy", "2026-10-08 21:38:31".to_string(), 2))
        );
        assert_eq!(
            parse_backup_name("before-swap-20261010-120000.syx"),
            Some(("Swap", "2026-10-10 12:00:00".to_string(), 1))
        );
        assert_eq!(
            parse_backup_name("before-move-20261023-120000.syx"),
            Some(("Move", "2026-10-23 12:00:00".to_string(), 1))
        );
        assert_eq!(parse_backup_name("Test.syx"), None);
        assert_eq!(parse_backup_name("before-write-2026.syx"), None);
        assert_eq!(parse_backup_name("before-write-20261008-213831.txt"), None);
    }

    #[test]
    fn damaged_backups_are_noticed() {
        let dir = files::test_dir("damaged");
        let path = dir.join("before-write-20261229-120000.syx");
        let dump = |location: &str| Message::ProgramDump {
            location: location.parse().unwrap(),
            program: Program::from_bytes(&[0; PROGRAM_SIZE]).unwrap(),
        };
        let whole = syx::encode(&[dump("U1:01"), dump("U1:02")]);
        let read = |bytes: &[u8]| {
            fs::write(&path, bytes).unwrap();
            let (programs, damaged) = backup_programs(&path).unwrap();
            (programs.len(), damaged)
        };
        assert_eq!(read(&whole), (2, false));
        // Cut short, a byte lost inside a program, and junk after the last one.
        assert_eq!(read(&whole[..whole.len() - 100]), (1, true));
        let mut shorter = whole.clone();
        shorter.remove(100);
        assert_eq!(read(&shorter), (1, true));
        assert_eq!(read(&[&whole[..], &[0]].concat()), (2, true));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn backups_of_one_second_are_numbered_in_order() {
        let dir = files::test_dir("backup-numbers");
        let stamp = "20261229-120000";
        let next = |prefix| {
            let path = backup_file(&dir, prefix, stamp);
            fs::write(&path, "").unwrap();
            path.file_name().unwrap().to_str().unwrap().to_string()
        };
        assert_eq!(next("before-write"), format!("before-write-{stamp}.syx"));
        assert_eq!(next("before-swap"), format!("before-swap-{stamp}-2.syx"));
        assert_eq!(next("before-write"), format!("before-write-{stamp}-3.syx"));
        // Deleting an earlier one doesn't hand its number out again.
        fs::remove_file(dir.join(format!("before-swap-{stamp}-2.syx"))).unwrap();
        assert_eq!(next("before-move"), format!("before-move-{stamp}-4.syx"));
        fs::remove_dir_all(dir).unwrap();
    }
}
