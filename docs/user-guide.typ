// P12 Studio — User Guide
// Build: docs/build.sh (needs the `typst` CLI). Output goes to
// docs/user-guide.pdf, which the app opens on F1.

#let version = "3.5.0"
// Nord (nordtheme.com), as the icon and the QutritLogic mark use it on light backgrounds, and as
// Qommander's guide does: Polar Night for text, Snow Storm for fills and rules, Frost #5E81AC for
// accents (the mark's lit top run), and Aurora for the callouts' stripes. Frost's lighter blues
// and Aurora green are too pale for text on paper, so they only ever colour bars and stripes.
#let nord0 = rgb("#2E3440")   // Polar Night: text
#let nord3 = rgb("#4C566A")   // Polar Night: muted text
#let nord4 = rgb("#D8DEE9")   // Snow Storm: rules and frames
#let nord5 = rgb("#E5E9F0")   // Snow Storm: key caps
#let nord6 = rgb("#ECEFF4")   // Snow Storm: fills
#let nord8 = rgb("#88C0D0")   // Frost: link underlines
#let nord10 = rgb("#5E81AC")  // Frost: accent
#let nord11 = rgb("#BF616A")  // Aurora red
#let nord14 = rgb("#A3BE8C")  // Aurora green
#let accent = nord10
#let muted = nord3
#let soft = nord6
// The connection status as the app shows it: Aurora green, darkened enough to read on paper.
#let ok = nord14.darken(45%)

#set document(title: "P12 Studio — User Guide", author: "Daniel Sandberg and Claude")
#set page(
  paper: "a4",
  margin: (x: 2.2cm, top: 2.2cm, bottom: 2.4cm),
  numbering: "1",
  footer: context {
    if here().page() > 2 [
      #set text(8.5pt, fill: muted)
      P12 Studio — User Guide #h(1fr) #counter(page).display()
    ]
  },
)
#set text(font: ("Ubuntu", "DejaVu Sans"), size: 10.5pt, lang: "en", fill: nord0)
#set par(justify: false, leading: 0.65em, spacing: 1em)
#show raw: set text(font: ("FiraCode Nerd Font Mono", "Fira Code", "DejaVu Sans Mono"), size: 9.5pt)
#set raw(theme: "nord-light.tmTheme")
#show raw.where(block: true): block.with(fill: soft, stroke: (left: 2pt + nord4), inset: 8pt, radius: (right: 4pt), width: 100%)
#set heading(numbering: "1.1")
// A chapter opens as the mark does: a short Frost run above the title, the number in Frost, the
// title in Polar Night.
#show heading.where(level: 1): it => {
  set text(16pt, fill: nord0, weight: "bold")
  block(above: 2.2em, below: 1em, sticky: true, {
    box(width: 1.6cm, height: 3pt, fill: accent, radius: 1.5pt)
    v(0.45em)
    if it.numbering != none {
      text(fill: accent, counter(heading).display(it.numbering))
      h(0.6em)
    }
    it.body
  })
}
#show heading.where(level: 2): it => {
  set text(12.5pt, fill: nord0, weight: "bold")
  block(above: 1.6em, below: 0.8em, sticky: true, {
    if it.numbering != none {
      text(fill: accent, counter(heading).display(it.numbering))
      h(0.5em)
    }
    it.body
  })
}
#show heading.where(level: 3): set text(11pt, fill: nord0)
#show link: it => underline(stroke: 0.8pt + nord8, offset: 2pt, text(fill: accent, it))
#show strong: set text(fill: nord0)
#set table(stroke: 0.5pt + nord4)
#show table.cell.where(y: 0): set text(fill: nord0)
#set list(marker: text(fill: accent, sym.bullet))
#set enum(numbering: n => text(fill: accent, str(n) + "."))
#show outline.entry.where(level: 1): it => {
  set text(fill: nord0, weight: "bold")
  v(0.3em)
  it
}

// A key or key combination: a Snow Storm cap with a Polar Night label.
#let key(..keys) = {
  let cap(k) = box(
    fill: nord5,
    stroke: 0.6pt + nord4,
    inset: (x: 3pt, y: 1.5pt),
    outset: (y: 1.5pt),
    radius: 2pt,
    text(8.5pt, fill: nord0, font: ("FiraCode Nerd Font Mono", "DejaVu Sans Mono"), k),
  )
  keys.pos().map(cap).join(text(fill: muted)[+])
}

// A button or menu item in the app.
#let ui(label) = text(weight: "bold", fill: nord0, label)

// Highlighted boxes: Snow Storm, with the colour in a stripe on the left. The titles stay in
// Polar Night (Aurora green is too pale to read as text), except Important's red.
#let callout(title, color, title-color, body) = block(
  fill: soft,
  stroke: (left: 3pt + color),
  inset: (x: 10pt, y: 8pt),
  width: 100%,
  radius: (right: 4pt),
)[#text(weight: "bold", fill: title-color, title) \ #body]
#let tip(body) = callout("Tip", nord14, nord0, body)
#let note(body) = callout("Note", accent, nord0, body)
#let warning(body) = callout("Important", nord11, nord11.darken(15%), body)

// A worked example: framed in Snow Storm, the title in Frost.
#let example(title, body) = block(
  stroke: 0.6pt + nord4,
  inset: 10pt,
  radius: 4pt,
  width: 100%,
)[#text(weight: "bold", fill: accent)[Example: #title] \ #body]

// A picture of the app, framed as the examples are.
#let shot(file, caption, width: 100%) = figure(
  block(stroke: 0.6pt + nord4, radius: 3pt, clip: true, width: width, image("images/" + file, width: 100%)),
  caption: caption,
)
#show figure.caption: set text(9pt, fill: muted)

// ───────────────────────────── Title page ─────────────────────────────

#page(numbering: none)[
  #v(5cm)
  #align(center)[
    #image("../assets/icons/icon.png", width: 3.2cm)
    #v(0.8cm)
    #text(26pt, weight: "bold")[P12 Studio]
    #v(0.2cm)
    #text(15pt, fill: muted)[User Guide]
    #v(1.2cm)
    #text(11pt)[Edit, play and organise the sounds \ of a Prophet 12]
    #v(1fr)
    #image("../assets/brand/lockup-on-light.svg", width: 4.2cm)
    #v(0.5cm)
    #text(9.5pt, fill: muted)[
      Version #version · January 2027 \
      Tested with Prophet 12 Keyboard, OS 1.4.2.3
    ]
  ]
]

#page(numbering: none)[
  #set text(9.3pt)
  #set par(leading: 0.45em, spacing: 0.55em)
  #outline(title: [Contents], indent: auto, depth: 2)
]
#counter(page).update(1)

// ───────────────────────────── Content ─────────────────────────────

= Introduction

P12 Studio is an editor and patch librarian for the Sequential (Dave Smith Instruments) Prophet 12. It talks
to the synth over MIDI and does two things:

- *Sound editing:* the synth's parameters as knobs, switches and lists on the computer, with modulation drawn
  as cables, envelopes you can drag, an arpeggiator pattern editor and a keyboard to play the synth with
  (@controls, @playing).
- *Patch management:* read, search, tag, rename, rearrange and back up the programs stored in the synth, and
  compare them with `.syx` files (@patches).

Editing changes the sound being edited on the synth, and stores nothing until you save it. Everything that does
store a program is protected the same way: the slots about to change are read and saved first, and every written
program is read back from the synth and compared with what was sent. Any such change can be undone (@safety).

*Use at your own risk.* Writing to the synth replaces the programs stored there, and data can be lost. Keep your
own backups. The app asks you to accept the disclaimer the first time it starts (@disclaimer).

#shot("cables.png", [The Controls page. Each coloured cable is a modulation, from a source in the bar at the
bottom to the knob it moves.])

== Tested setup

#table(
  columns: (auto, 1fr),
  stroke: none,
  column-gutter: 1.5em,
  inset: (x: 0pt, y: 3pt),
  [*Synthesizer*], [Prophet 12 Keyboard],
  [*Synth OS*], [1.4.2.3, the final release from DSI],
  [*Connection*], [USB, directly to the computer],
  [*Computer*], [Linux (Omarchy, Linux Mint) and Windows 11, 64-bit],
)

