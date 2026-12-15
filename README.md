# Viewer

**[⬇ Télécharger Viewer.exe / Download](https://github.com/Desarrh/viewer/releases/latest/download/Viewer.exe)** (Windows 10/11, x64)

Formerly Lecteur universel (anciennement Lecteur universel).

Part of [Copper](https://github.com/Desarrh/copper), a set of small Windows apps · [Viewer page with screenshots](https://github.com/Desarrh/copper/blob/main/docs/lecteur.md)

**A lightweight universal file viewer, editor and converter for Windows, written in Rust.**
Open almost any file — documents, images, audio, video, code — and convert it to another format in one click.
Small single `.exe` (~16 MB), instant start-up, no runtime to install, no ffmpeg bundled: decoding and encoding are delegated to what Windows already ships (Media Foundation, Windows.Data.Pdf, WIC).

> **English and French interface.** The app follows your Windows regional format (French if it is set to a French locale such as fr-FR, even when Windows itself is displayed in English). To switch, use `Ctrl+K` › *Language* or *Settings*; no restart needed.
>
> *En français : l'interface suit le format régional de Windows ; elle se change dans Ctrl+K › Réglages.*

**Two ways to look at a file** (v0.6): **A, to watch** (default) — no panels, the content sits on your desktop picture (or on a blurred copy of the photo or video itself), with the file name in large type, the folder's files on the right and the controls below; **B, to edit** (`T`) — a large preview with handle-based cropping, a tool column, *Convert* and a contact sheet of the folder. *Settings* (`Ctrl+K`) choose the theme (dark, light or like Windows), the background, and the glass opacity and blur.

![Video trimming with the thumbnail timeline](docs/screenshots/video-trim.png)

| | |
|---|---|
| ![Audio, dark theme](docs/screenshots/audio-dark.png) | ![Code editor, dark theme](docs/screenshots/code-dark.png) |
| ![Image editing](docs/screenshots/image-edit.png) | ![Word document](docs/screenshots/document.png) |

## Download

1. Go to [Releases](https://github.com/Desarrh/viewer/releases/latest) and download `viewer-vX.Y.Z-windows-x64.zip`.
2. Unzip anywhere and run `Viewer.exe`. Nothing to install.
3. Optional: `Ctrl+K` › **Add to Windows "Open with"** (or *Settings*) registers the app in Explorer's *Open with* menu (per-user, no admin rights).

**Automatic updates:** at start-up (at most once a day) the app asks GitHub for the latest release using Windows' built-in `curl.exe`. When a newer version exists, a banner offers *Install and restart*: the zip is downloaded to `%TEMP%` (only from github.com over HTTPS, and only if its SHA-256 matches the release), the running exe is renamed to `.old`, the new one takes its place and the app restarts. You can disable the daily check or check manually from *Settings* or `Ctrl+K`.

Requirements: Windows 10 or 11, x64.

## What it opens

| Type | View | Edit | Convert to |
|---|---|---|---|
| **Images** png, jpg/jpeg, webp, gif (animated), bmp, ico, tif/tiff, tga, qoi, hdr, dds, **psd, svg, exr** — plus **HEIC/HEIF, AVIF, JPEG XR, JPEG XL, camera RAW** (dng, cr2, cr3, nef, arw…) through Windows' own decoders | zoom (Ctrl + wheel, + / −, 0, 1), transparency checkerboard, animated GIF playback | rotate, mirror, crop (rule of thirds), resize, undo | **PDF** (A4 page per image, 1 cm margins, auto orientation; several images can be merged into one PDF; optional *scanned document* look that removes shadows and whitens the paper — handy for official papers photographed with a phone), PNG, JPG (quality), WEBP (lossy or lossless), BMP, TIFF, ICO, GIF |
| **PDF** | continuous pages, zoom, remembers the page, **text search (Ctrl+F)** with jump to page and excerpt, copy a page's text | — | PNG / JPG / WEBP (one image per page, ~200 dpi), **TXT**, HTML |
| **Word** .docx | headings, bold/italic, lists, tables, **embedded images** | — | PDF (**built-in PDF writer, no Microsoft Word needed**, images included; if Word happens to be installed it is used for a pixel-perfect layout), TXT, Markdown, HTML (images embedded) |
| **Markdown** .md | formatted page: headings, bold / italic / strikethrough, lists and task lists, quotes, inline code and code blocks (highlighted), tables, links (opened in your browser only when you click), local images (remote images are never loaded on their own); stays smooth on multi-MB files | **Read / Edit** switch (Ctrl+E), live preview beside the editor when the window is wide, Ctrl+S, warning on close with unsaved changes, atomic write, original encoding / BOM / line endings kept, warning if the file changed on disk meanwhile | PDF, HTML, TXT |
| **Text & code** (txt, json, toml, yaml, xml, css, js, ts, rs, py, c/cpp, cs, java, go, sh, ps1, sql, lua, gd, srt…) | syntax highlighting, line numbers (correct even with word wrap), current line | full editing, **find / replace** (Ctrl+F / Ctrl+H, match case, replace all), **go to line** (Ctrl+G), Ctrl+S saves the file (previous version kept as a backup) | PDF, HTML, TXT |
| **Audio** mp3, wav, m4a/aac, flac, wma, ogg | waveform, speed 0.25×–2×, loop | trim (MP3 is cut **without re-encoding**) | MP3 (128/192/320 kbit/s), WAV |
| **Video** mp4, mov, m4v, mkv, avi, wmv, webm (with the matching codecs) | thumbnail timeline, frame by frame, speed 0.25×–2×, frame capture (PNG + clipboard), **subtitles** (.srt / .vtt next to the video or dropped on it, adjustable offset) | trim with handles: **fast** (no re-encoding, keyframe-aligned) or **frame-accurate** (re-encoded H.264) | MP4 (resize / quality), optimised GIF, MP3, WAV, PNG |

Conversions follow a **hub graph** (inspired by ConvertX / VERT): every input decodes to a hub (raster image, PCM audio, frame sequence, document, text) and every output encodes from a hub, so available targets are derived automatically and adding a format means adding one decoder or one encoder (`src/convert.rs`).

Results are saved next to the original (never overwritten) and can be **dragged** straight from the *Convert* panel (view B) into Explorer, Discord, an e-mail…

## Quality of life

- **Clean view**: view A shows the content with its title and controls; `Tab` leaves the content alone (the rest comes back when the mouse moves), `F` / F11 full screen. A playing video fills the window; its controls appear on pause or when the mouse moves.
- **Single instance with tabs**: opening another file adds a tab to the running window (tab names in a line at the top; `Ctrl+Tab`, middle-click closes).
- **Neighbour files**: `PgUp` / `PgDn` (or ← → on images) open the previous / next file of the folder.
- **Resume**: video/audio position and PDF page are remembered; recent files on the home screen.
- **Batch conversion**: apply a conversion to every open tab of the same type.
- **Appearance**: dark, light or like Windows; desktop picture, Spotlight, your own image or plain background; glass opacity and blur (socle *habillage*).

### Shortcuts

| Key | Action |
|---|---|
| Ctrl+K · F1 | command palette (every action, fuzzy search; *Settings*) · all shortcuts |
| T · Esc | view B (edit, convert, contact sheet) · back to view A |
| *Settings › Shortcuts* | most single-key shortcuts below can be changed |
| Ctrl+F (video) | find a spoken line in the subtitles: blue marks on the timeline, Enter jumps to the next one |
| N · Shift+N · E | next / previous highlight (sudden loud moments of a video longer than 20 s, orange marks) · export ±10 s around it |
| Space / K | play / pause |
| ← → (Shift: 1 s) · J / L | seek ±5 s · ±10 s |
| ↑ ↓ · Home · Shift+Home | volume ±10 % · start · start of the selection |
| , . | previous / next frame |
| I / O (or [ ]) · Ctrl+S | trim start / end here — X: keep everything · save the clip (format chosen next to *Extract*) |
| Media keys | play / pause, next / previous file — also from the Windows media flyout, even when the window is in the background |
| Esc · Space (quick preview) | hide the preview opened with `--apercu` (separate instance that stays ready in the background, ← → open the neighbour file) |
| C | capture the current video frame |
| V · G / H | subtitles on/off · subtitle offset −/+ 0.1 s |
| Ctrl+F · Ctrl+H · Ctrl+G · Ctrl+E | find (with autocomplete: Tab completes) · replace · go to line · Read / Edit switch for Markdown (Ctrl+F also searches PDFs) |
| Speed pill | click: faster · right click: slower · double click: 1× |
| Tab · F / F11 | clean view · full screen |
| Ctrl+O · Ctrl+W · Ctrl+Tab / Ctrl+Shift+Tab | open · close tab · next / previous tab |
| PDF: ← → · + − | previous / next page · zoom |
| Image: ← → · + − 0 1 | neighbour file · zoom (0 fit, 1 = 100 %) |
| Ctrl+S · Ctrl+Shift+S | text/code: save the file · save a copy — images: save a copy · replace the original |
| R / Shift+R · Ctrl+Z · Enter | rotate image · undo · apply the crop |

## Performance

Measured on the author's machine (Windows 11, NVIDIA GPU, 5120×1440 monitor), release build:

| | |
|---|---|
| Executable | ~16.5 MB, single file, no dependencies |
| Start-up | 70 – 150 ms to first frame (measured with `LECTEUR_TRACE`) |

| File open | Private RAM |
|---|---|
| Empty window | 34 MB |
| MP3 | 43 MB |
| PDF | 115 MB |
| MP4 1080p 60 fps | ~145 MB |
| MP4 5120×1440 60 fps | ~600 MB (≈850 MB while the timeline thumbnails are computed) |

**Video playback**: the GPU decodes and presents the video directly in a child window placed under the UI (`src/vidwin.rs`), so no pixel goes through the CPU. Result: a 5120×1440 / 60 fps H.264 file plays at **60 fps with 0 dropped frames, both windowed and full screen**. Before this change (CPU copy path) full screen at that size dropped to 1–16 fps. Automatic fallbacks: GPU decoding with read-back, then software decoding (`LECTEUR_GPU=relecture` or `LECTEUR_GPU=0` to force them).

**UI rendering** is done on the CPU (egui + softbuffer, like the companion file explorer): no OpenGL/DirectX context for the interface, which saves the ~150 MB the GPU driver reserves. The GPU is only used while a video is open.

Other figures: 40 timeline thumbnails of a 1.8 GB / 12 min recording in about a second (decoder-side downscaling, coarse-to-fine order); fast video trim is a sample copy (no re-encoding); GIF export keeps only the pixels that change between frames (a 5 s clip went from 16.7 MB to 1.5 MB).

## Build from source

Requirements: [Rust](https://rustup.rs) (stable, MSVC toolchain, edition 2024) on Windows.

```
git clone https://github.com/Desarrh/viewer
cd viewer
cargo build --release
target\release\Viewer.exe [files…]
```

Main crates: [`socle`](https://github.com/Desarrh/socle) (shared theme, icons, command palette, image decoders, single instance, updates), `egui` / `egui-winit` / `winit`, `softbuffer` + `hdrshot-egui-backend` (CPU renderer), `windows` (Media Foundation, WinRT PDF, WIC, Direct3D 11, Win32), `image`, `webp`, `gif`, `hound`, `zip`, `quick-xml`, `lopdf` (PDF text), `flate2`, `egui_extras` (syntax highlighting), `drag`, `serde`.

### Command line & tests

```
Viewer --convert webp photo1.png photo2.jpg      # convert without opening a window
Viewer --assembler-pdf out.pdf [--scan] scan1.jpg scan2.jpg   # images → one PDF
Viewer --apercu photo.jpg                        # quick preview (separate instance); --fermer-apercu hides it
Viewer --formats pdf                             # possible conversions as JSON (no window); also works on a folder
Viewer --convert webp "C:\Photos" --sous-dossiers [--sortie "D:\Out"]   # a whole folder (see below)
Viewer --infos photo.jpg                         # what hidden info a JPEG / PNG / WebP holds (JSON, writes nothing)
Viewer --supprimer-infos [--remplacer] photo.jpg # remove it (copy "photo (sans infos).jpg" next to it)
Viewer --extensions                              # extensions Viewer opens by default (JSON)
```

Development tools, only in a `cargo build --release --features dev` build:

```
Viewer --cut rapide|precis|720p in.mp4 3 9 out.mp4
Viewer --generer-tests tests 5120 1440 60 60     # generate a folder with every supported format
Viewer --generer-partie <folder>                 # 60 s game-like video with three explosions + subtitles
Viewer --selftest <folder with i.png i.jpg k.rs a.mp3 v.mp4>   # 14 automated tests
Viewer --thumbs video.mp4                        # time the timeline thumbnails
```

`--generer-tests` builds the test set used during development: images (a HEIC photo too when Windows' HEVC extension is installed), audio (mp3, wav, m4a, wma, flac), docx + pdf, 27 text/code files, short videos (one with a French `.srt` subtitle file), the 60 s game-like video with its subtitles and a synthetic video at your screen resolution (frame counter, sweeping bar, bouncing square, flash + beep every second, so stutter or A/V drift is obvious). It is not stored in the repository because of its size.

Test switches (tests never disturb the user: the window is invisible and never takes the focus, sound is muted, settings are not written): `LECTEUR_SHOT=out.png` (+ `LECTEUR_SHOT_MS`, `LECTEUR_SIZE=800x560`, `LECTEUR_PPP=1.25`, `LECTEUR_DARK=0|1`, `LECTEUR_TABLE`, `LECTEUR_SCENE`, `LECTEUR_FOND`) renders and saves a screenshot, `LECTEUR_EVENTS="1000:move 30 780;1100:down;1300:move 300 780;1400:up"` replays mouse/keyboard input, `LECTEUR_FPS=1` prints rendering and decoding rates, `LECTEUR_TRACE=file` logs start-up steps. The full list is in [STACK.md](STACK.md) §5.

## Remove hidden info (GPS, camera, date)

Image view › shield button (or `Ctrl+K` › *Remove info*). A window first lists what each image contains, **GPS location in red**, plus camera, date, software, author, XMP / IPTC, comments, thumbnail. Then it removes it **without recompressing**: only the container is rewritten (JPEG, PNG, WebP), so the pixels, the color profile and the orientation are kept. By default a copy `name (sans infos).ext` is written next to the original; replacing the original is an option (a backup is kept for 30 days). The new file is read back and "removed" is only announced if nothing is left. Other formats are reported as unsupported, never silently skipped.

## Convert a whole folder

Drop a folder on the window, use the **A folder** button on the home screen, or `Ctrl+K` › *Convert a folder*. Pick the target format (the list only offers what applies to the folder's files), optionally include subfolders. The result goes into a separate folder `Name (FORMAT)` next to the original, with the same sub-folder structure; originals are never touched and nothing is ever overwritten. Progress and a cancel button are shown, then a report listing each failed file. The command line does the same: `Viewer --convert webp <folder> [--sous-dossiers] [--sortie <folder>]` prints the files written and exits with 1 if any file failed.

## Open with

Viewer opens by default everything listed above, **except web pages (`.html`, `.htm`)**, which stay with your browser: they are not registered in *Open with*, not offered as neighbouring files, and `Viewer --formats html` reports them as `explicit_only`. You can still open one explicitly (Open dialog, drag and drop). `Viewer --extensions` prints the list of extensions Viewer reads by default as JSON. Viewer never changes your Windows file associations, and never hands a file back to Windows.

## Known limitations

- No WEBM output (Windows has no VP9 encoder).
- DOCX → PDF without Microsoft Word: simple layout (standard fonts; images are included).
- HEIC needs the *HEIF Image Extensions* and *HEVC Video Extensions*, AVIF the *AV1 Video Extension*, camera RAW the *Raw Image Extension* (all from the Microsoft Store); HEVC / AV1 video likewise.
- PDF text search works on PDFs that contain text (not on scanned images); results jump to the page rather than highlighting the word.
- Subtitles: external .srt / .vtt only (subtitle tracks embedded in MKV/MP4 are not shown).

## License

[GPL-3.0-or-later](LICENSE) © Desarrh
