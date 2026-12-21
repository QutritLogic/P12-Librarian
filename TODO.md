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

## Control page for the synth's knobs and functions

A separate page for playing with the synth's panel parameters from the app (oscillators, Character,
filter, amplifier, envelopes, LFOs, delay, mod matrix, unison, split/stack, arpeggiator), for both
layers, in addition to the librarian. Possible, not decided.

What is known:

- The Prophet 12 takes NRPN for almost every panel parameter (full resolution; CC is coarser).
  Layer B is Layer A + 512. Numbers, ranges and signed encoding are in the manual; the Global
  parameters (NRPN 1024–1044) are already used in `crates/p12-core/src/sysex.rs`.
- `p12-midi` can already send raw messages (`Synth::send`); NRPN is four Control Changes
  (CC 99, 98, 6, 38), so sending needs little new code.
- `Program` byte offsets are not NRPN numbers, so showing the current values needs either a
  separate offset-to-NRPN table or a read-back of the edit buffer when the page opens.
- This changes the edit buffer only, not stored slots. Storing a result to U1–U4 must go through
  `write_and_verify`, as everywhere else.
- The manual lists NRPN 288 twice (A/B mode and arpeggiator BPM). Check on a real synth before
  using it.

To decide:

- All parameters at once, or sound-shaping sections first (oscillators, filter, envelopes, LFOs,
  delay).
- Layout: panel-style sections with knobs, layer A/B switch, throttling of sent values.
- Whether the app sets MIDI Param Send/Receive to NRPN itself or only warns when it isn't.

Steps: a parameter table in `p12-core` with tests; NRPN send in `p12-midi`; NRPN handling in
`p12-sim`; the page in `p12-gui`; user guide (and changelog when it ships). Test with the
simulator; a real synth only when asked.
