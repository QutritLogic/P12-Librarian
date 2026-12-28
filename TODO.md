# TODO

Planned work that isn't started yet. Each item says what it's for and what is known so far.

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
   `p12-sim`; `p12 set` in `p12-cli`.
2. The offset-to-NRPN map, found on a real synth; then `p12 get`, which reads values from the
   edit buffer.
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
