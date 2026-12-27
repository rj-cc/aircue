# Aircue phase status

Product name: Aircue
Executable: Aircue.exe
Project folder: /workspace/ceremony
UI: dark blue TV studio rundown

## Phase 1
Desktop shell with Playlists, Playlist items, Preview, and Controls. Dark blue studio theme and Aircue branding.

## Phase 2
Local video playback through libmpv software rendering (play, pause, stop, seek, volume, end detection, preview frames).

## Phase 3
SQLite playlists: create, rename, duplicate, delete, add media references, drag-and-drop media into playlists, reorder, remove, missing-file warnings, per-item settings, reopen.

## Phase 4
PDF page rendering with hayro. PPTX support was later removed; see docs/pptx-compatibility.md.

## Phase 5
Mixed-media rundown engine: automatic duration, manual hold, video end detection, next/previous, loop, On Air with ON AIR / NEXT studio badges and left-column rundown numbers.

## Phase 6
Live transitions (Cut, Fade to black, Crossfade) wired into both Editor Preview and Program Output. Dual-deck overlapping libmpv video playback with synchronized audio gain curves (preventing unintended overlapping audio) and background preloading for next images and slide decks to avoid black flashes. Verified with unit/integration tests and live mid-transition screenshot (screenshots/phase6_crossfade.png).

## Phase 7
Independent Logo (PNG/JPG/BMP/GIF/WebP, position, size, opacity, margin, per-item enable) and Ticker/Crawler (editable text, position, direction, speed, font family & size, background color & opacity, text color, per-item enable, SQLite-persisted reusable ticker presets) overlays wired into Preview and Program Output. Dedicated Overlays window replaces the stray top-bar text field. Verified with tests and screenshot (screenshots/phase7_overlays.png).

## Phase 8
Separate Aircue Program output window rendering live stage + transitions + overlays (no longer black). OS monitor enumeration & selection (Win32 EnumDisplayMonitors on Windows, xrandr on Linux), fullscreen toggle (F11), Standby black screen (B), keyboard shortcuts (Space, Left/Right, F5, B, L, F11, Esc), playlist looping, drag-and-drop hover prompt, and polished Controls spacing & vector icons. Verified on single-display Linux Xvfb (screenshots/phase8_editor_clean.png, phase8_program_live.png, phase8_standby.png); a second physical monitor was not available on the build computer.

## Phase 9
Portable Windows folder rebuilt at /workspace/ceremony/dist/Aircue-portable/ and zipped to /workspace/ceremony/dist/Aircue-portable.zip with Aircue.exe, libmpv-2.dll, portable.txt, data/, and README.txt. LibreOffice is not bundled. Cross-compiled on Linux (x86_64-pc-windows-gnu); not launched on Windows.

## Revision
PPTX removed in favour of PDF. PDF pages can be stepped while off air. Program output stays black or shows the standby image while off air, and shows live output only while on air. Stop and Standby show black or a chosen standby image. Playlist rows reorder by drag. Portable Windows folder remains the distribution.