#note[
  The *Prophet 12 Module* is expected to work the same way, but has not been tested. The macOS
  version has been started against the simulated synth, and not tried on a real Mac or with a synth there.
]

The pictures in this guide were taken with the simulated synth that comes with the source code, so the patch
names and values are made up.

= Getting started

== Installing

Download P12 Studio from #link("https://qutrit.se/p12-studio/")[qutrit.se/p12-studio]. Installing a
newer version over an older one keeps your settings and backups.

The app was called P12 Librarian up to version 2.2.2. Installing P12 Studio replaces it, and your settings,
favourites, tags, themes and backups are kept; their folders keep the old name (@files). An AppImage is a single
file: delete the old one yourself. On Omarchy, copy the icon again (below).

/ Linux: Ubuntu 24.04, Linux Mint 22, Debian 13 or newer, 64-bit. Install the `.deb` package from a terminal
  in the folder you downloaded it to, then start P12 Studio from the applications menu:
  ```sh
  sudo apt install ./p12-studio_<version>_amd64.deb
  ```

/ Arch Linux: Arch, Omarchy, EndeavourOS, Manjaro, 64-bit. Install the `.pkg.tar.zst` package from a terminal
  in the folder you downloaded it to, then start P12 Studio from the applications menu:
  ```sh
  sudo pacman -U p12-studio-<version>-1-x86_64.pkg.tar.zst
  ```

/ Other Linux: Fedora 40, openSUSE Tumbleweed and other 64-bit distributions from 2024 on. Download the
  AppImage, make it executable and start it; nothing is installed. If it doesn't start, install FUSE 2
  (`libfuse2`, on Ubuntu 24.04 `libfuse2t64`).
  ```sh
  chmod +x P12-Studio_<version>_x86_64.AppImage
  ./P12-Studio_<version>_x86_64.AppImage
  ```

/ macOS: Intel or Apple chip, macOS 11 or newer; not tried on real hardware. Open the `.dmg` and drag
  P12 Studio to Applications. It isn't signed with an Apple Developer ID, so macOS blocks it the first time:
  try to open it, then choose #ui[Open Anyway] under System Settings → Privacy & Security (before macOS 15,
  Control-click the app and choose Open).

/ Windows: Windows 11, 64-bit. Run the downloaded `setup.exe`. Windows shows #emph[“Windows protected your
  PC”] because the installer isn't signed: click #ui[More info], then #ui[Run anyway]. Accept the licence, and
  start P12 Studio from the Start menu. It installs for your user account only and needs no administrator
  rights; uninstall it in #ui[Settings → Apps].

The command-line tool `p12` (@cli) is only included in the Linux `.deb` and Arch packages for now.

On Omarchy, the dock and menus show app icons drawn in the theme's colours. The Arch package brings P12
Studio's icon drawn for Omarchy's Papercraft and Arcade icon sets; copy it to your icons folder once, and it
changes with the theme from then on:
```sh
cp -r /usr/share/p12-studio/omarchy/icons/. ~/.config/omarchy/icons/
omarchy-theme-set-icons
```

== Settings on the synth <settings-on-the-synth>

Press #ui[Global] on the synth and set:

#table(
  columns: (auto, auto, 1fr),
  inset: 6pt,
  stroke: 0.5pt + nord4,
  table.header([*Global setting*], [*Value*], [*Needed for*]),
  [MIDI SysEx Enable], [On], [Everything: without it the synth neither receives nor sends programs.],
  [MIDI SysEx Cable], [USB], [Everything. Use #ui[MIDI Port] instead if you connect through a MIDI interface.],
  [MIDI Param Receive], [NRPN], [Changes made on the Controls page to take effect.],
  [MIDI Param Send], [NRPN], [Knobs turned on the synth to show in the app.],
  [MIDI Program Change], [On], [The app to follow the program selected on the synth, and to select one.],
)

The Controls page says so if the two #ui[Param] settings are not NRPN.

== Connecting

Connect the Prophet 12 by USB and start the app. It looks for MIDI ports with “Prophet 12” in the name and
connects automatically. The P12 display at the right-hand end of the menu bar then lights up in red; it is grey
while no synth is connected. Click it for the model and OS version, e.g. Prophet 12 Keyboard, OS 1.4.2 (the synth reports its OS
version without the last part; the Global screen shows all of it), the #ui[In] and #ui[Out] ports,
#ui[Rescan MIDI ports], and #ui[Disconnect] or #ui[Connect].

#shot("connection.png", [The P12 display, clicked.], width: 45%)

If the synth is unplugged or switched off, the app notices within a few seconds and says so. When it comes
back, the app connects again by itself, unless you clicked #ui[Disconnect]\; #ui[Connect] turns this back on.

If it doesn't connect, click the P12 display, choose the ports under #ui[In] and #ui[Out] and click #ui[Connect]\;
#ui[Rescan MIDI ports] looks for them again. Connecting checks that a Prophet 12 really answers; if it doesn't, see @troubleshooting.

#note[
  On *Windows*, only one program at a time can use a MIDI port. Close any DAW, editor or other MIDI software
  that uses the Prophet 12 before connecting.
]

== A first look

The app opens on the *Controls* page, showing the sound being edited on the synth. The menu bar holds:

- #ui[Patches] (#key("Ctrl", "1")) and #ui[Controls] (#key("Ctrl", "2")), the two pages;
- #ui[Keyboard] (#key("Ctrl", "K")), which shows or hides the keyboard panel on either page;
- the P12 display at the right, lit while the synth is connected, which you click for the MIDI ports.

The status bar at the bottom says what just happened, or how far a running operation has come. Point at a button
or knob to see what it does; if it is greyed out, this also says why. This help can be turned off under
#ui[Help] in #ui[File → Preferences…].

= Editing sounds <controls>

The *Controls* page shows the synth's parameters in tabs for the oscillators, filter and amplifier, envelopes,
LFOs, delay, modulation matrix, unison and arpeggiator, arpeggiator pattern and Global settings, for Layer A or
Layer B.

#shot("controls.png", [The Oscillators tab. The bar along the bottom holds the modulation sources.])

The top of the page says which sound this is: the slot selected on the synth and the sound's name. A favourite mark
and tags are shown when the slot holds a patch of that name that has them. The buttons #ui[A] and #ui[B] below, with
the names of the two layers, choose which layer the tabs show. The symbol between them shows whether the layers are
split or stacked (@layers).

== Choosing a sound

Select a program on the synth as usual, and the page shows it. #ui[◀] and #ui[▶] do the same from the app: they
select the previous or next program, through all eight banks and round again. To go straight to a program,
right-click it in the Prophet 12 pane and choose #ui[Select on synth] (@follow). Clicking the sound's name goes to
the patch lists, with its slot selected.

The synth sends the sound but can't be asked which program it is on. After connecting, the app therefore looks
for the sound among the programs, starting with the slot it was last seen in, and shows that slot. A sound that
was changed without being stored and has moved since is found by its names, which takes longer; one stored in no
slot isn't found. Until the synth has said which program it is on, the arrows step from the last one the app saw.

== Knobs and values

Drag a knob up or down, holding #key("Shift") for fine steps; a double click returns a knob that goes both ways
to 0. To type a value, click the number under a knob, type it and press #key("Enter")\; #key("Esc") leaves it as
it was. Each change is sent to the sound being edited on the synth as you make it.

#ui[Undo] and #ui[Redo] above the page (#key("Ctrl", "Z") and #key("Ctrl", "Shift", "Z")) take back and repeat
changes made on the page: knobs, lists, assignments and the arpeggiator pattern, one drag or action at a time.
Selecting another program starts afresh. They don't undo a sound saved to a slot.

The page shows the values read from the synth when it is opened and when a program is selected. The synth doesn't
report every change, such as loading a basic patch or one made in its menus, so the page also reads the sound
every two seconds; #ui[View → Read again] (#key("F5")) reads it at once, with the Global settings.

When another sound is selected, the knobs move to its values. To have them jump instead, turn off
#ui[Move the knobs smoothly to a new sound's values] in #ui[File → Preferences…].

To start a new sound, right-click the name and choose #ui[Initialize]: the synth's Basic Patch, named
*Init Patch*, takes the place of the sound being edited. Nothing is stored until you save it. The first time, the
app asks for a copy of the Basic Patch, as for #link(<init-slots>)[initializing slots].

