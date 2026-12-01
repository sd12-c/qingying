//! 批量处理：格式转换 / 尺寸调整 / 重命名 / 加水印（Rayon 并行 + 进度事件 + 取消）
//! 长图拼接

use crate::image_engine::{apply_watermark, decode_oriented, flatten_rgb, FilterChain, WatermarkCfg};
use image::GenericImageView;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Emitter;

static BATCH_CANCEL: AtomicBool = AtomicBool::new(false);

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResizeCfg {
    /// pixels | percent
    pub mode: String,
    pub w: u32,
    pub h: u32,
    /// 等比缩放
    pub keep_aspect: bool,
    /// percent 模式下的百分比
    pub percent: u32,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct RenameCfg {
    pub prefix: String,
    pub use_date: bool,
    pub start: u32,
    pub pad: u32,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BatchConfig {
    pub files: Vec<String>,
    pub out_dir: String,
    /// None = 保持原格式
    pub format: Option<String>,
    pub quality: u8,
    pub resize: Option<ResizeCfg>,
    pub rename: Option<RenameCfg>,
    pub watermark: Option<WatermarkCfg>,
    pub adjustments: Option<FilterChain>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BatchProgress {
    pub done: usize,
    pub total: usize,
    pub current: String,
    pub success: bool,
    pub message: String,
    pub finished: bool,
}

#[tauri::command]
pub fn batch_cancel() {
    BATCH_CANCEL.store(true, Ordering::SeqCst);
}

#[tauri::command(async)]
pub fn run_batch(app: tauri::AppHandle, cfg: BatchConfig) -> Result<BatchResult, String> {
    BATCH_CANCEL.store(false, Ordering::SeqCst);
    std::fs::create_dir_all(&cfg.out_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;
    let total = cfg.files.len();
    let _ = app.emit(
        "batch-progress",
        BatchProgress {
            done: 0,
            total,
            current: String::new(),
            success: true,
            message: "开始处理".into(),
            finished: false,
        },
    );

    let out_dir = cfg.out_dir.clone();
    let results: Vec<(String, bool, String)> = cfg
        .files
        .par_iter()
        .enumerate()
        .map(|(idx, file)| process_one(&app, &cfg, &out_dir, idx, file))
        .collect();

    let ok_count = results.iter().filter(|r| r.1).count();
    let cancelled = BATCH_CANCEL.load(Ordering::SeqCst);
    let _ = app.emit(
        "batch-progress",
        BatchProgress {
            done: ok_count,
            total,
            current: String::new(),
            success: !cancelled,
            message: if cancelled { "已取消".into() } else { "全部完成".into() },
            finished: true,
        },
    );
    Ok(BatchResult {
        success: ok_count,
        failed: total - ok_count,
        cancelled,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchResult {
    pub success: usize,
    pub failed: usize,
    pub cancelled: bool,
}

fn process_one(
    app: &tauri::AppHandle,
    cfg: &BatchConfig,
    out_dir: &str,
    idx: usize,
    file: &str,
) -> (String, bool, String) {
    if BATCH_CANCEL.load(Ordering::SeqCst) {
        return (file.to_string(), false, "已取消".into());
    }
    let name = Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let _ = app.emit(
        "batch-progress",
        BatchProgress {
            done: idx,
            total: cfg.files.len(),
            current: name.clone(),
            success: true,
            message: "处理中".into(),
            finished: false,
        },
    );

    match process_inner(cfg, out_dir, idx, file) {
        Ok(out) => (file.to_string(), true, out),
        Err(e) => (file.to_string(), false, e),
    }
}

fn process_inner(cfg: &BatchConfig, out_dir: &str, idx: usize, file: &str) -> Result<String, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("创建输出目录失败: {e}"))?;
    let mut img = decode_oriented(file)?;

    // 尺寸调整
    if let Some(r) = &cfg.resize {
        let (iw, ih) = img.dimensions();
        let (tw, th) = match r.mode.as_str() {
            "percent" => {
                let p = r.percent.clamp(1, 1000) as f32 / 100.0;
                (((iw as f32 * p) as u32).max(1), ((ih as f32 * p) as u32).max(1))
            }
            _ => {
                if r.keep_aspect {
                    let ratio = r.w as f32 / r.h as f32;
                    let src_ratio = iw as f32 / ih as f32;
                    if src_ratio > ratio {
                        (r.w.max(1), ((r.h as f32 * src_ratio / ratio) as u32).max(1))
                    } else {
                        (((r.w as f32 * ratio / src_ratio) as u32).max(1), r.h.max(1))
                    }
                } else {
                    (r.w.max(1), r.h.max(1))
                }
            }
        };
        img = img.resize_exact(tw, th, image::imageops::FilterType::Lanczos3);
    }

    // 调色
    if let Some(adj) = &cfg.adjustments {
        if !adj.is_identity() {
            let mut rgba = img.to_rgba8();
            let cm = adj.to_matrix();
            crate::image_engine::apply_temp_tint(&mut rgba, adj.temp, adj.tint);
            crate::image_engine::apply_color_matrix(&mut rgba, &cm);
            if adj.sharpen > 0.0 {
                crate::image_engine::apply_sharpen(&mut rgba, adj.sharpen);
            }
            img = image::DynamicImage::ImageRgba8(rgba);
        }
    }

    // 水印
    if let Some(wm) = &cfg.watermark {
        apply_watermark(&mut img, wm)?;
    }

    // 输出文件名
    let src_path = PathBuf::from(file);
    let src_stem = src_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| format!("image_{idx}"));
    let target_ext = cfg
        .format
        .clone()
        .unwrap_or_else(|| {
            src_path
                .extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_lowercase())
                .unwrap_or_else(|| "png".into())
        });
    let out_name = if let Some(rn) = &cfg.rename {
        let mut base = rn.prefix.clone();
        if rn.use_date {
            let d = today_str();
            base = format!("{base}{d}_");
        }
        let seq = rn.start + idx as u32;
        let padded = format!("{:0width$}", seq, width = rn.pad.clamp(1, 8) as usize);
        format!("{base}{padded}.{target_ext}")
    } else {
        format!("{src_stem}.{target_ext}")
    };
    let out_path = Path::new(out_dir).join(out_name);

    // 编码
    let q = cfg.quality.clamp(1, 100) as u8;
    match target_ext.as_str() {
        "jpg" | "jpeg" => {
            let rgb = flatten_rgb(&img);
            let mut writer = std::io::BufWriter::new(std::fs::File::create(&out_path).map_err(ioerr)?);
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, q);
            let result = rgb.write_with_encoder(enc).map_err(|e| format!("编码失败: {e}"));
            use std::io::Write;
            let _ = writer.flush();
            result?;
        }
        "webp" => img
            .save_with_format(&out_path, image::ImageFormat::WebP)
            .map_err(|e| format!("编码失败: {e}"))?,
        _ => img.save(&out_path).map_err(|e| format!("编码失败: {e}"))?,
    }
    Ok(out_path.to_string_lossy().to_string())
}

fn ioerr(e: std::io::Error) -> String {
    format!("IO 错误: {e}")
}

fn today_str() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // UTC+8 日期
    let days = (now + 8 * 3600) / 86400;
    let (y, m, d) = civil_from_days(days as i64);
    format!("{y:04}{m:02}{d:02}")
}

/// Howard Hinnant 的 civil_from_days（z = 距 1970-01-01 的天数）
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = (if z >= 0 { z } else { z - 146096 }) / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m as u32, d as u32)
}

