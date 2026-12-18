## MODIFIED Requirements

### Requirement: Slicer
A SLICER page SHALL take the 4 or 8 beats (`[ChannelN],slicer_beats`, 8 by default) from the beat playing when it opens (`slicer_enabled`) as its section, an eighth of the section on each pad, with the pad of the slice playing lit (`slicer_N_status`). With `slicer_loop` on (the default) the section SHALL loop; with it off (Ongoing) the section SHALL not loop and SHALL move on to the next section of the same length when the track plays past it. Holding a pad (`slicer_N_activate`) SHALL repeat the start of its slice, `slicer_repeat` beats long (1/8 to 1, 1/2 by default, at most the slice), entering it at the same place in that length as the track was; letting go SHALL return to where the track would have been. Leaving the page SHALL end the slicer and the track SHALL play on. A slicer pad SHALL start the slicer when it is off. Changing the range or Loop while the slicer is on SHALL apply to the section at once.

#### Scenario: Slice
- **WHEN** pad 5 is held on an 8-beat slicer with a 1-beat repeat
- **THEN** the fifth beat of the section plays, in time, until it is let go

#### Scenario: Shorter repeat
- **WHEN** pad 3 is held with a 1/2-beat repeat
- **THEN** the first half of the third slice repeats until it is let go

#### Scenario: Four beats
- **WHEN** the range is 4 beats
- **THEN** each pad plays half a beat of a 4-beat section

#### Scenario: Ongoing
- **WHEN** Loop is off and the track plays past the section
- **THEN** the next section is on the pads and the track keeps playing

#### Scenario: Back in the section
- **WHEN** a slicer pad is let go
- **THEN** playback continues where the track would be had the pad not been pressed

## ADDED Requirements

### Requirement: Slicer settings on the deck
The pad side column SHALL show the slicer's repeat length in the cell beside the top row of pads, opening a menu with a Repeat length slider and Range (4 or 8 beats), and a Loop switch (Loop or Ongoing) beside the bottom row. With gapped pads the same settings SHALL show under the pads.

#### Scenario: Pick a range
- **WHEN** 4 beats is picked in the slicer menu
- **THEN** `slicer_beats` is 4 and the pads cover 4 beats