== Copying parts of a sound <copy-parts>

Right-click the title of a panel, such as #ui[LFO 1], and choose #ui[Copy LFO 1]. Then right-click the title of another
LFO and choose #ui[Paste]. The four oscillators, envelopes, LFOs and delays can be pasted into each other, and other
panels into the same panel elsewhere. Right-click a tab to copy everything on it, such as the whole modulation
matrix or the arpeggiator pattern, or #ui[A] or #ui[B] to copy the whole layer (@layers).

What you copied stays until you copy something else, so it can be pasted on the other layer, or in another sound after
selecting that. Selecting another sound replaces the one being edited, so save that first. Pasting changes the sound being
edited, as turning its knobs would, and #ui[Undo] takes it back in one step.

What the other panel doesn't have, or not in that range, stays as it was: the amplifier envelope has no destination,
for example, and its amount can't be negative. An LFO's or envelope's own destination is copied with it, but not what
it does in the modulation matrix.

#example[getting one part of the saved sound back][
  + Click #ui[Compare] (@compare-sound), right-click the title of the panel and copy it.
  + Click #ui[Compare] again to get your changes back.
  + Right-click the title and paste.
]

== Layers <layers>

A program has two layers, each a complete sound. The symbol between #ui[A] and #ui[B] shows how they share the
keyboard; click it, or right-click either button, to change that:

- #ui[Normal], one sheet: one layer plays at a time, Layer A unless #ui[Edit Layer B] is on on the synth.
- #ui[Split], a sheet cut in two: Layer B plays from the split point upwards, and Layer A below it. #ui[Point] in the
  panel #ui[Split and stack] on the #ui[Unison & arp] tab sets the split point.
- #ui[Stack], one sheet on another: both play together.

When they are split or stacked, both buttons are also outlined and tied to the symbol, and each layer has six of the
twelve voices.

To copy a whole layer, right-click #ui[A] or #ui[B] and choose #ui[Copy Layer A] or #ui[Copy Layer B]. Then right-click
the other button, or either one in another sound, and choose #ui[Paste]. Everything on the tabs but the split is copied.
Layer B gets the name of what is pasted too; Layer A keeps its own, as that is the sound's name, which you choose when
saving.

#example[a sound layered with a variation of itself][
  + Right-click #ui[A] and copy it, then right-click #ui[B] and paste.
  + Click the symbol between them and choose #ui[Stack].
  + Change Layer B, for example its pitch or filter.
  + Save the sound with #ui[Save to slot…].
]

To put a patch from the lists into Layer B of a program in a slot, see @layer-b.

== Saving a sound

Nothing is stored until you save it: selecting a program on the synth undoes the changes. #ui[Save to slot…]
stores the sound being edited in a User slot, under a name you can change. It starts at the slot selected on the
synth, when that is a User slot, and shows what the slot holds before #ui[Save] can be used. As with other
writes, the slot's contents are backed up first, the sound is read back and checked, and #ui[Undo] restores the
slot. #ui[Write] on the synth keeps the sound too.

== Comparing with the saved sound <compare-sound>

#ui[Compare], beside #ui[Undo], lets you hear the sound without the changes made since it was loaded or saved, like
#ui[Compare] on the synth. The knobs show the values you hear. Click it again to get your changes back. Only what
differs is sent, so a note you hold keeps sounding, unless the number of steps in the arpeggiator pattern differs.

The page can't be changed while you compare, apart from the #ui[Global] tab. A knob turned on the synth meanwhile
keeps its new value. Saving, or anything else that stores or replaces sounds, puts your changes back first. While
you compare they are only in the app, so a copy is saved in _Recovered sounds_ before they are taken out.

The button lights up too while #ui[Compare] is on on the synth itself, which the app notices within a few seconds. It
has to be turned off there before the sound can be changed or saved on the page. Knobs turned meanwhile aren't part
of your sound: the synth keeps them for the next time #ui[Compare] is on. With *MIDI Program Change* off, loading the
saved program again looks the same to the app. Click the button then, to go on with the saved sound; a copy of yours
is kept in _Recovered sounds_.

#ui[Compare] can't be used when the app doesn't know how the sound was without its changes: after the synth has
been disconnected with changes not saved, for example. For a sound changed before the app connected, it goes back to how the
sound was then.

== Unsaved changes <unsaved>

While the sound has changes that aren't saved, there is a dot after its name and #ui[Save to slot…] is in the
accent colour.

Before the app replaces a sound that has unsaved changes, with #ui[◀], #ui[▶], #ui[Select on synth], #ui[Initialize], by
auditioning or by picking a patch in the list (@follow), it asks.
#ui[Save to slot…] stores the sound and then carries on, unless it was stored over the patch to be auditioned.
#ui[Continue without saving] lets the changes go, and #ui[Cancel] leaves everything as it is.
Changes made with the synth's knobs while the app is connected count too, and still do after it has connected
again, if the sound is still on the synth.
Changes made before it connected don't: the synth alters some stored sounds as it loads them, so the app can't
tell those from edits.

The app can't ask before a program is selected on the synth itself. Instead it keeps a copy of a sound that is
replaced with unsaved changes, and a window explains what happened.

#shot("recovered.png", [Another program was selected on the synth with changes not saved.], width: 80%)

#ui[Bring it back] selects the slot the sound came from on the synth again and loads the copy into the edit
buffer, so it is as you left it; nothing is stored until you use #ui[Save to slot…]. If the slot isn't known, or
*MIDI Program Change* is off, only the copy is loaded. #ui[Dismiss] closes the window. Should another sound be
replaced with unsaved changes while it is open, it is offered after the first. After
#ui[Continue without saving], where you have already chosen, the app only says so at the bottom of the window.

Whichever way the app replaces the sound, it first reads it from the synth and keeps a copy unless the sound is
stored. That also covers changes made before the app connected, and those the synth doesn't report, such as some made
in its menus. The synth alters some programs as it loads them, so there can be copies of sounds you haven't changed.
If the sound can't be read or the copy can't be saved, the sound isn't replaced.

The last 1000 copies are kept as `.syx` files in _Recovered sounds_ in the backup folder, which can be opened
in the _File_ pane. When a program is selected on the synth itself, a copy needs the app to be running and connected,
and a change made in the last two seconds can be missed if the synth doesn't report it.

== Modulation <modulation>

A knob with a thin track around it can be modulated. There are two ways to assign a source to it:

- drag a source from the bar along the bottom onto the knob; the knobs that can take it light up, and holding
  the source over a tab opens that tab;
- or right-click the knob and pick a source, such as LFO 1 or Velocity.

The app takes a free slot of the mod matrix for it. Then drag the ring around the knob up or down to set the
amount, or hold #key("Ctrl") and drag the knob itself; the amount can also be typed in the right-click menu. The
ring starts at the top: clockwise is more, anticlockwise less than none, and a double click on the ring takes it
back to none. The knob itself is turned as before.

The ring also shows what was assigned on the synth, on the #ui[Mod matrix] tab, or as an LFO's or envelope's own
destination. When several sources modulate a knob, dots below it show the others; right-click to choose which one
the ring sets, or to remove one. _Slots_ in the source bar counts the mod matrix slots in use on the layer shown.
With all 16 in use, no new source can be added. Shared destinations, such as _Osc All Shape Mod_, have no knob of
their own to drop on; choose them in a knob's right-click menu.

