//! Markdown Studio ana penceresi: durum yönetimi, yaşam döngüsü ve alt modüller.

mod actions;
mod modals;
mod search;
mod ui;

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, Entity, Focusable, Hsla, SharedString, Subscription, Window, WindowAppearance,
    hsla, rgb,
};
use gpui_component::Theme as GpuiTheme;
use gpui_component::input::{EditorState, InputEvent, InputState};

use crate::i18n::{self, Language};
use crate::preview::PreviewDoc;
use crate::theme::{self, ThemeMode};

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
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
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
    // Bölünmüş görünüm ayracı sürükleme durumu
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
        let base_dir = initial
            .file_path
            .as_deref()
            .and_then(|p| p.parent())
            .map(PathBuf::from);
        let mut app = Self {
            content: initial.content.clone(),
            preview_doc: PreviewDoc::parse(
                &initial.content,
                base_dir,
                &p,
                1.0,
                theme_global.font_family.clone(),
                mono,
            ),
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
            splitter_position: 0.5,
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
            |this: &mut Self, _: &Entity<InputState>, event: &InputEvent, _window, cx| match event {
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
                    let base_dir = app
                        .file_path
                        .as_deref()
                        .and_then(|p| p.parent())
                        .map(PathBuf::from);
                    app.preview_doc = PreviewDoc::parse(
                        &content,
                        base_dir,
                        &p,
                        app.font_scale,
                        theme_global.font_family.clone(),
                        theme_global.mono_font_family.clone(),
                    );
                }
                if app.stats_gen == stats_gen {
                    app.stats = compute_stats(&content, app.stats.line, app.stats.col);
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
}

impl Render for MarkdownApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_root(window, cx)
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_extension_adds_when_missing_and_preserves_existing() {
        assert_eq!(
            with_extension_if_missing(PathBuf::from("notes"), "md"),
            PathBuf::from("notes.md")
        );
        assert_eq!(
            with_extension_if_missing(PathBuf::from("notes.markdown"), "md"),
            PathBuf::from("notes.markdown")
        );
    }

    #[test]
    fn compute_stats_counts_unicode_chars_and_words() {
        let s = compute_stats("Merhaba dünya!\nİkinci satır", 2, 5);
        assert_eq!(s.words, 4);
        assert_eq!(s.chars, "Merhaba dünya!\nİkinci satır".chars().count());
        assert_eq!(s.line, 2);
        assert_eq!(s.col, 5);
    }
}
