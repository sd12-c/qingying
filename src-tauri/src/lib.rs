mod batch;
mod image_engine;
mod pdf_ops;
#[cfg(test)]
mod selftest;
mod system;
mod thumbs;

use image_engine::EditSession;
use serde::Serialize;
use std::fs;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use exif::{In, Tag, Value};
use image::GenericImageView;

/// 支持的图片扩展名（WebView 可直接渲染的格式）
const IMAGE_EXTS: [&str; 17] = [
    "jpg", "jpeg", "jfif", "png", "gif", "bmp", "webp", "avif", "svg", "ico", "tif", "tiff",
    "heic", "heif", "psd", "ai", "raw",
];

#[derive(Serialize, Clone, Debug)]
pub struct ImageItem {
    pub name: String,
    pub path: String,
    #[serde(rename = "type")]
    pub kind: String, // "file" | "clipboard"
}

/// 列出某文件所在文件夹（或文件夹本身）内的全部图片，按自然顺序排序
#[tauri::command(async)]
fn list_images_in_folder(target: String) -> Result<Vec<ImageItem>, String> {
    let p = PathBuf::from(&target);
    let dir: &Path = if p.is_dir() {
        &p
    } else {
        p.parent().ok_or_else(|| "无法获取所在目录".to_string())?
    };

    let mut items: Vec<ImageItem> = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("读取目录失败: {e}"))? {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_default();
        if IMAGE_EXTS.contains(&ext.as_str()) {
            items.push(ImageItem {
                name: path
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_default(),
                path: path.to_string_lossy().to_string(),
                kind: "file".to_string(),
            });
        }
    }

    items.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    Ok(items)
}

/// 文件基础信息（供信息面板展示）
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub size: u64,
    pub modified: Option<u64>,
    pub created: Option<u64>,
}

#[tauri::command(async)]
fn get_file_info(path: String) -> Result<FileInfo, String> {
    let meta = fs::metadata(&path).map_err(|e| format!("读取文件信息失败: {e}"))?;
    let to_secs = |t: Result<std::time::SystemTime, std::io::Error>| {
        t.ok()
            .and_then(|st| st.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
    };
    Ok(FileInfo {
        size: meta.len(),
        modified: to_secs(meta.modified()),
        created: to_secs(meta.created()),
    })
}

/// EXIF 元数据
#[derive(Serialize, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct ExifInfo {
    pub make: Option<String>,
    pub model: Option<String>,
    pub lens: Option<String>,
    pub date_time: Option<String>,
    pub exposure_time: Option<String>,
    pub f_number: Option<String>,
    pub iso: Option<u32>,
    pub focal_length: Option<String>,
    pub focal_length_35mm: Option<String>,
    pub orientation: Option<u16>,
    pub software: Option<String>,
    pub gps: Option<String>,
}

fn ascii_val(exif: &exif::Exif, tag: Tag) -> Option<String> {
    match exif.get_field(tag, In::PRIMARY).map(|f| &f.value) {
        Some(Value::Ascii(v)) if !v.is_empty() => Some(
            String::from_utf8_lossy(&v[0])
                .trim_matches('\0')
                .trim()
                .to_string(),
        ),
        _ => None,
    }
}

fn rational_val(exif: &exif::Exif, tag: Tag) -> Option<f64> {
    match exif.get_field(tag, In::PRIMARY).map(|f| &f.value) {
        Some(Value::Rational(v)) if !v.is_empty() => Some(v[0].to_f64()),
        _ => None,
    }
}

fn uint_val(exif: &exif::Exif, tag: Tag) -> Option<u32> {
    match exif.get_field(tag, In::PRIMARY).map(|f| &f.value) {
        Some(Value::Short(v)) if !v.is_empty() => Some(v[0] as u32),
        Some(Value::Long(v)) if !v.is_empty() => Some(v[0]),
        _ => None,
    }
}