*Cables.* Pointing at a source or a knob draws cables between it and what it is connected with, or to the tab
where that is, and rings them. Each source has its own colour, used for its rings and cables, and the number
beside its name says how many things it modulates. Clicking a source keeps its cables and has the rings show and
set that source's amounts; click it again to let go. #ui[Cables], at the end of the bar, also draws all the
others, faintly (#ui[Cable thickness] in #ui[File → Preferences…] makes them all thicker). Thinner cables go
through a shared destination. Cables pass behind an LFO's or envelope's settings above the bar. On the
#ui[Mod matrix] and #ui[Arp pattern] tabs, which have no knobs for them, they go to the tabs.

Double-click a cable that goes to a tab to open that tab, with its cables to the knobs there selected: one cable
to a tab can stand for several modulations.

Click a cable to select it: it stays lit, and the ring of its knob sets it. #key("Ctrl")-click or
#key("Shift")-click selects more, or lets go of one. #key("←") and #key("→") select the next cable to that side,
and with #key("Shift") add it to those selected. #key("Delete") or #key("Backspace") removes the modulations
selected, all that a cable to a tab stands for, and #key("D") disables them or enables them again. #ui[Undo] takes
it back and selects the cables again.

A disabled modulation has its amount at 0 until it is enabled, which gives the amount back. It can also be done
from the knob's right-click menu. A cable without effect is dotted, also one whose amount was 0 already, which
#key("D") leaves as it is. A sound saved to a slot keeps the 0, and the amount to give back is forgotten when
another program is selected or the app is closed.

== Envelopes and LFOs

Clicking an LFO or envelope in the source bar slides its settings open just above the bar, so that they can be
changed without leaving the tab; close them with the × or by clicking the source again. Its panel is outlined in
its colour.

#shot("envelope.png", [The low-pass envelope, opened from the source bar.])

An envelope is drawn there and on the #ui[Envelopes] tab. Drag its points to set it: sideways for the delay,
attack, decay and release, and the point where the decay ends also up and down for the sustain. Hold
#key("Shift") for fine steps. The picture compares the settings; it doesn't show times in seconds.

== Arpeggiator pattern <arp-pattern>

The #ui[Arp pattern] tab shows the notes the synth plays when the arpeggiator's #ui[Lock] is on, one pattern of
up to 32 steps for each layer.

#shot("arp.png", [A 16-step pattern: notes, velocities and rests.])

- Click or drag in the roll to set the steps' notes. #ui[Higher] and #ui[Lower] move the view by an octave.
- Drag across the bars below it to set velocities.
- Click a square in the #ui[Rest] row to make a step a rest, or a note again.
- #ui[+] and #ui[−] add and remove steps at the end; right-click a step in the roll to insert or delete one
  there. A pattern keeps at least one step.

Adding or removing steps sends the whole sound back to the synth, since the number of steps can't be sent on its
own.

== Zen mode

#ui[View → Zen mode] (#key("F11")) shows the Controls page alone on the whole screen, without the menu bar and
the status bar, for undisturbed editing. The keyboard panel stays if it is shown. The P12 display and
#ui[×], which leaves it, are on the row with #ui[Save to slot…]. Errors, and the progress of a write, still
appear at the bottom. #key("F11") or going to the patch lists also leaves it.

== Global settings <globals>

The #ui[Global] tab shows the synth's own settings, such as tuning, MIDI channel and pedal functions. A change
takes effect at once and stays, whichever sound is selected. The greyed settings could stop the app and the synth
from hearing each other, so change those on the synth.

#warning[
  The changes replace the sound currently being edited. Save any unsaved edits on the synth first.
]

= Playing the synth <playing>

== The keyboard panel <keyboard-panel>

#ui[Keyboard] in the menu bar, #ui[View → Keyboard] or #key("Ctrl", "K") shows a keyboard above the status bar,
on both pages, and closes it again. The double arrow on the panel folds the keys down to leave its top row, with
the MIDI keyboard's symbol and #ui[Hold], and the same arrow brings them back.

#shot("keyboard.png", [The keyboard panel below the Controls page.])

- Click a key, or drag across them. The keys start at C0 each time the app is started; #ui[Octave] #ui[−] and
  #ui[+] move them.
- The computer's keys #key("A") to #key("P") also play, laid out as on a piano, with the black keys in the row
  above the white. #key("Z") and #key("X") go down and up an octave, #key("C") and #key("V") change the velocity.
  While the keys are out, these play instead of their other shortcuts, except that #key("D") disables or enables
  the cables selected on the Controls page, if there are any. Which key plays which letter, and where
  each C is, shows while the pointer is over the keys.
- #ui[PW] bends the pitch and springs back when let go. #ui[MW] is the mod wheel, which stays where it is left.
  Both follow the synth's own wheels and a keyboard passed through.
- What is played on the synth's keys lights up here too, as far as the keys shown reach.
- #ui[Hold] keeps notes sounding after their keys are let go, until it is turned off again. It carries on when
  the panel is folded or closed; closed, the button in the menu bar reads #ui[Keyboard (Hold)]. It is the app's
  own: it is separate from the synth's Hold button, and doesn't hold notes played on the synth's keys.

Nothing is stored by playing.

== A MIDI keyboard through the computer

The MIDI plug beside #ui[Keyboard] on the panel chooses a keyboard or controller plugged into the computer, to
pass through to the synth. It is green while one plays through, grey when none is chosen and red when the one
chosen is missing or can't be opened. What it plays goes to the synth on the synth's MIDI channel: notes,
pressure (aftertouch), pitch bend and controllers such as the mod wheel and sustain pedal. It stays on while the
panel is folded or closed, and picks the keyboard up again when it is plugged back in. SysEx, program changes,
bank selection and NRPN from it are not passed on, so it can't change what the synth has stored or selected.

To have the synth follow the tempo of a keyboard or sequencer, turn on #ui[Pass on its clock] in the same list.
Its MIDI clock, Start and Stop then go to the synth too. On the synth's #ui[Global] settings, #ui[Clock mode] has
to be #ui[Slave] or #ui[Slave thru], and #ui[Clock cable] the connection the app uses, such as #ui[USB]. In
those modes the synth's arpeggiator doesn't run without a clock. Leave it off if the synth already gets a clock
from somewhere else, such as a DAW.

== Audition <audition>

Double-click a patch, press #key("Space"), or select one and click #ui[Audition], to load it into the synth's
*edit buffer*. The app then plays middle C (C3) for one second so you hear the patch straight away, and you can
keep playing it from the keyboard. Nothing is stored: selecting a program on the synth loads its stored version
again. The menu bar shows the name of the patch last auditioned, e.g. #ui[▶ Velvet Sweep].

To step through a bank by ear, turn on #ui[Audition each patch as you move with the arrow keys] in
#ui[File → Preferences…]: every #key("↑") or #key("↓") then loads and plays the next patch.

#ui[File → Preferences…] (#key("Ctrl", ",")) also sets the note, its length (0.25–4 s) and the MIDI channel, or turns
the note off. The channel is normally *automatic*: the app asks the synth which channel it receives on, and uses
channel 1 when it is set to All. The note stops early when you audition another patch, or when the app reads
from or writes to the synth.

#warning[
  Auditioning replaces the sound currently being edited on the synth. The app asks first if that sound has changes
  that aren't saved (@unsaved). To keep an auditioned sound, press #ui[Write] on the synth and choose a slot.
]

= The patch lists <patches>

#ui[Patches] (#key("Ctrl", "1")) shows two lists side by side. Opening or adding a file, or starting a new list,
brings them up too.

#shot("patches.png", [The synth's programs on the left, a list of patches on the right.])

- *Prophet 12 pane (left):* the programs on the synth, one bank at a time. Tabs #raw("U1")–#raw("U4") are the
  User banks; #raw("F1")–#raw("F4") (in dimmer italics, a little apart) are the read-only Factory banks. The
  small number on a tab is how many of its 99 slots have been read. Slots not read yet show “—”.
- *File pane (right):* a list of patches, usually an opened `.syx` file. You can also build and edit lists here
  without a synth; see @file-lists.

Drag the gap between the panes to make one wider; double-click it for equal widths.

== Slots

A slot is written as bank and program number, as on the synth's panel: #raw("U1:05") is User bank 1,
program 5; #raw("F3:99") is Factory bank 3, program 99. The User banks #raw("U1")–#raw("U4") can be written;
the Factory banks #raw("F1")–#raw("F4") are read-only on the synth, and the app never writes to them.

Each program has two layers, A and B. The name in the #ui[Name] column is Layer A's, the one the synth shows;
the #ui[Layer B] column shows the second layer's name (@layer-b). A Layer B with the same name as
Layer A is shown faintly, so the programs whose Layer B is another sound stand out.

== Selecting

