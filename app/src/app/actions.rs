//! Dosya işlemleri, diyalog yönetimi, dışa aktarım ve pano işlemleri.

use std::path::PathBuf;

use gpui::{Context, PathPromptOptions, SharedString, Window};
use gpui_component::Theme as GpuiTheme;

use crate::i18n;
use crate::preview::PreviewDoc;
use crate::theme;

use super::{
    APP_TITLE, DialogAction, DialogButtons, DialogLevel, DialogState, MarkdownApp, compute_stats,
    default_directory, save_recent, with_extension_if_missing,
};

impl MarkdownApp {
    pub(super) fn show_dialog(
        &mut self,
        level: DialogLevel,
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
        buttons: DialogButtons,
        action: DialogAction,
        cx: &mut Context<Self>,
    ) {
        self.dialog = Some(DialogState {
            level,
            title: title.into(),
            message: message.into(),
            buttons,
            action,
        });
        cx.notify();
    }

    pub(super) fn show_info(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.show_dialog(
            DialogLevel::Info,
            APP_TITLE,
            message,
            DialogButtons::Ok,
            DialogAction::None,
            cx,
        );
    }

    pub(super) fn show_error(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.show_dialog(
            DialogLevel::Error,
            APP_TITLE,
            message,
            DialogButtons::Ok,
            DialogAction::None,
            cx,
        );
    }

    pub(super) fn close_dialog(&mut self, cx: &mut Context<Self>) {
        self.dialog = None;
        cx.notify();
    }

    fn require_confirm(&mut self, action: DialogAction, cx: &mut Context<Self>) -> bool {
        if self.is_dirty {
            let msg = i18n::tr(self.language).confirm_unsaved_continue;
            self.show_dialog(
                DialogLevel::Warning,
                APP_TITLE,
                msg,
                DialogButtons::YesNo,
                action,
                cx,
            );
            false
        } else {
            true
        }
    }

