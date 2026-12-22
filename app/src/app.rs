//! Markdown Studio ana penceresi: araç çubuğu, editör/önizleme, durum çubuğu,
//! ayarlar penceresi, dosya işlemleri ve dışa aktarma.

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Entity, Focusable as _, FontWeight, Hsla, IntoElement,
    MouseButton, MouseDownEvent, PathPromptOptions, SharedString, Subscription, Window,
    WindowAppearance, div, hsla, px, rgb, svg,
};
use gpui_component::Theme as GpuiTheme;
use gpui_component::input::{InputEvent, Textarea, TextareaState};
use gpui_component::text::TextView;

use crate::theme::{self, Palette, ThemeMode};

pub const APP_TITLE: &str = "Markdown Studio";

pub const DEFAULT_MD: &str = r#"# Markdown Studio'ya Hoş Geldiniz

Windows, macOS ve Linux destekli hızlı Markdown görüntüleyici ve düzenleyiciniz.

## Öne Çıkan Özellikler
- **Canlı Önizleme:** Yazdığınız anda biçimlendirilmiş çıktıyı görün.
- **Tema Desteği:** Ayarlar menüsünden Sistem, Açık, Koyu, Sepia veya Nord temalarını seçin.
- **Dosya İlişkilendirme:** `.md` dosyalarına çift tıkladığınızda doğrudan bu uygulamada açın.
- **PDF & DOCX Dışa Aktarma:** Ekstra program kurmadan belge çıktısı alın.

```rust
fn main() {
    println!("Merhaba Markdown Studio!");
}
```

| Özellik | Durum |
| :--- | :--- |
| Windows / macOS / Linux | Aktif |
| DOCX & PDF Dışa Aktarım | Aktif |
"#;

pub struct InitialState {
    pub content: String,
    pub file_path: Option<PathBuf>,
    pub theme: ThemeMode,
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

pub struct MarkdownApp {
    content: String,
    preview_content: String,
    preview_gen: u64,
    file_path: Option<PathBuf>,
    is_dirty: bool,
    view_mode: ViewMode,
    theme: ThemeMode,
    system_dark: bool,
    show_settings: bool,
    assoc_status: String,
    dialog: Option<DialogState>,
    editor: Entity<TextareaState>,
    ipc_rx: Option<Receiver<String>>,
    _subscriptions: Vec<Subscription>,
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

/// Kaydetme diyalogları için başlangıç klasörü.
fn default_directory() -> PathBuf {
    directories::UserDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."))
}

impl MarkdownApp {
    pub fn new(initial: InitialState, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let system_dark = is_dark_appearance(window.appearance());
        let editor = cx.new(|cx| {
            TextareaState::new(window, cx)
                .default_value(initial.content.clone())
                .placeholder("Markdown içeriğinizi buraya yazın...")
        });

        let mut app = Self {
            content: initial.content.clone(),
            preview_content: initial.content,
            preview_gen: 0,
            file_path: initial.file_path,
            is_dirty: false,
            view_mode: ViewMode::Split,
            theme: initial.theme,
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
            _subscriptions: Vec::new(),
        };

        let sub = cx.subscribe_in(
            &app.editor,
            window,
            |this: &mut Self, _: &Entity<TextareaState>, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    this.on_content_changed(window, cx);
                }
            },
        );
        app._subscriptions.push(sub);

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
        let name = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Adsız.md".to_string());
        let title = format!(
            "{}{} — {}",
            if self.is_dirty { "● " } else { "" },
            name,
            APP_TITLE
        );
        window.set_window_title(&title);
    }

    fn on_content_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.editor.read(cx).value().to_string();
        if self.content == text {
            return;
        }
        self.content = text;
        self.is_dirty = true;
        self.update_title(window);

