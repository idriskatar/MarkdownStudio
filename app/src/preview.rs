//! Ferromark → HTML → TextView::html önizleme.
//! Uzak görseller (HTTP/HTTPS, img.shields.io, SVG rozetler), yerel göreli görseller,
//! data: URL'leri ve tablo içinde linkli görseller (`[![alt](img)](url)`) desteklenir.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use gpui::prelude::*;
use gpui::{
    AnyElement, Image, ImageFormat, ImageSource, IntoElement, Resource, SharedString, SharedUri,
    div, px, rgb,
};
use gpui_component::StyledExt;
use gpui_component::text::TextView;

use crate::theme::Palette;

// Ferromark ile ayrıştırılmış HTML önizleme içeriği.
#[derive(Debug, Clone, Default)]
pub struct PreviewDoc {
    /// HTML içeriği (Ferromark tarafından üretilen).
    pub html: String,
    /// Göreli yerel görsel yollarını çözümlemek için açık belgenin dizini.
    pub base_dir: Option<PathBuf>,
    /// Metin boyutları ve stiller için yardımcı bilgiler.
    pub style: RenderStyle,
}

#[derive(Debug, Clone, Default)]
pub struct RenderStyle {
    pub palette: Palette,
    pub font_scale: f32,
    pub body_font: SharedString,
    pub mono_font: SharedString,
}

/// `data:` URL'sini (PNG, JPEG, GIF, WebP, SVG dahil) GPUI `Image` nesnesine çözer.
fn decode_data_url(uri: &str) -> Option<Arc<Image>> {
    let rest = uri.strip_prefix("data:")?;
    let (meta, payload) = rest.split_once(',')?;
    let mime = meta.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    let format = match mime.as_str() {
        "image/png" => ImageFormat::Png,
        "image/jpeg" | "image/jpg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::Webp,
        "image/gif" => ImageFormat::Gif,
        "image/bmp" => ImageFormat::Bmp,
        "image/tiff" => ImageFormat::Tiff,
        "image/x-icon" | "image/vnd.microsoft.icon" => ImageFormat::Ico,
        "image/svg+xml" => ImageFormat::Svg,
        _ => return None,
    };

    let is_base64 = meta
        .split(';')
        .skip(1)
        .any(|part| part.trim().eq_ignore_ascii_case("base64"));

    let bytes = if is_base64 {
        let cleaned: String = payload.chars().filter(|c| !c.is_whitespace()).collect();
        base64::engine::general_purpose::STANDARD.decode(cleaned).ok()?
    } else {
        percent_decode(payload)
    };

    Some(Arc::new(Image::from_bytes(format, bytes)))
}

fn percent_decode(input: &str) -> Vec<u8> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    out
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Görsel URI'sini uzak URL, `data:` URL veya yerel dosya yoluna çözümler.
pub(crate) fn resolve_image_source(uri: &SharedUri, base_dir: Option<&Path>) -> ImageSource {
    let raw = uri.as_ref().trim();
    if raw.starts_with("http://") || raw.starts_with("https://") {
        return ImageSource::Resource(Resource::Uri(uri.clone()));
    }
    if raw.starts_with("data:") {
        if let Some(img) = decode_data_url(raw) {
            return ImageSource::Image(img);
        }
        return ImageSource::Resource(Resource::Uri(uri.clone()));
    }
    if let Some(file_rest) = raw.strip_prefix("file://") {
        let trimmed = file_rest.trim_start_matches("localhost");
        #[cfg(target_os = "windows")]
        let path_str = trimmed.strip_prefix('/').unwrap_or(trimmed);
        #[cfg(not(target_os = "windows"))]
        let path_str = trimmed;
        let decoded = String::from_utf8(percent_decode(path_str))
            .unwrap_or_else(|_| path_str.to_string());
        return ImageSource::Resource(Resource::Path(Arc::from(PathBuf::from(decoded))));
    }

    // Sorgu/parça eklerini (ör. `badge.svg?v=1`) yerel dosya yolundan ayır.
    let clean = raw.split(['?', '#']).next().unwrap_or(raw);
    let candidate = Path::new(clean);
    if candidate.is_absolute() {
        return ImageSource::Resource(Resource::Path(Arc::from(candidate.to_path_buf())));
    }
    if let Some(dir) = base_dir {
        let joined = dir.join(candidate);
        if joined.exists() {
            return ImageSource::Resource(Resource::Path(Arc::from(joined)));
        }
    }
    ImageSource::Resource(Resource::Path(Arc::from(candidate.to_path_buf())))
}