    pub(super) fn dialog_yes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let action = self.dialog.take().map(|d| d.action);
        self.dialog = None;
        match action {
            Some(DialogAction::NewFile) => self.set_document(String::new(), None, window, cx),
            Some(DialogAction::OpenFile(path)) => self.load_file(path, window, cx),
            Some(DialogAction::CloseWindow) => cx.quit(),
            _ => {}
        }
        cx.notify();
    }

    pub fn handle_window_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_dirty {
            let msg = i18n::tr(self.language).confirm_unsaved_close;
            self.show_dialog(
                DialogLevel::Warning,
                APP_TITLE,
                msg,
                DialogButtons::YesNo,
                DialogAction::CloseWindow,
                cx,
            );
            false
        } else {
            cx.quit();
            true
        }
    }

    fn set_document(
        &mut self,
        text: String,
        path: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor
            .update(cx, |state, cx| state.set_value(text.clone(), window, cx));
        self.content = text.clone();
        let p = theme::palette(self.theme, self.system_dark);
        let theme_global = GpuiTheme::global(cx);
        let base_dir = path.as_deref().and_then(|p| p.parent()).map(PathBuf::from);
        self.preview_doc = PreviewDoc::parse(
            &text,
            base_dir,
            &p,
            self.font_scale,
            theme_global.font_family.clone(),
            theme_global.mono_font_family.clone(),
        );
        self.preview_gen = self.preview_gen.wrapping_add(1);
        self.stats = compute_stats(&text, 1, 1);
        self.stats_gen = self.stats_gen.wrapping_add(1);
        self.file_path = path.clone();
        self.is_dirty = false;
        self.update_title(window);
        if let Some(p) = path {
            self.remember_recent(p);
        }
        cx.notify();
    }

    fn remember_recent(&mut self, path: PathBuf) {
        self.recent_files.retain(|p| p != &path);
        self.recent_files.insert(0, path);
        self.recent_files.truncate(5);
        save_recent(&self.recent_files);
    }

    fn load_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match std::fs::read_to_string(&path) {
            Ok(text) => self.set_document(text, Some(path), window, cx),
            Err(e) => {
                let prefix = i18n::tr(self.language).file_read_error;
                self.show_error(format!("{}: {}", prefix, e), cx);
            }
        }
    }

    pub fn open_file_from_path(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.require_confirm(DialogAction::OpenFile(path.clone()), cx) {
            return;
        }
        self.load_file(path, window, cx);
    }

    pub(super) fn handle_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.require_confirm(DialogAction::NewFile, cx) {
            return;
        }
        self.set_document(String::new(), None, window, cx);
    }

    pub(super) fn handle_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let prompt = i18n::tr(self.language).open_file_prompt;
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = rx.await;
            let _ = this.update_in(cx, |app, window, cx| match result {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        app.open_file_from_path(path, window, cx);
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => {
                    let prefix = i18n::tr(app.language).file_pick_error;
                    app.show_error(format!("{}: {}", prefix, e), cx);
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    fn save_to(&mut self, target: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match std::fs::write(&target, self.content.as_bytes()) {
            Ok(()) => {
                self.preview_doc.base_dir = target.parent().map(PathBuf::from);
                self.file_path = Some(target.clone());
                self.is_dirty = false;
                self.update_title(window);
                self.remember_recent(target);
                cx.notify();
            }
            Err(e) => {
                let prefix = i18n::tr(self.language).save_error;
                self.show_error(format!("{}: {}", prefix, e), cx);
            }
        }
    }

    pub(super) fn handle_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.file_path.clone() {
            self.save_to(path, window, cx);
            return;
        }
        self.handle_save_as(window, cx);
    }

    pub(super) fn handle_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let suggested = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "belge.md".to_string());
        let start_dir = self
            .file_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(default_directory);
        let rx = cx.prompt_for_new_path(&start_dir, Some(&suggested));
        cx.spawn_in(window, async move |this, cx| {
            let result = rx.await;
            let _ = this.update_in(cx, |app, window, cx| match result {
                Ok(Ok(Some(path))) => {
                    app.save_to(with_extension_if_missing(path, "md"), window, cx)
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => {
                    let prefix = i18n::tr(app.language).save_path_error;
                    app.show_error(format!("{}: {}", prefix, e), cx);
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    pub(super) fn handle_export_docx(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.content.clone();
        let rx = cx.prompt_for_new_path(&default_directory(), Some("belge.docx"));
        cx.spawn_in(window, async move |this, cx| {
            let result = rx.await;
            let _ = this.update_in(cx, |app, _window, cx| match result {
                Ok(Ok(Some(path))) => {
                    let path = with_extension_if_missing(path, "docx");
                    let s = i18n::tr(app.language);
                    match crate::export::docx::markdown_to_docx(&content).and_then(|bytes| {
                        std::fs::write(&path, bytes)
                            .map_err(|e| format!("{}: {}", s.save_error, e))
                    }) {
                        Ok(()) => app.show_info(s.docx_saved, cx),
                        Err(e) => app.show_error(format!("{}: {}", s.docx_error, e), cx),
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => {
                    let prefix = i18n::tr(app.language).save_path_error;
                    app.show_error(format!("{}: {}", prefix, e), cx);
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    pub(super) fn handle_export_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let content = self.content.clone();
        let rx = cx.prompt_for_new_path(&default_directory(), Some("belge.pdf"));
        cx.spawn_in(window, async move |this, cx| {
            let result = rx.await;
            let _ = this.update_in(cx, |app, _window, cx| match result {
                Ok(Ok(Some(path))) => {
                    let path = with_extension_if_missing(path, "pdf");
                    let s = i18n::tr(app.language);
                    match crate::export::pdf::markdown_to_pdf(&content).and_then(|bytes| {
                        std::fs::write(&path, bytes)
                            .map_err(|e| format!("{}: {}", s.save_error, e))
                    }) {
                        Ok(()) => app.show_info(s.pdf_saved, cx),
                        Err(e) => app.show_error(format!("{}: {}", s.pdf_error, e), cx),
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => {
                    let prefix = i18n::tr(app.language).save_path_error;
                    app.show_error(format!("{}: {}", prefix, e), cx);
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    pub(super) fn handle_register_assoc(&mut self, cx: &mut Context<Self>) {
        self.assoc_status = match crate::file_assoc::register(self.language) {
            Ok(msg) => msg,
            Err(e) => format!("{}: {}", i18n::tr(self.language).error_prefix, e),
        };
        cx.notify();
    }

    pub(super) fn copy_to_clipboard(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.show_info(i18n::tr(self.language).copied_to_clipboard, cx);
    }
}
