#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod export;
mod file_assoc;
mod ipc;
mod settings;
mod theme;

use std::path::PathBuf;
use std::sync::mpsc;

use gpui::{
    App, AppContext as _, Bounds, TaskExt as _, TitlebarOptions, WindowBounds, WindowOptions, px,
    size,
};
use gpui_component::Root;
use gpui_platform::application;
use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

use app::{APP_TITLE, InitialState, MarkdownApp, apply_palette, is_dark_appearance};

/// Komut satırından geçerli bir dosya yolu alır (bayrakları yok sayar).
fn cli_file() -> Option<PathBuf> {
    std::env::args_os()
        .skip(1)
        .filter(|arg| !arg.to_string_lossy().starts_with('-'))
        .map(PathBuf::from)
        .find(|path| path.is_file())
}

fn main() {
    let initial_path = cli_file();

    // Tek örnek denetimi: sonraki örnekler dosya yolunu ilk örneğe iletip çıkar.
    let ipc_rx = match ipc::acquire() {
        ipc::Instance::Primary(listener) => {
            let (tx, rx) = mpsc::channel();
            ipc::spawn_listener(listener, tx);
            Some(rx)
        }
        ipc::Instance::Secondary => {
            ipc::forward(initial_path.as_deref());
            return;
        }
        ipc::Instance::Unavailable => None,
    };

    let (content, file_path) = match initial_path {
        Some(path) => match std::fs::read_to_string(&path) {
            Ok(text) => (text, Some(path)),
            Err(e) => {
                MessageDialog::new()
                    .set_level(MessageLevel::Error)
                    .set_title(APP_TITLE)
                    .set_description(format!("Dosya okunamadı: {}", e))
                    .set_buttons(MessageButtons::Ok)
                    .show();
                (app::DEFAULT_MD.to_string(), None)
            }
        },
        None => (app::DEFAULT_MD.to_string(), None),
    };

    let theme_mode = settings::load_theme();
    let initial = InitialState {
        content,
        file_path,
        theme: theme_mode,
        ipc_rx,
    };

    let initial_title = {
        let name = initial
            .file_path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Adsız.md".to_string());
        format!("{} — {}", name, APP_TITLE)
    };

    application().with_assets(assets::Assets).run(move |cx: &mut App| {
        gpui_component::init(cx);
        let system_dark = is_dark_appearance(cx.window_appearance());
        apply_palette(theme_mode, system_dark, cx);

        let bounds = Bounds::centered(None, size(px(1200.), px(800.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(initial_title.clone().into()),
                ..Default::default()
            }),
            window_min_size: Some(size(px(680.), px(440.))),
            app_id: Some("markdown-studio".into()),
            #[cfg(target_os = "linux")]
            icon: assets::window_icon(),
            ..Default::default()
        };

        cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| MarkdownApp::new(initial, window, cx));
            let (mode, dark) = {
                let app = view.read(cx);
                (app.theme(), app.system_dark())
            };
            apply_palette(mode, dark, cx);

            let view_for_close = view.clone();
            window.on_window_should_close(cx, move |_window, cx| {
                if !view_for_close.read(cx).is_dirty() {
                    cx.quit();
                    return true;
                }
                let result = MessageDialog::new()
                    .set_level(MessageLevel::Warning)
                    .set_title(APP_TITLE)
                    .set_description("Kaydedilmemiş değişiklikler var. Yine de kapatılsın mı?")
                    .set_buttons(MessageButtons::YesNo)
                    .show();
                let confirmed = matches!(result, MessageDialogResult::Yes);
                if confirmed {
                    cx.quit();
                }
                confirmed
            });

            cx.new(|cx| Root::new(view, window, cx))
        })
        .detach_and_log_err(cx);

        cx.activate(true);
    });
}
