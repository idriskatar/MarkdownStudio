# Markdown Studio (Windows, macOS, Linux)

A fast, lightweight, cross-platform Markdown viewer and editor written entirely in **Rust + GPUI** - no webview, no Tauri, no Node.js, no React.

![Split view (Dark theme)](app/assets/screenshots/01-split-view.png)

## Features

- **Native GPUI UI:** Direct native rendering for maximum startup speed
- **Split / Editor / Preview modes:** Flexible workspace layout
- **5 themes:** System / Light / Dark / Sepia / Nord
- **DOCX export:** Native `docx-rs` crate, no external programs
- **PDF export:** Native `printpdf` crate, no external programs
- **Single instance:** TCP IPC on `127.0.0.1:47621` - opening a `.md` file in a second instance forwards it to the running window
- **CLI file argument:** `markdown-studio path/to/file.md`
- **File association:** `.md`, `.markdown`, `.mdown`, `.mkd`
- **Unsaved-changes protection:** `*` indicator in the window title + confirmation on close
- **Word / character counter** in the status bar
- **Settings modal:** theme selection and file-association registration
- **Welcome content:** `DEFAULT_MD` shown on first launch

## Quick start guide

1. **Install** your platform's installer from the [Releases](https://github.com/idriskatar/MarkdownStudio/releases/tag/v1.0.3) page (one file, double-click / `dpkg -i`).
2. **Launch** Markdown Studio. On first run you see the welcome document in **Split** mode: raw Markdown on the left, live formatted preview on the right.
3. **Write or open:**
   - Click **Yeni** for a blank document, or **Aç** to pick a file.
   - Drag a `.md` file onto the app, pass it on the command line (`markdown-studio notes.md`), or double-click a `.md` file after registering the association.
4. **Switch views** with the middle buttons: **Editör** (raw only), **Bölünmüş** (both), **Önizleme** (preview only). Preview updates ~120 ms after you stop typing.
5. **Save:** click **Kaydet** (the label becomes `Kaydet*` while there are unsaved changes). A confirmation dialog protects unsaved work on New / Open / Close.
6. **Export:** click **PDF** or **DOCX** and choose the destination in the native save dialog. Both are generated in Rust without external tools.
7. **Themes & file association:** click **Ayarlar** to pick System / Light / Dark / Sepia / Nord and to register `.md`, `.markdown`, `.mdown`, `.mkd` as opened by Markdown Studio.

![Light theme](app/assets/screenshots/04-light-theme.png)

![Settings modal](app/assets/screenshots/02-settings.png)

> Note: Windows 10/11 does not let apps silently become the default app. The **Varsayılan Markdown Uygulaması Yap** button prepares the registry entry and opens *Default apps* so you can confirm the choice.

## Performance

Measured on Windows x86-64 (release build, `opt-level=3`, thin LTO, `codegen-units=1`, `strip=true`, `panic=abort`), 5 launches:

| Metric | Result |
|--------|--------|
| Cold first launch (OS file cache cold) | ~1.90 s |
| Warm launch (median of 5) | **~0.236 s** |
| Warm launch (min / max) | 0.219 s / 0.247 s |
| Startup to window visible + responsive | same as above |

For comparison, a typical Electron app needs ~1.5-3 s and a webview-based Tauri app ~0.4-0.8 s on the same class of hardware; this build is a single native GPUI binary with ~20 MB size.

### Markdown parsing: fastest tools and alternatives

Our export pipeline uses `pulldown-cmark 0.13` (streaming CommonMark event parser); the on-screen preview uses `tree-sitter-markdown` inside gpui-component (incremental parsing for live editing).

Independent native Markdown-to-HTML benchmark (Ferromark suite, 57 documents 37 B - 114 KB, Linux x86-64, 2026-10-01). Values show throughput **relative to our current `pulldown-cmark`** (1.00x = baseline; higher = faster):

| Parser | Language | Relative speed vs pulldown-cmark | Notes |
|--------|----------|----------------------------------|-------|
| **Ferromark v2** | Rust | **~2.35x** | Fastest native engine in this benchmark; PGO-built |
| **OX-Content** | Rust | **~1.68x** | Fast, fewer output-equivalent cases |
| **pulldown-cmark** (current) | Rust | **1.00x** | Streaming pull parser, no AST, very fast and mature |
| md4c | C | ~0.80x | Small C CommonMark parser |
| Bun MD | Rust | ~0.50x | Bun's native engine |
| Comrak | Rust | ~0.46x | Full GFM + AST, feature-rich |
| cmark / cmark-gfm | C | ~0.41x / ~0.38x | Reference CommonMark / GFM C implementations |
| markdown-rs | Rust | ~0.02x | CommonMark spec-compliant AST, much slower |

Measured locally on the same Windows x86-64 machine (release build, 0.29 MB Markdown sample, 61,500 events):

| Stage | Time | Throughput |
|-------|------|------------|
| `pulldown-cmark` parse only | **2.92 ms** | ~99 MB/s |
| Full DOCX export (parse + Word XML + zip) | 96.8 ms | ~3 MB/s |
| Full PDF export (parse + layout + embedded font) | 252.9 ms | ~1 MB/s |

Practical takeaway: for a Markdown editor/export tool, **`pulldown-cmark` is already near the top of the speed ranking** while being simple and stable. Switching to Ferromark would cut parsing from ~2.9 ms to ~1.2 ms, i.e. under 2% of total export time - document generation dominates, so the real-world gain is negligible.

## Installers (v1.0.3)

GitHub Actions builds native installers for every platform and attaches them to the **Releases** page - no manual upload needed.

| Platform | Installer | Install |
|----------|-----------|---------|
| Windows | `markdown-studio-1.0.3-windows-x64-setup.exe` | Double-click -> Next -> Install (per-user, adds Start Menu + Desktop shortcuts, file associations) |
| Windows | `markdown-studio-1.0.3-x86_64.msi` | Double-click MSI installer |
| Linux (Debian/Ubuntu) | `markdown-studio_1.0.3-1_amd64.deb` | `sudo dpkg -i markdown-studio_1.0.3-1_amd64.deb` |
| macOS (Apple Silicon) | `markdown-studio-1.0.3-macos-aarch64.dmg` | Open -> drag to Applications |
| macOS (Apple Silicon) | `markdown-studio-1.0.3-macos-aarch64.pkg` | Double-click PKG installer |

Download: **https://github.com/idriskatar/MarkdownStudio/releases/tag/v1.0.3**

## Building from source

Requirements: Rust stable 1.100+ and platform GPUI dependencies (X11/Wayland dev libs on Linux).

```bash
cargo build --release --manifest-path app/Cargo.toml
# Binary: app/target/release/markdown-studio(.exe)

# Optional: build installers locally
# Windows:  choco install nsis && cd app/resources && makensis /DAPP_VERSION=1.0.3 installer.nsi
# Linux:    cargo install cargo-deb && cd app && cargo deb --no-build
# macOS:    see .github/workflows/main.yml
```

## Project structure

```
MarkdownStudio/
|- app/                       # Rust + GPUI application (the entire app)
|  |- src/                    # main.rs, app.rs, theme.rs, ipc.rs,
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
- **pulldown-cmark 0.13** - Markdown parsing for DOCX/PDF export
- **tree-sitter-markdown** - incremental Markdown parsing for live preview
- **docx-rs 0.4.22** - DOCX generation
- **printpdf 0.14.0** - PDF generation
- **directories / serde / serde_json** - settings persistence
- **Rust stable 1.100.1** - edition 2024
