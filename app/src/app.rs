//! Markdown Studio ana penceresi: araç çubuğu, editör/önizleme, durum çubuğu,
//! arama/değiştirme, ayarlar penceresi, dosya işlemleri ve dışa aktarma.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, ExternalPaths, Focusable, FontWeight, Hsla,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PathPromptOptions, SharedString, Subscription, Window, WindowAppearance, div, hsla, px,
    relative, rgb, svg,
};
use gpui_component::Theme as GpuiTheme;
use gpui_component::StyledExt;
use gpui_component::scroll::ScrollableElement;
use gpui_component::tooltip::Tooltip;
use gpui_component::input::{
    Editor, EditorState, Input, InputEvent, InputState, Redo, Undo,
};
use crate::i18n::{self, Language};
use crate::preview::PreviewDoc;
use crate::theme::{self, Palette, ThemeMode};

pub const APP_TITLE: &str = "Markdown Studio";

pub const DEFAULT_MD: &str = "# Markdown Studio'ya Hoş Geldiniz\n\nWindows, macOS ve Linux destekli hızlı Markdown görüntüleyici ve düzenleyiciz.\n\n## Öne Çıkan Özellikler\n- **Canlı Önizleme:** Yazdığınız anda biçimlendirilmiş çıktıyı görün.\n- **Tema Desteği:** Ayarlar menüsünden Sistem, Açık, Koyu, Sepia veya Nord temalarını seçin.\n- **Dosya İlişkilendirme:** `.md` dosyalarına çift tıkladığınızda doğrudan bu uygulamada açın.\n- **PDF & DOCX Dışa Aktarma:** Ekstra program kurmadan belge çıktısı alın.\n\n```rust\nfn main() {\n    println!(\"Merhaba Markdown Studio!\");\n}\n```\n\n| Özellik | Durum |\n| :--- | :--- |\n| Windows / macOS / Linux | Aktif | \n| DOCX & PDF Dışa Aktarım | Aktif | \n| | |";