// ============ 长图拼接 ============

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct StitchCfg {
    pub files: Vec<String>,
    /// vertical | horizontal
    pub direction: String,
    /// 间距像素
    pub gap: u32,
    /// #RRGGBB
    pub background: String,
    pub dest: String,
}

#[tauri::command(async)]
pub fn stitch_images(cfg: StitchCfg) -> Result<String, String> {
    if cfg.files.is_empty() {
        return Err("未选择图片".into());
    }
    let mut imgs = Vec::new();
    for f in &cfg.files {
        imgs.push(decode_oriented(f)?.to_rgba8());
    }

    let bg = crate::image_engine::parse_hex_color_pub(&cfg.background);
    let gap = cfg.gap;

    let canvas = if cfg.direction == "vertical" {
        let w = imgs.iter().map(|i| i.width()).max().unwrap_or(1);
        let h: u32 = imgs.iter().map(|i| i.height()).sum::<u32>() + gap * (imgs.len() as u32 - 1);
        let mut c = image::ImageBuffer::from_pixel(w, h.max(1), bg);
        let mut y = 0;
        for im in &imgs {
            copy_centered(&mut c, im, ((w - im.width()) / 2, y));
            y += im.height() + gap;
        }
        c
    } else {
        let h = imgs.iter().map(|i| i.height()).max().unwrap_or(1);
        let w: u32 = imgs.iter().map(|i| i.width()).sum::<u32>() + gap * (imgs.len() as u32 - 1);
        let mut c = image::ImageBuffer::from_pixel(w.max(1), h, bg);
        let mut x = 0;
        for im in &imgs {
            copy_centered(&mut c, im, (x, (h - im.height()) / 2));
            x += im.width() + gap;
        }
        c
    };

    let path = Path::new(&cfg.dest);
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .unwrap_or_else(|| "png".into());
    let img = image::DynamicImage::ImageRgba8(canvas);
    match ext.as_str() {
        "jpg" | "jpeg" => img
            .to_rgb8()
            .save(path)
            .map_err(|e| format!("编码失败: {e}"))?,
        "webp" => img
            .save_with_format(path, image::ImageFormat::WebP)
            .map_err(|e| format!("编码失败: {e}"))?,
        _ => img.save(path).map_err(|e| format!("编码失败: {e}"))?,
    }
    Ok(cfg.dest)
}

