# Markdown Studio (Windows, macOS, Linux)

A fast, lightweight, cross-platform Markdown viewer and editor written entirely in **Rust + GPUI** - no webview, no Tauri, no Node.js, no React.

![Split view with line numbers and status bar](app/assets/screenshots/01-split-view.png)

## Features

- **Native GPUI UI:** Direct native rendering for maximum startup speed
- **Split / Editor / Preview modes:** Flexible workspace layout with draggable split divider
- **Fast GFM Ferromark preview:** `ferromark 4.1.0` with full GFM profile (tables, task lists, strikethrough, autolinks, footnotes) and linked badges/images inside tables (`[![alt](img)](url)`)
- **Remote, local & SVG images:** Built-in HTTP/HTTPS client (`rustls` + `gzip`) for remote images and SVG badges (including `img.shields.io` and `badge.svg`), plus relative local paths, `file://`, and `data:` URLs
- **7 languages (i18n):** English, German, French, Italian, Spanish, Russian, Turkish — auto-detects OS language on first launch, switchable in Settings
- **5 themes:** System / Light / Dark / Sepia / Nord + quick Light/Dark toggle
- **Drag & drop:** Drop any `.md` file onto the window to open it
- **Icon-only toolbar with tooltips:** Hover tooltips with keyboard shortcuts, plus Save As (`Ctrl+Shift+S`)
- **Live find & replace:** In-editor match highlighting, next/previous, case sensitivity, replace one / replace all
- **Line numbers, soft wrap, font scaling** and focus (zen) mode
- **DOCX export:** Native `docx-rs` crate, no external programs
- **PDF export:** Native `printpdf` crate, no external programs
- **Single instance:** TCP IPC on `127.0.0.1:47621` - opening a `.md` file in a second instance forwards it to the running window
- **CLI file argument:** `markdown-studio path/to/file.md`
- **File association:** `.md`, `.markdown`, `.mdown`, `.mkd` + recent files menu
- **Unsaved-changes protection:** `●` indicator in the window title + confirmation on close
- **Status bar:** cursor line/column, file size, save state, cached word/character count, and app version
- **Settings & About modal:** theme selection, file-association registration, developer/version/license info
- **Welcome content:** `DEFAULT_MD` shown on first launch

## Quick start guide

1. **Install** your platform's installer from the [Releases](https://github.com/idriskatar/MarkdownStudio/releases/tag/v1.6.0) page (one file, double-click / `dpkg -i`).
2. **Launch** Markdown Studio. On first run you see the welcome document in **Split** mode: raw Markdown with line numbers on the left, live formatted preview on the right.
3. **Write or open:**
   - Click **New** for a blank document, or **Open** to pick a file.
   - Use the **clock icon** for the last 5 files, drag a `.md` file onto the app, pass it on the command line (`markdown-studio notes.md`), or double-click a `.md` file after registering the association.
4. **Switch views** with the middle buttons: **Editor** (raw only), **Split** (both), **Preview** (preview only). Preview updates ~120 ms after you stop typing.
5. **Edit tools** (middle group): line numbers, soft wrap, font size `-`/`+`, quick Light/Dark theme, focus mode (hides toolbar + status bar; `Esc` restores).
6. **Find & replace** with the magnifier / replace icons or `Ctrl+F` / `Ctrl+H`: type a query to see all matches highlighted with `n/m` count; `Enter` jumps to the next match, `Shift+Enter` to the previous one.

![Find and replace bar](app/assets/screenshots/02-search.png)

7. **Save & export:** `Ctrl+S` saves (the tooltip shows `Save*` while unsaved), `Ctrl+Shift+S` opens Save As. Click **PDF** or **DOCX** to export with the native save dialog, **copy icon** to copy rendered HTML, or **file-code icon** to copy the full file path. A confirmation dialog protects unsaved work on New / Open / Close.
8. **Settings:** click the gear icon for all 5 themes, 7 languages, and file-association registration.

![Settings modal](app/assets/screenshots/03-settings.png)

### Keyboard shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+N` | New document |
| `Ctrl+O` | Open file |
| `Ctrl+S` | Save |
| `Ctrl+Shift+S` | Save As |
| `Ctrl+F` | Find |
| `Ctrl+H` | Find & replace |
| `Enter` / `Shift+Enter` (in find box) | Next / previous match |
| `Esc` | Close dialog / find bar / menus / focus mode |

> Note: Windows 10/11 does not let apps silently become the default app. The **Set as Default Markdown App** button prepares the registry entry and opens *Default apps* so you can confirm the choice.

## Performance

Measured on Windows x86-64 (release build, `opt-level=3`, thin LTO, `codegen-units=1`, `strip=true`, `panic=abort`), 5 launches:

| Metric | v1.2.0 | v1.0.3 (before editor/search upgrade) |
|--------|--------|---------------------------------------|
| Cold first launch (OS file cache cold) | ~1.97 s | ~1.90 s |
| Warm launch (median of 5) | **~0.311 s** | ~0.236 s |
| Warm launch (min / max) | 0.265 s / 0.327 s | 0.219 s / 0.247 s |

Startup to window visible + responsive is the same as warm launch. The ~75 ms increase comes from initializing the full `EditorState` (rope, gutter, search engine) and the find/replace inputs up front; it is still well under half a second.

Large-file optimizations in v1.2.0: the status bar word/character count is cached and recomputed on a 120 ms debounce instead of on every render, preview uses a `SharedString` (O(1) clone), and the editor uses GPUI's `EditorState` (rope-backed, up to ~50K lines).

