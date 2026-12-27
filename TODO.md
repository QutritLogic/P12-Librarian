# TODO

Planned work that isn't started yet. Each item says what it's for and what is known so far.

## Follow Omarchy's theme

On [Omarchy](https://omarchy.org), use the desktop's current theme, and change with it when the
theme is switched (`omarchy-theme-set`, or the theme menu), as Omarchy's own apps do.

What is known (seen on Omarchy in December 2026):

- The current theme is in `~/.local/state/omarchy/current/theme/`. `colors.toml` has `mode`
  (`dark` or `light`), `accent`, `selection`, `muted`, `background` and three shades of it,
  `foreground` and its shades, and the terminal colours (`red`, `bright_red` and so on).
  `../theme.name` holds the theme's name.
- The same folder has `kitty.conf`, a kitty theme. The app already reads kitty themes from its
  themes folder (View → Appearance), so reading this file is a first step that needs no new
  colour code.
- A switch replaces the files and changes `../theme.generation`. Watching that file (inotify)
  lets the app follow without any setup; a script in `~/.config/omarchy/hooks/theme-set.d/` is
  the other way, but it would have to be installed.
- `~/.config/omarchy/hooks/font-set.d/` runs when the desktop's monospace font changes; the
  app's font could follow it too.

To decide:

- An "Omarchy (follows the desktop)" entry in the Appearance list, shown only when that folder
  exists; and whether it is chosen by default on Omarchy.
- Which of Omarchy's colours map to which colours in the app. Colours it doesn't set are mixed
  and made readable, as for other themes.

Reads local files only, so it keeps the promise of no network connections. Update the user guide
(Appearance) when it's done.

## Full control of the synth's parameters, and sound matching

Set every synth parameter from the computer, for both layers: from the command line to build
patches from a description, and from a control page in the app (oscillators, Character, filter,
amplifier, envelopes, LFOs, delay, mod matrix, unison, split/stack, arpeggiator) to tweak them by
hand. Then get as close as possible to a given sound by comparing recordings of the synth with
it. Wanted; not started.

What is known:

- The Prophet 12 takes NRPN for almost every panel parameter (full resolution; CC is coarser).
  Layer B is Layer A + 512. Numbers, ranges and signed encoding are in the manual; the Global
  parameters (NRPN 1024–1044) are already used in `crates/p12-core/src/sysex.rs`.
- `p12-midi` can already send raw messages (`Synth::send`); NRPN is four Control Changes
  (CC 99, 98, 6, 38), so sending needs little new code. It can also load a whole program into
  the edit buffer (`Synth::send_edit_buffer`).
- `Program` byte offsets are not NRPN numbers, and the manual doesn't give the offsets. They can
  be found on a real synth: change one parameter by NRPN, fetch the edit buffer and see which
  byte changed.
- This changes the edit buffer only, not stored slots. Save the edit buffer first and put it back
  afterwards when mapping. Storing a result to U1–U4 must go through `write_and_verify`, as
  everywhere else.
- The manual lists NRPN 288 twice (A/B mode and arpeggiator BPM). Check on a real synth before
  using it.

Steps, in this order:

1. A parameter table in `p12-core` with tests; NRPN send in `p12-midi`; NRPN handling in
   `p12-sim`; `p12 set` and `p12 get` in `p12-cli`.
2. The offset-to-NRPN map, found on a real synth.
3. Sound matching, as a separate tool so the librarian doesn't take on audio: set parameters,
   play a note, record it, compare with the target, repeat.
4. The control page in `p12-gui`; user guide and changelog.

Test with the simulator; a real synth only when asked.

Limits of sound matching:

- Works best from a few clean, exposed notes. A sound separated from a full mix keeps traces of
  other instruments.
- The synth can't make everything, such as sampled sources or a large reverb.
- A close measurement (harmonics, envelope, movement) can still sound wrong; judge by ear.
- Effects between the synth and the recording input colour the result; bypass them unless they
  are meant to be part of the sound.

To decide:

- All parameters at once, or sound-shaping sections first (oscillators, filter, envelopes, LFOs,
  delay).
- Layout of the page: panel-style sections with knobs, layer A/B switch, throttling of sent
  values.
- Whether the app sets MIDI Param Send/Receive to NRPN itself or only warns when it isn't.
