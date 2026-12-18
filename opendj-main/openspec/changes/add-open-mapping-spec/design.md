# Design

## Decisions (confirmed 2026-12-05)

| Question | Default in this plan | Why |
| --- | --- | --- |
| Name | "openDJ Controller Mapping" spec, file extensions `.opendj-mapping` (mappings, overrides) and `.opendj-device` (device files) | Keeps the existing extension; the version number tells v1 from v2 |
| Licence of spec text and schema | CC0-1.0 | Any app, open or closed, can implement it without asking |
| Licence of `opendj-mapping` crate | MIT OR Apache-2.0 | It holds only format code written for openDJ (no Mixxx-derived code), so other Rust apps can use it; Mixxx-derived runtime code stays in `opendj-controllers` (GPL) |
| Where the spec lives | `website/docs/src/content/docs/spec/controller-mappings/` in this repo, served at `opendj.app/spec/controller-mappings/`; schemas at `opendj.app/schema/controller-mapping/2.json` | One repo while it changes often; a separate repo can come later |
| Version rules | Major version in every file; readers refuse unknown majors and keep unknown fields when writing back (as v1 does) | Newer files survive older apps |

## File kinds

```
device file (.opendj-device)        what the controller has
   └─ mapping file (.opendj-mapping)  what each named control does
         └─ user override               the DJ's changes, by control name
```

A mapping names one device file. A Mixxx mapping or a version 1 file has no device file; the reader builds one from its MIDI messages (control names `midi.90.0B`), so every older file is still a valid version 2 mapping.

## Device files

```json
{
  "format": "opendj-device", "version": 2,
  "name": "Pioneer DDJ-FLX4", "vendor": "Pioneer DJ", "category": "decks",
  "match": { "midi_ports": ["DDJ-FLX4"], "usb": ["2b73:0042"] },
  "controls": {
    "deck1.play": { "kind": "button", "midi": "90 0B", "light": { "midi": "90 0B" } },
    "deck1.jog": { "kind": "jog", "midi": "B0 21", "encoding": "rel64" },
    "deck1.jog.touch": { "kind": "button", "midi": "90 36" }
  },
  "palettes": { "pads": { "red": 15, "green": 60 } },
  "drawing": { "width": 600, "height": 340, "parts": { "deck1.play": [40, 280, 30, 30] } }
}
```

Control names follow a small vocabulary (`deckN`, `mixer`, `chN`, `fx`, `browse`, `pad1`…`pad16`, `shift`) so a mapping written for one Decks controller mostly fits another. Vendors' labels stay in `label`.

## Modifiers and conditions

```json
"modifiers": {
  "shift":   { "type": "hold",   "control": "shift" },
  "padmode": { "type": "cycle",  "states": ["hotcue", "loop", "roll", "sampler"], "next": "deck1.padmode" },
  "lock":    { "type": "latch",  "control": "shift" },
  "deckL":   { "type": "radio",  "states": [1, 3], "controls": ["deck1.select1", "deck1.select3"] }
},
"rows": [
  { "control": "deck1.pad1", "when": "press", "if": "padmode == hotcue & !shift", "do": "deck {deckL} hotcue 1" },
  { "control": "deck1.pad1", "light": "deck {deckL} hotcue 1 ? color cue : off", "if": "padmode == hotcue" }
]
```

`if` combines modifiers and app-state words with `&`, `|`, `!` and `==`. The row matching the most terms wins, as layers do in version 1. Lights use the same `if`.

## Reference crate and tools

- `crates/mapping` (`opendj-mapping`): types, readers (v1, v2, Mixxx XML), writers (v2, Mixxx), schema validation, the override merge. No engine, UI or MIDI I/O dependencies.
- `opendj-controllers` keeps the runtime (MIDI/HID I/O, JavaScript host, takeover) and the imports from other apps, and loads files through `opendj-mapping`.
- `opendj mapping convert <in> [--to v2|mixxx] [--device file]`, `opendj mapping validate <file>`, `opendj mapping test <mapping> <recording.midi|.jsonl>`.

## Risks

- A control-name vocabulary that is too loose makes mappings not move between controllers; too strict and vendors' odd controls don't fit. Start with the bundled Decks controllers and widen on use.
- App-state words tie the spec to openDJ's controls; keep them to a short, documented list and let other apps say which they support.
