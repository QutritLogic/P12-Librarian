# TODO

Planned work that isn't started yet. Each item says what it's for and what is known so far.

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
