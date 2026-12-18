# Proposal

Planned for: **v0.9.8 · More test releases before 1.0** (a user request after checking the slicer, 2026-12-03)

## Why

The SLICER page always loops 8 beats and a held pad always repeats its whole beat. Other DJ apps' slicers let the DJ pick the section's length, repeat a shorter part of a slice while a pad is held, and let the section move on with the track instead of looping it.

## What Changes

- **Repeat length** (`[ChannelN],slicer_repeat`, 1/8 to 1 beat, 1/2 by default): a held pad repeats this much from its slice's start, in time, cut to the slice when the slice is shorter.
- **Range** (`slicer_beats`, 4 or 8, 8 by default): the section is 4 or 8 beats, an eighth of it on each pad.
- **Loop / Ongoing** (`slicer_loop`, on by default): on, the section loops as today; off (Ongoing), the section is not looped and the next one takes the pads once the track plays past it. Letting go of a pad goes back to where the track would be, in the next section if it got there.
- The settings sit in the pad side column under the Quantize corner: the top cell shows the repeat length and opens a menu with a repeat length slider and the 4 | 8 beats range, the bottom cell turns Loop on and off. With gapped pads they are pills under the pads.
- No quantize setting of its own: slices already start on the grid and held pads keep time.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `performance-pads`: slicer repeat length, range and Loop / Ongoing.

## Out of Scope

- Keeping the settings between launches (pad tab pages are not kept either).
- Controller buttons for the settings; mappings can set the three controls.

## Impact

Engine slicer, the deck's pad side column and pad settings row, the controller catalog, website/docs/supported-controls.txt and the Pads guide page.
