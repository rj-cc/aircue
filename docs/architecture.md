# Architecture

Product: a local presentation and video playlist application for Windows.
Suggested name: **Aircue**. The portable executable name already written in the distribution notes is `Aircue.exe`. The name is a suggestion only; the project folder is `/workspace/ceremony` and the binary is `Aircue` so a later rename does not move the files.

This document is the Phase 1 design. Later engines are described so the shell does not paint the project into a corner. They are not implemented in Phase 1.

## 1. Project folder structure

```
ceremony/
  Cargo.toml
  Cargo.lock
  README.md
  .cargo/config.toml          # MinGW linker for the Windows GNU target
  docs/
    architecture.md           # this file
    phase1.md                 # Phase 1 scope, tests, results
  src/
    lib.rs                    # crate root; re-exports the shell
    main.rs                   # native entry point
    app.rs                    # eframe application and window setup
    ui/
      mod.rs                  # shell layout: the four labeled regions
      theme.rs                # colors and spacing for the shell
  tests/
    shell.rs                  # Phase 1 layout and honesty checks
  screenshots/                # captures of the running shell
  dist/                       # Windows executable output, rebuildable
```

Planned later, not created now:

```
  src/playlist/               # Phase 3 and 5: playlist model and engine
  src/playback/               # Phase 2: local video playback
  src/slides/                 # Phase 4: PPTX and PDF rendering
  src/compositor/             # Phase 6: transitions
  src/overlay/                # Phase 7: logo and ticker
  src/output/                 # Phase 8: presentation window and monitors
  src/store/                  # Phase 3: SQLite
  assets/                     # icons, bundled runtime notes
  packaging/                  # Phase 9: portable folder layout
```

## 2. Main application modules

| Module | Responsibility | Phase |
| --- | --- | --- |
| `app` / `ui` | Editor window, panels, labels, later the real controls | 1 |
| `playback` | Local video and audio through a playback engine. Owns play, pause, stop, seek, volume, end-of-file | 2 |
| `playlist` | Playlist and item model. References original files. Does not copy media | 3 |
| `store` | SQLite persistence for playlists, items, settings, overlays, preferences | 3 |
| `slides` | PPTX and PDF to slide images, slide order, dimensions, timing metadata | 4 |
| `engine` | Mixed-media sequence, manual vs automatic advance, per-item duration | 5 |
| `compositor` | Cut, fade, crossfade between frames from any source | 6 |
| `overlay` | Logo and ticker as independent layers | 7 |
| `output` | Separate full-screen presentation window, monitor choice, shortcuts | 8 |

The UI talks to these modules through commands and state snapshots. It does not open media files, decode video, or render slides itself.

## 3. Separation of responsibilities

```
+------------------+        commands         +------------------+
| Editor UI        | ----------------------> | Playlist engine  |
| (egui/eframe)    | <---------------------- | (sequence,       |
|                  |        state            |  timing, loop)   |
+------------------+                         +--------+---------+
                                                      |
                         +----------------------------+------------------+
                         |                            |                  |
                         v                            v                  v
                 +---------------+            +---------------+   +-------------+
                 | Video playback|            | Slide renderer|   | Image / PDF |
                 | (libmpv later)|            | (PPTX later)  |   | decode      |
                 +-------+-------+            +-------+-------+   +------+------+
                         |  frames                    | frames           |
                         +-------------+--------------+------------------+
                                       v
                              +------------------+
                              | Compositor       |
                              | transitions +    |
                              | overlay layers   |
                              +--------+---------+
                                       v
                              +------------------+
                              | Presentation     |
                              | output window    |
                              +------------------+

Playlist data <----> SQLite store
Media files stay where the user put them. The database stores paths and settings.
```

Rules:

- The playlist engine decides *what* is current and *when* to advance. It does not draw.
- Video playback produces frames and an end-of-media signal. It does not own the playlist.
- The slide renderer produces still frames (and, only if later proven, animation frames). It does not own timing policy.
- The compositor owns transitions and overlays. Sources hand it frames; it does not load files.
- The presentation window displays the compositor output. The editor stays on the operator display.
- Persistence stores references and settings. A missing file marks the item; it does not delete the row.

Phase 1 implements only the editor shell and the window. The other boxes are design boundaries, not code.