fn format_exposure(sec: f64) -> String {
    if sec > 0.0 && sec < 1.0 {
        let denom = (1.0 / sec).round();
        format!("1/{denom:.0} s")
    } else {
        format!("{sec:.1} s")
    }
}

fn gps_coord(exif: &exif::Exif, tag: Tag, ref_tag: Tag, pos: char, neg: char) -> Option<String> {
    let field = exif.get_field(tag, In::PRIMARY)?;
    let Value::Rational(v) = &field.value else {
        return None;
    };
    if v.len() < 3 {
        return None;
    }
    let d = v[0].to_f64();
    let m = v[1].to_f64();
    let s = v[2].to_f64();
    let dec = d + m / 60.0 + s / 3600.0;
    let r = ascii_val(exif, ref_tag).unwrap_or_default();
    let is_neg = r.starts_with(neg);
    let hemisphere = if is_neg { neg } else { pos };
    let signed = if is_neg { -dec } else { dec };
    Some(format!("{signed:.5}° {hemisphere}"))
}

/// 解析图片 EXIF 元数据（JPEG / TIFF 等含 EXIF 的格式）
#[tauri::command(async)]
fn read_exif(path: String) -> Result<ExifInfo, String> {
    let file = fs::File::open(&path).map_err(|e| format!("打开文件失败: {e}"))?;
    let mut buf = BufReader::new(&file);
    let exif = match exif::Reader::new().read_from_container(&mut buf) {
        Ok(e) => e,
        Err(_) => return Err("no-exif".to_string()), // 图片不含 EXIF 数据
    };

    let exposure = rational_val(&exif, Tag::ExposureTime).map(|sec| format_exposure(sec));
    let f_number = rational_val(&exif, Tag::FNumber).map(|f| format!("f/{f:.1}"));
    let focal = rational_val(&exif, Tag::FocalLength).map(|f| format!("{f:.1} mm"));
    let focal_35 = rational_val(&exif, Tag::FocalLengthIn35mmFilm).map(|f| format!("{f:.0} mm"));
    let orientation = uint_val(&exif, Tag::Orientation).map(|v| v as u16);

    let gps = match (
        gps_coord(&exif, Tag::GPSLatitude, Tag::GPSLatitudeRef, 'N', 'S'),
        gps_coord(&exif, Tag::GPSLongitude, Tag::GPSLongitudeRef, 'E', 'W'),
    ) {
        (Some(lat), Some(lon)) => Some(format!("{lat}, {lon}")),
        (Some(lat), None) => Some(lat),
        _ => None,
    };

    Ok(ExifInfo {
        make: ascii_val(&exif, Tag::Make),
        model: ascii_val(&exif, Tag::Model),
        lens: ascii_val(&exif, Tag::LensModel),
        date_time: ascii_val(&exif, Tag::DateTimeOriginal)
            .or_else(|| ascii_val(&exif, Tag::DateTime)),
        exposure_time: exposure,
        f_number,
        iso: uint_val(&exif, Tag::PhotographicSensitivity),
        focal_length: focal,
        focal_length_35mm: focal_35,
        orientation,
        software: ascii_val(&exif, Tag::Software),
        gps,
    })
}

/// 自然排序比较（数字感知，大小写不敏感）
fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let ab: Vec<char> = a.chars().collect();
    let bb: Vec<char> = b.chars().collect();
    let (mut ai, mut bi) = (0usize, 0usize);

    while ai < ab.len() && bi < bb.len() {
        let ca = ab[ai];
        let cb = bb[bi];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let sa = ai;
            while ai < ab.len() && ab[ai].is_ascii_digit() {
                ai += 1;
            }
            let sb = bi;
            while bi < bb.len() && bb[bi].is_ascii_digit() {
                bi += 1;
            }
            let na: String = ab[sa..ai].iter().collect();
            let nb: String = bb[sb..bi].iter().collect();
            let na = na.trim_start_matches('0');
            let nb = nb.trim_start_matches('0');
            let ord = na.len().cmp(&nb.len()).then_with(|| na.cmp(nb));
            if ord != std::cmp::Ordering::Equal {
                return ord;
            }
        } else {
            let la = ca.to_lowercase().next().unwrap_or(ca);
            let lb = cb.to_lowercase().next().unwrap_or(cb);
            if la != lb {
                return la.cmp(&lb);
            }
            ai += 1;
            bi += 1;
        }
    }
    (ab.len() - ai).cmp(&(bb.len() - bi))
}

