# TODO

Planned work that isn't started yet. Each item says what it's for and what is known so far.

## Keep an envelope's knobs in view when the "Bring it back" bar appears

On the Envelopes tab with an envelope's picture open above the source bar, the bar that offers to
bring back an unsaved sound takes room from the page, and the picture then covers the lower part of
the envelope's knobs until the page is scrolled. Seen with 3.1.0, after Initialize with unsaved
changes, on the simulator.

What is known:

- The page follows the panel only while the picture above the source bar slides or changes height
  (`settings` in `crates/p12-gui/src/control.rs`), not when something else makes the page shorter.
- Following when the page's height changes would cover this and resizing the window.

## Pass a controller's MIDI clock to the synth

So that the synth's arpeggiator, delays and synced LFOs follow the tempo of a controller or
sequencer passed through the app, such as a KeyStep's. Wanted; not started.

What is known:

- The pass-through leaves clock out twice: `p12_midi::listen` ignores it (`Ignore::All` includes
  timing), and `p12_core::channel::playable` passes only channel messages. Start, Stop and
  Continue go with the clock.
- The synth follows it only with MIDI Clock Mode (NRPN 1027) set to Slave or Slave Thru, and MIDI
  Clock Cable (NRPN 1028) set to the cable the app is on. In those modes, by the manual, the
  arpeggiator doesn't run without a clock.
- Clock is 24 messages a quarter note, so it must not make the window repaint for each one, as
  other messages from the input do.
- Whether the timing is steady enough through the computer needs checking on a real synth.

To decide:

- Always passed on, or a choice beside the input's list.