#table(
  columns: (auto, 1fr),
  stroke: none,
  column-gutter: 1.5em,
  inset: (x: 0pt, y: 3pt),
  [Click], [Select one patch.],
  [#key("Ctrl") + click], [Add or remove a patch.],
  [#key("Shift") + click], [Select a range.],
  [Double-click], [Audition the patch (@audition).],
  [Right-click], [Menu with everything you can do with the selection.],
)

== Sorting

Click a column heading (#ui[★], #ui[Slot], #ui[Name], #ui[Layer B] or #ui[Compare]) to sort the list by it, again
for the other way round, and a third time for the list's own order; ▲ or ▼ shows which. Sorting only changes
how the list is shown: #ui[Save] still saves a file in its own order. Selected patches follow the order
shown when you write them to consecutive slots (by dragging or with #ui[Write to synth…]) or use
#ui[Save selected…]. While a list is sorted, patches can't be dropped
onto it, except onto a Layer B cell, because the slots they would fill aren't in order on screen.

== Searching

Type in the search box above either list, or press #key("Ctrl", "F") to jump to the box of the pane you used last.
#key("Esc") clears it.

- Upper and lower case don't matter. Several words must *all* match, in any order: `bof pad` finds
  “BOF COOL PAD”.
- The slot counts too: `u2 pad` finds pads in bank U2.
- In the Prophet 12 pane the search covers *every bank that has been read*, not just the open tab. Each tab
  shows its number of matches; click a tab to clear the search and open that bank. Use
  #ui[Read all User banks] first to search everything.
- `#pad` finds patches tagged Pad (see the next section). Tags and words can be combined: `#pad warm`.
- The #ui[★] button next to the search box shows only favourites; it works together with the search.
- `is:dup` shows patches that are in the pane more than once (@duplicates). `is:same`, `is:differs` and
  `is:missing` filter by how the synth and the File pane compare (@compare).
- Matching letters are highlighted.

#note[
  Patches hidden by a search are never acted on, even if they were selected before. While searching, patches
  can't be dropped onto the Prophet 12 list, because the slots they would fill might be hidden. Dropping onto a
  Layer B cell still works.
]

== Tags and favourites <tags>

Tags and favourites help you find patches again. They are kept by the app on your computer; nothing is stored
on the synth or changed in your `.syx` files.

- *Favourites:* click the #ui[☆] next to a patch, or select patches and press #key("F"). Press it again to
  remove the mark. The #ui[★] button next to the search box shows only favourites.
- *Tags:* select one or more patches and press #key("T"), or right-click → #ui[Tags…]. Type a tag and press
  #key("Enter"), or click a suggestion; #key("Enter") in the empty field saves. Spaces in a tag become
  hyphens, so `warm pad` is stored as `warm-pad`. With several patches selected, tags that only some of them
  have are shown dashed with a count; #ui[+] gives all of them the tag.
- Tags appear after the name. Click one to show all patches with that tag, or search for it with `#tag`.

Tags and favourites belong to the *sound*, not to the slot or the name. They stay with a patch when it's
swapped, moved, written to another slot, renamed, given a new Layer B, saved to a file or restored from a backup,
and they show up on the
same patch in any `.syx` file. Patches that sound exactly the same share them, so tagging one unedited
“Basic Program” tags them all.

Editing a patch on the synth changes its sound. When the app reads that slot again (#key("R"), or reading the
bank), it sees that the slot changed since it last read it and gives the new version the old one's tags and
favourite mark; the old version keeps them too, for your backups. So does #ui[Save to slot…] when it replaces a
patch with the name the sound had. Reading a slot again works for slots read since the app was
started; a change made while the app was closed gives an untagged patch.

== Following the synth <follow>

While connected, the *Prophet 12* pane follows the program selected on the synth: with #key("Pgm Up") and
#key("Pgm Down"), a bank button or the number keys, the app opens that bank and selects the slot, read or not.
A selected slot that hasn't been read is only outlined.
A small dot at the left of the slot shows which program the synth is on, also when you select other patches in
the list.
While a search is on, the list stays as it is, and the slot is selected if it is among the results.

Selecting a patch in the app doesn't change the program on the synth. To go to it there, right-click it in the
Prophet 12 pane and choose #ui[Select on synth]. The app asks first if the sound being edited has changes that
aren't saved (@unsaved).

To browse on the synth from the app, turn on #ui[Select a patch on the synth when you pick it in the Prophet 12 pane]
in #ui[File → Preferences…], under #ui[Audition]. A click on a patch, or moving to it with #key("↑") and #key("↓"),
then selects it on the synth too; selecting several, dragging and right-clicking don't. Each time, the app first reads
the sound being edited again, and asks if it has changes that aren't saved. As always, it keeps a copy
of a sound that isn't stored (@unsaved).

All of this needs *MIDI Program Change* to be on in the synth's Global settings.

= Backing up

#warning[
  Back up all User banks *before updating the synth's OS*. OS updates have been reported to change or erase
  user programs. Keep a copy of the backup somewhere other than the computer.
]

== Reading programs

- #ui[Read U1] (the name follows the open tab) reads the 99 programs of that bank, in about 3 seconds.
- #ui[Read all User banks] reads all 396 User programs, in about 10 seconds.
- To read a Factory bank, open its tab and click #ui[Read F1] (and so on).

A progress bar shows each program as it arrives. #ui[Cancel] stops reading; programs read so far are kept.

The app doesn't notice changes made on the synth itself: the Prophet 12 sends nothing when you save with
#ui[Write]. After saving an edit on the synth, select the slot and press #key("R"), or right-click →
#ui[Re-read from synth], to read just that slot again. The status line says which slots had changed.

== Backing up everything

#ui[Back up all…] (#key("Ctrl", "B"), also in the #ui[File] menu) asks where to save, reads all four User banks
and saves them to one `.syx` file.

#example[a backup before an OS update][
  + Press #key("Ctrl", "B").
  + Keep the suggested name, e.g. `p12-backup-20261008-210500.syx`, or type your own, and click #ui[Save].
  + Wait about 10 seconds. The status bar says #emph[“Saved all 396 User programs to …”].
  + Copy the file to a USB stick or cloud storage.
]

== Saving a selection

Select patches in either pane, then:

- #ui[Save selected…] saves them into *one* `.syx` file;
- #ui[Save as separate files…] (right-click the selection in the Prophet 12 pane) saves *one file per
  patch* into a folder you choose, named after slot and name, e.g. `U1-05 BOF Cascade 5th.syx`. A
  different file of that name is never overwritten: the new one is saved as `U1-05 BOF Cascade 5th (2).syx`.

The files are ordinary SysEx: other librarians and SysEx tools can read them, and each one remembers which
slot it came from.

== Bank sheets <bank-sheet>

#ui[File → Export bank sheet…] saves a list of patch names, to print or to open in a spreadsheet:

- *Prophet 12 banks*: tick the banks to include. Only banks that have been read completely can be chosen.
- *The list in the File pane*: every patch in the list as it is shown, including changes not saved yet.

As a *PDF* it is A4, one bank per page in two columns: slot, name, Layer B, and a ★ for favourites. As *CSV*
it has one row per patch with slot, name, Layer B, favourite and tags, for LibreOffice Calc, Excel or similar.

#example[a printed sheet of the User banks][
  + #ui[Read all User banks].
  + #ui[File → Export bank sheet…], keep #ui[U1]–#ui[U4] and #ui[PDF, to print], and click #ui[Export…].
  + Choose where to save it, then print the four pages.
]

= Writing patches to the synth

== Opening a file

#ui[Open .syx…] (#key("Ctrl", "O")) loads a `.syx` file into the File pane; #ui[File → Open recent] lists the
last eight files you opened or saved there. Files from this app, from the synth's
own #ui[Dump] functions and from other tools work. SysEx in the file that isn't a Prophet 12 program
(for example the play lists in a #ui[Dump All User Banks] file) is skipped and counted in the status bar.

== Writing

There are two ways to write patches from the File pane:

- *Drag* them onto a slot in the Prophet 12 pane. Several patches fill consecutive slots from where you drop
  them; the slots that will be filled are outlined while you drag.
- Select them and click #ui[Write to synth…], then choose either the patches' *original locations* or
  *consecutive slots starting at* a slot you pick.

Either way, a confirmation lists every slot, the patch going there, and what it replaces. Nothing is written
until you click #ui[Write].

#example[restoring one patch from a backup][
  + #ui[Open .syx…] and choose your backup.
  + Type part of the name in the File pane's search box, e.g. `strings`.
  + Select the patch and click #ui[Write to synth…].
  + Leave #ui[Original locations] selected and check that the #ui[Replaces] column shows what you expect.
  + Click #ui[Write]. The status bar confirms that the patch was written and verified.
]

