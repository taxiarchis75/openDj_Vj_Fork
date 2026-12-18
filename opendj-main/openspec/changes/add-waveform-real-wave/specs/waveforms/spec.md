## ADDED Requirements

### Requirement: Mono style
The Wave panel's Style choice SHALL include Mono: one tint shaded from dim for low sounds to near white for high sounds, on the large waveforms and the overviews. Mono's Color row SHALL offer Accent (the default, following the app's accent colour), White and Custom.

#### Scenario: Following the accent
- **WHEN** Mono with Accent is shown and the DJ changes the accent colour in Settings
- **THEN** the waveforms redraw in the new accent's shades

#### Scenario: Tone shading
- **WHEN** a sine sweep from 40 Hz to 8 kHz is shown in Mono
- **THEN** it runs from the tint's dim shade at the start to near white at the end

### Requirement: Overview outline
The overviews (RGB, Stems, Mono and 3-Band) SHALL draw each column as tall as its peak, with the highs' share of that peak held to about 12%, so bass, mids and kicks set the height and hiss and hats stay low. 3-Band SHALL split that same outline between low, mid and high by each band's peak on a square-root scale. Every shape SHALL be lightest on its centre line and about 38% darker at its edges, on a smooth curve, on overviews and large waveforms alike; in RGB the bass SHALL also lighten towards white on the centre line, a glare by its share of the slice.

#### Scenario: Bass against hiss
- **WHEN** one stretch of a track is bass and another is hiss at the same peak level
- **THEN** the overview draws the bass well over twice as tall as the hiss

#### Scenario: Kicks keep their spikes
- **WHEN** a stretch is short kicks with silence between them
- **THEN** the overview keeps each kick's full peak instead of averaging it away

### Requirement: Closer look zoomed in
The large scrolling waveforms SHALL leave headroom, their tallest peak filling about 72% of the room, in every style and at every zoom. In RGB the large waveforms SHALL fade a sound's colour towards grey as it dies away and flash white where a hit sounds across all bands, and a tone near 250 Hz SHALL read orange. Zoomed right in, the real wave SHALL draw a line about 3 px thick where the cycles crowd together and a thin one at the closest zoom, the same width and shade along the trace. The zoom SHALL run from about 75 s across to about 0.3 s.

#### Scenario: A kick's tail
- **WHEN** a kick with a long decaying tail is shown in RGB on a large waveform
- **THEN** its attack is white, its body red, and its tail fades to grey

#### Scenario: Loud passage
- **WHEN** the loudest part of a track is shown on a large waveform
- **THEN** its peaks stop short of the edges, leaving dark space above and below

#### Scenario: Zoom range
- **WHEN** the DJ zooms all the way out and then all the way in
- **THEN** about 75 s fit across at the widest and about 0.3 s at the closest
