# P12 Studio

An editor and patch librarian for the Sequential (Dave Smith Instruments) Prophet 12, called
P12 Librarian up to version 2.2.1.

Edit the synth's parameters and play it from the app, and back up, browse, search, rename and rearrange the programs on a Prophet 12 over MIDI SysEx, compare
the synth with a backup and edit `.syx` files. Every write to the synth is backed up first and
verified afterwards, and can be undone. Runs on Linux and Windows and works offline. There is no
macOS release, but it builds on macOS from source ([docs/macos.md](docs/macos.md)).

[![P12 Studio in the Nord theme: reading a bank, tagging a patch, swapping patches on the synth and writing one from a file](docs/showcase.webp)](https://qutrit.se/assets/p12-showcase.mp4)

*Click the picture for a 90-second video of the app in use (qutrit.se).*

- **Download:** <https://qutrit.se/p12-librarian/> (Linux `.deb`, Arch package and AppImage, Windows
  installer)
- **User guide:** [PDF](docs/user-guide.pdf), also in the app (F1)
- **Changes:** [CHANGELOG.md](CHANGELOG.md)
- **Contact:** qutritlogic@proton.me

P12 Studio is free and open source under the [MIT License](LICENSE): you may use, change,
build and share it. See also the [disclaimer](DISCLAIMER.md) and the
[third-party notices](THIRD-PARTY-NOTICES.md). Not
affiliated with Sequential or Dave Smith Instruments.

The rest of this file is for building and developing the app.

## Layout

```
crates/
  p12-core/   protocol only, no I/O: 7-in-8 packing, Program, Message, .syx files
  p12-midi/   midir transport: port selection, request/reply with timeout, throttled writes
  p12-cli/    the `p12` command-line tool
  p12-sim/    a simulated Prophet 12 on virtual MIDI ports, for testing without the synth
  p12-gui/    the app, drawn with egui (released from 2.0.0)
assets/       icons, fonts, brand images and colour themes built into the app
docs/         user guide (Typst), macOS build notes
```

## The app