== Rearranging patches on the synth <rearrange>

Drag a patch in the Prophet 12 pane onto another slot, and the app asks how to rearrange them:

- *Swap*: the two patches trade places. #raw("U1:04") goes to #raw("U4:50") and #raw("U4:50") goes to
  #raw("U1:04"). Several selected patches swap with the same number of consecutive slots from where you drop
  them, pair by pair; the two groups must not overlap.
- *Move and shift*: the patch goes to the slot you drop it on, and the patches in between move up or down one
  place to close the gap, as in a list. Several selected patches are gathered at the drop slot in slot order.
  The four User banks count as one long row of slots, so a patch moved from #raw("U1:99") to #raw("U2:01")
  pushes #raw("U2:01") back into #raw("U1:99"). Nothing is lost: the patches only change places.

The dialog lists what goes where and how long it takes. The app remembers your choice for the next drop. Either
way it reads the slots that change, keeps them as a restore point, writes the patches and checks the result.
#ui[Undo] (#key("Ctrl", "Z")) puts everything back. A long move rewrites many slots: moving a patch from
#raw("U1:01") to #raw("U4:99") rewrites all 396, which takes a couple of minutes.

To drop in another bank, hold the dragged patch over the bank's tab for a moment; the tab opens.

To *copy* instead, hold #key("Ctrl") while dropping: the patch is written to the new slot and stays where it was.
Patches from the Factory banks are always copied, since those banks can't be changed.

#example[moving a pad to the top of a bank][
  + Read bank U1.
  + Drag #raw("U1:37") onto #raw("U1:01"), choose #ui[Move and shift] and click #ui[Move].
  + The pad is now at #raw("U1:01"), and the patches that were at #raw("U1:01")–#raw("U1:36") are one place
    further down, at #raw("U1:02")–#raw("U1:37").
]

== Rename

Select one or more patches and click #ui[Rename…], press #key("F2"), or right-click and choose #ui[Rename…].
Each patch gets an editable name field. A name needs at least one character, and can be up to 20: letters (upper and lower case),
digits, spaces and most punctuation. The synth can't show #raw("* / : < > ? \\ | ~"), so those are refused and the
field turns red.

- In the *Prophet 12* pane, renaming stores the new name on the synth. Each slot is *read again first* and only
  its 20 name characters change, so edits you've made on the synth since reading it are kept. Factory patches
  can't be renamed; copy them to a User slot first.
- In the *File* pane, renaming changes the list in the app only. Save the patches or write them to the synth to
  keep the new names.

== Cleanify names

Names typed on the synth are often in capitals. Select patches, right-click and choose
#ui[Cleanify names…]. The app suggests tidier names and shows them in the same dialog, where you can change
any of them before confirming. Names that wouldn't change aren't listed.

#table(
  columns: (1fr, 1fr, 2fr),
  inset: 6pt,
  stroke: 0.5pt + nord4,
  table.header([*Before*], [*Suggested*], [*Why*]),
  [`BOF COOL PAD`], [`Bof Cool Pad`], [Each word in capitals gets one capital letter.],
  [`DISTPAD`], [`DistPad`], [Run-together sound words are split.],
  [`WARMSTRINGS`], [`WarmStrings`], [Plurals are recognised.],
  [`LFO MADNESS`], [`LFO Madness`], [Known abbreviations (FM, LFO, PWM, EP…) stay in capitals.],
  [`SUBBASS-DIST`], [`SubBass-Dist`], [Punctuation and digits are kept.],
  [`Kepler`], [`Kepler`], [Words with lowercase letters are left alone.],
  [`BOFJUPITER`], [`Bofjupiter`], [Unknown words can't be split; edit the suggestion.],
)

Splitting uses a built-in list of about 100 sound words (pad, lead, bass, string, dist, warm…). Anything else
is just given a capital letter, so check the suggestions before confirming.

== Layer B <layer-b>

Each Prophet 12 program has two layers, A and B. Layer B is heard when #ui[Split A | B] (B plays from the split point
upwards) or #ui[Stack A + B] (both play together) is on; otherwise #ui[Edit Layer B] on the synth plays it. They can
also be turned on, and a layer copied in the sound being edited, on the Controls page (@layers).

*To put any patch into Layer B of a program*, drag it onto the #ui[Layer B] column of that program's row in the
Prophet 12 pane. Only the Layer B cell is outlined while you hover over it. The dragged patch's Layer A sound and
name become the program's Layer B; Layer A stays exactly as it is on the synth.

This is the synth's #ui[Layers → Copy A -> B], but with the sound taken from any patch. Dropping a patch onto
its *own* Layer B does exactly what Copy A -> B does.

#example[a layered pad][
  + Read bank #raw("U1") and open a file with a string patch in the File pane.
  + Drag the string patch onto the #ui[Layer B] cell of your pad, e.g. #raw("U1:20").
  + Confirm. The pad keeps its sound in Layer A and gets the strings in Layer B.
  + On the synth, select #raw("U1:20") and press #ui[Stack A + B] to hear both at once.
]

#note[
  Dropping a patch on the *rest* of a row writes the whole patch to that slot instead. Watch which part of the
  row is outlined before you let go.
]

== Initializing slots <init-slots>

Right-click one or more User slots and choose #ui[Initialize…] to replace them with the synth's Basic Patch,
named *Init Patch*: a clean starting point for a new sound.

The first time, the app needs a copy of the Basic Patch, and the dialog explains how:

+ On the synth, press #ui[Global] and go to *23 Basic Patch*.
+ Press #ui[Write Now] (soft key 1). This loads the Basic Patch into the edit buffer, replacing any unsaved
  edits; nothing is stored.
+ Click #ui[Capture template] in the app.

After that the template is remembered, and #ui[Initialize…] goes straight to the confirmation.
#ui[Recapture template…] in the same dialog reads it again.

= Editing patch lists <file-lists>

The File pane is also an editor for `.syx` files. It works without a synth, and nothing in it touches the synth
until you write patches there.

- #ui[File → New list] (#key("Ctrl", "N")) starts an empty list.
- *Add patches* by dragging them from the Prophet 12 pane into the File pane, or right-click → #ui[Add to the
  File list]. Drop them onto a patch to insert them before it, or below the last patch to add them at the end.
  #ui[File → Add .syx file to the list…] adds a whole file's patches at the end.
- *Reorder* by dragging patches within the File pane. Hold #key("Ctrl") to copy them instead.
- *Remove* the selected patches with #key("Delete"), or right-click → #ui[Remove from list].
- *Renumber…* (right-click) gives the list, or the selected patches, consecutive User slots in list order,
  continuing into the next bank, for example to plan a bank before writing it with #ui[Original locations].
- #ui[Rename…] renames patches in the list.
- #ui[Save] (#key("Ctrl", "S")) saves the list to its file, in the order shown; #ui[File → Save list as…]
  (#key("Ctrl", "Shift", "S")) saves it under a new name. A restore point is never overwritten: saving one asks
  for a new name.

A `*` after the file name means the list has changes that aren't saved. Opening another file, starting a new
list or closing the app then asks first. While a search is active, patches can't be dropped into the list.

== Comparing the synth with a file <compare>

Click #ui[Compare] above the File pane to add a Compare column to both panes. Patches are matched by *sound*,
so a copy that was only renamed still counts as the same. Each patch shows one of:

- *same*: the same sound in the same slot (also when only the name differs, which is shown);
- *differs*: a different sound in that slot, and where the file's sound is, if anywhere;
- *elsewhere*: the sound is there, but in another slot;
- *not on the synth* / *not in the file*: the sound isn't on the other side at all;
- *slot not read*: that slot hasn't been read from the synth yet.

The File pane's toolbar sums it up, e.g. “92 same · 5 differ · 2 not on the synth”. Read all banks first for a
full comparison; until then, missing patches show as “not in the banks read”.

#example[what changed since the last backup?][
  + #ui[Read all User banks].
  + #ui[Open .syx…] and choose the backup.
  + Click #ui[Compare] and search `is:differs` in either pane.
]

