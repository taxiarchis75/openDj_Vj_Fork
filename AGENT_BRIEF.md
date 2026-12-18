\# Agent Execution Guidelines \& Desired Outcome (`AGENT\_BRIEF.md`)



\## 1. Target Hardware Profile \& Constraints

The application will run live on an \*\*HP EliteBook 855 G7\*\*:

\- \*\*CPU/GPU:\*\* AMD Ryzen (4000 series) with integrated \*\*AMD Radeon Graphics\*\* (Vega architecture, shared system memory).

\- \*\*RAM:\*\* \*\*8 GB total\*\* (shared between Windows OS, audio buffers, and GPU VRAM).

\- \*\*OS:\*\* Windows 10/11 (64-bit).



\### Critical Resource Rules for the Agent:

1\. \*\*Strict Memory Budget:\*\* Keep total combined RAM + VRAM usage of `opendj.exe` + `openvj.exe` well under \*\*3.5 GB\*\* to leave headroom for Windows and prevent disk paging/swapping during live sets.

2\. \*\*Hardware-Accelerated Video Decoding (D3D11VA):\*\* Configure `openVJ`'s FFmpeg pipeline to use Windows Direct3D 11 (`d3d11va`) hardware decoding on the AMD Radeon GPU rather than CPU software decoding.

3\. \*\*Output Resolution Cap (1080p @ 60fps max):\*\* Cap internal render targets, Spout textures, and video scaling to \*\*1920x1080 (Full HD)\*\* maximum—even if a 4K video file is loaded—to protect the AMD integrated GPU's shared VRAM.

4\. \*\*Immediate Memory Cleanup:\*\* Release decoded video buffers and GPU textures immediately when a video track is unloaded or replaced on a deck (never cache full video files in RAM).



\---



\## 2. Mission \& Desired Final Outcome

Merge the user experience of \*\*openDJ\*\* and \*\*openVJ\*\* into a single, seamless Windows application where the user interacts with \*\*one program\*\* and \*\*one external output window\*\*.



\### The 3 Live Playback Scenarios (All inside ONE Unified Output Window):

1\. \*\*Audio-Only Track (e.g., `.mp3`, `.flac`, `.wav` without video):\*\*

&#x20;  - `openDJ` plays the audio; `openVJ` automatically renders beat-synced \*\*visualizations\*\* (GLSL shaders/audio-reactive visuals locked to BPM, beat phase, and drops).

2\. \*\*Karaoke Track (Audio + `.lrc` lyrics):\*\*

&#x20;  - `openDJ` plays the audio; the unified output window renders `openVJ` \*\*visualizations\*\* as the background and overlays synchronized \*\*Karaoke lyrics\*\* cleanly on top (with subtle contrast/dimming for readability).

3\. \*\*Video Track (e.g., `.mp4`, `.mkv`, `.mov` with embedded audio):\*\*

&#x20;  - `openDJ` extracts and mixes the embedded audio through its normal deck engine (supporting pitch/tempo, hot cues, scratching, and crossfader).

&#x20;  - Simultaneously, `openVJ` decodes and renders the corresponding \*\*video stream\*\* locked frame-accurately to `openDJ`'s deck position, playback speed, and crossfader (allowing smooth video-to-video or video-to-visualization crossfading).



\### Core UX Requirements:

\- \*\*Single Launch \& Exit:\*\* Launching `opendj.exe` starts `openvj.exe` silently in the background with zero extra windows or manual configuration, and terminates it cleanly on exit.

\- \*\*Zero Audio Compromise:\*\* Video decoding and GPU rendering remain isolated in `openvj.exe` so heavy video transitions never cause audio dropouts in `opendj.exe`.



\---



\## 3. How the Agent Should Operate (Principles \& Strategy)



\### Architectural Approach: Sidecar Pattern (Do Not Merge Core Engines)

\- \*\*Keep processes separate:\*\* Keep `opendj.exe` as the Host/Audio Engine and `openvj.exe` as a headless background Video \& Visualization Engine.

\- \*\*Extend Built-in OSC + Link:\*\* Reuse and extend the local OSC (`127.0.0.1:9000`) and Ableton Link channels already present in both codebases.



\### Decision-Making Rules for the Agent

1\. \*\*Explore First, Modify Second:\*\* Inspect both repositories (`opendj` and `openvj`) to see how `opendj` creates its Karaoke output window, handles deck loading/OSC events, and how `openvj` processes OSC, shaders, and video playback.

2\. \*\*Choose the Cleanest Zero-Copy Rendering Bridge:\*\*

&#x20;  - \*Preferred:\* Share GPU frames from `openVJ` into `openDJ`'s Karaoke window canvas via \*\*Spout\*\* (DirectX GPU texture sharing). Both processes run on the same AMD Radeon GPU, giving near-zero CPU/RAM overhead and allowing `openDJ` to layer `.lrc` Karaoke text directly on top of either videos or visualizations.

&#x20;  - \*Fallback:\* Embed `openVJ`'s borderless output window inside `openDJ`'s Karaoke window container via Win32 `SetParent`, ensuring Karaoke lyrics remain visible above it.

3\. \*\*Deck State \& Media Type Routing via OSC:\*\*

&#x20;  - Broadcast deck state (`/opendj/deck/{1|2}/load` with file path, `play`, `position`, `rate`, and `/opendj/mixer/crossfader`) to `127.0.0.1:9000`.

&#x20;  - In `openVJ`, inspect the loaded file path per deck: if it contains a video stream, load and sync that video to the deck's position/rate; if it is audio-only, switch that deck's visual layer to active audio-reactive visualizations.

4\. \*\*Release Optimization:\*\* Compile both binaries with `--release` (and LTO) for minimal memory and CPU footprint.

5\. \*\*Incremental Verification:\*\*

&#x20;  - \*Milestone 1:\* Both projects compile cleanly on Windows with FFmpeg D3D11VA support.

&#x20;  - \*Milestone 2:\* `openDJ` spawns `openvj.exe` silently on startup and terminates it cleanly on exit.

&#x20;  - \*Milestone 3:\* Deck actions (load video/audio, play/pause, pitch, scratch, crossfader) control `openVJ` playback \& visualization mode via OSC.

&#x20;  - \*Milestone 4:\* Videos, visualizations, and Karaoke `.lrc` lyrics coexist seamlessly inside the single external output window within the 8GB RAM constraint.



\---



\## 4. Definition of Done (Acceptance Criteria)

The task is complete only when all of the following conditions are met in a single bundled folder (`dist/`):

\- \[ ] Double-clicking `opendj.exe` starts both audio and video/visualization engines with zero configuration dialogs.

\- \[ ] Playing an audio-only track displays beat-synced visualizations in the external output window.

\- \[ ] Playing a track with `.lrc` lyrics overlays synchronized Karaoke text over the visualizations/video in that same window.

\- \[ ] Loading `.mp4` video tracks on Deck A \& B and using pitch, cues, or the crossfader produces frame-accurate, beat-synced video mixing on the external output window.

\- \[ ] Combined RAM/VRAM usage stays well within the 8 GB laptop limit (\~3.5 GB max) with zero audio glitches during live mixing.

\- \[ ] Closing `opendj.exe` cleanly terminates `openvj.exe` with no orphan background processes.