/// 应用编辑会话并导出（裁剪 → 旋转翻转 → 调色滤镜 → 标注 → 水印 → 编码）
#[tauri::command(async)]
fn export_edited(session: EditSession) -> Result<ExportResult, String> {
    let img = image_engine::apply_session(&session)?;
    let (w, h) = img.dimensions();
    image_engine::save_image(&img, &session.output)?;
    Ok(ExportResult {
        path: session.output.dest,
        width: w,
        height: h,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

/// 把启动 / 运行期错误写到 %LOCALAPPDATA%\qingying\startup-error.log。
/// Release 版是 windows 子系统、没有控制台，窗口一闪而过时这是唯一线索。
pub fn log_startup_error(msg: &str) {
    use std::io::Write;
    let Ok(base) = std::env::var("LOCALAPPDATA") else {
        return;
    };
    let dir = std::path::Path::new(&base).join("qingying");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("startup-error.log"))
    {
        let _ = writeln!(f, "{msg}");
    }
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(
        hwnd: *mut core::ffi::c_void,
        text: *const u16,
        caption: *const u16,
        utype: u32,
    ) -> i32;
}

static ERROR_DIALOG_SHOWN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// 启动失败时弹一个原生错误框，避免用户只看到「窗口一闪而过」。
fn show_native_error(msg: &str) {
    use std::sync::atomic::Ordering;
    if ERROR_DIALOG_SHOWN.swap(true, Ordering::SeqCst) {
        return;
    }
    let wide = |s: &str| -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    };
    let text = wide(msg);
    let caption = wide("清映图片查看器 · 启动失败");
    // MB_ICONERROR | MB_TOPMOST
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            0x0000_0010 | 0x0004_0000,
        );
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    log_startup_error(&format!(
        "boot: run() entered, exe={:?}, args={:?}",
        std::env::current_exe().ok(),
        std::env::args().collect::<Vec<_>>()
    ));

    // panic 默认只写 stderr；Release 下 stderr 不可见（且 panic=abort），必须落盘
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("panic: {info}");
        log_startup_error(&format!(
            "{msg}\n{}",
            std::backtrace::Backtrace::force_capture()
        ));
        show_native_error(&format!(
            "清映启动失败。\n\n{msg}\n\n详细日志：%LOCALAPPDATA%\\qingying\\startup-error.log"
        ));
    }));

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(system::StartupPath::default())
        .invoke_handler(tauri::generate_handler![
            list_images_in_folder,
            get_file_info,
            read_exif,
            export_edited,
            batch::run_batch,
            batch::batch_cancel,
            batch::stitch_images,
            pdf_ops::images_to_pdf,
            pdf_ops::pdf_extract_images,
            thumbs::get_thumbnail,
            thumbs::get_preview,
            thumbs::clear_thumbnail_cache,
            system::get_startup_path,
            system::copy_image_to_clipboard,
            system::register_associations,
            system::unregister_associations,
            system::get_association_status,
            system::reveal_in_explorer,
            system::open_default_apps_settings
        ])
        .setup(|app| {
            system::init_startup_path(app);
            Ok(())
        })
        .run(tauri::generate_context!());

    match result {
        Ok(()) => log_startup_error("run: event loop ended normally"),
        Err(err) => {
            log_startup_error(&format!("run error: {err}"));
            show_native_error(&format!(
                "清映启动失败。\n\n{err}\n\n详细日志：%LOCALAPPDATA%\\qingying\\startup-error.log"
            ));
            std::process::exit(1);
        }
    }
}
