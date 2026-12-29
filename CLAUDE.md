# P12 Studio: notes for Claude Code

An editor and patch librarian for the Sequential (Dave Smith Instruments) Prophet 12 (called
P12 Librarian up to 2.2.0; folder, repository and web addresses still say so), open source under the
MIT License, by **Qutrit** (qutritlogic@proton.me) at <https://qutrit.se>. Start with
`README.md` and `CONTRIBUTING.md`; on macOS also `docs/macos.md`.

## Working on this repo

- **Branches and pull requests only.** Never commit to `main` or push it. For each piece of work,
  create a branch from an up-to-date `main` (e.g. `mac/cmd-shortcuts`, `fix/…`), commit there,
  push the branch and open a pull request with `gh pr create`. The maintainer reviews and merges;
  don't merge pull requests yourself.
- In the pull request, say what changed, how it was tested (simulator, real synth, which OS) and
  what wasn't tested.
- **GitHub releases.** When there are changes a user would notice, you may make a release on
  GitHub without asking first. Bump the version and move the `## [Unreleased]` entries under the
  new version in `CHANGELOG.md` on a branch and open a pull request, as for any other change;
  the maintainer merges it. Then tag the merge, build the packages from the tag, not from
  `main`, and publish them with `SHA256SUMS` and the user guide PDF, as for earlier releases.
  Say in your reply what was published.
- **The website and the download server are the maintainer's.** Don't touch them, or anything
  about deployment, without being asked.
- Commit messages: a short summary line, then what and why. Keep each commit to one change.

## Rules for the project

- **Credits.** The project is credited to Daniel Sandberg (QutritLogic). Don't add other people's
  names to code, docs, package metadata or credits; contributors are credited by the git history.
- **MIT License.** `LICENSE` is the MIT License, copyright Daniel Sandberg. New dependencies must have a
  permissive licence listed in `licenses/about.toml` (Rust); `licenses/rust.md` is generated,
  don't edit it by hand.
- **No network connections.** The app works offline and promises not to connect anywhere: no
  update checks, telemetry, crash reports, fonts or scripts from the web.
- **Changelog.** Every change a user would notice (feature, behaviour, fix) gets a line under
  `## [Unreleased]` in `CHANGELOG.md`, in the same commit, under Added / Changed / Fixed /
  Removed. Developer-only changes (simulator, build scripts, refactoring) don't.
- **User guide.** When behaviour changes, update `docs/user-guide.typ` too. `docs/build.sh`
  rebuilds `docs/user-guide.pdf` (needs the `typst` CLI); if you can't run it,
  say so in the pull request.
- **Wording.** Plain, factual, British spelling (favourite, colour, licence), as in the existing
  UI and guide. No marketing language.

## Safety: the app writes to a real synth

- Every change on the synth goes through `write_and_verify` in `crates/p12-gui/src/backend.rs`:
  it backs up the target slots first (a restore point), writes, then reads every slot back and
  compares. Don't add a write path that skips it.
- The Factory banks (F1–F4) are never written; only U1–U4.
- **Test with the simulator**, not a real synth: `cargo run --release -p p12-sim` (see
  `README.md`, "Testing without the synth"). Never send anything to a real Prophet 12 unless the
  person you're working with asks for it explicitly.

## Layout

```
crates/p12-core/   protocol only, no I/O: 7-in-8 packing, Program, Message, .syx files
crates/p12-midi/   midir transport: ports, request/reply with timeout, throttled writes
crates/p12-cli/    the `p12` command-line tool (Linux only in releases)
crates/p12-sim/    simulated Prophet 12 on virtual MIDI ports (macOS, Linux)
crates/p12-gui/    the app, drawn with egui (released from 2.0.0): backend.rs (synth operations),
                   app.rs (state), view.rs (main window), dialogs.rs, table.rs
assets/            icons, fonts, brand images and colour themes built into the app
docs/              user guide (Typst; user-guide.pdf is built from it), macOS build notes
```

SysEx details found by testing a real synth are in comments in `crates/p12-core/src/sysex.rs` and
`program.rs`, and in `README.md` ("Program data layout"). Trust those over the manual where they
differ.

## Checking a change

```bash
cargo test --workspace          # libraries, CLI, simulator and the app
cargo clippy --workspace --all-targets
cargo run --release -p p12-gui  # run the app (with p12-sim running in another terminal)
```

Rust code uses edition 2024 (let-chains), so it needs Rust 1.88 or newer. Match the style of
the surrounding code: doc comments on functions and types, few inline comments, names as in the
neighbouring code.

## macOS

The app isn't released for macOS; it's being built and tested there from source (see
`docs/macos.md`). Fixes for macOS should keep Linux and Windows working as they do now.