impl PreviewDoc {
    /// Ham metni Ferromark parser'ı kullanarak HTML ve stillere dönüştürür.
    pub fn parse(
        source: &str,
        base_dir: Option<PathBuf>,
        palette: &Palette,
        font_scale: f32,
        body_font: SharedString,
        mono_font: SharedString,
    ) -> Self {
        match ferromark::to_html_with_options(
            source,
            ferromark::ParserOptions::gfm(),
            ferromark::HtmlRendererOptions::default(),
        ) {
            Ok(html) => Self {
                html,
                base_dir,
                style: RenderStyle {
                    palette: *palette,
                    font_scale,
                    body_font,
                    mono_font,
                },
            },
            Err(_) => Self {
                base_dir,
                ..Self::default()
            },
        }
    }

    /// HTML'i görüntülemek için element oluştur.
    pub fn element(&self, palette: &Palette, font_scale: f32) -> AnyElement {
        let base_dir = self.base_dir.clone();
        let text_view = TextView::html("preview", self.html.clone())
            .image_source(move |uri| resolve_image_source(uri, base_dir.as_deref()));
        let text_size = px(15. * font_scale);
        div()
            .child(text_view)
            .text_size(text_size)
            .text_color(rgb(palette.text_primary))
            .font_family(self.style.body_font.clone())
            .paddings(px(20.))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::LIGHT;

    #[test]
    fn ferromark_parses_headings_and_inline_markup() {
        let doc = PreviewDoc::parse(
            "# Hello\n\n**bold** and `code`",
            None,
            &LIGHT,
            1.0,
            "sans".into(),
            "mono".into(),
        );
        assert!(
            doc.html.contains("<h1") && doc.html.contains("Hello</h1>"),
            "unexpected html: {}",
            doc.html
        );
        assert!(
            doc.html.contains("<strong>bold</strong>"),
            "unexpected html: {}",
            doc.html
        );
        assert!(
            doc.html.contains("<code>code</code>"),
            "unexpected html: {}",
            doc.html
        );
    }

    #[test]
    fn ferromark_parses_linked_svg_badges_inside_tables() {
        let md = "\
| Proje | Durum |
| :--- | :--- |
| CI | [![Build](https://img.shields.io/badge/build-passing-brightgreen)](https://example.com/ci) |
| Local | [![Badge](badge.svg)](https://example.com/badge) |
";
        let doc = PreviewDoc::parse(md, None, &LIGHT, 1.0, "sans".into(), "mono".into());
        assert!(doc.html.contains("<table>"), "missing table: {}", doc.html);
        assert!(
            doc.html.contains("<td") && doc.html.contains("<a href=\"https://example.com/ci\""),
            "missing linked cell: {}",
            doc.html
        );
        assert!(
            doc.html.contains("<img src=\"https://img.shields.io/badge/build-passing-brightgreen\" alt=\"Build\""),
            "linked remote badge missing in table: {}",
            doc.html
        );
        assert!(
            doc.html.contains("<a href=\"https://example.com/badge\"")
                && doc.html.contains("<img src=\"badge.svg\" alt=\"Badge\""),
            "linked local svg badge missing in table: {}",
            doc.html
        );
    }

    #[test]
    fn resolve_image_source_handles_remote_local_and_svg_data_url() {
        let remote: SharedUri = "https://img.shields.io/badge/rust-1.85-orange".into();
        assert!(matches!(
            resolve_image_source(&remote, None),
            ImageSource::Resource(Resource::Uri(_))
        ));

        let local: SharedUri = "badge.svg?raw=1".into();
        match resolve_image_source(&local, None) {
            ImageSource::Resource(Resource::Path(p)) => assert_eq!(p.as_ref(), Path::new("badge.svg")),
            _ => panic!("expected local path"),
        }

        let svg_data: SharedUri =
            "data:image/svg+xml;utf8,%3Csvg%20xmlns%3D%22http%3A%2F%2Fwww.w3.org%2F2000%2Fsvg%22%3E%3C%2Fsvg%3E"
                .into();
        assert!(matches!(
            resolve_image_source(&svg_data, None),
            ImageSource::Image(_)
        ));
    }
}
