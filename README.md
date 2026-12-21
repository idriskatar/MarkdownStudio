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
- **File association:** `.md`, `.markdown`, `.mdown`, `.mkd` (Windows registry, Linux `xdg-mime`, macOS instructions)
- **Unsaved-changes protection:** `●` indicator in the window title + confirmation on close
- **Word / character counter** in the status bar
- **Settings modal:** theme selection and file-association registration
- **Welcome content:** `DEFAULT_MD` shown on first launch

## 📦 Release (v1.0.1)

GitHub Actions builds the app directly with `cargo build --release` for Windows, macOS and Linux, then publishes the archives as a GitHub Release. No manual file upload is needed.

Download binaries from the **Releases** page:

| Platform | Archive |
|----------|---------|
| Windows x86_64 | `markdown-studio-v1.0.1-windows-x86_64.zip` |
| macOS aarch64 | `markdown-studio-v1.0.1-macos-aarch64.tar.gz` |
| Linux x86_64 | `markdown-studio-v1.0.1-linux-x86_64.tar.gz` |

## 🛠 Building from source

Requirements: Rust stable 1.100+ and platform GPUI dependencies (X11/Wayland dev libs on Linux).

```bash
# Development
cargo run --manifest-path app/Cargo.toml

# Release
cargo build --release --manifest-path app/Cargo.toml
# Binary: app/target/release/markdown-studio(.exe)
```

## 📁 Project structure

```
MarkdownStudio/
├── app/                     # Rust + GPUI application (the entire app)
│   ├── src/                 # main.rs, app.rs, theme.rs, ipc.rs,
│   │                        # settings.rs, file_assoc.rs, export/*
│   ├── assets/icons/        # App icons (.ico/.icns/.png + SVG toolbar icons)
│   ├── assets/fonts/        # Embedded font for PDF export
│   ├── Cargo.toml           # Dependencies + optimized release profile
│   ├── build.rs             # Windows icon + VERSIONINFO resource
│   └── resources/app.rc     # Windows resource script
├── .github/workflows/       # CI/CD: cargo build + GitHub Release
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
