# TODO

Planned work that isn't started yet. Each item says what it's for and what is known so far.

The items below build on the parameter table in `p12-core`, NRPN sending, the map from parameters
to program bytes, `p12 set` and the app's Controls page. These are in draft pull requests #31 and
#32, not yet merged.

## Sound matching

Get the synth as close as possible to a given sound: set parameters, play a note, record it,
compare with the target, and repeat. Wanted; not started.

What is known:

- It should be a separate tool, so the librarian doesn't take on audio.
- It changes the edit buffer only. Save the edit buffer first and put it back afterwards. Storing
  a result to U1–U4 must go through `write_and_verify`, as everywhere else.
- The simulator makes no sound, so comparing recordings needs a real synth; use one only when
  asked.

Limits:

- Works best from a few clean, exposed notes. A sound separated from a full mix keeps traces of
  other instruments.
- The synth can't make everything, such as sampled sources or a large reverb.
- A close measurement (harmonics, envelope, movement) can still sound wrong; judge by ear.
- Effects between the synth and the recording input colour the result; bypass them unless they
  are meant to be part of the sound.

To decide:

- All parameters at once, or sound-shaping sections first (oscillators, filter, envelopes, LFOs,
  delay).

## `p12 get`

Read parameter values from the synth's edit buffer on the command line, so that a sound can be
described as well as set. Not started. What it needs exists: the Controls page reads values with
`Program::value` (`crates/p12-core/src/program.rs`).

## Two switches of unknown purpose

The synth has parameters at NRPN 102 and 297 that neither `p12 set` nor the Controls page offers,
because what they do isn't known. Finding out needs a real synth.
