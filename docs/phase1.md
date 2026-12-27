# Phase 1 — Project foundation and desktop UI

Status: implemented for review. Phase 2 has not been started.

## Scope

- Native desktop window.
- Editor layout with four labeled regions: playlists, playlist items, preview, and controls.
- Honest empty states. No buttons that do nothing.
- Architecture documented before the later engines exist.
- Build, run, and test the shell.
- Windows executable if the MinGW cross toolchain is available.

Out of scope: video playback, playlist editing, SQLite, PPTX, transitions, overlays, external display, portable packaging.

## Acceptance criteria

1. The application opens a native window and stays running.
2. The window shows Playlists, Playlist items, Preview, and Controls as separate labeled regions.
3. Empty regions say that nothing is there yet, and do not offer fake actions.
4. The project builds on Linux, and tests for the shell pass.
5. A Windows `Aircue.exe` is produced if the cross toolchain works. It is not claimed to have been run on Windows unless it was.

## Results

Filled in after the build. See the report that accompanies this phase.