== Duplicates <duplicates>

A #raw("×2") (or #raw("×3"), …) after a name means the same sound is in that pane more than once. Its tooltip
says where. Search `is:dup` to list them all.

= Safety and backups <safety>

Every operation that changes the synth (writing, renaming, initializing and Layer B copies) works the same way:

+ The slots about to change are *read from the synth* and saved to a backup file.
+ The sound being edited is read too.
+ The new programs are written, one at a time, with a short pause after each so the synth can store it.
+ Every slot is *read back* and compared with what was sent. A mismatch is reported, with the backup's location.
  Two bytes that the synth always stores as 0 may be 0 there.
+ The sound being edited is *sent back*. The synth loads every program it receives into its edit buffer, so
  without this, unsaved edits would be lost. If the sound had no edits and was a copy of one of the slots just
  written, the synth gets that slot's new program instead. Some stored sounds are altered by the synth as it
  loads them, which the app can't tell from edits; such a sound is sent back as it was. If you select another program on the synth during
  the write, that one is loaded.

If something goes wrong after writing has started, such as a failed check or the synth being unplugged, the
status bar says what, names the backup and offers #ui[Undo]. The Prophet 12 pane shows what the slots hold now;
a slot that couldn't be read is left empty until you read it again.

If you close the app while it is writing, it finishes first and then closes. If something went wrong, it stays
open to say what.

Backups go to `~/Documents/Prophet 12 Backups/` (on Windows: `Documents\Prophet 12 Backups`) and are named after what was done and when, e.g.
`before-rename-20261008-210232.syx`. The app never deletes them unless you ask it to.

The Factory banks are never written: the app refuses before anything is sent.

== Undo and restore points <restore>

Right after a write, swap, move, rename, initialize or Layer B copy, the status bar shows an #ui[Undo] button
(#key("Ctrl", "Z")). It writes the previous contents back from the backup just made, with the same backup and
verification, so the undo can itself be undone.

#ui[File → Restore points…] lists every backup, newest first, e.g. #emph[“10 Oct 2026, 20:32 — Before rename ·
U1:03–U1:07”]. Selecting one shows the slots it holds, the names they had then, and what is in those slots on
the synth now. From there you can:

- #ui[Restore] all its slots to the synth;
- #ui[Open in File pane], to restore only some of the patches by writing them as usual;
- #ui[Show in folder] or #ui[Delete] it (click #ui[Delete] twice).

A restore point marked #emph[Damaged] is a file that can only partly be read, so #ui[Restore] is turned off.
#ui[Open in File pane] still gives you the patches that can be read.

#example[undoing a rename from yesterday][
  + #ui[File → Restore points…] and select the one marked #emph[Before rename] at the right time.
  + Check the #ui[Saved] and #ui[On the synth now] columns.
  + Click #ui[Restore].
]

= Settings

#ui[File → Preferences…] (#key("Ctrl", ",")) has its sections listed on the left: #ui[Audition] (@audition), #ui[Controls],
#ui[Appearance] and #ui[Help]. It opens at the one shown last.

== Zoom, font and theme <appearance>

