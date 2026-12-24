//! Ferromark → HTML → TextView::html önizleme.
//! markdown-rs (0.02x) yerine Ferromark 4.1.0 parser kullanıyor.
//! Tıklanabilir linkler, seçim, tablo, kod bloğu stilleri korunuyor.

use gpui::prelude::*;
use gpui::{div, AnyElement, IntoElement, SharedString, rgb, px};
use gpui_component::StyledExt;
use gpui_component::text::TextView;
use crate::theme::Palette;

// Ferromark ile ayrıştırılmış HTML önizleme içeriği.
#[derive(Debug, Clone, Default)]
pub struct PreviewDoc {
    /// HTML içeriği (Ferromark tarafından üretilen).
    pub html: String,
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

impl PreviewDoc {
    /// Ham metni Ferromark parser'ı kullanarak HTML ve stillere dönüştürür.
    pub fn parse(source: &str, palette: &Palette, font_scale: f32, body_font: SharedString, mono_font: SharedString) -> Self {
        match ferromark::to_html(source) {
            Ok(html) => Self {
                html,
                style: RenderStyle {
                    palette: palette.clone(),
                    font_scale,
                    body_font,
                    mono_font,
                },
            },
            Err(_) => Self::default(),
        }
    }

    /// HTML'i görüntülemek için element oluştur.
    pub fn element(&self, palette: &Palette, font_scale: f32) -> AnyElement {
        let text_view = TextView::html("preview", self.html.clone());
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
        let doc = PreviewDoc::parse("# Hello\n\n**bold** and `code`", &LIGHT, 1.0, "sans".into(), "mono".into());
        assert!(doc.html.contains("<h1") && doc.html.contains("Hello</h1>"), "unexpected html: {}", doc.html);
        assert!(doc.html.contains("<strong>bold</strong>"), "unexpected html: {}", doc.html);
        assert!(doc.html.contains("<code>code</code>"), "unexpected html: {}", doc.html);
    }
}