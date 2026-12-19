# Third-Party Notices

P12 Librarian includes libraries, colour themes and fonts made by others,
under their own licences. P12 Librarian itself is under the MIT License (see LICENSE);
nothing in its licence limits the rights these licences give you.

## Libraries

The licences of the Rust and JavaScript libraries built into the app and the
`p12` tool are listed in full in `licenses/rust.md` and
`licenses/javascript.md` (in the app: Help → Licences; the Debian package
installs them in `/usr/share/doc/p12-librarian/licenses/`). The five libraries
under the Mozilla Public License 2.0 (cssparser, cssparser-macros, dtoa-short,
option-ext and selectors) are used unmodified; their source code is available
from crates.io.

## AppImage runtime

The AppImage only: the start of the file is the AppImage type2 runtime
(<https://github.com/AppImage/type2-runtime>, release 20251108), a separate program that
mounts the app and starts it. It is under the MIT License, Copyright (c) 2004-23 probonopd,
and has these libraries built in: musl libc (MIT License, Copyright Rich Felker et al.),
libfuse (GNU Lesser General Public License 2.1, Copyright 2001-2007 Miklos Szeredi),
squashfuse (BSD 2-Clause, Copyright 2012 Dave Vasilevsky and Phillip Lougher), zstd (BSD
3-Clause, Copyright Meta Platforms, Inc. and affiliates) and zlib (zlib License, Copyright
Jean-loup Gailly and Mark Adler). The app itself is not linked to any of them. The runtime's
source code, with these libraries' licences, is at the address above.

## Windows installer

The Windows installer only: it is made with NSIS 3 (<https://nsis.sourceforge.io>). Its setup
and uninstall program code comes from NSIS, under the zlib License, Copyright NSIS
Contributors. The LZMA decompression code in it, Copyright Igor Pavlov, is under the Common
Public License 1.0, with a special exception from its authors that lets code be linked to it
without coming under that licence. The app itself doesn't contain NSIS code. NSIS's source
code, with its licences, is at the address above.

## Colour themes

The colours of these themes are taken from the theme files in
[kitty-themes](https://github.com/kovidgoyal/kitty-themes) and their upstream projects,
and adapted to the app (see `app/src/app.css`). Every theme listed here is licensed under the
MIT License, reproduced below.

| Theme | Author | Upstream |
|---|---|---|
| Dracula | Dracula Theme; kitty port by Keegan Carruthers-Smith | <https://github.com/dracula/kitty> |
| Catppuccin Mocha, Catppuccin Latte | Catppuccin; kitty port by Pocco81 | <https://github.com/catppuccin/kitty> |
| Tokyo Night | Folke Lemaitre | <https://github.com/folke/tokyonight.nvim> |
| Gruvbox Dark | Pavel Pertsev; kitty port by gruvbox-community | <https://github.com/gruvbox-community/gruvbox-contrib> |
| One Dark Pro | VictorPL, after Binaryify's One Dark Pro | <https://github.com/VictorPLopes/OneDark-Pro-Kitty-Terminal> |
| Rosé Pine | mvllow | <https://github.com/rose-pine/kitty> |
| Kanagawa | Tommaso Laurenzi | <https://github.com/rebelot/kanagawa.nvim> |
| Everforest Dark | Sainnhe Park | <https://github.com/ewal/kitty-everforest> |
| Solarized Dark | Ethan Schoonover | <https://ethanschoonover.com/solarized/> |

### Themes included as files

These kitty theme files from [kitty-themes](https://github.com/kovidgoyal/kitty-themes) are included
unchanged in `app/src-tauri/themes/` and built into the app, with their headers naming the author, licence
and upstream; the app derives its colours from them when you choose them. All are under the MIT License
(MIT/X11 included) and come under the licence text below.

| File (theme) | Author | Licence | Upstream |
|---|---|---|---|
| `Alabaster.conf` (Alabaster) | Nikita Prokopov | MIT | <https://raw.githubusercontent.com/anmolmathias/kitty-alabaster/master/alabaster.conf> |
| `Carbonfox.conf` (Carbonfox) | EdenEast | MIT | <https://github.com/EdenEast/nightfox.nvim/blob/main/extra/carbonfox/kitty.conf> |
| `Catppuccin-Frappe.conf` (Catppuccin-Frappe) | Pocco81 (https://github.com/Pocco81) | MIT | <https://github.com/catppuccin/kitty/blob/main/themes/frappe.conf> |
| `Catppuccin-Macchiato.conf` (Catppuccin-Macchiato) | Pocco81 (https://github.com/Pocco81) | MIT | <https://github.com/catppuccin/kitty/blob/main/themes/macchiato.conf> |
| `Cobalt2.conf` (Cobalt2) | Lalit Kumar(@laltimee) | MIT | <https://github.com/lalitmee/kitty-cobalt2/blob/master/cobalt2.conf> |
| `Dawnfox.conf` (Dawnfox) | EdenEast | MIT | <https://github.com/EdenEast/nightfox.nvim/blob/main/extra/dawnfox/kitty.conf> |
| `Dayfox.conf` (Dayfox) | EdenEast | MIT | <https://github.com/EdenEast/nightfox.nvim/blob/main/extra/dayfox/kitty.conf> |
| `Doom_One.conf` (Doom One) | Henrik Lissner <https://github.com/hlissner> | MIT |  |
| `GitHub_Dark.conf` (GitHub Dark) | GitHub | MIT |  |
| `GitHub_Dark_Dimmed.conf` (GitHub Dark Dimmed) | GitHub | MIT |  |
| `GitHub_Light.conf` (GitHub Light) | GitHub | MIT |  |
| `GruvboxMaterialDarkMedium.conf` (Gruvbox Material Dark Medium) | Sainnhe Park | MIT | <https://raw.githubusercontent.com/rsaihe/gruvbox-material-kitty/main/colors/gruvbox-material-dark-medium.conf> |
| `GruvboxMaterialLightMedium.conf` (Gruvbox Material Light Medium) | Sainnhe Park | MIT | <https://raw.githubusercontent.com/rsaihe/gruvbox-material-kitty/main/colors/gruvbox-material-light-medium.conf> |
| `Nightfox.conf` (Nightfox) | EdenEast | MIT | <https://github.com/EdenEast/nightfox.nvim/blob/main/extra/nightfox/nightfox_kitty.conf> |
| `OneHalfLight.conf` (One Half Light) | Son A. Pham | MIT | <https://raw.githubusercontent.com/sonph/onehalf/master/kitty/onehalf-light.conf> |
| `PaperColor_light.conf` (PaperColor Light) | Nikyle Nguyen | MIT |  |
| `Solarized_Light.conf` (Solarized Light) | Ethan Schoonover | MIT |  |
| `VSCode_Dark.conf` (VSCode_Dark) | ported from Microsoft VSCode by huabeiyou | MIT |  |
| `adwaita_light.conf` (Adwaita light) | Emil Löfquist (https://github.com/ewal) | MIT | <https://github.com/ewal/kitty-adwaita/blob/main/adwaita_light.conf> |
| `everforest_light_medium.conf` (Everforest Light Medium) | Sainnhe Park | MIT | <https://github.com/ewal/kitty-everforest/blob/master/themes/everforest_light_medium.conf> |
| `flexoki_dark.conf` (Flexoki (Dark)) | Kepano | MIT | <https://raw.githubusercontent.com/kepano/flexoki/main/kitty/flexoki_dark.conf> |
| `flexoki_light.conf` (Flexoki (Light)) | Kepano | MIT | <https://raw.githubusercontent.com/kepano/flexoki/main/kitty/flexoki_light.conf> |
| `gruvbox-dark-hard.conf` (Gruvbox Dark Hard) | Pavel Pertsev | MIT/X11 | <https://raw.githubusercontent.com/gruvbox-community/gruvbox-contrib/master/kitty/gruvbox-dark-hard.conf> |
| `gruvbox-light.conf` (Gruvbox Light) | Pavel Pertsev | MIT/X11 | <https://raw.githubusercontent.com/gruvbox-community/gruvbox-contrib/master/kitty/gruvbox-light.conf> |
| `kanagawa_dragon.conf` (Kanagawa_dragon) | Tommaso Laurenzi | MIT | <https://github.com/rebelot/kanagawa.nvim/> |
| `kanagawa_light.conf` (Kanagawa_light) | Tommaso Laurenzi | MIT | <https://github.com/rebelot/kanagawa.nvim/> |
| `night_owl.conf` (Night Owl) | Luke Glazebrook <lukeglazebrook@hey.com> | MIT | <https://github.com/Glazy/night-owl-kitty-theme/blob/main/night-owl.conf> |
| `tokyo_night_day.conf` (Tokyo Night Day) | Folke Lemaitre | MIT | <https://github.com/folke/tokyonight.nvim/raw/main/extras/kitty/tokyonight_day.conf> |
| `tokyo_night_moon.conf` (Tokyo Night Moon) | Folke Lemaitre | MIT | <https://github.com/folke/tokyonight.nvim/raw/main/extras/kitty/tokyonight_moon.conf> |
| `tokyo_night_storm.conf` (Tokyo Night Storm) | Folke Lemaitre | MIT | <https://github.com/folke/tokyonight.nvim/raw/main/extras/kitty/tokyonight_storm.conf> |

### MIT License

Copyright (c) the theme authors named above

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## Fonts

JetBrains Mono and Hack are the unmodified [Nerd Fonts](https://www.nerdfonts.com) v3.5.1
builds; Fira Code comes from the `@fontsource/fira-code` package. The full licence texts
are next to the font files, and the Debian package installs them in
`/usr/share/doc/p12-librarian/fonts/`.

| Font | Copyright | Licence | Files |
|---|---|---|---|
| JetBrains Mono Nerd Font | Copyright 2020 The JetBrains Mono Project Authors | SIL Open Font License 1.1 | `app/src/assets/fonts/jetbrains-mono/` (`OFL.txt`) |
| Hack Nerd Font | Copyright 2018 Source Foundry Authors; Bitstream Vera Sans Mono Copyright 2003 Bitstream Inc.; DejaVu changes in the public domain | MIT License and Bitstream Vera License | `app/src/assets/fonts/hack/` (`LICENSE.md`) |
| Fira Code | Copyright 2014-2020 The Fira Code Project Authors | SIL Open Font License 1.1 | via the `@fontsource/fira-code` package; the egui version uses the TrueType files in `crates/p12-gui/assets/fonts/fira-code/` (`OFL.txt`) |

The egui version of the app (`crates/p12-gui`) also has egui's own fonts built in, unmodified,
from the `epaint_default_fonts` library. The SIL Open Font License, the Ubuntu Font Licence and
the MIT License are in full in `licenses/rust.md`; the Bitstream Vera License, which applies to
Hack, is below.

| Font | Copyright | Licence |
|---|---|---|
| Ubuntu Light | Copyright 2011 Canonical Ltd. | Ubuntu Font Licence 1.0 |
| Hack | Copyright 2018 Source Foundry Authors; Bitstream Vera Sans Mono Copyright 2003 Bitstream, Inc.; DejaVu changes in the public domain | MIT License and Bitstream Vera License |
| Noto Emoji | Copyright 2013 Google Inc. | SIL Open Font License 1.1 |
| emoji-icon-font, and egui's five-glyph subset of it | Copyright 2014 John Slegers | MIT License |

The user guide is built with the [Ubuntu font family](https://design.ubuntu.com/font/)
(© 2010–2022 Canonical Ltd), which is included unchanged in `docs/fonts/` with its licence
(`UFL.txt`, the Ubuntu Font Licence 1.0). It's used only to build the guide PDF, which embeds the
characters it uses; the app and the packages contain no Ubuntu font files.

The Nerd Fonts icon glyphs come from their respective icon projects, as listed in the
Nerd Fonts licence: <https://github.com/ryanoasis/nerd-fonts/blob/master/LICENSE>.

### Bitstream Vera License

```text
Copyright (c) 2003 by Bitstream, Inc. All Rights Reserved. Bitstream Vera is a trademark of
Bitstream, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy of the fonts
accompanying this license ("Fonts") and associated documentation files (the "Font
Software"), to reproduce and distribute the Font Software, including without limitation the
rights to use, copy, merge, publish, distribute, and/or sell copies of the Font Software, and
to permit persons to whom the Font Software is furnished to do so, subject to the following
conditions:

The above copyright and trademark notices and this permission notice shall be included in all
copies of one or more of the Font Software typefaces.

The Font Software may be modified, altered, or added to, and in particular the designs of
glyphs or characters in the Fonts may be modified and additional glyphs or characters may be
added to the Fonts, only if the fonts are renamed to names not containing either the words
"Bitstream" or the word "Vera".

This License becomes null and void to the extent applicable to Fonts or Font Software that
has been modified and is distributed under the "Bitstream Vera" names.

The Font Software may be sold as part of a larger software package but no copy of one or more
of the Font Software typefaces may be sold by itself.

THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
PURPOSE AND NONINFRINGEMENT OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT
SHALL BITSTREAM OR THE GNOME FOUNDATION BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL DAMAGES, WHETHER IN AN
ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF THE USE OR INABILITY TO USE THE
FONT SOFTWARE OR FROM OTHER DEALINGS IN THE FONT SOFTWARE.

Except as contained in this notice, the names of Gnome, the Gnome Foundation, and Bitstream
Inc., shall not be used in advertising or otherwise to promote the sale, use or other dealings
in this Font Software without prior written authorization from the Gnome Foundation or
Bitstream Inc., respectively. For further information, contact: fonts at gnome dot org.
```
