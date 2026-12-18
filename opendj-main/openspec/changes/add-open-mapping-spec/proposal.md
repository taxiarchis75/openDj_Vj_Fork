# Proposal

Planned for: **v1.0 · Ready for any DJ switching over** (issue #1393, a user request, 2026-12-05)

## Why

Every DJ app keeps controller mappings in its own format, and none of them is an open standard. Mixxx's `.midi.xml` binds MIDI bytes to named controls and leaves SHIFT, pad modes and layers to hand-written JavaScript, so mappings for similar controllers differ and are hard for DJs to change. Traktor has the richest modifiers (M1 to M8, values 0 to 7, usable on inputs and lights) in a closed binary file. VirtualDJ splits what the hardware has (a definition file) from what it does (a mapper), but its definitions are encrypted. rekordbox, Serato and djay Pro are simple tables with SHIFT only.

openDJ's `.opendj-mapping` version 1 already reads Mixxx mappings with nothing lost, adds Traktor-style layers, long, tap and double presses, pickup and script lights, and imports VirtualDJ, Traktor, rekordbox and djay Pro files. It is documented for openDJ only, it names controls by MIDI bytes, and its modifiers are untyped variables.

Publishing it as an open, versioned spec, with a schema, a reference reader and conversion tools, lets other apps, mapping authors and AI tools read and write the same files, and gives DJs one place to share mappings.

## What Changes

- **openDJ Controller Mapping spec, version 2**, published on opendj.app with a JSON Schema at a stable URL and a permissive licence on the spec and schema (the app stays GPL).
- **Three kinds of file:**
  - a **device file** per controller model: every control by name (`deck1.play`, `deck1.pad3`, `deck1.jog.touch`, `mixer.ch1.eq.high`), its kind, its MIDI or HID address, its lights and colour palette, and the drawing the editor shows;
  - a **mapping file**: rows keyed by control name, with today's actions (a control, an openDJscript line or a JavaScript function), press types, takeover, range and steps;
  - a **user override**: the DJ's changes on top of a mapping, kept by control name so a shipped mapping can be updated without losing them.
- **Typed modifiers**: hold, toggle, latch (double-tap locks), cycle (named states such as pad modes), radio group, timed and chord, declared once and set by any control.
- **Conditions** on modifiers and on app state (`deck1.playing`, `deck1.loop`, `layout`, `browse.target`), shared by rows and lights, so a pad mode's lights follow the mode. Layers can inherit from another layer.
- **Reference crate** `opendj-mapping`: reads version 1, version 2 and Mixxx files, writes version 2 and Mixxx, validates against the schema. openDJ itself loads mappings through it.
- **Conversion tools** in the `opendj` command line: `opendj mapping convert`, `validate` and `test` (plays recorded MIDI through a mapping and lists the controls that moved). Imports reuse the VirtualDJ, Traktor, rekordbox and djay Pro readers.
- **Device files for the bundled controllers**, generated from the existing layout drawings (114 files) and checked by hand.
- Version 1 files and Mixxx files keep working unchanged.

## Out of scope

- Changing Mixxx's own format, or asking other apps to drop theirs.
- Writing VirtualDJ, Traktor, rekordbox, Serato or djay Pro files (imports only, as today).
- HID protocols that need a vendor's secret (Pioneer CDJ HID mode).
- A website gallery for sharing mappings (follows later, on top of the spec).
- Screens on controllers (jog screens, S4 MK3 displays): the spec reserves a place for them only.
