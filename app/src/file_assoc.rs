//! Dosya türü ilişkilendirme (eski src-tauri/src/file_assoc.rs portu).

use crate::i18n::{self, Language};

#[cfg(target_os = "windows")]
pub fn register(lang: Language) -> Result<String, String> {
    use std::env;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use winreg::enums::*;
    use winreg::RegKey;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let s = i18n::tr(lang);

    let exe_path = env::current_exe().map_err(|e| format!("{}: {}", s.assoc_win_exe_err, e))?;
    let exe_str = exe_path.to_string_lossy();

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let classes = hkcu
        .open_subkey_with_flags("Software\\Classes", KEY_WRITE)
        .map_err(|e| format!("{}: {}", s.assoc_win_reg_err, e))?;

    let prog_id = "MarkdownStudio.Document";
    let (prog_key, _) = classes
        .create_subkey(prog_id)
        .map_err(|e| format!("{}: {}", s.assoc_win_progid_err, e))?;
    prog_key
        .set_value("", &"Markdown Document")
        .map_err(|e| e.to_string())?;

    let (icon_key, _) = prog_key
        .create_subkey("DefaultIcon")
        .map_err(|e| e.to_string())?;
    icon_key
        .set_value("", &format!("\"{}\",0", exe_str))
        .map_err(|e| e.to_string())?;

    let (cmd_key, _) = prog_key
        .create_subkey("shell\\open\\command")
        .map_err(|e| e.to_string())?;
    cmd_key
        .set_value("", &format!("\"{}\" \"%1\"", exe_str))
        .map_err(|e| e.to_string())?;

    for ext in [".md", ".markdown", ".mdown", ".mkd"] {
        let (ext_key, _) = classes
            .create_subkey(ext)
            .map_err(|e| format!("{} ({}): {}", s.assoc_win_ext_err, ext, e))?;
        ext_key.set_value("", &prog_id).map_err(|e| e.to_string())?;

        let (owp_key, _) = classes
            .create_subkey(format!("{}\\OpenWithProgids", ext))
            .map_err(|e| e.to_string())?;
        owp_key.set_value(prog_id, &"").map_err(|e| e.to_string())?;
    }

    // Windows 10/11 varsayılan uygulama seçimini kullanıcıya bırakır.
    let _ = Command::new("cmd")
        .args(["/C", "start", "", "ms-settings:defaultapps"])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();

    Ok(s.assoc_win_ok.to_string())
}

#[cfg(target_os = "linux")]
pub fn register(lang: Language) -> Result<String, String> {
    use std::process::Command;

    let s = i18n::tr(lang);
    let mut last_err = None;
    for mime in ["text/markdown", "text/x-markdown"] {
        match Command::new("xdg-mime")
            .args(["default", "markdown-studio.desktop", mime])
            .status()
        {
            Ok(st) if st.success() => {}
            Ok(_) => last_err = Some(s.assoc_linux_err.to_string()),
            Err(e) => last_err = Some(format!("{} ({})", s.assoc_linux_err, e)),
        }
    }

    match last_err {
        None => Ok(s.assoc_linux_ok.to_string()),
        Some(e) => Err(e),
    }
}

#[cfg(target_os = "macos")]
pub fn register(lang: Language) -> Result<String, String> {
    Ok(i18n::tr(lang).assoc_macos_ok.to_string())
}