fn copy_centered(base: &mut image::RgbaImage, top: &image::RgbaImage, (x, y): (u32, u32)) {
    for (dx, dy, px) in top.enumerate_pixels() {
        let bx = x + dx;
        let by = y + dy;
        if bx < base.width() && by < base.height() {
            base.put_pixel(bx, by, *px);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    #[test]
    fn batch_convert_resize_rename_watermark() {
        let dir = std::env::temp_dir().join("qingying_selftest_batch");
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.png");
        let mut img = image::RgbImage::new(160, 120);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([(x % 256) as u8, (y % 256) as u8, 80]);
        }
        img.save(&src).unwrap();

        let out_dir = dir.join("out");
        let cfg = BatchConfig {
            files: vec![src.to_string_lossy().to_string()],
            out_dir: out_dir.to_string_lossy().to_string(),
            format: Some("jpg".into()),
            quality: 88,
            resize: Some(ResizeCfg {
                mode: "pixels".into(),
                w: 80,
                h: 60,
                keep_aspect: false,
                percent: 100,
            }),
            rename: Some(RenameCfg {
                prefix: "T_".into(),
                use_date: false,
                start: 1,
                pad: 3,
            }),
            watermark: Some(WatermarkCfg {
                text: Some("批量水印".into()),
                image: None,
                position: "br".into(),
                opacity: 0.5,
                color: "#FFFFFF".into(),
                font_size: 20.0,
                margin: 0.04,
                image_scale: 0.2,
            }),
            adjustments: Some(FilterChain {
                brightness: 1.1,
                ..Default::default()
            }),
        };

        let out = process_inner(&cfg, &cfg.out_dir, 0, &cfg.files[0]).expect("批量处理失败");
        assert!(out.ends_with("T_001.jpg"), "重命名规则未生效: {out}");
        let saved = image::open(&out).expect("输出文件无法解码");
        assert_eq!(saved.dimensions(), (80, 60), "尺寸调整未生效");
    }
}
