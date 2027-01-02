# Changelog

All notable changes to P12 Studio (called P12 Librarian up to 2.2.2) are listed here, newest first.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the
project uses [Semantic Versioning](https://semver.org/): changes that break existing files or
behaviour raise the first number (1.0.0 → 2.0.0), new features the middle one (1.0.0 → 1.1.0)
and bug fixes the last one (1.0.0 → 1.0.1). Before 1.0, new features and breaking changes
raised the middle number and bug fixes the last one.

Each release lists its changes under these headings, as needed: **Added** (new
features), **Changed** (changes to existing behaviour), **Fixed** (bug fixes),
**Removed** (features taken out) and **Security**.

## [Unreleased]

## [3.6.0] - 2027-01-02

### Added

- The clock of a MIDI keyboard or sequencer passed through the app can go to the synth too, with its Start
  and Stop, so that the synth's arpeggiator, synced delays and synced LFOs follow its tempo. Turn on "Pass on
  its clock" in the list the MIDI plug on the keyboard panel opens. It is off unless you turn it on.
- Compare on the Controls page: hear the sound without the changes made since it was loaded or saved, and
  click again to get them back.
- Copy and paste parts of a sound: right-click the title of a panel on the Controls page, or a tab, and paste
  it into another of its kind, on either layer or in another sound. Right-click A or B for a whole layer.
- A symbol between the buttons A and B on the Controls page shows whether the layers are split, stacked or
  neither. Click it to change that.

### Fixed

- While Compare was on on the synth itself, the app lost track of the changes that weren't saved: it didn't ask
  before replacing the sound, or said that the changes had been lost though they came back. It now shows
  that Compare is on, and keeps your changes until it is turned off.
- Split and Stack were mixed up on the Controls page and in `p12 set split.mode`: the synth was split when
  Stack was chosen, and the other way round.

## [3.5.0] - 2027-01-02

### Added

- The keyboard panel shows what is played on the synth itself: its keys light up, and the PW and MW
  sliders follow its pitch and mod wheels.

### Fixed

- With the keyboard panel open, D played a note instead of disabling the modulation cables selected.
  It now works on the cables while any are selected.
- Clicking Save in "Save to slot…" while another slot was being read closed the dialog without saving.
  The button now waits until the slot has been read.
- Choosing "Save to slot…" when asked before an audition, and saving over the patch to be auditioned, gave
  the error "Unknown patch id" and no Undo, though the sound was saved.
- After disconnecting and connecting again, the app said that another sound had taken the place of one with
  unsaved changes, and no longer counted it as unsaved, though it was still on the synth.
- When auditioning, initializing or "Bring it back" failed, the app also offered to bring back the sound
  that was still on the synth.
- One missed reply from the synth stopped the search for the slot of the sound being edited, and "Looking
  through the programs…" stayed up.
- Knobs turned on the Controls page while the sound was being saved under a new name went back to where they
  were. They now stay, as unsaved changes.
- A knob turned right before auditioning or selecting another patch could, rarely, change that patch's sound
  instead.

## [3.4.0] - 2027-01-01

### Changed

- The light at the right of the menu bar is now a small LED display that says P12. It flickers on, in
  red, when the synth connects, and is grey while no synth is connected. Clicking it opens the MIDI
  ports as before.

## [3.3.0] - 2027-01-01

### Added

- A dot after the sound's name on the Controls page shows that it has changes that aren't saved, and
  "Save to slot…" is then in the accent colour.
- Double-click a cable that goes to another tab to open that tab, with its cables to the knobs there
  selected.
- Ctrl-click or Shift-click selects several cables, to disable or remove them together, as one step
  to undo. Cables that Undo brings back are selected again.
- The left and right arrow keys select the next cable to that side of the one selected. With Shift,
  they add it to those selected.
- D and Delete also work on a cable to another tab, for everything that it stands for.

### Changed

- A selected slot that hasn't been read is outlined rather than filled, as there is nothing in it to
  rename, save or audition.
- A Layer B with the same name as its patch is less faint in the patch lists.
- The panels on the Controls page stand side by side where they fit, and take less height, so that
  there is less to scroll. Switches and lists stand two in a column, and the mod matrix is in two
  halves. In a window of 1280 × 820, all four oscillators, envelopes, LFOs or delays show at once.
- The top of the Controls page takes two rows instead of three. The layers' names are on the buttons
  that choose the layer, and "Read again" is in the View menu, with the key F5.
- Help, menus and lists that open are darker than the panels behind them and have a clearer edge.
- The Controls page has a softer look: shaded panels without outlines, titles in the accent colour,
  knobs with caps, and lists and switches as flat fields with a line below. It uses the theme's
  colours.
- A cable is dotted whenever it has no effect: also when its amount is 0, and not only when it was
  disabled in the app.
- The status bar no longer says "Connected to the Prophet 12."; the green light does.

### Fixed

- The list in the File pane started higher than the one in the Prophet 12 pane, against the buttons above it.
- The right and bottom edges of the patch lists' outlines were cut off.
- The hint in the search boxes was cut short.
- The knobs in the Mod matrix tab weren't level with the lists beside them.
- A click could select a cable that wasn't shown.
- Selecting a cable could add a row to the bar of sources, which moved the cables. What the keys do
  is now shown above the bar.
- The bar of sources lost its right edge in a narrow window.
- D and Delete took only one modulation at a time where a source modulates the same knob twice.

## [3.2.0] - 2026-12-31

### Added

- Right-click a patch in the Prophet 12 pane and choose "Select on synth" to go to its bank and
  program on the synth. If the sound being edited has unsaved changes, the app asks first.
- A dot in the Prophet 12 pane marks the slot of the program selected on the synth, apart from the
  patches selected in the list.
- A setting in Preferences, off by default, to select a patch on the synth when you pick it in the
  Prophet 12 pane with a click or the arrow keys. The app first reads the sound being edited again and
  asks if it has unsaved changes.

### Changed

- Before the app replaces the sound being edited, in any way, it now reads it from the synth and keeps
  a copy in _Recovered sounds_ unless it is stored. If that can't be done, the sound isn't replaced.
- _Recovered sounds_ keeps the last 1000 copies instead of 10.

### Fixed

- Changes that the synth doesn't report, such as some made in its menus, could be lost without a copy
  when the app selected or auditioned another patch, or during a write. So could a knob turned on the
  Controls page right after choosing another program.
- A knob turned on the Controls page while the sound was being saved counted as saved, though the
  slot didn't have it. It is now an unsaved change, which the app asks about and keeps a copy of.
- Selecting a program on the synth during a write left the sound from before the write loaded under
  the new program's number. The program selected is now loaded.
- Auditioning two patches quickly, such as with the arrow keys, could make the app ask about unsaved
  changes to the second when there were none, and keep needless copies in _Recovered sounds_.
- Saving an edited sound over the patch it came from with "Save to slot…" lost the patch's tags and
  favourite mark. The new version now has them too, as after an edit saved on the synth.
- Notes and velocities drawn in the arpeggiator's pattern right after adding or removing steps could
  be lost if the synth was busy, such as during a write.
- If the file with your tags and favourites, or your settings, couldn't be read, the app started
  without them and wrote over the file at the next change. The file is now kept under another name,
  and the app says so.
- "Save to slot…" could say "Verification failed" though the sound was stored, and leave it marked as
  unsaved; `p12 send --verify` could fail in the same way. The synth never stores two of a program's
  1024 bytes, whose purpose isn't known, and the check now accepts 0 there. All others must still match.
- Writing another patch to the slot being played left the old sound playing, though it had no unsaved
  changes. The slot's new patch is now loaded, also after `p12 send`, unless the old one is among
  those the synth alters as it loads them, which can't be told from edits.

## [3.1.0] - 2026-12-30

### Added

- Right-click the sound's name on the Controls page and choose Initialize to start a new sound
  from the synth's Basic Patch. Only the sound being edited changes; nothing is stored.
- A "Buy me a coffee" link in About, for supporting the project.
- A macOS disk image for Intel and Apple-chip Macs (first added to the 3.0.0 release). It isn't
  signed with an Apple Developer ID, and it has not been tried on a real Mac or with a real
  Prophet 12.

### Changed

- The Mod matrix and Arp pattern tabs show cables too, to the tabs with the knobs, so that they
  no longer disappear there.

### Fixed

- On the Envelopes tab, an envelope's knobs are no longer left behind its picture, which opens
  above the source bar.

## [3.0.0] - 2026-12-30

A sound editor as well as a librarian, under a new name: P12 Studio.

### Added

- A keyboard panel (Ctrl+K) to play the synth with the mouse or the computer's keys, with
  pitch bend and mod wheel sliders, and Hold to keep notes sounding. Its keys fold away, and Hold carries on. A MIDI keyboard plugged into the computer can be passed
  through to the synth; SysEx, program changes and NRPN from it are left out.
- `p12 set` changes sound parameters of the program being edited on the synth, such as
  `p12 set osc1.shape=saw lpf.frequency=80`, on Layer A or B, without storing anything.
  `p12 params` lists the parameters and their values.
- Zen mode (View, F11): the Controls page alone on the whole screen.
- The help shown on pointing at things can be turned off: Preferences, Help.
- Arrows on the Controls page select the previous or next program on the synth, and clicking
  the sound's name there shows it in the patch lists.
- If the sound being edited is replaced before it was saved, such as by selecting another
  program on the synth, the app keeps a copy and offers to bring it back, selecting its slot on
  the synth again. The last 10 copies are kept in Recovered sounds in the backup folder.
- After connecting, the app looks up the slot of the sound being edited, shows it on the
  Controls page and selects it in the Prophet 12 pane.
- A Controls page in the app (Ctrl+2) with every parameter `set` takes as a knob, switch or
  list, for Layer A or B. It shows the values of the sound being edited, and knobs turned on
  the synth show on it.
- An arpeggiator pattern editor on the Controls page: draw the notes, set velocities and rests,
  and add or remove steps.
- Modulation can be assigned on the knobs: right-click one to choose a source, which takes a
  free slot of the mod matrix, then drag the ring around the knob, or Ctrl-drag the knob, to set
  the amount. The bar counts the matrix slots in use, and says beside the knob when there is
  none left for a dropped source.
- A bar of modulation sources on the Controls page: drag one onto a knob to assign it, holding it
  over a tab to get there, or click it to have the rings show and set its amounts. Each source has
  its own colour. Pointing at a source or a knob shows cables to what it is connected with, and
  all cables can be switched on, faintly. Delete removes the modulation of a clicked cable, and D
  disables it for the time being, shown as a dotted cable. Cables pass behind the settings
  above the bar, and the Mod matrix and Arp pattern tabs show
  none.
- The cables can be made thicker: Cable thickness in Preferences, 100 to 300 %.
- Undo and Redo on the Controls page (Ctrl+Z, Ctrl+Shift+Z).
- Clicking an LFO or envelope in the Controls page's source bar slides its settings open above the bar,
  with a picture of an envelope whose points can be dragged. Its panel is outlined in its colour, and scrolled into view
  on its own tab.
- Values can be typed on the Controls page: click the number under a knob. A modulation's amount
  can be typed in the knob's right-click menu.
- The Controls page's knobs move smoothly to the values of a newly selected sound. This can be
  turned off in Preferences.
- Save to slot on the Controls page stores the sound being edited in a User slot, with the same
  backup and verification as other writes.
- The synth's 26 Global settings on the Controls page. Those that could cut the connection are
  shown but can't be changed there.
- The top of the Controls page says which sound it shows: the slot selected on the synth, both
  layers' names, split or stack, and the stored patch's favourite mark and tags.
- The Controls page reads the sound from the synth every two seconds, so that it also follows
  changes the synth doesn't report, such as loading a basic patch.

### Changed

- A new icon: "12" drawn with two patch cables.
- The user guide is rewritten around editing, playing and the patch lists, with pictures.
- The web page is now <https://qutrit.se/p12-studio/>.
- The app is now called P12 Studio. The program, the packages and the installer are renamed, and
  installing one replaces P12 Librarian. Settings, favourites, tags, themes and backups are kept;
  their folders keep the old name.
- The connection is a green or red light at the top right. Clicking it shows the model, OS
  version and MIDI ports, with Connect or Disconnect. The separate row for connecting is gone.
- The standing hints in the status bar and on the Controls page, and the version number in the
  status bar, are gone. The explanations show on pointing at things; the version is in About.
- Auditioning a patch, and the Controls page's arrows, ask first if the sound being edited
  has changes that aren't saved, with the choice of saving it to a slot.
- The app opens on the Controls page. Ctrl+1 or Patches shows the patch lists, which also come up
  when a file is opened or added, or a new list started.
- Preferences is in four sections, Audition, Controls, Appearance and Help, listed on the left. View →
  Appearance… (Ctrl+Shift+A) opens it at Appearance.

## [2.2.2] - 2026-12-30

Fixes for quitting during a write, reconnecting the synth and smaller faults.

### Fixed

- Quitting while the app is writing to the synth now waits for the write also when the window is
  minimised or on another workspace. In 2.2.1 the app closed at once and left the write half done.
  A list with unsaved changes could be closed there without asking, too.
- A Prophet 12 that is plugged in again but doesn't answer at once is tried a few more times,
  and if the app was busy just then, it connects when it is free. Before, it was tried once.
- A patch can no longer be renamed to nothing, or to spaces only.
- `p12 --timeout` with a negative number or `nan` says what it needs instead of crashing.
- `p12 list` piped into a program that stops reading, such as `head`, no longer crashes.
- Confirming a dialog while another job runs no longer closes it and does nothing. The button
  waits until the job has finished.
- Messages about one thing use the singular: “Opened 1 patch”, not “Opened 1 patches”.
- Your own file whose name starts with `before-` is treated like any other: Save writes to it
  and it is listed under Open recent. Only the app's automatic backups are protected.

## [2.2.1] - 2026-12-29

Fixes for writing to the synth and for keeping backups and files.

### Fixed

- Writing, renaming, swapping, moving, initializing, Layer B copies, restoring and `p12 send` no
  longer replace the sound being edited on the synth, so unsaved edits are kept. The synth loads
  every program it receives; the app reads the sound first and sends it back afterwards. If it was
  an unchanged copy of one of the slots written, it now holds that slot's new program.
- When a write fails part way, or verification fails, the Prophet 12 pane now shows what the slots
  really hold (empty where they couldn't be read), the message says where the backup is, and Undo
  is offered. Before, the pane kept the old contents, and reading again could move tags and
  favourites to the wrong sound. `p12 send` also names the backup.
- Closing the app while it is writing to the synth no longer stops the write half way: the app
  closes when the write has finished, or stays open to say what went wrong.
- Long error messages in the status bar wrap instead of being cut off.
- Saving over a `.syx` list or the settings no longer destroys the old file if the save fails
  part way.
- "Save as separate files" no longer overwrites files. Patches with the same slot and name, or
  a different file already in the folder, get a number: `U1-05 Name (2).syx`.
- Restore points made within the same second are listed in the order they were made.
- A damaged or cut-off restore point is marked as damaged and can't be restored as if it were
  whole. Before, only the patches that could still be read were written back, without a warning.
- `p12 send` and `p12 backup` no longer overwrite an earlier backup made in the same second.
- Esc closes the name field of Save current theme as…; it did nothing before.

## [2.2.0] - 2026-12-28

The Prophet 12 pane follows the program selected on the synth.

### Added

- The Prophet 12 pane follows the program selected on the synth, opening its bank and selecting
  the slot. MIDI Program Change must be on in the synth's Global settings.

### Removed

- The earlier web-view app (Tauri), released up to 1.1.2, is no longer kept up. Its source is
  removed from the repository; the app released from 2.0.0 uses the same settings, tags and
  themes.

## [2.1.0] - 2026-12-20

The QutritLogic logo in Help → About and the user guide is the new one, the app icon is drawn
in Nord colours, the patch lists are easier to read, the MIDI connection moves into the menu bar
once connected, Help → About is simpler, and the user guide is in Nord colours.

### Changed

- The user guide's cover and About section show the new QutritLogic logo (Ternary Wave), and
  Help → About shows its mark beside the credit, in light or dark colours to suit the theme.
- The app icon keeps its piano keys and red bookmark, drawn flat in Nord colours: a dark
  slate tile, light keys and a softer red, like Qommander's icon.
- In the patch lists, the slot column is dimmer so the names lead, and a Layer B with the same
  name as the patch is shown faintly, so programs whose Layer B is another sound stand out.
- The Factory bank tabs are dimmer and set a little apart from the User banks.
- The Prophet 12 pane's buttons at the bottom are the same as the File pane's: Save as separate
  files is in the right-click menu, and the selection count is no longer shortened to "0 selec…"
  in a narrow window.
- Once connected, the row with the MIDI ports goes away: the synth and its OS version sit at the
  right of the menu bar, and clicking them shows the ports, Rescan MIDI ports and Disconnect.
  The patch last auditioned is shown there too.
- Buttons in the accent colour are kept for what you'll do next: Connect, Write to synth…,
  Write and the like are drawn as ordinary buttons while they can't be used, and Back up all…
  is an ordinary button.
- The user guide is in Nord colours, like Qommander's: Polar Night text, Frost headings and
  links, Snow Storm key caps and code, and callouts with a coloured stripe.
- The user guide's tested setup no longer lists Linux Mint.
- Help → About is simpler: the studio photo with its caption on it, the app and its version,
  one sentence on the Prophet 12, who made it with links to email and the website, one line on
  the licence, and buttons for Licences and Disclaimer. The credits for themes and fonts are
  in Help → Licences.

## [2.0.0] - 2026-12-19

The app is now drawn with egui instead of a web view. It looks and works as before, keeps your
settings, tags, themes and backups, and no longer needs WebKitGTK or WebView2.

### Changed

- The app is drawn with egui instead of a web view (Tauri), with the same layout, dialogs, themes
  and keyboard shortcuts, and uses the same settings, tags, themes and init template as earlier
  versions. The menu bar is drawn in the window, Help → Licences has no JavaScript tab (there is
  no JavaScript), and the font choice "System font" uses the app's built-in sans-serif font. On
  Windows without OpenGL 2 (Remote Desktop, virtual machines) it draws with Direct3D 12.
- The `.deb` package has the egui app and no longer needs WebKitGTK and GTK.
- The Arch package (added to 1.1.2 on 13 December) has the egui app.
- The AppImage has the egui app and is much smaller: 14 MB instead of 88 MB.
- The Windows installer has the egui app and no longer needs WebView2. It installs over the
  earlier version and keeps settings and backups, also when uninstalling. The app shows its icon
  and name in Explorer and Task Manager.

### Added

- On Omarchy, the System theme follows the desktop's theme and changes with it, and View →
  Appearance offers Omarchy's font (the desktop's monospace font).
- The app's icon drawn for Omarchy's Papercraft and Arcade icon sets, in the Arch package: copied
  to `~/.config/omarchy/icons`, it is drawn in the desktop theme's colours and changes with it.

## [1.1.2] - 2026-12-11

### Changed

- New app icon: piano keys with a red bookmark. It replaces the LED icon from 1.1.1, which was hard to read
  at small sizes; the small sizes are now drawn pixel by pixel so they stay sharp.

## [1.1.1] - 2026-12-11

### Changed

- New app icon: "P12" in red LED digits, like the Prophet 12's display.

## [1.1.0] - 2026-12-08

### Added

- 30 more colour themes, made by others for the kitty terminal (16 dark, 14 light), under More themes in
  View → Appearance; picking one shows its author and licence.
- Your own colour themes: TOML files, or kitty terminal themes (.conf), in the themes folder in the app's settings
  folder. Colours left out are mixed from text, accent and panel and made readable; colours that are hard to read
  are noted. A saved change shows at once. "Save current theme as…" writes the theme shown as a file to start
  from, and "Open themes folder" opens the folder. Qommander's theme files work as they are.
- Favourite themes: F or a click on a theme's ☆ marks it. Favourites are listed first.

### Changed

- View → Appearance lists the themes by name, with a preview of the one chosen beside the list; ↑ and ↓ change
  the theme at once.
- The About box, the user guide and the licence credit Daniel Sandberg (QutritLogic) by name.

### Removed

- View → Theme and View → Font: themes and fonts are chosen in View → Appearance, where all of them are.

## [1.0.1] - 2026-10-28

### Changed

- P12 Librarian is now open source under the MIT License, replacing the freeware licence. The source code is on
  GitHub: <https://github.com/QutritLogic/P12-Studio>. The disclaimer names the new licence, so the app asks
  to accept it again.

## [1.0.0] - 2026-10-28

### Changed

- The user guide's introduction lists every feature, and its shortcut table includes Ctrl+drag (copy) and
  Ctrl+Shift+A (Appearance).

### Fixed

- A failed tag or settings command can no longer make later tag changes fail as well.

## [0.11.0] - 2026-10-23

### Added

- Move and shift on the synth: dropping patches within the Prophet 12 pane now asks whether to swap them or to
  move them to the drop slot, with the patches in between moving up or down to close the gap. U1–U4 count as one
  long row of slots. The dialog shows what goes where and roughly how long it takes, and remembers the choice.
  Backed up, verified and undoable like a swap.
- Holding a dragged patch over a bank tab opens that bank, so patches can be dropped in another bank.
- Bank sheets: File → Export bank sheet… saves banks read from the synth, or the File pane's list, as a PDF to
  print (A4, one bank per page with slot, name, Layer B and favourites) or as CSV for a spreadsheet (with tags).

## [0.10.0] - 2026-10-18

### Added

- Sortable columns: click a heading to sort by favourite, slot, name, Layer B or comparison; click again for the
  other way round, a third time for the list's own order. Writing selected patches to consecutive slots, and
  Save selected…, follow the order shown.
- File → Open recent lists the last eight `.syx` files opened or saved in the File pane.
- The panes can be resized by dragging the gap between them; double-click it for equal widths. The width is
  remembered.
- The header shows the synth's model and OS version, e.g. “Prophet 12 Keyboard · OS 1.4.2”. `p12 identify` also
  shows the OS version this way.
- Reconnecting: the app notices when the synth is unplugged or switched off, and connects again by itself when
  it comes back (unless you clicked Disconnect).

### Fixed

- The In and Out labels in the header could wrap onto two lines at 110 % zoom and above.

## [0.9.0] - 2026-10-18

### Added

- Edit `.syx` files without a synth: start a new list (Ctrl+N), drag patches into it from the Prophet 12 pane,
  add another file's patches, reorder by dragging, remove (Delete), renumber to consecutive User slots, and
  save (Ctrl+S) or save as (Ctrl+Shift+S). A `*` marks unsaved changes, and the app asks before they're lost.
- Compare: a column in both panes showing, by sound, whether each patch is the same, differs, is elsewhere or
  is missing on the other side, with a summary above the File pane.
- Duplicates: a ×2 badge after a name when the same sound is in the pane more than once.
- Search words `is:dup`, `is:same`, `is:differs` and `is:missing`.

### Fixed

- Opening a file that can't be read no longer empties the File pane.

## [0.8.2] - 2026-10-11

### Fixed

- The search box in the File pane could stick out past the right edge of the window.

## [0.8.1] - 2026-10-11

### Fixed

- Copying a patch into Layer B of a tagged or favourite patch made it lose its tags and favourite mark.

## [0.8.0] - 2026-10-11

### Added

- Favourites: click the ☆ next to a patch, or press F, to mark it; the ★ button next to each search box shows
  only favourites.
- Tags: press T, or right-click → Tags…, to tag the selected patches. Tags show after the name; click one, or
  search for `#tag`, to find the patches that have it. Tags and favourites belong to the sound, so they stay
  with a patch when it's moved, renamed or saved to a file. They're kept in `tags.json` next to the settings.
- Re-read from synth (R, or right-click) reads the selected slots again, e.g. after saving an edit on the
  synth, and says which had changed. When a tagged or favourite slot has changed on the synth since it was last
  read, the new version keeps its tags and favourite mark.
- The version number is shown at the bottom right of the main window.

### Changed

- A cleaner About box, with a photo of a Prophet 12 in Qutrit's studio.

## [0.7.1] - 2026-10-11

### Added

- An AppImage for other 64-bit Linux distributions (Fedora 40, Arch, openSUSE Tumbleweed and
  others from 2024 on). It runs without installing and has no `p12` command-line tool.

### Fixed

- On Linux, after opening Appearance with Ctrl+Shift+A, dragging a patch to another slot on
  the synth offered to copy it (the Write dialog) instead of swapping the two, until the
  app was restarted. Ctrl is now read from the keyboard itself when a patch is dropped.
- The user guide named Debian 12, Ubuntu 22.04 and Linux Mint 21 as supported, but the app
  needs Ubuntu 24.04, Linux Mint 22, Debian 13 or newer.

## [0.7.0] - 2026-10-10

### Added

- A Windows 11 version (64-bit), installed with a setup program. The `p12`
  command-line tool is only included in the Linux version for now.
- The user guide covers installing on Linux and Windows, where the app keeps its files
  on each, and Windows' rule that only one program at a time can use a MIDI port.

## [0.6.0] - 2026-10-10

### Added

- Help → Licences shows P12 Librarian's licence and the full licences of the libraries,
  fonts and themes it includes. The Debian package also installs them in
  `/usr/share/doc/p12-librarian/`.

### Changed

- P12 Librarian is now freeware: free to use, including professionally, but not to
  redistribute or modify. Earlier versions were MIT-licensed. You're asked to accept
  the disclaimer once more, as it refers to the new licence.
- The About box links to the website, qutrit.se, instead of the source code.

## [0.5.0] - 2026-10-10

### Added

- An Undo button (Ctrl+Z) in the status bar after every write, rename, initialize or
  Layer B copy. It writes the previous contents back from the automatic backup.
- File → Restore points… lists every automatic backup with the slots it holds, the
  names they had and what is on the synth now, and restores it, opens it in the File
  pane, shows it in its folder or deletes it.
- Rearranging: drag a patch onto another slot in the Prophet 12 pane to swap the two
  (several selected patches swap pair by pair). Ctrl+drag copies instead.

### Changed

- Dragging within the Prophet 12 pane now swaps patches instead of copying; hold Ctrl
  to copy as before.
- Status messages after a change are shorter and no longer show the backup's full path.

### Fixed

- Two changes within the same second no longer share one backup file name, which made
  the second backup replace the first.

## [0.4.0] - 2026-10-10

### Added

- Auditioning a patch now also plays a note, middle C (C3) for one second by default, so
  you hear it without touching the keyboard. Space auditions the selected patch.
- File → Preferences… (Ctrl+,) sets the audition note, its length and MIDI channel, or
  turns the note off. The channel is read from the synth automatically.
- `p12 identify` also shows the synth's MIDI channel.
- Keyboard navigation: arrow keys, Home/End and Page Up/Down move through the list
  (with Shift to extend the selection), Left/Right switch panes, Ctrl+Page Up/Down
  switch banks, Ctrl+A selects all, Enter writes the selected file patches and Delete
  initializes the selected slots (both ask first). The active pane is outlined.
- An option to audition each patch as you move to it with the arrow keys.

### Changed

- Switching bank or searching starts the list at the top.

## [0.3.0] - 2026-10-09

The first release of P12 Librarian, a patch librarian for the Sequential (Dave Smith
Instruments) Prophet 12.

### Added

- Back up, browse, search, audition, rename, initialize and restore programs over MIDI
  SysEx, including copying patches into Layer B of an existing program.
- Every write saves the affected slots to `~/Documents/Prophet 12 Backups/` first and
  reads each written program back to verify it. The Factory banks are never written.
- A disclaimer that the app asks you to accept before first use (Help → Disclaimer,
  `p12 disclaimer`).
- Eleven colour themes and four fonts, previewed and chosen in View → Appearance…
  (Ctrl+Shift+A).
- A PDF user guide (F1) and the `p12` command-line tool.
- The Debian package `p12-librarian` for Linux Mint and Ubuntu (amd64).

[Unreleased]: https://github.com/QutritLogic/P12-Studio/compare/v3.6.0...HEAD
[3.6.0]: https://github.com/QutritLogic/P12-Studio/compare/v3.5.0...v3.6.0
[3.5.0]: https://github.com/QutritLogic/P12-Studio/compare/v3.4.0...v3.5.0
[3.4.0]: https://github.com/QutritLogic/P12-Studio/compare/v3.3.0...v3.4.0
[3.3.0]: https://github.com/QutritLogic/P12-Studio/compare/v3.2.0...v3.3.0
[3.2.0]: https://github.com/QutritLogic/P12-Studio/compare/v3.1.0...v3.2.0
[3.1.0]: https://github.com/QutritLogic/P12-Studio/compare/v3.0.0...v3.1.0
[3.0.0]: https://github.com/QutritLogic/P12-Studio/compare/v2.2.2...v3.0.0
[2.2.2]: https://github.com/QutritLogic/P12-Studio/compare/v2.2.1...v2.2.2
[2.2.1]: https://github.com/QutritLogic/P12-Studio/compare/v2.2.0...v2.2.1
[2.2.0]: https://github.com/QutritLogic/P12-Studio/compare/v2.1.0...v2.2.0
[2.1.0]: https://github.com/QutritLogic/P12-Studio/compare/v2.0.0...v2.1.0
[2.0.0]: https://github.com/QutritLogic/P12-Studio/compare/v1.1.2...v2.0.0
[1.1.2]: https://github.com/QutritLogic/P12-Studio/compare/v1.1.1...v1.1.2
[1.1.1]: https://github.com/QutritLogic/P12-Studio/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/QutritLogic/P12-Studio/compare/v1.0.1...v1.1.0
[1.0.1]: https://github.com/QutritLogic/P12-Studio/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.11.0...v1.0.0
[0.11.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.9.0...v0.10.0
[0.9.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.8.2...v0.9.0
[0.8.2]: https://github.com/QutritLogic/P12-Studio/compare/v0.8.1...v0.8.2
[0.8.1]: https://github.com/QutritLogic/P12-Studio/compare/v0.8.0...v0.8.1
[0.8.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.7.1...v0.8.0
[0.7.1]: https://github.com/QutritLogic/P12-Studio/compare/v0.7.0...v0.7.1
[0.7.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.6.0...v0.7.0
[0.6.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/QutritLogic/P12-Studio/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/QutritLogic/P12-Studio/releases/tag/v0.3.0
