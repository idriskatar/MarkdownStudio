//! Ferromark → HTML → TextView::html önizleme.
//! markdown-rs (0.02x) yerine Ferromark 4.1.0 parser kullanıyor.
//! Tıklanabilir linkler, seçim, tablo, kod bloğu stilleri korunuyor.

use ferromark::Allocator;
use ferromark::Parser;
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
    /// Bron metinle Ferromark parser'ı kullanarak HTML ve stilleri üretir.
    pub fn parse(source: &str, palette: &Palette, font_scale: f32, body_font: SharedString, mono_font: SharedString) -> Self {
        let arena = Allocator::for_source_len(source.len());
        match Parser::new(&arena, source).parse() {
            Ok(_doc) => {
                // Ferromark basit HTML çıktısı
                let html = ferromark::to_html(source).expect("ferromark parse failed");
                Self {
                    html,
                    style: RenderStyle {
                        palette: palette.clone(),
                        font_scale,
                        body_font,
                        mono_font,
                    },
                }
            }
            Err(_) => Self::default(),
        }
    }

    /// HTML'i görüntülemek için element oluştur.
    pub fn element(&self) -> AnyElement {
        // TextView::html ile HTML'i render et
        let text_view = TextView::html("preview", self.html.clone());
        // Boyut ayarları
        let text_size = px(15. * self.style.font_scale);
        // Metni içeren bir div wrap ile padding ekleyelim
        // Scrollbar'in altında content'in kalmaması için yat padding ekleyin
        div()
            .child(text_view)
            .text_size(text_size)
            .text_color(rgb(self.style.palette.text_primary))
            .font_family(self.style.body_font.clone())
            .paddings(px(20.)) // Scrollbar için padding - content'in scrollbar altında kalmaması için
            .into_any_element()
    }
}