        // Önizlemeyi kısa bir gecikmeyle güncelle (yazarken akıcı kalması için).
        self.preview_gen = self.preview_gen.wrapping_add(1);
        let generation = self.preview_gen;
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let _ = this.update_in(cx, |app, _window, cx| {
                if app.preview_gen == generation {
                    app.preview_content = app.content.clone();
                    cx.notify();
                }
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

    /// Devam etmeden önce kaydedilmemiş değişiklik onayı ister.
    /// `false` dönerse işlem ertelenir ve kullanıcı onayı beklenir.
    fn require_confirm(&mut self, action: DialogAction, cx: &mut Context<Self>) -> bool {
        if self.is_dirty {
            self.show_dialog(
                DialogLevel::Warning,
                APP_TITLE,
                "Kaydedilmemiş değişiklikler var. Devam ederseniz kaybolacaklar.",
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

    /// Pencere kapatılırken çağrılır: kirliyse onay modalı gösterir ve kapatmayı erteler.
    pub fn handle_window_close(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_dirty {
            self.show_dialog(
                DialogLevel::Warning,
                APP_TITLE,
                "Kaydedilmemiş değişiklikler var. Yine de kapatılsın mı?",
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
        self.preview_content = text;
        self.preview_gen = self.preview_gen.wrapping_add(1);
        self.file_path = path;
        self.is_dirty = false;
        self.update_title(window);
        cx.notify();
    }

    fn load_file(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match std::fs::read_to_string(&path) {
            Ok(text) => self.set_document(text, Some(path), window, cx),
            Err(e) => self.show_error(format!("Dosya okunamadı: {}", e), cx),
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
        // rfd'nin blocking diyaloğu GPUI'nin App borrow'unu yeniden almaya
        // çalışıp çökmeye neden oluyordu. GPUI'nin async API'sini kullanıyoruz.
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Dosya Aç".into()),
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
                Ok(Err(e)) => app.show_error(format!("Dosya seçilemedi: {}", e), cx),
                Err(_) => {}
            });
        })
        .detach();
    }

    fn save_to(&mut self, target: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        match std::fs::write(&target, self.content.as_bytes()) {
            Ok(()) => {
                self.file_path = Some(target);
                self.is_dirty = false;
                self.update_title(window);
                cx.notify();
            }
            Err(e) => self.show_error(format!("Kaydetme hatası: {}", e), cx),
        }
    }

    fn handle_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.file_path.clone() {
            self.save_to(path, window, cx);
            return;
        }
        let rx = cx.prompt_for_new_path(&default_directory(), Some("belge.md"));
        cx.spawn_in(window, async move |this, cx| {
            let result = rx.await;
            let _ = this.update_in(cx, |app, window, cx| match result {
                Ok(Ok(Some(path))) => {
                    app.save_to(with_extension_if_missing(path, "md"), window, cx)
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => app.show_error(format!("Kaydetme konumu alınamadı: {}", e), cx),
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
                    match crate::export::docx::markdown_to_docx(&content).and_then(|bytes| {
                        std::fs::write(&path, bytes)
                            .map_err(|e| format!("Dosya yazılamadı: {}", e))
                    }) {
                        Ok(()) => app.show_info("DOCX dosyası başarıyla kaydedildi.", cx),
                        Err(e) => app.show_error(format!("DOCX dönüştürme hatası: {}", e), cx),
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => app.show_error(format!("Kaydetme konumu alınamadı: {}", e), cx),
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
                    match crate::export::pdf::markdown_to_pdf(&content).and_then(|bytes| {
                        std::fs::write(&path, bytes)
                            .map_err(|e| format!("Dosya yazılamadı: {}", e))
                    }) {
                        Ok(()) => app.show_info("PDF dosyası başarıyla kaydedildi.", cx),
                        Err(e) => app.show_error(format!("PDF dönüştürme hatası: {}", e), cx),
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(e)) => app.show_error(format!("Kaydetme konumu alınamadı: {}", e), cx),
                Err(_) => {}
            });
        })
        .detach();
    }

    fn handle_register_assoc(&mut self, cx: &mut Context<Self>) {
        self.assoc_status = match crate::file_assoc::register() {
            Ok(msg) => msg,
            Err(e) => format!("Hata: {}", e),
        };
        cx.notify();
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
            .h(px(30.))
            .px(px(10.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .flex()
            .flex_none()
            .items_center()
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
            .h(px(32.))
            .w(px(132.))
            .rounded(px(6.))
            .border_1()
            .border_color(border)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .bg(bg)
            .text_color(fg)
            .hover(move |s| s.bg(hover_bg))
            .child(mode.label())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.set_theme(mode, window, cx);
            }))
            .into_any_element()
    }

    fn settings_modal(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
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

        let assoc_btn = self.tool_btn(
            cx,
            "btn-assoc",
            "icons/check-circle-2.svg",
            "Varsayılan Markdown Uygulaması Yap",
            false,
            true,
            p,
            |this, _, cx| this.handle_register_assoc(cx),
        );

        let assoc_status = self.assoc_status.clone();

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
                    .w(px(460.))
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
                            .mb(px(16.))
                            .border_b(px(1.))
                            .border_color(h(p.border))
                            .child(
                                div()
                                    .text_size(px(17.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Uygulama Ayarları"),
                            )
                            .child(close_btn),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .mb(px(18.))
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Görünüm Teması"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child("Arayüz ve Markdown önizleme renk şemasını seçin."),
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
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child("Dosya Türü İlişkilendirme"),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(h(p.text_secondary))
                                    .child(
                                        ".md, .markdown, .mdown ve .mkd uzantılı dosyaları Markdown Studio ile açılacak şekilde kaydeder. Windows'ta son seçimi sizin yapmanız gerekebilir.",
                                    ),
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
                    ),
            )
            .into_any_element()
    }

    fn dialog_modal(&self, cx: &mut Context<Self>, p: Palette) -> AnyElement {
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
            if state.buttons == DialogButtons::YesNo { "Evet" } else { "Tamam" },
            false,
            true,
            p,
            |this, window, cx| this.dialog_yes(window, cx),
        );
        let no_btn = self.tool_btn(
            cx,
            "btn-dialog-no",
            "icons/x.svg",
            "Hayır",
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

impl Render for MarkdownApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = theme::palette(self.theme, self.system_dark);
        let mono = GpuiTheme::global(cx).mono_font_family.clone();

        let file_name = self
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Adsız.md".to_string());
        let full_path = self
            .file_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Yerel Taslak".to_string());
        let words = self.content.split_whitespace().count();
        let chars = self.content.chars().count();

        let save_label = if self.is_dirty { "Kaydet*" } else { "Kaydet" };

        let btn_new = self.tool_btn(
            cx,
            "btn-new",
            "icons/file-text.svg",
            "Yeni",
            false,
            false,
            p,
            |this, window, cx| this.handle_new(window, cx),
        );
        let btn_open = self.tool_btn(
            cx,
            "btn-open",
            "icons/folder-open.svg",
            "Aç",
            false,
            false,
            p,
            |this, window, cx| this.handle_open(window, cx),
        );
        let btn_save = self.tool_btn(
            cx,
            "btn-save",
            "icons/save.svg",
            save_label,
            false,
            true,
            p,
            |this, window, cx| this.handle_save(window, cx),
        );
        let btn_editor = self.tool_btn(
            cx,
            "btn-editor",
            "icons/edit-3.svg",
            "Editör",
            self.view_mode == ViewMode::Editor,
            false,
            p,
            |this, _, cx| {
                this.view_mode = ViewMode::Editor;
                cx.notify();
            },
        );
        let btn_split = self.tool_btn(
            cx,
            "btn-split",
            "icons/columns.svg",
            "Bölünmüş",
            self.view_mode == ViewMode::Split,
            false,
            p,
            |this, _, cx| {
                this.view_mode = ViewMode::Split;
                cx.notify();
            },
        );
        let btn_preview = self.tool_btn(
            cx,
            "btn-preview",
            "icons/eye.svg",
            "Önizleme",
            self.view_mode == ViewMode::Preview,
            false,
            p,
            |this, _, cx| {
                this.view_mode = ViewMode::Preview;
                cx.notify();
            },
        );
        let btn_pdf = self.tool_btn(
            cx,
            "btn-pdf",
            "icons/printer.svg",
            "PDF",
            false,
            false,
            p,
            |this, window, cx| this.handle_export_pdf(window, cx),
        );
        let btn_docx = self.tool_btn(
            cx,
            "btn-docx",
            "icons/file-down.svg",
            "DOCX",
            false,
            false,
            p,
            |this, window, cx| this.handle_export_docx(window, cx),
        );
        let btn_settings = self.tool_btn(
            cx,
            "btn-settings",
            "icons/settings.svg",
            "Ayarlar",
            false,
            false,
            p,
            |this, _, cx| {
                this.show_settings = true;
                cx.notify();
            },
        );

        let toolbar = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(14.))
            .py(px(8.))
            .bg(h(p.bg_secondary))
            .border_b(px(1.))
            .border_color(h(p.border))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(btn_new)
                    .child(btn_open)
                    .child(btn_save)
                    .child(
                        div()
                            .max_w(px(260.))
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(13.))
                            .text_color(h(p.text_secondary))
                            .child(file_name),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(btn_editor)
                    .child(btn_split)
                    .child(btn_preview),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(btn_pdf)
                    .child(btn_docx)
                    .child(btn_settings),
            );

        let show_editor = matches!(self.view_mode, ViewMode::Split | ViewMode::Editor);
        let show_preview = matches!(self.view_mode, ViewMode::Split | ViewMode::Preview);

        let mut workspace = div().flex().flex_1().min_h(px(0.)).overflow_hidden();
        if show_editor {
            let editor_pane = div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .flex_col()
                .when(show_preview, |el| {
                    el.border_r(px(1.)).border_color(h(p.border))
                })
                .child(
                    div()
                        .size_full()
                        .px(px(20.))
                        .py(px(20.))
                        .font_family(mono)
                        .text_size(px(14.))
                        .child(
                            Textarea::new(&self.editor)
                                .appearance(false)
                                .bordered(false)
                                .h_full()
                                .w_full(),
                        ),
                );
            workspace = workspace.child(editor_pane);
        }
        if show_preview {
            let preview = div()
                .flex_1()
                .min_w(px(0.))
                .h_full()
                .flex()
                .justify_center()
                .px(px(32.))
                .py(px(24.))
                .bg(h(p.bg_primary))
                .child(
                    div().w_full().max_w(px(860.)).h_full().child(
                        TextView::markdown("preview", self.preview_content.clone())
                            .scrollable(true)
                            .selectable(true)
                            .text_size(px(15.))
                            .on_link_click(|url: &SharedString, _event, _window, cx| {
                                let href = url.to_string();
                                if href.starts_with("http://")
                                    || href.starts_with("https://")
                                    || href.starts_with("mailto:")
                                {
                                    cx.open_url(&href);
                                }
                            }),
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
                    .flex_none()
                    .child(format!("{} kelime • {} karakter", words, chars)),
            );

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(h(p.bg_primary))
            .text_color(h(p.text_primary))
            .child(toolbar)
            .child(workspace)
            .child(statusbar)
            .when(self.show_settings && self.dialog.is_none(), |el| {
                el.child(self.settings_modal(cx, p))
            })
            .when(self.dialog.is_some(), |el| el.child(self.dialog_modal(cx, p)))
    }
}

/// Seçili temayı gpui-component renklerine ve dolayısıyla Markdown önizlemesine uygular.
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
        c.table = bg;
        c.table_even = bg;
        c.table_head = bg2;
        c.table_head_foreground = fg;
        c.table_hover = bg2;
        c.table_active = bg3;
        c.table_active_border = accent;
        c.table_row_border = bd;
        c.title_bar = bg2;
        c.title_bar_border = bd;
        c.popover = bg;
        c.popover_foreground = fg;
        c.list = bg;
        c.list_hover = bg2;
        c.list_active = bg3;
        c.list_active_border = accent;
        c.list_even = bg;
        c.list_head = bg2;
        c.sidebar = bg2;
        c.sidebar_border = bd;
        c.sidebar_foreground = fg;
        c.scrollbar = bg;
        c.scrollbar_thumb = bd;
        c.scrollbar_thumb_hover = fg2;
        c.overlay = hsla(0., 0., 0., 0.5);
        c.status_bar = bg2;
        c.status_bar_border = bd;
        c.accordion = bg;
        c.group_box = bg;
        c.group_box_foreground = fg;
        c.tab_bar = bg2;
        c.tab = bg2;
        c.tab_active = bg;
        c.tab_foreground = fg2;
        c.tab_active_foreground = fg;
    });
}
