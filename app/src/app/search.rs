//! Arama ve değiştirme mantığı ile arama çubuğu arayüzü.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Focusable, IntoElement, Window, div, px};
use gpui_component::input::Input;

use crate::i18n;
use crate::theme::Palette;

use super::{MarkdownApp, h};

impl MarkdownApp {
    pub(super) fn on_search_query_changed(&mut self, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            if query.is_empty() {
                state.close_search(cx);
            } else {
                state.set_search_query(query, self.search_case_insensitive, cx);
                state.next_search_match(cx);
            }
        });
        cx.notify();
    }

    pub(super) fn toggle_search(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.show_search = true;
        self.replace_mode = replace;
        let query = self.search_input.read(cx).value().to_string();
        if !query.is_empty() {
            self.editor.update(cx, |state, cx| {
                state.set_search_query(query, self.search_case_insensitive, cx);
            });
        }
        let focus = self.search_input.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_search = false;
        self.editor.update(cx, |state, cx| state.close_search(cx));
        let focus = self.editor.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub(super) fn search_next(&self, backwards: bool, cx: &mut Context<Self>) {
        let query = self.search_input.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            if !query.is_empty() {
                state.set_search_query(query.clone(), self.search_case_insensitive, cx);
            }
            if backwards {
                state.previous_search_match(cx);
            } else {
                state.next_search_match(cx);
            }
        });
        cx.notify();
    }

    pub(super) fn replace_one(&self, window: &mut Window, cx: &mut Context<Self>) {
        let replacement = self.replace_input.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            state.replace_current_search_match(&replacement, window, cx);
            state.next_search_match(cx);
        });
        cx.notify();
    }

    pub(super) fn replace_all(&self, window: &mut Window, cx: &mut Context<Self>) {
        let replacement = self.replace_input.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            state.replace_all_search_matches(&replacement, window, cx);
        });
        cx.notify();
    }

    pub(super) fn search_bar(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
        let s = i18n::tr(self.language);
        let match_label = self
            .editor
            .read(cx)
            .search_session()
            .matcher
            .label();
        let bg = h(p.bg_secondary);
        let border = h(p.border);

        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .px(px(12.))
            .py(px(6.))
            .bg(bg)
            .border_b(px(1.))
            .border_color(border)
            .child(
                div()
                    .w(px(220.))
                    .h(px(28.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(border)
                    .bg(h(p.bg_primary))
                    .child(Input::new(&self.search_input).appearance(false).bordered(false)),
            )
            .when(self.replace_mode, |el| {
                el.child(
                    div()
                        .w(px(220.))
                        .h(px(28.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(border)
                        .bg(h(p.bg_primary))
                        .child(Input::new(&self.replace_input).appearance(false).bordered(false)),
                )
            })
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(h(p.text_secondary))
                    .whitespace_nowrap()
                    .child(match_label),
            )
            .child(self.tool_icon_btn(
                cx,
                "btn-search-case",
                "icons/file-text.svg",
                s.tip_case_sensitive,
                !self.search_case_insensitive,
                p,
                |this, _window, cx| {
                    this.search_case_insensitive = !this.search_case_insensitive;
                    let q = this.search_input.read(cx).value().to_string();
                    if !q.is_empty() {
                        this.editor.update(cx, |state, cx| {
                            state.set_search_query(q, this.search_case_insensitive, cx);
                        });
                    }
                    cx.notify();
                },
            ))
            .child(self.tool_icon_btn(
                cx,
                "btn-search-prev",
                "icons/arrow-up.svg",
                s.tip_prev_match,
                false,
                p,
                |this, _window, cx| this.search_next(true, cx),
            ))
            .child(self.tool_icon_btn(
                cx,
                "btn-search-next",
                "icons/arrow-down.svg",
                s.tip_next_match,
                false,
                p,
                |this, _window, cx| this.search_next(false, cx),
            ))
            .when(self.replace_mode, |el| {
                el.child(self.tool_icon_btn(
                    cx,
                    "btn-replace-one",
                    "icons/replace.svg",
                    s.tip_replace_one,
                    false,
                    p,
                    |this, window, cx| this.replace_one(window, cx),
                ))
                .child(self.tool_icon_btn(
                    cx,
                    "btn-replace-all",
                    "icons/check-circle-2.svg",
                    s.tip_replace_all,
                    false,
                    p,
                    |this, window, cx| this.replace_all(window, cx),
                ))
            })
            .child(self.tool_icon_btn(
                cx,
                "btn-search-close",
                "icons/x.svg",
                s.tip_close,
                false,
                p,
                |this, window, cx| this.close_search(window, cx),
            ))
            .into_any_element()
    }
}
