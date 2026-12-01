//! 系统集成：剪贴板复制图片、文件关联（右键菜单 / 打开方式）、启动参数、资源管理器定位

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::Manager;
use winreg::enums::*;
use winreg::RegKey;

const PROG_ID: &str = "QingYing.Image";
const MENU_KEY: &str = "QingYing.View";

const EXTS: [&str; 12] = [
    "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "tif", "tiff", "svg", "heic", "heif",
];

#[derive(Default)]
pub struct StartupPath(pub Mutex<Option<String>>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupPayload {
    pub path: Option<String>,
}

/// 启动时获取命令行参数中的图片路径（一次性消费）
#[tauri::command]
pub fn get_startup_path(state: tauri::State<StartupPath>) -> StartupPayload {
    let mut guard = state.0.lock().unwrap();
    let p = guard.take();
    StartupPayload { path: p }
}

/// 初始化：解析 argv 并注册全局状态
pub fn init_startup_path(app: &tauri::App) {
    if let Some(arg) = std::env::args().nth(1) {
        let p = std::path::PathBuf::from(&arg);
        if p.is_file() {
            let ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_default();
            if EXTS.contains(&ext.as_str()) {
                let state = app.state::<StartupPath>();
                *state.0.lock().unwrap() = Some(p.to_string_lossy().to_string());
            }
        }
    }
}

// ============ 剪贴板 ============

#[tauri::command(async)]
pub fn copy_image_to_clipboard(path: String) -> Result<(), String> {
    let img = crate::image_engine::decode_oriented(&path)?;
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut data = rgba.into_raw();
    // BGRA
    for px in data.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let mut clipboard = arboard::Clipboard::new().map_err(|e| format!("剪贴板初始化失败: {e}"))?;
    clipboard
        .set_image(arboard::ImageData {
            width: w as usize,
            height: h as usize,
            bytes: std::borrow::Cow::Owned(data),
        })
        .map_err(|e| format!("写入剪贴板失败: {e}"))?;
    Ok(())
}

// ============ 文件关联 ============

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssociationStatus {
    pub menu_registered: bool,
    pub prog_id_exists: bool,
}

fn exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// 注册右键菜单「使用清映查看」+ ProgId（出现在"打开方式"列表）
#[tauri::command(async)]
pub fn register_associations() -> Result<(), String> {
    let exe = exe_path();
    if exe.is_empty() {
        return Err("无法定位程序路径".into());
    }
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    // 1. ProgId（出现在"打开方式"）
    let prog = hkcu
        .open_subkey_with_flags("Software\\Classes", KEY_SET_VALUE)
        .map_err(|e| format!("注册表访问失败: {e}"))?;
    let (prog_key, _) = prog
        .create_subkey(PROG_ID)
        .map_err(|e| format!("注册表写入失败: {e}"))?;
    prog_key
        .set_value("", &"清映图片查看器")
        .map_err(|e| format!("注册表写入失败: {e}"))?;
    prog_key
        .set_value("FriendlyTypeName", &"清映图片查看器")
        .map_err(|e| format!("注册表写入失败: {e}"))?;
    let (cmd_key, _) = prog_key
        .create_subkey("shell\\open\\command")
        .map_err(|e| format!("注册表写入失败: {e}"))?;
    cmd_key
        .set_value("", &format!("\"{exe}\" \"%1\""))
        .map_err(|e| format!("注册表写入失败: {e}"))?;

    // 2. 每个扩展：右键菜单 + OpenWithProgids
    for ext in EXTS {
        let ext_path = format!("Software\\Classes\\.{ext}");
        let (menu, _) = hkcu
            .create_subkey(format!("{ext_path}\\shell\\{MENU_KEY}"))
            .map_err(|e| format!("注册表写入失败: {e}"))?;
        menu.set_value("", &"使用清映查看")
            .map_err(|e| format!("注册表写入失败: {e}"))?;
        menu.set_value("Icon", &exe.as_str())
            .map_err(|e| format!("注册表写入失败: {e}"))?;
        let (cmd, _) = menu
            .create_subkey("command")
            .map_err(|e| format!("注册表写入失败: {e}"))?;
        cmd.set_value("", &format!("\"{exe}\" \"%1\""))
            .map_err(|e| format!("注册表写入失败: {e}"))?;

        let (owp, _) = hkcu
            .create_subkey(format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{ext}\\OpenWithProgids"
            ))
            .map_err(|e| format!("注册表写入失败: {e}"))?;
        let _ = owp.set_value(PROG_ID, &"");
    }
    Ok(())
}

/// 移除右键菜单与"打开方式"注册
#[tauri::command(async)]
pub fn unregister_associations() -> Result<(), String> {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    for ext in EXTS {
        let _ = hkcu.delete_subkey_all(format!(
            "Software\\Classes\\.{ext}\\shell\\{MENU_KEY}"
        ));
        let _ = hkcu.delete_subkey(format!(
            "Software\\Classes\\{PROG_ID}"
        ));
        if let Ok(owp) = hkcu.open_subkey_with_flags(
            format!(
                "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\FileExts\\.{ext}\\OpenWithProgids"
            ),
            KEY_SET_VALUE,
        ) {
            let _ = owp.delete_value(PROG_ID);
        }
    }
    Ok(())
}

/// 查询关联状态
#[tauri::command(async)]
pub fn get_association_status() -> AssociationStatus {
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let menu_registered = hkcu
        .open_subkey(format!("Software\\Classes\\.jpg\\shell\\{MENU_KEY}"))
        .is_ok();
    let prog_id_exists = hkcu
        .open_subkey(format!("Software\\Classes\\{PROG_ID}"))
        .is_ok();
    AssociationStatus {
        menu_registered,
        prog_id_exists,
    }
}

// ============ 其他系统操作 ============

/// 在资源管理器中定位文件（选中）
#[tauri::command(async)]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg(format!("/select,\"{path}\""))
        .spawn()
        .map_err(|e| format!("打开资源管理器失败: {e}"))?;
    Ok(())
}

/// 打开 Windows「默认应用」设置页（引导用户将清映设为默认查看器）
#[tauri::command(async)]
pub fn open_default_apps_settings() -> Result<(), String> {
    std::process::Command::new("cmd")
        .args(["/C", "start", "ms-settings:defaultapps"])
        .spawn()
        .map_err(|e| format!("打开设置失败: {e}"))?;
    Ok(())
}

