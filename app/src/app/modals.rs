//! Ayarlar modalı, onay/bilgi diyalogu ve son dosyalar açılır menüsü.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, div,
    hsla, px,
};

use crate::i18n::{self, Language};
use crate::theme::{Palette, ThemeMode};

use super::{DialogButtons, DialogLevel, MarkdownApp, h};

impl MarkdownApp {
    fn theme_btn(
        &self,
        cx: &mut Context<Self>,
        mode: ThemeMode,
        active: bool,
        p: Palette,
    ) -> AnyElement {
        let s = i18n::tr(self.language);
        let label = match mode {
            ThemeMode::System => s.theme_system,
            ThemeMode::Light => s.theme_light,
            ThemeMode::Dark => s.theme_dark,
            ThemeMode::Sepia => "Sepia",
            ThemeMode::Nord => "Nord",
        };
        let accent = h(p.accent);
        let bg = if active { accent } else { h(p.bg_primary) };
        let fg = if active {
            hsla(0., 0., 1., 1.)
        } else {
            h(p.text_primary)
        };
        let border = if active { accent } else { h(p.border) };
        let hover_bg = if active { accent } else { h(p.bg_tertiary) };

        div()
            .id(("theme-btn", mode as usize))
            .h(px(30.))
            .w(px(136.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .bg(bg)
            .text_color(fg)
            .hover(move |s| s.bg(hover_bg))
            .child(label)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_theme(mode, window, cx);
            }))
            .into_any_element()
    }

    fn lang_btn(
        &self,
        cx: &mut Context<Self>,
        lang: Language,
        active: bool,
        p: Palette,
    ) -> AnyElement {
        let accent = h(p.accent);
        let bg = if active { accent } else { h(p.bg_primary) };
        let fg = if active {
            hsla(0., 0., 1., 1.)
        } else {
            h(p.text_primary)
        };
        let border = if active { accent } else { h(p.border) };
        let hover_bg = if active { accent } else { h(p.bg_tertiary) };

        div()
            .id(("lang-btn", lang as usize))
            .h(px(28.))
            .px(px(12.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .bg(bg)
            .text_color(fg)
            .hover(move |s| s.bg(hover_bg))
            .child(lang.label())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_language(lang, window, cx);
            }))
            .into_any_element()
    }

    pub(super) fn recent_popup(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
        let s = i18n::tr(self.language);
        let mut col = div()
            .absolute()
            .top(if self.show_search { px(74.) } else { px(42.) })
            .left(px(4.))
            .w(px(380.))
            .rounded(px(8.))
            .border_1()
            .border_color(h(p.border))
            .bg(h(p.bg_primary))
            .shadow_lg()
            .p(px(8.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .occlude()
            .child(
                div()
                    .px(px(8.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(h(p.text_secondary))
                    .child(s.recent_files),
            );

        if self.recent_files.is_empty() {
            col = col.child(
                div()
                    .px(px(8.))
                    .py(px(6.))
                    .text_size(px(12.))
                    .text_color(h(p.text_secondary))
                    .child(s.no_recent_files),
            );
        } else {
            for (i, path) in self.recent_files.iter().enumerate() {
                let path = path.clone();
                let label = path.to_string_lossy().into_owned();
                col = col.child(
                    div()
                        .id(("recent-file", i))
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(4.))
                        .text_size(px(12.))
                        .text_color(h(p.text_primary))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .cursor_pointer()
                        .hover(move |s| s.bg(h(p.bg_tertiary)))
                        .child(label)
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            this.show_recent = false;
                            this.open_file_from_path(path.clone(), window, cx);
                            cx.notify();
                        })),
                );
            }
        }
        col.into_any_element()
    }

    pub(super) fn settings_modal(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
        let s = i18n::tr(self.language);
        let close_btn = self.tool_btn(
            cx,
            "btn-settings-close",
            "icons/x.svg",
            "",
            false,
            false,
            p,
            |this, _, cx| {
                this.show_settings = false;
                cx.notify();
            },
        );

        let theme_btns: Vec<AnyElement> = ThemeMode::ALL
            .into_iter()
            .map(|t| self.theme_btn(cx, t, self.theme == t, p))
            .collect();

        let lang_btns: Vec<AnyElement> = Language::ALL
            .into_iter()
            .map(|l| self.lang_btn(cx, l, self.language == l, p))
            .collect();

        let assoc_btn = self.tool_btn(
            cx,
            "btn-assoc",
            "icons/check-circle-2.svg",
            s.assoc_btn,
            false,
            true,
            p,
            |this, _, cx| this.handle_register_assoc(cx),
        );

        let assoc_status = self.assoc_status.clone();
        let platform_name = match std::env::consts::OS {
            "windows" => "Windows",
            "macos" => "macOS",
            "linux" => "Linux",
            other => other,
        };
        let version_text = format!("Markdown Studio v{}", env!("CARGO_PKG_VERSION"));

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.5))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _window, cx| {
                    this.show_settings = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(500.))
                    .max_h(px(640.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(h(p.border))
                    .bg(h(p.bg_primary))
                    .p(px(20.))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .pb(px(10.))
                            .mb(px(14.))
                            .border_b(px(1.))
                            .border_color(h(p.border))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(s.settings_title),
                            )
                            .child(close_btn),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .mb(px(14.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(s.theme_section),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child(s.theme_desc),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(8.))
                                    .children(theme_btns),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .mb(px(14.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(s.language_section),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child(s.language_desc),
                            )
                            .child(
                                div()
                                    .mt(px(2.))
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(6.))
                                    .children(lang_btns),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(s.assoc_section),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child(s.assoc_desc),
                            )
                            .child(div().mt(px(2.)).child(assoc_btn))
                            .when(!assoc_status.is_empty(), |el| {
                                el.child(
                                    div()
                                        .mt(px(4.))
                                        .px(px(10.))
                                        .py(px(6.))
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(h(p.border))
                                        .bg(h(p.bg_secondary))
                                        .text_size(px(12.))
                                        .child(assoc_status),
                                )
                            }),
                    )
                    .child(
                        div()
                            .mt(px(14.))
                            .pt(px(12.))
                            .border_t(px(1.))
                            .border_color(h(p.border))
                            .flex()
                            .flex_col()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(s.about_section),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_primary))
                                    .child(version_text),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child(s.developer_label),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child(format!(
                                        "{}: {} • {}",
                                        s.platform_label, platform_name, s.license_label
                                    )),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn dialog_modal(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
        let s = i18n::tr(self.language);
        let state = self.dialog.as_ref().expect("dialog_modal called without dialog");
        let title_color = match state.level {
            DialogLevel::Info => h(p.accent),
            DialogLevel::Warning => h(p.accent_hover),
            DialogLevel::Error => h(p.accent),
        };

        let yes_btn = self.tool_btn(
            cx,
            "btn-dialog-yes",
            "icons/check-circle-2.svg",
            if state.buttons == DialogButtons::YesNo { s.yes } else { s.ok },
            false,
            true,
            p,
            |this, window, cx| this.dialog_yes(window, cx),
        );
        let no_btn = self.tool_btn(
            cx,
            "btn-dialog-no",
            "icons/x.svg",
            s.no,
            false,
            false,
            p,
            |this, _window, cx| this.close_dialog(cx),
        );

        let message = state.message.clone();
        let title = state.title.clone();
        let has_no = state.buttons == DialogButtons::YesNo;

        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(hsla(0., 0., 0., 0.5))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_this, _: &MouseDownEvent, _window, cx| cx.stop_propagation()),
            )
            .child(
                div()
                    .w(px(440.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(h(p.border))
                    .bg(h(p.bg_primary))
                    .p(px(22.))
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(title_color)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(h(p.text_primary))
                            .child(message),
                    )
                    .child(
                        div()
                            .mt(px(4.))
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .when(has_no, |el| el.child(no_btn))
                            .child(yes_btn),
                    ),
            )
            .into_any_element()
    }
}
