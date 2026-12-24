//! Araç çubuğu, çalışma alanı (editör / ayraç / önizleme), durum çubuğu ve kök görünüm.

use gpui::prelude::*;
use gpui::{
    AnyElement, ClickEvent, Context, ExternalPaths, Focusable, FontWeight, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, SharedString, Window,
    div, hsla, px, relative, svg,
};
use gpui_component::StyledExt;
use gpui_component::Theme as GpuiTheme;
use gpui_component::input::{Editor, Redo, Undo};
use gpui_component::scroll::ScrollableElement;
use gpui_component::tooltip::Tooltip;

use crate::i18n;
use crate::theme::{self, Palette, ThemeMode};

use super::{MarkdownApp, ViewMode, h};

impl MarkdownApp {
    pub(super) fn tool_icon_btn<F>(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        icon: &'static str,
        tip: &'static str,
        active: bool,
        p: Palette,
        f: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let accent = h(p.accent);
        let bg = if active {
            accent.opacity(0.25)
        } else {
            h(p.bg_primary)
        };
        let fg = if active { accent } else { h(p.text_primary) };
        let border = if active { accent } else { h(p.border) };
        let hover_bg = h(p.bg_tertiary);

        div()
            .id(id)
            .w(px(28.))
            .h(px(28.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .bg(bg)
            .text_color(fg)
            .hover(move |s| s.bg(hover_bg))
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
            .child(svg().path(icon).size(px(15.)).text_color(fg))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| f(this, window, cx)))
            .into_any_element()
    }