pub struct InitialState {
    pub content: String,
    pub file_path: Option<PathBuf>,
    pub theme: ThemeMode,
    pub language: Language,
    pub ipc_rx: Option<Receiver<String>>,
    pub startup_error: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Split,
    Editor,
    Preview,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogLevel {
    Info,
    Warning,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DialogButtons {
    Ok,
    YesNo,
}

#[derive(Clone)]
enum DialogAction {
    None,
    NewFile,
    OpenFile(PathBuf),
    CloseWindow,
}

struct DialogState {
    level: DialogLevel,
    title: SharedString,
    message: SharedString,
    buttons: DialogButtons,
    action: DialogAction,
}

/// Durum çubuğu istatistikleri: büyük dosyalarda her karede hesaplanmaz,
/// yalnızca içerik değiştiğinde gecikmeli olarak güncellenir.
#[derive(Clone, Copy, Default)]
struct TextStats {
    words: usize,
    chars: usize,
    line: usize,
    col: usize,
}

pub struct MarkdownApp {
    content: String,
    preview_doc: PreviewDoc,
    preview_gen: u64,
    stats_gen: u64,
    stats: TextStats,
    file_path: Option<PathBuf>,
    is_dirty: bool,
    view_mode: ViewMode,
    theme: ThemeMode,
    language: Language,
    system_dark: bool,
    show_settings: bool,
    assoc_status: String,
    dialog: Option<DialogState>,
    editor: Entity<EditorState>,
    ipc_rx: Option<Receiver<String>>,
    // Araç çubuğu / düzenleme özellikleri
    show_search: bool,
    replace_mode: bool,
    search_case_insensitive: bool,
    search_input: Entity<InputState>,
    replace_input: Entity<InputState>,
    show_line_numbers: bool,
    soft_wrap: bool,
    font_scale: f32,
    focus_mode: bool,
    show_recent: bool,
    recent_files: Vec<PathBuf>,
    _subscriptions: Vec<Subscription>,
    // Bölünmüş görünüm ayracı çekmegi
    splitter_dragging: bool,
    splitter_drag_start_x: f32,
    splitter_position: f32, // 0.0 = editor tam, 1.0 = preview tam
}

fn h(hex: u32) -> Hsla {
    rgb(hex).into()
}

pub fn is_dark_appearance(appearance: WindowAppearance) -> bool {
    matches!(appearance, WindowAppearance::Dark | WindowAppearance::VibrantDark)
}

fn with_extension_if_missing(mut path: PathBuf, ext: &str) -> PathBuf {
    if path.extension().is_none() {
        path.set_extension(ext);
    }
    path
}

fn default_directory() -> PathBuf {
    directories::UserDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn compute_stats(text: &str, line: usize, col: usize) -> TextStats {
    TextStats {
        words: text.split_whitespace().count(),
        chars: text.chars().count(),
        line,
        col,
    }
}

fn recent_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("com", "MarkdownStudio", "MarkdownStudio")
        .map(|dirs| dirs.config_dir().join("recent.json"))
}

fn load_recent() -> Vec<PathBuf> {
    recent_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| serde_json::from_str::<Vec<String>>(&s).ok())
        .map(|v| v.into_iter().map(PathBuf::from).filter(|p| p.is_file()).collect())
        .unwrap_or_default()
}

fn save_recent(files: &[PathBuf]) {
    if let Some(path) = recent_path() {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let list: Vec<String> = files.iter().map(|p| p.to_string_lossy().into_owned()).collect();
        if let Ok(json) = serde_json::to_string_pretty(&list) {
            let _ = std::fs::write(path, json);
        }
    }
}

impl MarkdownApp {
    pub fn new(initial: InitialState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let s = i18n::tr(initial.language);
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .default_value(initial.content.clone())
                .placeholder(s.editor_placeholder)
        });
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(s.search_placeholder));
        let replace_input = cx.new(|cx| InputState::new(window, cx).placeholder(s.replace_placeholder));

        let system_dark = is_dark_appearance(window.appearance());
        let p = theme::palette(initial.theme, system_dark);
        let theme_global = GpuiTheme::global(cx);
        let mono = theme_global.mono_font_family.clone();
        let stats = compute_stats(&initial.content, 1, 1);
        let mut app = Self {
            content: initial.content.clone(),
            preview_doc: PreviewDoc::parse(&initial.content, &p, 1.0, theme_global.font_family.clone(), mono.clone()),
            preview_gen: 0,
            stats_gen: 0,
            stats,
            file_path: initial.file_path,
            is_dirty: false,
            view_mode: ViewMode::Split,
            theme: initial.theme,
            language: initial.language,
            system_dark,
            show_settings: false,
            assoc_status: String::new(),
            dialog: initial.startup_error.map(|message| DialogState {
                level: DialogLevel::Error,
                title: APP_TITLE.into(),
                message: message.into(),
                buttons: DialogButtons::Ok,
                action: DialogAction::None,
            }),
            editor,
            ipc_rx: initial.ipc_rx,
            show_search: false,
            replace_mode: false,
            search_case_insensitive: true,
            search_input,
            replace_input,
            show_line_numbers: true,
            soft_wrap: true,
            font_scale: 1.0,
            focus_mode: false,
            show_recent: false,
            recent_files: load_recent(),
            _subscriptions: Vec::new(),
            splitter_dragging: false,
            splitter_drag_start_x: 0.0,
            splitter_position: 0.5, // Varsayılan: %50 % %50 böle
        };

        let sub = cx.subscribe_in(
            &app.editor,
            window,
            |this: &mut Self, _: &Entity<EditorState>, event: &InputEvent, window, cx| {
                match event {
                    InputEvent::Change => this.on_content_changed(window, cx),
                    InputEvent::Focus => this.update_cursor_stats(cx),
                    _ => {}
                }
            },
        );
        app._subscriptions.push(sub);

        let search_sub = cx.subscribe_in(
            &app.search_input,
            window,
            |this: &mut Self, _: &Entity<InputState>, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.on_search_query_changed(cx),
                InputEvent::PressEnter { .. } => this.search_next(false, cx),
                _ => {}
            },
        );
        app._subscriptions.push(search_sub);

        let replace_sub = cx.subscribe_in(
            &app.replace_input,
            window,
            |this: &mut Self, _: &Entity<InputState>, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    this.replace_one(window, cx);
                }
            },
        );
        app._subscriptions.push(replace_sub);

        let appearance_sub = cx.observe_window_appearance(window, |this, window, cx| {
            this.on_system_appearance(window, cx);
        });
        app._subscriptions.push(appearance_sub);

        let focus = app.editor.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        app.update_title(window);

        // İkincil örneklerden gelen dosya yollarını arka planda dinle.
        if let Some(rx) = app.ipc_rx.take() {
            cx.spawn_in(window, async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(250))
                        .await;
                    let mut messages = Vec::new();
                    while let Ok(msg) = rx.try_recv() {
                        messages.push(msg);
                    }
                    if messages.is_empty() {
                        continue;
                    }
                    let updated = this.update_in(cx, |app, window, cx| {
                        for msg in messages {
                            if msg == crate::ipc::FOCUS_REQUEST {
                                window.activate_window();
                                cx.activate(true);
                            } else {
                                app.open_file_from_path(PathBuf::from(msg), window, cx);
                            }
                        }
                    });
                    if updated.is_err() {
                        break;
                    }
                }
            })
            .detach();
        }

        app
    }

    pub fn theme(&self) -> ThemeMode {
        self.theme
    }

    pub fn system_dark(&self) -> bool {
        self.system_dark
    }

    fn update_title(&self, window: &mut Window) {
        let untitled = i18n::tr(self.language).untitled;
        let name = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| untitled.to_string());
        let title = format!(
            "{}{} — {}",
            if self.is_dirty { "● " } else { "" },
            name,
            APP_TITLE
        );
        window.set_window_title(&title);
    }

    fn update_cursor_stats(&mut self, cx: &mut Context<Self>) {
        let pos = self.editor.read(cx).cursor_position();
        self.stats.line = pos.line as usize + 1;
        self.stats.col = pos.character as usize + 1;
    }

    fn on_content_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        if self.content == text {
            self.update_cursor_stats(cx);
            return;
        }
        self.content = text;
        self.is_dirty = true;
        self.update_title(window);
        self.update_cursor_stats(cx);

        // Önizleme ve istatistikler gecikmeli güncellenir: büyük dosyalarda
        // her tuş vuruşunda tüm metni taramak UI'ı yavaşlatmaz.
        self.preview_gen = self.preview_gen.wrapping_add(1);
        let preview_gen = self.preview_gen;
        let stats_gen = {
            self.stats_gen = self.stats_gen.wrapping_add(1);
            self.stats_gen
        };
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let _ = this.update_in(cx, |app, _window, cx| {
                let content = app.content.clone();
                let p = theme::palette(app.theme, app.system_dark);
                let theme_global = GpuiTheme::global(cx);
                if app.preview_gen == preview_gen {
                    app.preview_doc = PreviewDoc::parse(&content, &p, app.font_scale, theme_global.font_family.clone(), theme_global.mono_font_family.clone());
                }
                if app.stats_gen == stats_gen {
                    app.stats = compute_stats(
                        &content,
                        app.stats.line,
                        app.stats.col,
                    );
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn on_system_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dark = is_dark_appearance(window.appearance());
        if dark != self.system_dark {
            self.system_dark = dark;
            if self.theme == ThemeMode::System {
                apply_palette(self.theme, dark, cx);
                cx.notify();
            }
        }
    }

    fn set_theme(&mut self, mode: ThemeMode, window: &mut Window, cx: &mut Context<Self>) {
        self.theme = mode;
        crate::settings::save_theme(mode);
        self.system_dark = is_dark_appearance(window.appearance());
        apply_palette(mode, self.system_dark, cx);
        cx.notify();
    }

    fn toggle_quick_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = if self.theme == ThemeMode::Dark {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        };
        self.set_theme(next, window, cx);
    }

    fn set_language(&mut self, lang: Language, window: &mut Window, cx: &mut Context<Self>) {
        self.language = lang;
        crate::settings::save_language(lang);
        self.update_title(window);
        cx.notify();
    }

    fn show_dialog(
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

    fn show_info(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.show_dialog(DialogLevel::Info, APP_TITLE, message, DialogButtons::Ok, DialogAction::None, cx);
    }

    fn show_error(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.show_dialog(DialogLevel::Error, APP_TITLE, message, DialogButtons::Ok, DialogAction::None, cx);
    }

    fn close_dialog(&mut self, cx: &mut Context<Self>) {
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

    fn dialog_yes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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
        self.preview_doc = PreviewDoc::parse(&text, &p, self.font_scale, theme_global.font_family.clone(), theme_global.mono_font_family.clone());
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

    fn handle_new(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.require_confirm(DialogAction::NewFile, cx) {
            return;
        }
        self.set_document(String::new(), None, window, cx);
    }

    fn handle_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn handle_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.file_path.clone() {
            self.save_to(path, window, cx);
            return;
        }
        self.handle_save_as(window, cx);
    }

    fn handle_save_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn handle_export_docx(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn handle_export_pdf(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    fn handle_register_assoc(&mut self, cx: &mut Context<Self>) {
        self.assoc_status = match crate::file_assoc::register() {
            Ok(msg) => msg,
            Err(e) => format!("{}: {}", i18n::tr(self.language).error_prefix, e),
        };
        cx.notify();
    }

    // ---------- Arama / Değiştirme ----------

    fn on_search_query_changed(&mut self, cx: &mut Context<Self>) {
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

    fn toggle_search(&mut self, replace: bool, window: &mut Window, cx: &mut Context<Self>) {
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

    fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_search = false;
        self.editor.update(cx, |state, cx| state.close_search(cx));
        let focus = self.editor.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    fn search_next(&self, backwards: bool, cx: &mut Context<Self>) {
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

    fn replace_one(&self, window: &mut Window, cx: &mut Context<Self>) {
        let replacement = self.replace_input.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            state.replace_current_search_match(&replacement, window, cx);
            state.next_search_match(cx);
        });
        cx.notify();
    }

    fn replace_all(&self, window: &mut Window, cx: &mut Context<Self>) {
        let replacement = self.replace_input.read(cx).value().to_string();
        self.editor.update(cx, |state, cx| {
            state.replace_all_search_matches(&replacement, window, cx);
        });
        cx.notify();
    }

    fn copy_to_clipboard(&mut self, text: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
        self.show_info(i18n::tr(self.language).copied_to_clipboard, cx);
    }

    // ---------- UI bileşenleri ----------

    fn tool_icon_btn<F>(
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

    fn tool_btn<F>(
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

    fn recent_popup(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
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

    fn search_bar(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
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
                |this, window, cx| {
                    this.search_case_insensitive = !this.search_case_insensitive;
                    let q = this.search_input.read(cx).value().to_string();
                    if !q.is_empty() {
                        this.editor.update(cx, |state, cx| {
                            state.set_search_query(q, this.search_case_insensitive, cx);
                        });
                    }
                    let _ = window;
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

    fn settings_modal(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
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
                                    .child(format!("{}: {} • {}", s.platform_label, platform_name, s.license_label)),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn dialog_modal(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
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

    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = i18n::tr(self.language);
        let p = theme::palette(self.theme, self.system_dark);
        let theme_global = GpuiTheme::global(cx);
        let mono = theme_global.mono_font_family.clone();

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
        let font_size = px(14. * self.font_scale);

        // ---------- Araç çubuğu: 4 grup ----------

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
                this.editor.update(cx, |state, cx| state.set_line_number(this.show_line_numbers, window, cx));
                cx.notify();
            },
        );
        let btn_wrap = self.tool_icon_btn(
            cx, "btn-wrap", "icons/wrap-text.svg", s.tip_word_wrap,
            self.soft_wrap, p,
            |this, window, cx| {
                this.soft_wrap = !this.soft_wrap;
                this.editor.update(cx, |state, cx| state.set_soft_wrap(this.soft_wrap, window, cx));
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
        let theme_icon = if self.theme == ThemeMode::Dark { "icons/sun.svg" } else { "icons/moon.svg" };
        let btn_quick_theme = self.tool_icon_btn(
            cx, "btn-quick-theme", theme_icon, s.tip_quick_theme, false, p,
            |this, window, cx| this.toggle_quick_theme(window, cx),
        );
        let btn_focus = self.tool_icon_btn(
            cx, "btn-focus",
            if self.focus_mode { "icons/minimize-2.svg" } else { "icons/maximize-2.svg" },
            s.tip_focus_mode, self.focus_mode, p,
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
                pulldown_cmark::html::push_html(&mut html, pulldown_cmark::Parser::new(&this.content));
                this.copy_to_clipboard(html, cx);
            },
        );
        let btn_copy_path = self.tool_icon_btn(
            cx, "btn-copy-path", "icons/file-code.svg", s.tip_copy_path, false, p,
            |this, _window, cx| {
                let fallback = i18n::tr(this.language).local_draft.to_string();
                let path = this.file_path.as_ref()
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

        let toolbar = div()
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
            );

        let show_editor = matches!(self.view_mode, ViewMode::Split | ViewMode::Editor);
        let show_preview = matches!(self.view_mode, ViewMode::Split | ViewMode::Preview);

        let mut workspace = div().flex().flex_1().min_h(px(0.)).overflow_hidden();
        if show_editor {
            let mut editor_pane = div()
                .min_w(px(0.))
                .h_full()
                .flex()
                .flex_col();
            if show_preview {
                editor_pane = editor_pane
                    .w(relative(self.splitter_position))
                    .flex_none()
                    .border_r(px(1.))
                    .border_color(h(p.border));
            } else {
                editor_pane = editor_pane.flex_1();
            }
            let editor_pane = editor_pane
                .child(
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
        // Bölünmüş görünüm ayracı (splitter)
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

        let statusbar = div()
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
                    .child(format!("{} {}, {} {}", s.line_label, stats.line, s.col_label, stats.col))
                    .child(size_label)
                    .child(if self.is_dirty { s.unsaved } else { s.saved })
                    .child(format!("{} {} • {} {}", stats.words, s.words_label, stats.chars, s.chars_label))
                    .child(format!("Markdown Studio v{}", env!("CARGO_PKG_VERSION"))),
            );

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

// ---------- Render implementasyonu ----------

impl Render for MarkdownApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render(window, cx)
    }
}

// ---------- Uygulama renk paleti ----------

pub fn apply_palette(mode: ThemeMode, system_dark: bool, cx: &mut App) {
    let pal = theme::palette(mode, system_dark);
    let gpui_mode = pal.gpui_mode();
    if GpuiTheme::global(cx).mode != gpui_mode {
        GpuiTheme::change(gpui_mode, None, cx);
    }

    GpuiTheme::update(cx, |t| {
        let bg = h(pal.bg_primary);
        let bg2 = h(pal.bg_secondary);
        let bg3 = h(pal.bg_tertiary);
        let fg = h(pal.text_primary);
        let fg2 = h(pal.text_secondary);
        let bd = h(pal.border);
        let accent = h(pal.accent);
        let accent_hover = h(pal.accent_hover);
        let white = hsla(0., 0., 1., 1.);

        let c = &mut t.colors;
        c.background = bg;
        c.foreground = fg;
        c.border = bd;
        c.muted = h(pal.code_bg);
        c.muted_foreground = fg2;
        c.accent = bg3;
        c.accent_foreground = fg;
        c.primary = accent;
        c.primary_foreground = white;
        c.primary_hover = accent_hover;
        c.primary_active = accent_hover;
        c.secondary = bg2;
        c.secondary_foreground = fg;
        c.secondary_hover = bg3;
        c.secondary_active = bg3;
        c.link = accent;
        c.link_hover = accent_hover;
        c.link_active = accent_hover;
        c.selection = accent.opacity(0.3);
        c.caret = accent;
        c.input = bd;
        c.ring = accent;
        c.overlay = hsla(0., 0., 0., 0.5);
        c.status_bar = bg2;
        c.status_bar_border = bd;
    });
}