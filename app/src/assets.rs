//! Araç çubuğu ve ayarlar penceresi için gömülü SVG simgeler (lucide ikon seti).

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString};

macro_rules! icon_assets {
    ($($file:literal),* $(,)?) => {
        pub struct Assets;

        impl AssetSource for Assets {
            fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
                let bytes: Option<&'static [u8]> = match path {
                    $(concat!("icons/", $file) => Some(include_bytes!(concat!("../assets/icons/", $file))),)*
                    _ => None,
                };
                Ok(bytes.map(Cow::Borrowed))
            }

            fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
                Ok(Vec::new())
            }
        }
    };
}

icon_assets!(
    "check-circle-2.svg",
    "columns.svg",
    "edit-3.svg",
    "eye.svg",
    "file-down.svg",
    "file-text.svg",
    "folder-open.svg",
    "printer.svg",
    "save.svg",
    "settings.svg",
    "x.svg",
);

/// Pencere simgesi (yalnızca X11/Wayland'da kullanılır; Windows'ta exe kaynağı,
/// macOS'ta uygulama paketindeki .icns kullanılır).
#[cfg(target_os = "linux")]
pub fn window_icon() -> Option<std::sync::Arc<image::RgbaImage>> {
    let img = image::load_from_memory(include_bytes!("../assets/icons/icon.png")).ok()?;
    Some(std::sync::Arc::new(img.to_rgba8()))
}
