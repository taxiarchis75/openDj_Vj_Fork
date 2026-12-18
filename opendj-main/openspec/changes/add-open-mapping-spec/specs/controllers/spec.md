## ADDED Requirements

### Requirement: Open controller mapping spec
openDJ SHALL publish its controller mapping format as a versioned public spec with JSON Schemas at stable URLs on opendj.app, under a licence that lets any app implement it. Version 2 SHALL define device files (named controls with kind, MIDI or HID address, lights, colour palettes and a drawing), mapping files keyed by control name, and user overrides that hold a DJ's changes by control name. Every file SHALL state its format and major version; a reader SHALL refuse a major version it doesn't know and SHALL keep fields it doesn't know when it writes a file back.

#### Scenario: Older files keep working
- **WHEN** a Mixxx `.midi.xml` mapping or a version 1 `.opendj-mapping` is loaded
- **THEN** it works as before, and converting it to version 2 and loading the result gives the same behaviour

#### Scenario: A shipped mapping updates under a DJ's changes
- **WHEN** a DJ has changed what `deck1.pad1` does and a new openDJ ships an updated mapping for the same controller
- **THEN** the DJ's change to `deck1.pad1` stays and the other updated rows take effect

### Requirement: Typed modifiers and conditions
Mappings SHALL declare modifiers with a type: hold, toggle, latch, cycle (named states), radio group, timed or chord, each set by named controls. Rows and lights SHALL be able to carry a condition on modifiers and on a documented list of app-state words (such as a deck playing, a loop being on, the current layout, the browse target). When several rows of one control match, the row with the most matching terms SHALL act.

#### Scenario: Pad mode with lights
- **WHEN** a mapping has a cycle modifier `padmode` and the DJ steps it from hot cue to loop
- **THEN** the pads act as loop pads and their lights show the loop pads' state, with no script code

#### Scenario: Latched shift
- **WHEN** a latch modifier is set on SHIFT and the DJ double-taps SHIFT
- **THEN** SHIFT stays on until it is pressed again

### Requirement: Mapping conversion tools
The `opendj` command line SHALL convert mappings (`opendj mapping convert`) from VirtualDJ, Traktor, rekordbox, djay Pro, Mixxx and version 1 files to version 2 or Mixxx, and report what didn't convert. It SHALL validate a file against the schema (`opendj mapping validate`) and play recorded MIDI through a mapping and list the controls that moved (`opendj mapping test`).

#### Scenario: Converting a Traktor file
- **WHEN** a DJ runs `opendj mapping convert my.tsi`
- **THEN** a version 2 mapping is written with Traktor's modifier conditions as modifiers and conditions, and the report lists any commands that have no openDJ action