The app (`crates/p12-gui`) is drawn with [egui](https://github.com/emilk/egui). One-time setup
(Linux Mint / Ubuntu): `sudo apt install build-essential libasound2-dev`. Then:

```bash
cargo run --release -p p12-gui      # the binary is target/release/p12-studio
```

It draws with OpenGL 2 or newer. On Windows, where that is missing (Remote Desktop, virtual
machines, no graphics driver), it opens with Direct3D 12 through wgpu instead, which falls back
to Windows' software renderer.

On [Omarchy](https://omarchy.org), the System theme uses the desktop's current theme
(`~/.local/state/omarchy/current/theme`) and changes with it, and View → Appearance offers
Omarchy's font, the desktop's monospace font, which changes when it is changed in Omarchy's menu.

### .deb (Debian, Ubuntu, Linux Mint), built on Linux Mint

The `.deb` holds the egui version of the app (`crates/p12-gui`, installed as `p12-studio`)
and the `p12` command-line tool, built with cargo:

```bash
sudo apt install build-essential libasound2-dev
packaging/deb/build.sh
# -> target/deb/p12-studio_<version>_amd64.deb
sudo apt install ./target/deb/p12-studio_<version>_amd64.deb
```

The binaries need the glibc of the system they're built on or newer, so build it on the oldest
system it should install on: on Linux Mint 22 it needs glibc 2.39 (Ubuntu 24.04, Debian 13).
The script writes that into the package's dependencies, along with the libraries the app loads
when it starts (OpenGL, X11 and Wayland, xkbcommon).

### AppImage, built on Linux Mint

The AppImage holds the egui version of the app (not the `p12` tool):

```bash
sudo apt install build-essential libasound2-dev curl
packaging/appimage/build.sh
# -> target/appimage/P12-Studio_<version>_x86_64.AppImage
```

The first run downloads appimagetool 1.9.1 and the AppImage runtime from GitHub into
`target/appimage/tools/` and checks their SHA-256 checksums. No libraries are bundled: the app
loads OpenGL, X11 or Wayland and xkbcommon from the system, and needs glibc 2.39 or newer when
built on Linux Mint 22.

### Arch package (Arch, Omarchy), built on Arch

The Arch package holds the egui version of the app (`crates/p12-gui`, installed as
`p12-studio`) and the `p12` command-line tool, built from this repository with cargo.

```bash
sudo pacman -S --needed base-devel rust alsa-lib
cd packaging/arch && makepkg -f
# -> packaging/arch/p12-studio-<version>-1-x86_64.pkg.tar.zst
sudo pacman -U p12-studio-<version>-1-x86_64.pkg.tar.zst
```

Build it on an up-to-date Arch system. `makepkg` writes the version from `Cargo.toml` into
`pkgver` in the PKGBUILD. The build keeps the build machine's paths out of the binaries
(`--remap-path-prefix`).

It also installs the app's icon drawn for Omarchy's Papercraft and Arcade icon sets
(`packaging/omarchy/icons/<set>/p12-studio.svg.tpl`) to
`/usr/share/p12-studio/omarchy/icons/`. Omarchy fills in the `{{ icon_* }}` colours from the
current theme; the user guide says how to copy them to `~/.config/omarchy/icons/`.

### Windows installer, built on Linux

The installer holds the egui version of the app (`crates/p12-gui`), cross-built for Windows
with cargo-xwin and packed with NSIS. One-time setup:

```bash
sudo apt install nsis lld llvm clang
rustup target add x86_64-pc-windows-msvc
cargo install --locked cargo-xwin
```

Build (`XWIN_ACCEPT_LICENSE=1` accepts the licence of the Microsoft libraries that
cargo-xwin downloads):

```bash
XWIN_ACCEPT_LICENSE=1 sh packaging/windows/build.sh
# -> target/windows/P12-Studio_<version>_x64-setup.exe
```

It installs for the current user, without administrator rights, in the same folder and under
the same entry in Settings → Apps as the earlier installers, so it replaces an installed earlier
version. The C runtime is linked into the `.exe`, so it doesn't need the Visual C++
Redistributable. The NSIS script is `packaging/windows/installer.nsi`.

The installer is unsigned, so Windows SmartScreen warns before running it.

### macOS (built from source, not released)

See [docs/macos.md](docs/macos.md): prerequisites for macOS 11 Big Sur and newer, building, and
testing with the simulator. I don't build or test for macOS. Anyone may build it and share
their builds under the MIT License, and pull requests that improve it on macOS are welcome.
Contributions are accepted under the same licence; see [CONTRIBUTING.md](CONTRIBUTING.md).

### Testing without the synth

`p12-sim` pretends to be a Prophet 12 on virtual MIDI ports named "Prophet 12 Simulator"
(macOS and Linux; Windows has no virtual ports). Start it, then the app, which connects by
itself:

```bash
cargo run --release -p p12-sim                         # made-up patches in all 8 banks
cargo run --release -p p12-sim -- --state sim.syx      # keep writes in sim.syx across restarts
cargo run --release -p p12-sim -- --load backup.syx    # start from a real backup
cargo run --release -p p12-sim -- --fail-every 5       # drop every 5th write, to test verification
p12 --port simulator identify                          # the CLI, if a real synth is connected too
```

It answers Device Inquiry (OS 1.4.2), program, edit buffer and Global parameter requests,
stores programs written to U1-U4 and ignores writes to the Factory banks. Type a slot such as
`U2:38`, or `+` or `-`, and Enter to select a program as from the synth's panel, or
`lpf.frequency=80` to turn a knob, or `init` to load a basic patch without saying so. The last ten slots
of U4 repeat programs from U1, some renamed, so Compare and the duplicate badges have
something to find. With a real Prophet 12 connected as well, the app picks whichever port
comes first; choose the simulator in the In and Out menus.

The left pane shows the synth's banks (read a bank, read all User banks, or back up all
of them to one file). The right pane shows an opened `.syx` file. Drag patches from the
file onto a slot to write them, or use "Write to synth…". Double-click any patch to
audition it through the edit buffer. Before every write the target slots are saved to
`~/Documents/Prophet 12 Backups/`, and every written patch is read back and verified.

## Synth setup

Global menu: **MIDI SysEx Enable = On**, **MIDI SysEx Cable = USB** (or MIDI Port
if you connect through a MIDI interface's DIN ports).

## Usage

```bash
cargo build --release
alias p12=./target/release/p12

p12 ports                                   # list MIDI ports
p12 identify                                # check the synth answers, show its MIDI channel
p12 backup                                  # all 4 User banks -> p12-backup-<time>.syx
p12 backup -s U1,U2:10-20 -o mine.syx       # a selection
p12 backup -s user --split -o patches/      # one file per program
p12 edit-buffer -o current.syx              # unsaved edits
p12 list mine.syx                           # offline listing
p12 send mine.syx --select U1:05 --audition # try it without storing
p12 send mine.syx --select U1:05 --to U4:99 --verify
p12 params lpf                              # parameters `set` takes, with their values
p12 set osc1.shape=saw lpf.frequency=80     # change the sound being edited (NRPN)
```

The port defaults to any port whose name contains "Prophet 12". Use
`--port <index|name>`, or `--in`/`--out` separately, for anything else.

Locations are `U1`-`U4` (User, wire banks 0-3) and `F1`-`F4` (Factory, wire
banks 4-7, read-only), programs `01`-`99`.

## User guide

The PDF user guide (opened with F1 in the app) is written in [Typst](https://typst.app):
`docs/user-guide.typ`. After editing it, rebuild the PDF that the app bundles:

```bash
cargo install --locked typst-cli   # once
docs/build.sh                      # writes docs/user-guide.pdf
```

`build.sh` gives typst only a fixed set of fonts, so the PDF is the same on every system: the
Ubuntu font in `docs/fonts/`, and Ubuntu Italic, DejaVu Sans, DejaVu Sans Mono and FiraCode Nerd
Font Mono from the system (on Mint `fonts-ubuntu` and `fonts-dejavu`, on Arch
`ttf-ubuntu-font-family` and `ttf-dejavu`; FiraCode from [nerdfonts.com](https://www.nerdfonts.com)).
It stops and says which font is missing.

## Safety

- `send` reads the target slots first and saves them to `backups/before-send-<time>.syx`,
  shows what will be replaced and asks for confirmation.
- Factory banks are never written.
- Writes are paced (`--delay-ms`, default 150) so the synth can store each program.

## Program data layout

- Unpacked program = 1024 bytes: Layer A in bytes 0-511, Layer B in 512-1023.
- Name: bytes 402-421 (Layer A) and 914-933 (Layer B), 20 ASCII chars, space padded.
  Verified against real dumps. Byte offsets do NOT equal NRPN numbers.
- SysEx bank numbering matches Bank Select: 0-3 User, 4-7 Factory. Verified by
  reading all 396 Factory programs; the replies carry banks 4-7 and F1:01 is
  "It's a Prophet!".

## Credits

The Prophet 12 was designed by Dave Smith Instruments (DSI), now Sequential:
<https://sequential.com/product/prophet-12-keyboard/>. This project is not affiliated
with Sequential or Dave Smith Instruments.

## Changes

See [CHANGELOG.md](CHANGELOG.md) for what changed in each version.

## Disclaimer

**Use at your own risk.** Writing to the synth replaces the programs stored there, and data
can be lost. The software is provided as is, without warranty, and the author accepts no
liability for lost or corrupted data or damage to equipment. Keep your own backups. By using
the software you accept the full [disclaimer](DISCLAIMER.md), which the app asks you to accept
on first start (`p12 disclaimer` shows it in the terminal).

## License

MIT License: free to use, change and share, including professionally. Builds from anywhere
other than qutrit.se are not made or checked by Qutrit. See [LICENSE](LICENSE) and [DISCLAIMER.md](DISCLAIMER.md). Third-party components keep
their own licences: [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) and `licenses/`,
regenerated by `licenses/generate.sh` (needs `cargo install --locked cargo-about --features cli`).
