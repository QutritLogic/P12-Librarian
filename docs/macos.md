# Building P12 Studio on macOS

P12 Studio isn't released for macOS, but it builds there from source. These steps are written
for macOS 11 Big Sur (tested target: 11.7) and also work on newer versions. No Prophet 12 is
needed: the simulator in `crates/p12-sim` stands in for the synth.

## 1. Prerequisites

Open Terminal and install:

1. **Xcode Command Line Tools** (compiler and linker; the full Xcode isn't needed):

   ```bash
   xcode-select --install
   ```

2. **Rust**, with rustup:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   source "$HOME/.cargo/env"
   ```

Check:

```bash
rustc --version     # 1.88 or newer
```

## 2. Get the code and build

```bash
git clone https://github.com/QutritLogic/P12-Studio.git
cd P12-Studio
```

## 3. Run with the simulator

In one Terminal window, from the `P12-Studio` folder, start the simulated Prophet 12:

```bash
cargo run --release -p p12-sim -- --state ~/p12-sim.syx
```

It prints what the app asks for and what gets written. `--state` keeps the simulated synth's
programs in `~/p12-sim.syx`, so writes are still there next time; leave it out to start fresh
each time. Ctrl+C stops it (the app then shows the synth as disconnected, like unplugging it).

In a second Terminal window, start the app (the first build takes several minutes):

```bash
cd P12-Studio
cargo run --release -p p12-gui
```

Accept the disclaimer. The light at the top right should turn green; clicking it shows **"Prophet 12,
OS 1.4.2"**: the app found the ports named "Prophet 12 Simulator". Things to try (the user guide, F1 or
`docs/user-guide.pdf`, describes each):

- Read U1, Read all User banks, back up all User banks (Cmd+B in the menu).
- Double-click a patch to audition it: the simulator prints "Loaded into the edit buffer" and the
  note played.
- Write patches from a `.syx` file (e.g. the backup just made) by dragging them onto slots.
- Drag patches within the Prophet 12 pane: Swap, and Move and shift.
- Rename, Initialize, Layer B copy, Undo (the status bar button), File → Restore points.
- Compare with the backup, `is:dup` in the search box (U4:90–U4:99 repeat patches from U1).
- File → Export bank sheet… as PDF and CSV.
- Stop the simulator and start it again: the app should notice and reconnect by itself.

To test what happens when a write doesn't arrive, start the simulator with `--fail-every 5`:
every fifth write is dropped, and the app should report the verification failure and name the
restore point.

## Known differences on macOS

The app hasn't been checked on macOS since it moved to egui in 2.0.0, so expect rough edges and
please report what you notice. The app keeps backups in `~/Documents/Prophet 12 Backups/`, and
settings and tags in `~/Library/Application Support/`.

When reporting a problem, include the macOS version, whether the Mac has an Intel or Apple
chip, and what the simulator's window printed.
