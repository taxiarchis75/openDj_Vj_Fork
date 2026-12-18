## ADDED Requirements

### Requirement: Smart Cues
When Smart Cues are on, a loaded track SHALL get hot cues placed from its phrases on bar lines of its grid, in fixed slots of the chosen bank, without deleting, moving or renaming the DJ's own or imported cues. The set SHALL NOT be stored until the DJ keeps it.

#### Scenario: Phrases set on load
- **WHEN** Smart Cues are on with Bank B and a track with Intro, Build, Drop, Breakdown, Drop and Outro phrases is loaded
- **THEN** pads 9, 10, 12, 13, 14, 15 and 16 hold Start, Intro end, Build, Drop, Break, Drop 2 and Outro on the bar lines where those phrases start, and pad 11 (All in) stays empty

#### Scenario: Own cues kept
- **WHEN** Smart Cues use Bank A and the track has an own cue on pad 5
- **THEN** pad 5 keeps the own cue and the Smart Drop is not shown

#### Scenario: Not stored until kept
- **WHEN** a track with a Smart set is unloaded without the DJ editing a Smart cue or choosing Bank › Save
- **THEN** no Smart cue is saved to the library or exported

#### Scenario: Editing keeps the set
- **WHEN** the DJ moves the Smart Drop cue by one bar
- **THEN** the whole Smart set is saved as the DJ's own cues

### Requirement: Hot cue Bank menu
The hot cue pads SHALL have a Bank menu with Save (keep the Smart set), Fill (Smart cues only on empty pads), Sort (cues in track order with no gaps) and Clear.

#### Scenario: Fill
- **WHEN** a track has own cues on pads 1 and 2 and the DJ chooses Bank › Fill
- **THEN** pads 1 and 2 are unchanged and the Smart cues fill the empty pads in slot order

### Requirement: Smart Cue rules
Smart Cues SHALL follow either the Automatic Phrases set or a Custom preset of rules, each rule naming a phrase kind, which one of that kind, an offset in bars, an optional loop length, a colour and an optional fallback rule.

#### Scenario: Fallback
- **WHEN** a rule "1st Outro" has the fallback "16 bars before the end" and the track has no Outro phrase
- **THEN** that pad's cue sits 16 bars before the music ends
