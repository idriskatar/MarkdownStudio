# Markdown Studio (Windows, macOS, Linux)

A fast, lightweight, cross-platform Markdown viewer and editor written entirely in **Rust + GPUI** — no webview, no Tauri, no Node.js, no React.

![Markdown Studio](app/assets/icons/128x128.png)

## ✨ Features

- **Native GPUI UI:** Direct native rendering for maximum startup speed
- **Split / Editor / Preview modes:** Flexible workspace layout
- **5 themes:** System / Light / Dark / Sepia / Nord
- **DOCX export:** Native `docx-rs` crate — no external programs
- **PDF export:** Native `printpdf` crate — no external programs
- **Single instance:** TCP IPC on `127.0.0.1:47621` — opening a `.md` file in a second instance forwards it to the running window
- **CLI file argument:** `markdown-studio path/to/file.md`
- **File association:** `.md`, `.markdown`, `.mdown`, `.mkd`
- **Unsaved-changes protection:** `●` indicator in the window title + confirmation on close
- **Word / character counter** in the status bar
- **Settings modal:** theme selection and file-association registration
- **Welcome content:** `DEFAULT_MD` shown on first launch

## 📦 Installers (v1.0.2)

GitHub Actions builds native installers for every platform and attaches them to the **Releases** page — no manual upload needed.

| Platform | Installer | Install |
|----------|-----------|---------|
| Windows | `markdown-studio-1.0.2-windows-x64-setup.exe` | Double-click → Next → Install (per-user, adds Start Menu + Desktop shortcuts, file associations) |
| Windows | `markdown-studio_1.0.2_x64.msi` | Double-click MSI installer |
| Linux (Debian/Ubuntu) | `markdown-studio_1.0.2_amd64.deb` | `sudo dpkg -i markdown-studio_1.0.2_amd64.deb` |
| Linux (any distro) | `markdown-studio-1.0.2-linux-x86_64.AppImage` | `chmod +x` → double-click |
| macOS (Apple Silicon) | `markdown-studio-1.0.2-macos-aarch64.dmg` | Open → drag to Applications |
| macOS (Apple Silicon) | `markdown-studio-1.0.2-macos-aarch64.pkg` | Double-click PKG installer |

👉 **https://github.com/idriskatar/MarkdownStudio/releases/tag/v1.0.2**

## 🛠 Building from source

Requirements: Rust stable 1.100+ and platform GPUI dependencies (X11/Wayland dev libs on Linux).

```bash
cargo build --release --manifest-path app/Cargo.toml
# Binary: app/target/release/markdown-studio(.exe)

# Optional: build installers locally
# Windows:  choco install nsis && cd app/resources && makensis /DAPP_VERSION=1.0.2 installer.nsi
# Linux:    cargo install cargo-deb && cd app && cargo deb --no-build
# macOS:    see .github/workflows/main.yml
```

## 📁 Project structure

```
MarkdownStudio/
├── app/                       # Rust + GPUI application (the entire app)
│   ├── src/                   # main.rs, app.rs, theme.rs, ipc.rs,
│   │                          # settings.rs, file_assoc.rs, export/*
│   ├── assets/icons/          # App icons (.ico/.icns/.png + SVG toolbar icons)
│   ├── assets/desktop/        # .desktop launcher for Linux
│   ├── assets/fonts/          # Embedded font for PDF export
│   ├── resources/
│   │   ├── app.rc             # Windows VERSIONINFO + embedded icon
│   │   └── installer.nsi      # Windows NSIS setup script
│   ├── Cargo.toml             # Dependencies, release profile, .deb metadata
│   └── build.rs               # Windows resource compiler
├── .github/workflows/main.yml # CI/CD: cargo build + installers + GitHub Release
└── README.md
```

Legacy Tauri/React sources are preserved only in `MarkdownStudio_old_*.zip*` archives and are not part of the build.

## 🧰 Technologies

- **GPUI 0.3.0 + gpui-component 1.1.0** — native UI, no webview
- **pulldown-cmark** — Markdown parsing
- **docx-rs 0.4.22** — DOCX generation
- **printpdf 0.14.0** — PDF generation
- **rfd 0.18** — native file dialogs
- **Rust stable 1.100.1** — edition 2024
