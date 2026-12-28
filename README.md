<p align="center">
  <img src="assets/aircue-icon-256.png" width="96" alt="Aircue icon">
</p>

<h1 align="center">Aircue</h1>

<p align="center">
  A portable Windows playout app for local video, PDF, and image playlists.
</p>

<p align="center">
  <img src="screenshots/rev_editor_pdf_off_air.png" alt="Aircue editor off air, rehearsing a PDF page in Preview" width="860">
</p>

<p align="center">
  <img src="screenshots/fix_program_page2_on_air.png" alt="Aircue on air, with the Program window showing the live PDF page" width="860">
</p>

<p align="center">
  <img src="screenshots/fix_overlays_centered.png" alt="Aircue Overlays window with logo, Stop / Standby screen, and ticker settings" width="860">
</p>

<p align="center">
  <img src="screenshots/rev_program_off_air_standby_image.png" alt="Aircue Program window showing the standby image while off air" width="860">
</p>

## Description

Aircue plays local videos, PDF pages, and images from a playlist, in a dark blue layout inspired by TV studio rundown apps. Your media stays in its own folders. Playlists point at the original files without copying them.

The editor holds your playlists, the playlist items, a Preview for rehearsing, and the playback controls. A separate Program window is the live output for the audience screen or projector. While the rundown is off air, Program stays black or shows your standby image. When you go on air, Program shows the live output.

A logo and a scrolling ticker can be shown over the output as independent overlays. Everything works offline, with no account, backend, or cloud.

PowerPoint files are not opened directly. Export them to PDF first (in PowerPoint, **File > Save As** or **Export > PDF**), then add the PDF.

## Download

Aircue is a portable Windows app. Download the zip, extract it, and run it from the folder.

1. Open the [Aircue releases](https://github.com/rj-cc/aircue/releases) page and download [Aircue-portable.zip](https://github.com/rj-cc/aircue/releases/download/v0.1.1/Aircue-portable.zip).
2. Extract the zip to any folder, for example on your desktop or a USB drive.
3. Open the extracted `Aircue-portable` folder and double-click `Aircue.exe`.

Keep `libmpv-2.dll` in the same folder as `Aircue.exe`. Aircue uses it to play videos. There is no installer, and you do not need Rust or any build tools. Playlists and settings are saved in the `data` folder inside the Aircue folder. To remove Aircue, delete the folder.

## How to use

1. In **Playlists**, click **New** to create a playlist. **Rename**, **Duplicate**, and **Delete** are next to it.
2. Click **Add** or **Add media** to add local videos, images, or PDFs. You can also drop files onto the playlist.
3. Drag a playlist row by its grip (the dotted handle on the left) to change the order. **Remove** takes an item out of the playlist.
4. Click an item to open it in **Preview**. While off air, this is your rehearsal: videos play in Preview, and **Prev page** and **Next page** step through a PDF. The Program window stays black or shows the standby image.
5. Click **Program** to open the Program window, and choose the screen it should use from the screen list at the top. **F11** makes it fullscreen.
6. Click **Go on air** (or press **F5**) to send the live rundown to the Program window. Click **End on air** to go back off air.
7. For a PDF, use **Prev page** and **Next page** (or **Left** and **Right**) to move between pages. On the first or last page, they move to the neighbouring playlist item.
8. Under **Item settings**, set **On air advance** to **Automatic** so the item moves on by itself while on air (a video when it ends, an image or PDF page after its seconds), or to **Wait for Next** so it stays until you press Next. You can also choose the transition for the item (**Cut**, **Fade to black**, or **Crossfade**) and whether the logo and ticker are shown.
9. **Stop** and **Standby** (**B**) both show a black screen. To show a picture instead, open **Overlays**, and under **Stop / Standby screen** click **Choose image…** and pick a PNG or JPG. **Use plain black** switches back to black.
10. In **Overlays**, you can also choose a logo, set its position, size, and opacity, and set up the ticker text, direction, speed, font, and colors. Ticker settings can be saved as presets.

Keyboard shortcuts:

| Key | Action |
| --- | --- |
| Space | Play or pause the video |
| Left / Right | Previous or next PDF page or playlist item (also PageUp / PageDown) |
| F5 | Go on air or end on air |
| B | Toggle the standby screen |
| L | Toggle playlist loop |
| F11 | Toggle Program window fullscreen |
| Esc | Clear Stop / Standby, or leave fullscreen |

## Compatible media formats

| Kind | Formats |
| --- | --- |
| Video files | MP4, M4V, MOV, MKV, WebM, AVI, WMV, MPG, MPEG, TS |
| Video codecs | H.264/AVC, H.265/HEVC, AV1, VP8, VP9, MPEG-4 Part 2, MPEG-2, and Windows Media Video (WMV2) |
| Audio in videos | AAC, MP3, MP2, AC-3, Opus, Vorbis, WMA, and PCM |
| Images | PNG, JPG, JPEG, BMP, GIF, WebP |
| Documents | PDF, including multi-page PDFs |

PowerPoint files (`.pptx`) are not opened directly. Export them to PDF first, then add the PDF.

## Features

| Feature | What it does |
| --- | --- |
| Local playlists | Plays local videos, images, and multi-page PDFs (see Compatible media formats) |
| Playlist editor | Create, rename, duplicate, and delete playlists, and add or remove items without copying the files |
| Drag to reorder | Drag playlist rows by their grip to change the order |
| Preview and Program | Rehearse in Preview while off air; Program shows the live output only while on air |
| PDF pages | Step through PDF pages with Prev page and Next page, on air or off air |
| Automatic or manual advance | Each item can advance by itself while on air, or wait for Next |
| Transitions | Cut, fade to black, or crossfade between items |
| Logo and ticker | Independent logo and scrolling ticker overlays, with reusable ticker presets |
| Stop and standby screen | Stop and Standby show black, or a standby image you choose |
| Program window | Separate output window with screen selection and fullscreen |
| Missing file warnings | Marks playlist items whose files were moved or deleted |
| Portable | Runs from a folder, with playlists and settings saved beside the app |

## Stack

| Part | Used for |
| --- | --- |
| Rust | The application |
| egui and eframe | The editor window, Program window, and interface |
| libmpv, loaded with libloading | Local video playback (`libmpv-2.dll` beside `Aircue.exe`) |
| hayro | Rendering PDF pages |
| image | Decoding images and logos |
| SQLite, through rusqlite | Saved playlists, item settings, overlays, and preferences |
| rfd | File dialogs for adding media, logos, and the standby image |

## License

Aircue's own code is licensed under the MIT License. See [LICENSE](LICENSE).

The MIT License covers Aircue's own code only. It does not relicense third-party libraries. Those libraries keep their own licenses. See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md), including `libmpv-2.dll`, which stays under the GNU Lesser General Public License and is loaded separately beside `Aircue.exe`.
