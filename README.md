# Markdown Studio (Windows, macOS, Linux)

A fast, lightweight, cross-platform Markdown viewer and editor written entirely in **Rust + GPUI** â€” no webview, no Tauri, no Node.js, no React.

![Markdown Studio](app/assets/icons/128x128.png)

## âœ¨ Features

- **Native GPUI UI:** Direct native rendering for maximum startup speed
- **Split / Editor / Preview modes:** Flexible workspace layout
- **5 themes:** System / Light / Dark / Sepia / Nord
- **DOCX export:** Native `docx-rs` crate â€” no external programs
- **PDF export:** Native `printpdf` crate â€” no external programs
- **Single instance:** TCP IPC on `127.0.0.1:47621` â€” opening a `.md` file in a second instance forwards it to the running window
- **CLI file argument:** `markdown-studio path/to/file.md`
- **File association:** `.md`, `.markdown`, `.mdown`, `.mkd`
- **Unsaved-changes protection:** `â—` indicator in the window title + confirmation on close
- **Word / character counter** in the status bar
- **Settings modal:** theme selection and file-association registration
- **Welcome content:** `DEFAULT_MD` shown on first launch

## ğŸ“¦ Installers (v1.0.3)

GitHub Actions builds native installers for every platform and attaches them to the **Releases** page â€” no manual upload needed.

| Platform | Installer | Install |
|----------|-----------|---------|
| Windows | `markdown-studio-1.0.3-windows-x64-setup.exe` | Double-click â†’ Next â†’ Install (per-user, adds Start Menu + Desktop shortcuts, file associations) |
| Windows | `markdown-studio-1.0.3-x86_64.msi` | Double-click MSI installer |
| Linux (Debian/Ubuntu) | `markdown-studio_1.0.3-1_amd64.deb` | `sudo dpkg -i markdown-studio_1.0.3-1_amd64.deb` |
| Linux (any distro) | `markdown-studio-1.0.3-linux-x86_64.AppImage` | `chmod +x` â†’ double-click |
| macOS (Apple Silicon) | `markdown-studio-1.0.3-macos-aarch64.dmg` | Open â†’ drag to Applications |
| macOS (Apple Silicon) | `markdown-studio-1.0.3-macos-aarch64.pkg` | Double-click PKG installer |

ğŸ‘‰ **https://github.com/idriskatar/MarkdownStudio/releases/tag/v1.0.3**

## ğŸ›  Building from source

Requirements: Rust stable 1.100+ and platform GPUI dependencies (X11/Wayland dev libs on Linux).

```bash
cargo build --release --manifest-path app/Cargo.toml
# Binary: app/target/release/markdown-studio(.exe)

# Optional: build installers locally
# Windows:  choco install nsis && cd app/resources && makensis /DAPP_VERSION=1.0.3 installer.nsi
# Linux:    cargo install cargo-deb && cd app && cargo deb --no-build
# macOS:    see .github/workflows/main.yml
```

## ğŸ“ Project structure

```
MarkdownStudio/
â”œâ”€â”€ app/                       # Rust + GPUI application (the entire app)
â”‚   â”œâ”€â”€ src/                   # main.rs, app.rs, theme.rs, ipc.rs,
â”‚   â”‚                          # settings.rs, file_assoc.rs, export/*
â”‚   â”œâ”€â”€ assets/icons/          # App icons (.ico/.icns/.png + SVG toolbar icons)
â”‚   â”œâ”€â”€ assets/desktop/        # .desktop launcher for Linux
â”‚   â”œâ”€â”€ assets/fonts/          # Embedded font for PDF export
â”‚   â”œâ”€â”€ resources/
â”‚   â”‚   â”œâ”€â”€ app.rc             # Windows VERSIONINFO + embedded icon
â”‚   â”‚   â””â”€â”€ installer.nsi      # Windows NSIS setup script
â”‚   â”œâ”€â”€ Cargo.toml             # Dependencies, release profile, .deb metadata
â”‚   â””â”€â”€ build.rs               # Windows resource compiler
â”œâ”€â”€ .github/workflows/main.yml # CI/CD: cargo build + installers + GitHub Release
â””â”€â”€ README.md
```

Legacy Tauri/React sources are preserved only in `MarkdownStudio_old_*.zip*` archives and are not part of the build.

## ğŸ§° Technologies

- **GPUI 0.3.0 + gpui-component 1.1.0** â€” native UI, no webview
- **pulldown-cmark** â€” Markdown parsing
- **docx-rs 0.4.22** â€” DOCX generation
- **printpdf 0.14.0** â€” PDF generation
- **rfd 0.18** â€” native file dialogs
- **Rust stable 1.100.1** â€” edition 2024