## 4. Technical risks

### PPTX compatibility

A PPTX file is a zip of Office Open XML. Reading the XML gives slide order, sizes, and object positions. It does not reproduce PowerPoint's layout engine: font metrics, theme colors, placeholder inheritance, SmartArt, charts, gradients, tables, and effects.

Candidates to evaluate in Phase 4, not chosen yet:

1. **LibreOffice Impress, headless.** `soffice --headless --convert-to pdf` then rasterize pages. Available on this Linux box (`/usr/bin/soffice`). Good static fidelity for many decks, offline, redistributable, but not identical to PowerPoint. Animations, transitions, and embedded media are lost or flattened in a PDF export. Bundling LibreOffice makes the portable folder large. A target PC would need LibreOffice beside the app, or a bundled copy.
2. **Microsoft PowerPoint automation (COM).** Highest fidelity, including animations if exported as video, but requires PowerPoint installed. That conflicts with a portable app that must run without extra software. Not a default.
3. **Rust PPTX parsers.** Useful for metadata, slide count, and maybe extracting embedded media. They are not renderers. Do not treat a parser as visual compatibility.
4. **Commercial SDKs** (for example Aspose). Often better rendering, but licensing and redistribution need a decision from Rj. Not assumed.
5. **PDF fallback.** If a deck is exported to PDF, static slides can be shown. Animations, transitions, and interactive behavior are lost. This must be stated in a compatibility report.

Phase 4 must build a test PPTX with text and several font sizes, images, shapes, tables, gradients, different slide dimensions, transitions, animated objects, and embedded media, then compare renders with Microsoft PowerPoint. No claim of full PowerPoint compatibility until that comparison exists.

### Smooth transitions

Crossfading video with a slide means both sources must be frames the compositor can blend.

- If libmpv draws into its own child window, the compositor cannot blend that video with a slide texture, and a native child window can flash or cover overlays.
- The libmpv render API (OpenGL or software) can deliver frames into a texture. That is the path that makes video-to-slide crossfades possible. It is harder to set up on Windows and must be proven in Phase 2 or 6, not assumed.
- Two videos overlapping needs two decoders, or a held last frame of the outgoing video. Audio must be faded or cut so two soundtracks do not play together by accident.
- Preload the next item before the transition starts, or the cut shows a black gap.
- wgpu is the proposed compositor. egui already uses a GPU backend internally; the presentation surface may still want its own wgpu pipeline so transitions are not tied to editor repaint timing. That choice is for Phase 6.

### Other risks

- Windows portable packaging: libmpv is a DLL, not a Rust crate alone. Phase 9 must ship the DLL beside `Aircue.exe`.
- Fonts: slides that use fonts missing on the target PC will substitute fonts and shift layout.
- External displays and full screen: monitor enumeration differs between winit versions and Windows DPI settings.
- File paths: playlists must keep the original path and survive a temporarily missing drive.

## 5. Dependencies

### Used in Phase 1

| Crate | Purpose |
| --- | --- |
| `eframe` 0.31.1 | Native desktop window and event loop |
| `egui` 0.31.1 | Immediate-mode UI for the shell panels |

No database, media, or rendering crate is linked in Phase 1.

### Planned later, not added now

| Crate or tool | Purpose | Planned phase |
| --- | --- | --- |
| libmpv / an mpv binding | Local video and audio playback, completion detection | 2 |
| rusqlite (bundled SQLite) | Playlists, items, settings. Preferred over sqlx because the app is local and does not need async SQL | 3 |
| serde | Configuration serialization | 3 |
| notify | Optional watch for missing or changed media | 3 |
| rfd | Native file dialogs for adding media | 3 |
| LibreOffice and/or a PDF rasterizer | PPTX to static slides, after the Phase 4 comparison | 4 |
| image | Decode images and rendered slide pages | 4 |
| wgpu | Presentation compositor and transitions | 6 |
| A font/text stack for the ticker | Ticker drawing | 7 |

wgpu is not a Phase 1 dependency. eframe may pull a GPU backend transitively; the application code does not use wgpu directly.

## Name

**Aircue** is the suggested product name: a ceremony is a sequence of items shown in order, which is what this playlist does. **Aircue.exe** is the executable name already used in the distribution notes. Rj can keep either name.