    pub(super) fn tool_btn<F>(
        &self,
        cx: &mut Context<Self>,
        id: &'static str,
        icon: &'static str,
        label: impl Into<SharedString>,
        active: bool,
        primary: bool,
        p: Palette,
        f: F,
    ) -> AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    {
        let accent = h(p.accent);
        let bg = if active || primary { accent } else { h(p.bg_primary) };
        let fg = if active || primary {
            hsla(0., 0., 1., 1.)
        } else {
            h(p.text_primary)
        };
        let border = if active || primary { accent } else { h(p.border) };
        let hover_bg = if primary {
            h(p.accent_hover)
        } else if active {
            accent
        } else {
            h(p.bg_tertiary)
        };

        div()
            .id(id)
            .h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .bg(bg)
            .text_color(fg)
            .hover(move |s| s.bg(hover_bg))
            .child(svg().path(icon).size(px(15.)).text_color(fg))
            .child(label.into())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| f(this, window, cx)))
            .into_any_element()
    }

    fn render_toolbar(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
        let s = i18n::tr(self.language);

        let btn_new = self.tool_icon_btn(
            cx, "btn-new", "icons/file-text.svg", s.tip_new, false, p,
            |this, window, cx| this.handle_new(window, cx),
        );
        let btn_open = self.tool_icon_btn(
            cx, "btn-open", "icons/folder-open.svg", s.tip_open, false, p,
            |this, window, cx| this.handle_open(window, cx),
        );
        let btn_recent = self.tool_icon_btn(
            cx, "btn-recent", "icons/history.svg", s.tip_recent, self.show_recent, p,
            |this, _window, cx| {
                this.show_recent = !this.show_recent;
                cx.notify();
            },
        );
        let btn_save = self.tool_icon_btn(
            cx, "btn-save", "icons/save.svg",
            if self.is_dirty { s.tip_save_dirty } else { s.tip_save },
            self.is_dirty, p,
            |this, window, cx| this.handle_save(window, cx),
        );
        let btn_save_as = self.tool_icon_btn(
            cx, "btn-save-as", "icons/save-as.svg", s.tip_save_as, false, p,
            |this, window, cx| this.handle_save_as(window, cx),
        );
        let btn_undo = self.tool_icon_btn(
            cx, "btn-undo", "icons/undo-2.svg", s.tip_undo, false, p,
            |this, window, cx| {
                let focus = this.editor.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                window.dispatch_action(Box::new(Undo), cx);
            },
        );
        let btn_redo = self.tool_icon_btn(
            cx, "btn-redo", "icons/redo-2.svg", s.tip_redo, false, p,
            |this, window, cx| {
                let focus = this.editor.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                window.dispatch_action(Box::new(Redo), cx);
            },
        );

        let btn_editor = self.tool_btn(
            cx, "btn-editor", "icons/edit-3.svg", s.view_editor,
            self.view_mode == ViewMode::Editor, false, p,
            |this, _, cx| { this.view_mode = ViewMode::Editor; cx.notify(); },
        );
        let btn_split = self.tool_btn(
            cx, "btn-split", "icons/columns.svg", s.view_split,
            self.view_mode == ViewMode::Split, false, p,
            |this, _, cx| { this.view_mode = ViewMode::Split; cx.notify(); },
        );
        let btn_preview = self.tool_btn(
            cx, "btn-preview", "icons/eye.svg", s.view_preview,
            self.view_mode == ViewMode::Preview, false, p,
            |this, _, cx| { this.view_mode = ViewMode::Preview; cx.notify(); },
        );
        let btn_lines = self.tool_icon_btn(
            cx, "btn-lines", "icons/list-ordered.svg", s.tip_line_numbers,
            self.show_line_numbers, p,
            |this, window, cx| {
                this.show_line_numbers = !this.show_line_numbers;
                this.editor.update(cx, |state, cx| {
                    state.set_line_number(this.show_line_numbers, window, cx)
                });
                cx.notify();
            },
        );
        let btn_wrap = self.tool_icon_btn(
            cx, "btn-wrap", "icons/wrap-text.svg", s.tip_word_wrap,
            self.soft_wrap, p,
            |this, window, cx| {
                this.soft_wrap = !this.soft_wrap;
                this.editor.update(cx, |state, cx| {
                    state.set_soft_wrap(this.soft_wrap, window, cx)
                });
                cx.notify();
            },
        );
        let btn_font_down = self.tool_icon_btn(
            cx, "btn-font-down", "icons/minus.svg", s.tip_font_down, false, p,
            |this, _, cx| {
                this.font_scale = (this.font_scale - 0.1).max(0.7);
                cx.notify();
            },
        );
        let btn_font_up = self.tool_icon_btn(
            cx, "btn-font-up", "icons/plus.svg", s.tip_font_up, false, p,
            |this, _, cx| {
                this.font_scale = (this.font_scale + 0.1).min(1.8);
                cx.notify();
            },
        );
        let theme_icon = if self.theme == ThemeMode::Dark {
            "icons/sun.svg"
        } else {
            "icons/moon.svg"
        };
        let btn_quick_theme = self.tool_icon_btn(
            cx, "btn-quick-theme", theme_icon, s.tip_quick_theme, false, p,
            |this, window, cx| this.toggle_quick_theme(window, cx),
        );
        let btn_focus = self.tool_icon_btn(
            cx,
            "btn-focus",
            if self.focus_mode { "icons/minimize-2.svg" } else { "icons/maximize-2.svg" },
            s.tip_focus_mode,
            self.focus_mode,
            p,
            |this, window, cx| {
                this.focus_mode = !this.focus_mode;
                let focus = this.editor.read(cx).focus_handle(cx);
                window.focus(&focus, cx);
                cx.notify();
            },
        );

        let btn_find = self.tool_icon_btn(
            cx, "btn-find", "icons/search.svg", s.tip_find, self.show_search, p,
            |this, window, cx| this.toggle_search(false, window, cx),
        );
        let btn_replace = self.tool_icon_btn(
            cx, "btn-replace", "icons/replace.svg", s.tip_replace,
            self.show_search && self.replace_mode, p,
            |this, window, cx| this.toggle_search(true, window, cx),
        );

        let btn_copy_html = self.tool_icon_btn(
            cx, "btn-copy-html", "icons/copy.svg", s.tip_copy_html, false, p,
            |this, _window, cx| {
                let mut html = String::new();
                pulldown_cmark::html::push_html(
                    &mut html,
                    pulldown_cmark::Parser::new(&this.content),
                );
                this.copy_to_clipboard(html, cx);
            },
        );
        let btn_copy_path = self.tool_icon_btn(
            cx, "btn-copy-path", "icons/file-code.svg", s.tip_copy_path, false, p,
            |this, _window, cx| {
                let fallback = i18n::tr(this.language).local_draft.to_string();
                let path = this
                    .file_path
                    .as_ref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or(fallback);
                this.copy_to_clipboard(path, cx);
            },
        );
        let btn_pdf = self.tool_btn(
            cx, "btn-pdf", "icons/printer.svg", "PDF", false, false, p,
            |this, window, cx| this.handle_export_pdf(window, cx),
        );
        let btn_docx = self.tool_btn(
            cx, "btn-docx", "icons/file-down.svg", "DOCX", false, false, p,
            |this, window, cx| this.handle_export_docx(window, cx),
        );
        let btn_settings = self.tool_icon_btn(
            cx, "btn-settings", "icons/settings.svg", s.tip_settings, false, p,
            |this, _, cx| { this.show_settings = true; cx.notify(); },
        );

        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(12.))
            .py(px(8.))
            .bg(h(p.bg_secondary))
            .border_b(px(1.))
            .border_color(h(p.border))
            .child(
                div()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(btn_new)
                    .child(btn_open)
                    .child(btn_recent)
                    .child(btn_save)
                    .child(btn_save_as)
                    .child(btn_undo)
                    .child(btn_redo)
                    .when(self.show_recent, |el| el.child(self.recent_popup(cx, p))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(btn_editor)
                    .child(btn_split)
                    .child(btn_preview)
                    .child(btn_lines)
                    .child(btn_wrap)
                    .child(btn_font_down)
                    .child(btn_font_up)
                    .child(btn_quick_theme)
                    .child(btn_focus),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .child(btn_find)
                    .child(btn_replace)
                    .child(btn_copy_html)
                    .child(btn_copy_path)
                    .child(btn_pdf)
                    .child(btn_docx)
                    .child(btn_settings),
            )
            .into_any_element()
    }

    fn render_workspace(&self, cx: &mut Context<Self>, p: Palette, mono: SharedString) -> AnyElement {
        let font_size = px(14. * self.font_scale);
        let show_editor = matches!(self.view_mode, ViewMode::Split | ViewMode::Editor);
        let show_preview = matches!(self.view_mode, ViewMode::Split | ViewMode::Preview);

        let mut workspace = div().flex().flex_1().min_h(px(0.)).overflow_hidden();
        if show_editor {
            let mut editor_pane = div().min_w(px(0.)).h_full().flex().flex_col();
            if show_preview {
                editor_pane = editor_pane
                    .w(relative(self.splitter_position))
                    .flex_none()
                    .border_r(px(1.))
                    .border_color(h(p.border));
            } else {
                editor_pane = editor_pane.flex_1();
            }
            let editor_pane = editor_pane.child(
                div()
                    .size_full()
                    .px(px(16.))
                    .py(px(16.))
                    .font_family(mono)
                    .text_size(font_size)
                    .child(
                        Editor::new(&self.editor)
                            .appearance(false)
                            .bordered(false)
                            .h_full()
                            .w_full(),
                    ),
            );
            workspace = workspace.child(editor_pane);
        }

        if show_editor && show_preview {
            let splitter_bg = if self.splitter_dragging {
                h(p.accent).opacity(0.4)
            } else {
                h(p.bg_secondary)
            };
            let splitter = div()
                .id("split-divider")
                .w(px(8.))
                .flex_none()
                .h_full()
                .bg(splitter_bg)
                .border_r(px(1.))
                .border_color(h(p.border))
                .cursor_col_resize()
                .hover(|s| s.bg(h(p.bg_tertiary)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, _window, cx| {
                        this.splitter_dragging = true;
                        this.splitter_drag_start_x = f32::from(event.position.x);
                        cx.notify();
                    }),
                );
            workspace = workspace.child(splitter);
        }

        if show_preview {
            let preview = div()
                .id("preview-scroll")
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .overflow_y_scrollbar()
                .bg(h(p.bg_primary))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .justify_center()
                        .px(px(32.))
                        .py(px(24.))
                        .child(
                            div()
                                .w_full()
                                .max_w(px(860.))
                                .paddings(px(20.))
                                .child(self.preview_doc.element(&p, self.font_scale)),
                        ),
                );
            workspace = workspace.child(preview);
        }

        workspace.into_any_element()
    }

    fn render_statusbar(&self, p: Palette) -> AnyElement {
        let s = i18n::tr(self.language);
        let full_path = self
            .file_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| s.local_draft.to_string());
        let file_size = self.content.len();
        let size_label = if file_size >= 1_000_000 {
            format!("{:.1} MB", file_size as f64 / 1_000_000.0)
        } else if file_size >= 1000 {
            format!("{:.1} KB", file_size as f64 / 1000.0)
        } else {
            format!("{} B", file_size)
        };
        let stats = self.stats;

        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(14.))
            .py(px(5.))
            .bg(h(p.bg_secondary))
            .border_t(px(1.))
            .border_color(h(p.border))
            .text_size(px(12.))
            .text_color(h(p.text_secondary))
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(full_path),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(14.))
                    .child(format!(
                        "{} {}, {} {}",
                        s.line_label, stats.line, s.col_label, stats.col
                    ))
                    .child(size_label)
                    .child(if self.is_dirty { s.unsaved } else { s.saved })
                    .child(format!(
                        "{} {} • {} {}",
                        stats.words, s.words_label, stats.chars, s.chars_label
                    ))
                    .child(format!("Markdown Studio v{}", env!("CARGO_PKG_VERSION"))),
            )
            .into_any_element()
    }

    pub(super) fn render_root(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = theme::palette(self.theme, self.system_dark);
        let mono = GpuiTheme::global(cx).mono_font_family.clone();

        let toolbar = self.render_toolbar(cx, p);
        let workspace = self.render_workspace(cx, p, mono);
        let statusbar = self.render_statusbar(p);

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(h(p.bg_primary))
            .text_color(h(p.text_primary))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if this.splitter_dragging {
                    let total_w = f32::from(window.viewport_size().width).max(1.0);
                    let pos_x = f32::from(event.position.x);
                    this.splitter_position = (pos_x / total_w).clamp(0.1, 0.9);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _window, cx| {
                    if this.splitter_dragging {
                        this.splitter_dragging = false;
                        cx.notify();
                    }
                }),
            )
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                if let Some(path) = paths.paths().first() {
                    this.open_file_from_path(path.clone(), window, cx);
                }
            }))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let k = event.keystroke.key.as_str();
                let ctrl = event.keystroke.modifiers.control || event.keystroke.modifiers.platform;
                let shift = event.keystroke.modifiers.shift;
                if ctrl {
                    match k {
                        "f" => { this.toggle_search(false, window, cx); return; }
                        "h" => { this.toggle_search(true, window, cx); return; }
                        "s" if shift => { this.handle_save_as(window, cx); return; }
                        "s" => { this.handle_save(window, cx); return; }
                        "o" => { this.handle_open(window, cx); return; }
                        "n" => { this.handle_new(window, cx); return; }
                        _ => {}
                    }
                }
                if k == "escape" {
                    if this.dialog.is_some() {
                        this.close_dialog(cx);
                    } else if this.show_search {
                        this.close_search(window, cx);
                    } else if this.show_recent {
                        this.show_recent = false;
                        cx.notify();
                    } else if this.focus_mode {
                        this.focus_mode = false;
                        cx.notify();
                    }
                }
            }))
            .when(!self.focus_mode, |el| el.child(toolbar))
            .when(self.show_search, |el| el.child(self.search_bar(cx, p)))
            .child(workspace)
            .when(!self.focus_mode, |el| el.child(statusbar))
            .when(self.show_settings && self.dialog.is_none(), |el| {
                el.child(self.settings_modal(cx, p))
            })
            .when(self.dialog.is_some(), |el| el.child(self.dialog_modal(cx, p)))
    }
}
