Aircue — Local Video, PDF and Image Playlist Application (Portable Windows Release)
====================================================================================

Run Aircue.exe directly. No installation, Rust, Cargo, or internet connection is required.
This is a portable folder: copy it anywhere (another folder, a USB drive, another PC)
and run Aircue.exe from inside it.

Contents of this folder:
- Aircue.exe       Main Windows 64-bit desktop application
- libmpv-2.dll     Local video playback engine (loaded beside Aircue.exe)
- portable.txt     Marker file so playlists & settings stay inside this folder
- data\            Created on first launch; holds aircue.sqlite (playlists, item settings,
                   overlay configurations, standby image choice, reusable ticker presets,
                   and preferences)
- README.txt       This guide

Compatible media formats:
- Video files: MP4, M4V, MOV, MKV, WebM, AVI, WMV, MPG, MPEG, TS
- Video codecs: H.264/AVC, H.265/HEVC, AV1, VP8, VP9, MPEG-4 Part 2, MPEG-2,
  and Windows Media Video (WMV2)
- Audio in videos: AAC, MP3, MP2, AC-3, Opus, Vorbis, WMA, and PCM
- Images: PNG, JPG, JPEG, BMP, GIF, WebP
- Documents: PDF, including multi-page PDFs
- PowerPoint (.pptx) is not supported. In PowerPoint use File > Save As / Export > PDF,
  then add the PDF. Playlist rows saved by earlier versions that point at a .pptx file
  stay in the playlist and are marked "Unsupported, export to PDF".

Features:
- Dark-blue TV studio rundown UI (Playlists, Playlist items, Preview, Controls)
- Drag-and-drop media files directly into playlists (references original files without copying)
- Drag playlist rows by their grip to reorder them; Add and Remove stay available
- Dual-deck smooth transitions: Cut, Fade to black, and Crossfade with synchronized audio
  gain curves and background preloading for next images and PDF pages
- Independent Logo and Ticker/Crawler overlays (position, size, opacity, direction, speed,
  font, colors, and SQLite-saved reusable ticker presets)
- Separate Program output window with monitor selection and fullscreen toggle

On air and off air:
- Off air: click a playlist item to rehearse it in the editor Preview. Videos play there and
  PDF pages can be stepped with Left / Right or the Prev page / Next page buttons.
  The Program window stays black (or shows the standby image) while off air.
- On air (Go on air, F5): the rundown is live on the Program output. Items set to
  "Automatic" advance by themselves (videos when they end, images and PDF pages after
  their seconds). Items set to "Wait for Next" are manual: they stay until you press Next.
- Left / Right (also PageUp / PageDown / P / N) move to the next or previous PDF page.
  On the first or last page they move to the neighbouring playlist item.

Stop and Standby:
- Stop and Standby both show a plain black screen on the Program output and the Preview.
- To show a picture instead, open Overlays and use "Stop / Standby screen" > "Choose image…"
  (PNG or JPG). "Use plain black" returns to black. The choice is remembered.
- The editor status line still says when the output is stopped or on standby.

Keyboard shortcuts:
- Space             Play / Pause active video
- Left / Right      Previous / Next PDF page or playlist item (also PageUp / PageDown / P / N)
- F5                Go on air / End on air
- B                 Toggle Standby screen
- L                 Toggle Playlist Loop
- F11               Toggle Program window Fullscreen
- Esc               Clear Stop / Standby, or exit Fullscreen

Runtime notes:
- libmpv-2.dll is a slimmer build of the video engine. It depends only on standard
  Windows system libraries (it does not need vulkan-1.dll).
- This build was cross-compiled on Linux (x86_64-pc-windows-gnu) and was not launched on
  a Windows machine during packaging.