For comparison, a typical Electron app needs ~1.5-3 s and a webview-based Tauri app ~0.4-0.8 s on the same class of hardware; this build is a single native GPUI binary with ~20 MB size.

### Markdown parsing: fastest tools and alternatives

Our export pipeline uses `pulldown-cmark 0.13` (streaming CommonMark event parser); the on-screen preview uses `ferromark 4.1.0` (migrated from `markdown-rs` in v1.3.0) rendered via gpui-component's `TextView::html`.

Independent native Markdown-to-HTML benchmark (Ferromark suite, 57 documents 37 B - 114 KB, Linux x86-64, 2026-10-01). Values show throughput **relative to our `pulldown-cmark`** (1.00x = baseline; higher = faster):

| Parser | Language | Relative speed vs pulldown-cmark | Notes |
|--------|----------|----------------------------------|-------|
| **Ferromark v2** | Rust | **~2.35x** | Fastest native engine in this benchmark; PGO-built |
| **OX-Content** | Rust | **~1.68x** | Fast, fewer output-equivalent cases |
| **pulldown-cmark** (export) | Rust | **1.00x** | Streaming pull parser, no AST, very fast and mature |
| md4c | C | ~0.80x | Small C CommonMark parser |
| Bun MD | Rust | ~0.50x | Bun's native engine |
| Comrak | Rust | ~0.46x | Full GFM + AST, feature-rich |
| cmark / cmark-gfm | C | ~0.41x / ~0.38x | Reference CommonMark / GFM C implementations |
| markdown-rs (preview) | Rust | ~0.02x | CommonMark spec-compliant AST, much slower |

Measured locally on the same Windows x86-64 machine (release build, 0.29 MB Markdown sample, 61,500 events):

| Stage | Time | Throughput |
|-------|------|------------|
| `pulldown-cmark` parse only | **2.92 ms** | ~99 MB/s |
| Full DOCX export (parse + Word XML + zip) | 96.8 ms | ~3 MB/s |
| Full PDF export (parse + layout + embedded font) | 252.9 ms | ~1 MB/s |

Parsing is under 3% of total export time, so export stays on `pulldown-cmark`. The preview path migrated from `markdown-rs` to `ferromark 4.1.0` in v1.3.0.

## Installers (v1.6.0)

GitHub Actions builds native installers for every platform and attaches them to the **Releases** page - no manual upload needed.

| Platform | Installer | Install |
|----------|-----------|---------|
| Windows | `markdown-studio-1.6.0-windows-x64-setup.exe` | Double-click -> Next -> Install (per-user, adds Start Menu + Desktop shortcuts, file associations) |
| Windows | `markdown-studio-1.6.0-x86_64.msi` | Double-click MSI installer |
| Linux (Debian/Ubuntu) | `markdown-studio_1.6.0-1_amd64.deb` | `sudo dpkg -i markdown-studio_1.6.0-1_amd64.deb` |
| Linux (Portable) | `markdown-studio-1.6.0-linux-x86_64.AppImage` | `chmod +x` -> run |
| macOS (Apple Silicon) | `markdown-studio-1.6.0-macos-aarch64.dmg` | Open -> drag to Applications |
| macOS (Apple Silicon) | `markdown-studio-1.6.0-macos-aarch64.pkg` | Double-click PKG installer |

Download: **https://github.com/idriskatar/MarkdownStudio/releases/tag/v1.6.0**

## Building from source

Requirements: Rust stable 1.100+ and platform GPUI dependencies (X11/Wayland dev libs on Linux).

```bash
cargo build --release --manifest-path app/Cargo.toml
# Binary: app/target/release/markdown-studio(.exe)

# Optional: build installers locally
# Windows:  choco install nsis && cd app/resources && makensis /DAPP_VERSION=1.6.0 installer.nsi
# Linux:    cargo install cargo-deb && cd app && cargo deb --no-build
# macOS:    see .github/workflows/main.yml
```

## Project structure

```
MarkdownStudio/
|- app/                       # Rust + GPUI application (the entire app)
|  |- src/                    # main.rs, app/*, preview.rs, http.rs, theme.rs, i18n.rs, ipc.rs,
|  |                          # settings.rs, file_assoc.rs, export/*
|  |- assets/icons/           # App icons (.ico/.icns/.png + SVG toolbar icons)
|  |- assets/screenshots/     # README screenshots
|  |- assets/desktop/         # .desktop launcher for Linux
|  |- assets/fonts/           # Embedded font for PDF export
|  |- resources/
|  |  |- app.rc               # Windows VERSIONINFO + embedded icon
|  |  |- installer.nsi        # Windows NSIS setup script
|  |- Cargo.toml              # Dependencies, release profile, .deb metadata
|  |- build.rs                # Windows resource compiler
|- .github/workflows/main.yml # CI/CD: cargo build + installers + GitHub Release
|- README.md
```

## Technologies

- **GPUI 0.3.0 + gpui-component 1.1.0** - native UI, no webview
- **ferromark 4.1.0** - fast live GFM Markdown-to-HTML preview (`gpui-component` `TextView::html`)
- **reqwest 0.12 (rustls + gzip)** - native HTTP/HTTPS client for remote images and SVG badges (`img.shields.io`, `badge.svg`)
- **pulldown-cmark 0.13** - Markdown parsing for DOCX/PDF export
- **docx-rs 0.4.22** - DOCX generation
- **printpdf 0.14.0** - PDF generation
- **directories / serde / serde_json** - settings and recent files persistence
- **sys-locale 0.3** - OS language detection for 7-language UI (EN, DE, FR, IT, ES, RU, TR)
- **Rust stable 1.100.1** - edition 2024
