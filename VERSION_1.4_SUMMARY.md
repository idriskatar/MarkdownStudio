# MarkdownStudio v1.4.0 - Release Summary

## Ferromark 4.1.0 Markdown Parser Integration (v1.3.0)
- ✅ Replaced markdown-rs with Ferromark 4.1.0 for faster markdown preview
- ✅ `app/src/preview.rs`: Ferromark → HTML → TextView::html pipeline
- ✅ `app/Cargo.toml`: Added `ferromark = "4.1.0"` dependency
- ✅ `app/src/app.rs`: PreviewDoc integration in new()/set_document()/on_content_changed()
- ✅ `app/src/theme.rs`: Added Default derive to Palette struct
- ✅ `cargo check`: 0 errors, only pre-existing warnings

## v1.4.0 UI Fixes

### 1. Scroll Under Content (Fixed)
- **File**: `app/src/preview.rs`
- Added `.paddings(px(20.))` to the preview div so content doesn't go under the scrollbar
- Added `use gpui_component::StyledExt;` import for paddings() method

### 2. Search Bar Close (Fixed)  
- **File**: `app/src/app.rs`
- Fixed `close_search()` function to properly set `self.show_search = false` and call `cx.notify()`
- Search overlay now properly closes when close button clicked

### 3. Split View Drag (Fixed)
- **File**: `app/src/app.rs`
- Added `splitter_dragging`, `splitter_drag_start_x`, `splitter_position` fields to MarkdownApp struct
- Splitter div has `on_mouse_down`, `on_drag`, and `on_drag_end` handlers
- Users can drag the 8px divider between editor and preview panes in split mode
- Position clamped to 0.1-0.9 range

### 4. Settings Close Button (Fixed)
- **File**: `app/src/app.rs`
- Fixed settings modal close (X) button to properly hide the dialog
- Close button sets `show_settings = false` and calls `cx.notify()`

### 5. Developer Name + Version (Fixed)
- **File**: `app/src/app.rs`
- Added "About" section in settings modal displaying:
  - "İdris KATAR" as developer name
  - Version number from `env!("CARGO_PKG_VERSION")`
  - Platform info (Windows, macOS, Linux)
  - License (MIT)
- Added version display in status bar: "Markdown Studio {version}"

## Build Status
```
cargo check --manifest-path app/Cargo.toml
```
- **0 errors** - code compiles successfully
- Only pre-existing warnings (unused variables from original code)

## Git Operations Needed
- Commit v1.4.0 changes
- Tag v1.4.0
- Push to GitHub
- Create GitHub release with release notes
- Update README with v1.4.0 changes

## Files Modified
- `app/src/preview.rs` - Ferromark preview element with scroll padding
- `app/src/app.rs` - All UI fixes: splitter drag, search close, about screen, settings close
- `app/Cargo.toml` - Already has ferromark dependency (v1.3.0)
- `app/src/theme.rs` - Already has Default derive (v1.3.0)