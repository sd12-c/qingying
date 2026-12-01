//! 缩略图磁盘缓存 + 大图降采样预览

use std::time::UNIX_EPOCH;

fn cache_dir() -> Result<std::path::PathBuf, String> {
    let base = dirs::cache_dir()
        .or_else(dirs::data_local_dir)
        .ok_or("无法定位缓存目录")?;
    let dir = base.join("qingying").join("thumbs");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建缓存目录失败: {e}"))?;
    Ok(dir)
}

/// 简单 FNV-1a 哈希
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in bytes {
        hash ^= *b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn cache_key(path: &str, size: u32) -> String {
    let mtime = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let src = format!("{path}|{mtime}|{size}");
    format!("{:016x}", fnv1a(src.as_bytes()))
}

/// 获取（或生成）缩略图，返回缓存文件路径（前端经 asset protocol 显示）
#[tauri::command(async)]
pub fn get_thumbnail(path: String, size: Option<u32>) -> Result<String, String> {
    let size = size.unwrap_or(240).clamp(48, 1024);
    let key = cache_key(&path, size);
    let dir = cache_dir()?;
    let cached = dir.join(format!("{key}.jpg"));

    if cached.exists() {
        // 命中缓存
        return Ok(cached.to_string_lossy().to_string());
    }

    let img = crate::image_engine::decode_oriented(&path)?;
    let thumb = img.thumbnail(size, size);
    thumb
        .save_with_format(&cached, image::ImageFormat::Jpeg)
        .map_err(|e| format!("生成缩略图失败: {e}"))?;
    Ok(cached.to_string_lossy().to_string())
}

/// 预览信息：可渲染路径 + 原图真实尺寸（供画布坐标换算使用）
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInfo {
    pub path: String,
    pub width: u32,
    pub height: u32,
}

/// 大图降采样预览：超大图（> 24MP）生成适配屏幕的预览缓存。
/// 普通图片只读文件头拿尺寸（不解码像素），几乎无额外开销。
#[tauri::command(async)]
pub fn get_preview(path: String, size: u32) -> Result<PreviewInfo, String> {
    let (w, h) = crate::image_engine::image_dimensions(&path)?;
    let total = w as u64 * h as u64;
    let threshold: u64 = 24_000_000;
    if total < threshold {
        return Ok(PreviewInfo { path, width: w, height: h });
    }
    let edge = size.clamp(320, 4096) as f32;
    let ratio = (edge / w as f32).min(edge / h as f32);
    if ratio >= 1.0 {
        return Ok(PreviewInfo { path, width: w, height: h });
    }
    let tw = ((w as f32 * ratio) as u32).max(1);
    let th = ((h as f32 * ratio) as u32).max(1);
    let key = format!("{:016x}", fnv1a(format!("{path}|preview|{tw}x{th}").as_bytes()));
    let dir = cache_dir()?;
    let cached = dir.join(format!("{key}.jpg"));
    if cached.exists() {
        return Ok(PreviewInfo { path: cached.to_string_lossy().to_string(), width: w, height: h });
    }
    let img = crate::image_engine::decode_oriented(&path)?;
    let preview = img.resize_exact(tw, th, image::imageops::FilterType::Lanczos3);
    preview
        .save_with_format(&cached, image::ImageFormat::Jpeg)
        .map_err(|e| format!("生成预览失败: {e}"))?;
    Ok(PreviewInfo { path: cached.to_string_lossy().to_string(), width: w, height: h })
}

/// 清空缩略图缓存
#[tauri::command(async)]
pub fn clear_thumbnail_cache() -> Result<(), String> {
    let dir = cache_dir()?;
    for entry in std::fs::read_dir(&dir).map_err(|e| e.to_string())? {
        if let Ok(e) = entry {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("jpg") {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    Ok(())
}