#table(
  columns: (auto, 1fr),
  stroke: none,
  column-gutter: 1.5em,
  inset: (x: 0pt, y: 3pt),
  [#key("Ctrl", "+") or #key("Ctrl") + wheel up], [Zoom in],
  [#key("Ctrl", "−") or #key("Ctrl") + wheel down], [Zoom out],
  [#key("Ctrl", "0")], [Actual size],
)

The #ui[View] menu has the same commands.

#ui[View → Appearance…] (#key("Ctrl", "Shift", "A")) opens Preferences at #ui[Appearance], which lists
the themes by name, with a preview beside the list of the one chosen, and every font with a sample line.
#key("↑") and #key("↓") or a click in the list change the theme at once; a click on a font uses it.

- *Themes:* System (light or dark, following the desktop; on Omarchy, the desktop's current theme, which
  changes with it), Dracula, Catppuccin Mocha, Catppuccin Latte (light),
  Tokyo Night, Gruvbox Dark, One Dark Pro, Rosé Pine, Kanagawa, Everforest Dark and Solarized Dark. Under
  #ui[More themes] are 30 more (14 of them light), made by others for the kitty terminal; each one's author and
  licence are shown when you pick it. Under #ui[Your themes] are your own (@own-themes).
- *Favourites:* #key("F"), or a click on a theme's ☆, makes it a favourite. Favourites are listed first.
- *Fonts:* Fira Code, JetBrains Mono and Hack (Nerd Font versions, included with the app; an installed copy is
  used when present), or the system font (the app's built-in sans-serif font). On Omarchy, #ui[Omarchy's font] is
  offered too: the desktop's monospace font, which changes when you change it in Omarchy's menu.

Zoom (80–250%), font and theme are remembered.

== Your own themes <own-themes>

A theme is a small text file in the themes folder (`~/.config/app.p12librarian/themes` on Linux,
`%APPDATA%\app.p12librarian\themes` on Windows); #ui[Open themes folder] under #ui[Appearance] in Preferences opens it.
The app reads two kinds:

- *Theme files* (`.toml`). The quickest start is #ui[Save current theme as…]: it writes the theme you see as a
  file with every colour, each with a note on what it colours, and switches to it. Only `text`, `accent` and
  `panel` (or `background`) are needed; colours you leave out are mixed from those. Qommander's theme files use
  the same format and work as they are.
- *kitty terminal themes* (`.conf`), as they are: the background, foreground and terminal colours become the
  panel, text, accent and the rest, the way the themes under #ui[More themes] are made.

```toml
name = "Nord"
dark = true              # optional: worked out from the panel
background = "#2e3440"   # behind the panes and bars
panel      = "#3b4252"   # the patch lists, dialogs, buttons
text       = "#eceff4"
accent     = "#88c0d0"   # selected patches, buttons, focus
highlight  = "#6b6555"   # search matches
```

The other colours are `alt_row` (table headers, tags), `hover`, `border`, `muted`, `on_accent` (text on the
accent), `ok` and `danger`. Colours are written `#rrggbb` or `#rgb`. Save the file and the app shows the change
at once. Colours it mixes are made readable; colours you set are kept as they are, and #ui[Appearance]
notes the ones that are hard to read (text needs a contrast of about 4.5:1). A file with a mistake is listed
with what is wrong, and isn't used; while the theme you chose can't be used, the app shows System.

== Where the app keeps things <files>

#table(
  columns: (auto, 1fr, 1fr),
  inset: 6pt,
  stroke: 0.5pt + nord4,
  table.header([], [*Linux*], [*Windows*]),
  [Backups], [`~/Documents/Prophet 12 Backups/`], [`Documents\Prophet 12 Backups\`],
  [Settings], [`~/.config/app.p12librarian/settings.json`], [`%APPDATA%\app.p12librarian\settings.json`],
  [Tags and favourites], [`~/.config/app.p12librarian/tags.json`], [`%APPDATA%\app.p12librarian\tags.json`],
  [Your themes], [`~/.config/app.p12librarian/themes/`], [`%APPDATA%\app.p12librarian\themes\`],
  [Init template], [`~/.local/share/app.p12librarian/init-template.syx`], [`%APPDATA%\app.p12librarian\init-template.syx`],
)

If the settings or tags file can't be read when the app starts, it is kept as `settings-unreadable.json` or
`tags-unreadable.json` in the same folder, and the app says so and starts without it.

= Keyboard shortcuts

#table(
  columns: (auto, 1fr),
  inset: 6pt,
  stroke: 0.5pt + nord4,
  table.header([*Keys*], [*Action*]),
  [#key("Ctrl", "1") #key("Ctrl", "2")], [The patch lists, or the Controls page],
  [#key("Ctrl", "Shift", "Z")], [Controls page: redo],
  [#key("←") #key("→")], [Controls page: select the next cable; with #key("Shift"), add it],
  [#key("Ctrl", "N")], [New, empty list in the File pane],
  [#key("Ctrl", "O")], [Open a `.syx` file],
  [#key("Ctrl", "S")], [Save the File pane's list],
  [#key("Ctrl", "Shift", "S")], [Save the list under a new name],
  [#key("Ctrl", "B")], [Back up all User banks],
  [#key("Ctrl", "F")], [Search in the pane used last],
  [#key("F2")], [Rename the selected patches],
  [#key("F")], [Mark or unmark the selected patches as favourites],
  [#key("T")], [Tags for the selected patches],
  [#key("R")], [Prophet 12 pane: read the selected slots again],
  [#key("Space")], [Audition the selected patch],
  [#key("↑") #key("↓")], [Move through the list; with #key("Shift"), extend the selection],
  [#key("Home") #key("End")], [First or last patch],
  [#key("Page Up") #key("Page Down")], [Move a screenful],
  [#key("←") #key("→")], [Switch between the Prophet 12 pane and the File pane],
  [#key("Ctrl", "Page Up") #key("Ctrl", "Page Down")], [Previous or next bank],
  [#key("Ctrl", "A")], [Select all patches in the pane],
  [#key("Enter")], [File pane: write the selected patches to the synth (asks first)],
  [#key("Delete")], [Prophet 12 pane: initialize the selected slots (asks first). File pane: remove them from
    the list],
  [#key("↓") in a search box], [Jump to the first result],
  [#key("Ctrl", "Z")], [Undo the last change on the synth],
  [#key("Ctrl") + drag], [Copy patches instead of moving them],
  [#key("Ctrl", ",")], [Preferences (audition, controls, appearance, help)],
  [#key("Ctrl", "Shift", "A")], [Preferences at Appearance (theme and font)],
  [#key("Ctrl", "K")], [Show or hide the keyboard panel],
  [#key("F5")], [Read the sound and the Global settings from the synth again],
  [#key("F11")], [Zen mode on or off],
  [#key("F1")], [Open this guide],
  [#key("Ctrl", "+") #key("Ctrl", "−") #key("Ctrl", "0")], [Zoom in, out, actual size],
  [#key("Esc")], [Close a dialog or menu; clear a search; clear the selection],
  [#key("Ctrl", "Q")], [Quit],
)

= Troubleshooting <troubleshooting>

/ “The ports opened, but no Prophet 12 answered”: Check *MIDI SysEx Enable* and *MIDI SysEx Cable* in the
  synth's Global menu (@settings-on-the-synth), and that the selected ports are the synth's.

/ Timeouts or failed verification: Some MIDI interfaces corrupt long SysEx messages. Owners have reported
  problems with Native Instruments Maschine MIDI ports, Digidesign Mbox and CME U2MIDI interfaces. Connect the
  synth directly by USB.

/ The app doesn't find the synth after plugging it in: Click P12 at the top right, then #ui[Rescan
  MIDI ports].

/ Connecting fails on Windows although the synth is listed: Another program is using the Prophet 12's MIDI
  port; Windows allows only one at a time. Close DAWs, editors and other MIDI software, then click #ui[Connect]
  under P12 at the top right.

/ A patch sounds different after auditioning: Auditioning replaced the edit buffer. Select the program on the
  synth again to reload it.

/ Layer B can't be heard: Turn on #ui[Split A | B] or #ui[Stack A + B] on the synth, or press #ui[Edit Layer B]
  to play Layer B alone.

/ Changes on the Controls page aren't heard: *MIDI Param Receive* must be NRPN in the synth's Global settings.

/ Knobs turned on the synth don't show: *MIDI Param Send* must be NRPN.

/ The app doesn't follow the program selected on the synth, or #ui[◀], #ui[▶] and #ui[Select on synth] can't be used: *MIDI Program Change*
  must be on.

= Command-line tool <cli>

The Linux `.deb` and Arch packages also include `p12`, a command-line version of the main functions, which is useful for
scripts and scheduled backups. Run `p12 --help` for every option. It isn't part of the Windows version yet.

```sh
p12 ports                                    # list MIDI ports
p12 identify                                 # check the synth answers
p12 backup                                   # all User banks to one file
p12 backup -s U1,U2:10-20 -o mine.syx        # a selection
p12 backup -s user --split -o patches/       # one file per program
p12 edit-buffer -o current.syx               # the sound being edited
p12 list mine.syx                            # list a file (no synth needed)
p12 send mine.syx --select U1:05 --audition  # play without storing
p12 send mine.syx --select U1:05 --to U4:99 --verify
p12 params lpf                               # parameters and their values
p12 set osc1.shape=saw lpf.frequency=80      # change the sound being edited
```

`set` changes parameters of the sound being edited on the synth: oscillators, glide, Character, filters,
feedback, voice, envelopes, LFOs, delay, the modulation matrix and unison. `p12 params` lists them; values are
the synth's own numbers, or names where they have them, and modulation sources and destinations are numbers.
Add #raw("--layer b") for Layer B. Nothing is stored: selecting a program on the synth undoes the changes, and
#ui[Write] on the synth keeps them. *MIDI Param Receive* must be set to NRPN in the synth's Global settings; `set` checks this first and sends
nothing otherwise.

`send` backs up the slots it will overwrite, shows what will be replaced and asks before writing. Like the app,
it puts the sound being edited back afterwards; with `--no-backup` it always puts back exactly what was there.

= Technical notes

For the curious, and for anyone building on this work.

- *Messages* (manual, Appendix D): request a program with `F0 01 2A 05 <bank> <program> F7`; the reply and
  writes use `F0 01 2A 02 <bank> <program> <1171 bytes> F7`. The edit buffer uses types `06` (request) and `03`
  (dump). Banks 0–3 are U1–U4 and 4–7 are F1–F4; programs are 0–98.
- *Packing:* each program is 1024 bytes, sent as 1171 MIDI bytes: every 7 bytes travel as 8, with the top bits
  collected in a leading byte.
- *Layout* (found on the tested synth; not in the manual): Layer A is bytes 0–511 and Layer B bytes 512–1023. The
  name is at bytes 402–421 (Layer A) and 914–933 (Layer B), 20 characters padded with spaces. Byte positions are
  *not* the NRPN parameter numbers.
- *Copy A -> B* on the synth copies all 512 bytes of the layer. Bytes 23 and 293 of each layer hold the same value
  in both layers of every program examined, so they are kept when a layer is copied from another program.
- *Global Parameters dump*: the manual describes 50 nibbles, but the synth (OS 1.4.2.3) sends one byte per
  parameter, 26 bytes in all, in NRPN order from 1024. The MIDI channel is the third byte (0 = All, 1–16) and
  MIDI Param Receive the seventh (0 = Off, 1 = CC, 2 = NRPN).
- The *Device Inquiry* reply gives the OS version without its last part: OS 1.4.2.3 replies 1.4.2, which the
  menu bar shows after connecting. The Global screen shows the full version.

= About

#image("../assets/brand/lockup-on-light.svg", width: 5cm)

P12 Studio is made by *Daniel Sandberg* (QutritLogic) and *Claude* (Opus 5.5), an AI model made by Anthropic.
Contact: #link("mailto:qutritlogic@proton.me")[qutritlogic\@proton.me]. Website, with new versions:
#link("https://qutrit.se/p12-studio/")[qutrit.se/p12-studio].

The *Prophet 12* was designed by *Dave Smith Instruments (DSI)*, founded by Dave Smith, and released in 2013. The
company is now called Sequential:
#link("https://sequential.com/product/prophet-12-keyboard/").

This project is not affiliated with Sequential or Dave Smith Instruments. Prophet 12 is a trademark of its owner.

P12 Studio is free and open source under the *MIT License*: you may use, change and share it, including for
professional work. The source code is on GitHub: #link("https://github.com/QutritLogic/P12-Studio"). The full licence, and the licences of the libraries, fonts and themes it includes, are
under #ui[Help → Licences].

// The text comes from DISCLAIMER.md, the same file the app shows.

= Disclaimer <disclaimer>

#{
  set text(size: 9pt)
  for block in read("../DISCLAIMER.md").split("\n\n").map(b => b.trim()) {
    if block == "" or block.starts-with("# ") {
      continue
    } else if block.starts-with("## ") {
      heading(level: 2, outlined: false, numbering: none, block.slice(3))
    } else {
      par(block.replace("\n", " "))
    }
  }
}
