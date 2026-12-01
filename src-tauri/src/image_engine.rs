//! 图像编辑引擎：W3C filter 矩阵、调色、裁剪、旋转翻转、水印、标注绘制、统一导出管线

use ab_glyph::{Font, FontRef, PxScale, ScaleFont};
use image::{DynamicImage, GenericImageView, ImageBuffer, Rgba, RgbaImage};
use imageproc::drawing::draw_hollow_ellipse_mut;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

// ============ W3C feColorMatrix 兼容的颜色矩阵（3x3 + offset） ============

#[derive(Clone, Copy, Debug)]
pub struct ColorMatrix {
    pub m: [f32; 9], // 行优先 [r0c0..r2c2]
    pub o: [f32; 3],
}

impl Default for ColorMatrix {
    fn default() -> Self {
        ColorMatrix {
            m: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
            o: [0.0, 0.0, 0.0],
        }
    }
}

impl ColorMatrix {
    fn mul(&self, rhs: &ColorMatrix) -> ColorMatrix {
        // self * rhs（先应用 rhs）
        let mut m = [0f32; 9];
        for r in 0..3 {
            for c in 0..3 {
                m[r * 3 + c] = self.m[r * 3] * rhs.m[c]
                    + self.m[r * 3 + 1] * rhs.m[3 + c]
                    + self.m[r * 3 + 2] * rhs.m[6 + c];
            }
        }
        let o = [
            self.m[0] * rhs.o[0] + self.m[1] * rhs.o[1] + self.m[2] * rhs.o[2] + self.o[0],
            self.m[3] * rhs.o[0] + self.m[4] * rhs.o[1] + self.m[5] * rhs.o[2] + self.o[1],
            self.m[6] * rhs.o[0] + self.m[7] * rhs.o[1] + self.m[8] * rhs.o[2] + self.o[2],
        ];
        ColorMatrix { m, o }
    }

    /// 亮度（CSS brightness，1 = 无变化）
    pub fn brightness(x: f32) -> Self {
        Self::diag(x, 0.0)
    }

    /// 对比度（CSS contrast）
    pub fn contrast(x: f32) -> Self {
        Self::diag(x, 0.5 - 0.5 * x)
    }

    /// 饱和度（CSS saturate，W3C 标准矩阵）
    pub fn saturate(s: f32) -> Self {
        ColorMatrix {
            m: [
                0.213 + 0.787 * s, 0.715 - 0.715 * s, 0.072 - 0.072 * s,
                0.213 - 0.213 * s, 0.715 + 0.285 * s, 0.072 - 0.072 * s,
                0.213 - 0.213 * s, 0.715 - 0.715 * s, 0.072 + 0.928 * s,
            ],
            o: [0.0, 0.0, 0.0],
        }
    }

    /// 灰度（CSS grayscale）
    pub fn grayscale(x: f32) -> Self {
        Self::saturate(1.0 - x)
    }

    /// 复古（CSS sepia，W3C 标准矩阵与单位阵插值）
    pub fn sepia(x: f32) -> Self {
        let s = [
            0.393, 0.769, 0.189,
            0.349, 0.686, 0.168,
            0.272, 0.534, 0.131,
        ];
        let i = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        let mut m = [0f32; 9];
        for k in 0..9 {
            m[k] = i[k] * (1.0 - x) + s[k] * x;
        }
        ColorMatrix { m, o: [0.0, 0.0, 0.0] }
    }

    /// 色相旋转（CSS hue-rotate，W3C 标准矩阵）
    pub fn hue_rotate(deg: f32) -> Self {
        let rad = deg.to_radians();
        let (sin, cos) = rad.sin_cos();
        ColorMatrix {
            m: [
                0.213 + cos * 0.787 - sin * 0.213, 0.715 - cos * 0.715 - sin * 0.715, 0.072 - cos * 0.072 + sin * 0.928,
                0.213 - cos * 0.213 + sin * 0.143, 0.715 + cos * 0.285 + sin * 0.140, 0.072 - cos * 0.072 - sin * 0.283,
                0.213 - cos * 0.213 - sin * 0.787, 0.715 - cos * 0.715 + sin * 0.715, 0.072 + cos * 0.928 + sin * 0.072,
            ],
            o: [0.0, 0.0, 0.0],
        }
    }

    fn diag(x: f32, off: f32) -> Self {
        ColorMatrix {
            m: [x, 0.0, 0.0, 0.0, x, 0.0, 0.0, 0.0, x],
            o: [off, off, off],
        }
    }
}

/// 对 RGBA 图像逐像素应用颜色矩阵（Rayon 按像素并行）
pub fn apply_color_matrix(img: &mut RgbaImage, cm: &ColorMatrix) {
    let raw: &mut [u8] = img.as_flat_samples_mut().samples;
    let m = cm.m;
    let o = cm.o;
    raw.par_chunks_mut(4).for_each(|px| {
        if px.len() < 4 {
            return;
        }
        let r = px[0] as f32 / 255.0;
        let g = px[1] as f32 / 255.0;
        let b = px[2] as f32 / 255.0;
        px[0] = ((m[0] * r + m[1] * g + m[2] * b + o[0]).clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = ((m[3] * r + m[4] * g + m[5] * b + o[1]).clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = ((m[6] * r + m[7] * g + m[8] * b + o[2]).clamp(0.0, 1.0) * 255.0).round() as u8;
    });
}

/// 色温（-100..100：正=暖，负=冷）与色调（-100..100：正=品红，负=绿）
pub fn apply_temp_tint(img: &mut RgbaImage, temp: f32, tint: f32) {
    if temp == 0.0 && tint == 0.0 {
        return;
    }
    let tr = 1.0 + (temp / 100.0) * 0.25;
    let tb = 1.0 - (temp / 100.0) * 0.25;
    let tg = 1.0 - (tint / 100.0) * 0.20;
    for px in img.pixels_mut() {
        px[0] = ((px[0] as f32) * tr).clamp(0.0, 255.0) as u8;
        px[1] = ((px[1] as f32) * tg).clamp(0.0, 255.0) as u8;
        px[2] = ((px[2] as f32) * tb).clamp(0.0, 255.0) as u8;
    }
}

/// USM 锐化（0..100），3x3 拉普拉斯核
pub fn apply_sharpen(img: &mut RgbaImage, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    let k = amount / 100.0 * 2.0;
    let (w, h) = img.dimensions();
    if w < 3 || h < 3 {
        return;
    }
    let src = img.clone();
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            for c in 0..3 {
                let p = |dx: i64, dy: i64| -> i32 {
                    src.get_pixel((x as i64 + dx) as u32, (y as i64 + dy) as u32)[c] as i32
                };
                let center = p(0, 0);
                let lap = 4 * center - p(1, 0) - p(-1, 0) - p(0, 1) - p(0, -1);
                let v = (center as f32 + k * lap as f32).clamp(0.0, 255.0) as u8;
                img.get_pixel_mut(x, y)[c] = v;
            }
        }
    }
}

// ============ 编辑会话数据结构 ============

#[derive(Deserialize, Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FilterChain {
    pub brightness: f32, // 1 = 原始
    pub contrast: f32,
    pub saturate: f32,
    pub hue: f32,   // 度
    pub sepia: f32, // 0..1
    pub grayscale: f32,
    pub temp: f32,   // -100..100
    pub tint: f32,
    pub sharpen: f32, // 0..100
}

impl Default for FilterChain {
    fn default() -> Self {
        FilterChain {
            brightness: 1.0,
            contrast: 1.0,
            saturate: 1.0,
            hue: 0.0,
            sepia: 0.0,
            grayscale: 0.0,
            temp: 0.0,
            tint: 0.0,
            sharpen: 0.0,
        }
    }
}

impl FilterChain {
    pub fn is_identity(&self) -> bool {
        self.brightness == 1.0
            && self.contrast == 1.0
            && self.saturate == 1.0
            && self.hue == 0.0
            && self.sepia == 0.0
            && self.grayscale == 0.0
            && self.temp == 0.0
            && self.tint == 0.0
            && self.sharpen == 0.0
    }

    pub fn to_matrix(&self) -> ColorMatrix {
        let mut cm = ColorMatrix::default();
        if self.grayscale > 0.0 {
            cm = ColorMatrix::grayscale(self.grayscale).mul(&cm);
        }
        if self.sepia > 0.0 {
            cm = ColorMatrix::sepia(self.sepia).mul(&cm);
        }
        if self.hue != 0.0 {
            cm = ColorMatrix::hue_rotate(self.hue).mul(&cm);
        }
        if self.saturate != 1.0 {
            cm = ColorMatrix::saturate(self.saturate).mul(&cm);
        }
        if self.contrast != 1.0 {
            cm = ColorMatrix::contrast(self.contrast).mul(&cm);
        }
        if self.brightness != 1.0 {
            cm = ColorMatrix::brightness(self.brightness).mul(&cm);
        }
        cm
    }
}

#[derive(Deserialize, Debug, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct CropRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct WatermarkCfg {
    pub text: Option<String>,
    pub image: Option<String>,
    /// tl tc tr ml mc mr bl bc br / tile
    pub position: String,
    pub opacity: f32,
    pub color: String,
    pub font_size: f32,
    pub margin: f32,
    pub image_scale: f32,
}

#[derive(Deserialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Shape {
    /// rect ellipse arrow line text pen
    pub kind: String,
    pub points: Vec<(f32, f32)>,
    pub color: String,
    pub width: f32,
    pub text: Option<String>,
    pub font_size: Option<f32>,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct OutputCfg {
    pub dest: String,
    /// jpg png webp same
    pub format: String,
    pub quality: u8,
}

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct EditSession {
    pub path: String,
    pub crop: Option<CropRect>,
    /// 0/90/180/270 顺时针
    pub rotate: i32,
    pub flip_h: bool,
    pub flip_v: bool,
    pub filters: Option<FilterChain>,
    pub watermark: Option<WatermarkCfg>,
    #[serde(default)]
    pub annotations: Vec<Shape>,
    pub output: OutputCfg,
}

// ============ 管线执行 ============

/// 解码并应用 EXIF 方向（与 WebView 自动转正一致）
pub fn decode_oriented(path: &str) -> Result<DynamicImage, String> {
    let mut img = image::open(path).map_err(|e| format!("解码失败: {e}"))?;
    if let Ok(orient) = read_orientation(path) {
        match orient {
            2 => img = img.fliph(),
            3 => img = img.rotate180(),
            4 => img = img.flipv(),
            5 => img = img.rotate90().fliph(),
            6 => img = img.rotate90(),
            7 => img = img.rotate270().fliph(),
            8 => img = img.rotate270(),
            _ => {}
        }
    }
    Ok(img)
}

/// 只读文件头获取图片尺寸（不解码像素），并按 EXIF 方向交换宽高
pub fn image_dimensions(path: &str) -> Result<(u32, u32), String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| format!("打开图片失败: {e}"))?
        .with_guessed_format()
        .map_err(|e| format!("识别格式失败: {e}"))?;
    let (mut w, mut h) = reader
        .into_dimensions()
        .map_err(|e| format!("读取尺寸失败: {e}"))?;
    if let Ok(o) = read_orientation(path) {
        if (5..=8).contains(&o) {
            std::mem::swap(&mut w, &mut h);
        }
    }
    Ok((w, h))
}

fn read_orientation(path: &str) -> Result<u16, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut buf = std::io::BufReader::new(&file);
    let exif = exif::Reader::new()
        .read_from_container(&mut buf)
        .map_err(|e| e.to_string())?;
    use exif::{In, Tag, Value};
    match exif.get_field(Tag::Orientation, In::PRIMARY).map(|f| &f.value) {
        Some(Value::Short(v)) if !v.is_empty() => Ok(v[0]),
        _ => Err("no-orientation".into()),
    }
}

pub fn apply_session(session: &EditSession) -> Result<DynamicImage, String> {
    let mut img = decode_oriented(&session.path)?;

    // 1. 裁剪
    if let Some(c) = &session.crop {
        let (iw, ih) = img.dimensions();
        let x = c.x.min(iw.saturating_sub(1));
        let y = c.y.min(ih.saturating_sub(1));
        let w = c.w.min(iw - x);
        let h = c.h.min(ih - y);
        if w > 0 && h > 0 {
            img = img.crop_imm(x, y, w, h);
        }
    }

    // 2. 旋转（顺时针）与翻转
    match ((session.rotate % 360 + 360) % 360) as u32 {
        90 => img = img.rotate90(),
        180 => img = img.rotate180(),
        270 => img = img.rotate270(),
        _ => {}
    }
    if session.flip_h {
        img = img.fliph();
    }
    if session.flip_v {
        img = img.flipv();
    }

    // 3. 调色 / 滤镜
    if let Some(f) = &session.filters {
        if !f.is_identity() {
            let mut rgba = img.to_rgba8();
            let cm = f.to_matrix();
            if f.temp != 0.0 || f.tint != 0.0 {
                apply_temp_tint(&mut rgba, f.temp, f.tint);
            }
            apply_color_matrix(&mut rgba, &cm);
            if f.sharpen > 0.0 {
                apply_sharpen(&mut rgba, f.sharpen);
            }
            img = DynamicImage::ImageRgba8(rgba);
        }
    }

    // 4. 标注
    if !session.annotations.is_empty() {
        let mut rgba = img.to_rgba8();
        for shape in &session.annotations {
            draw_shape(&mut rgba, shape);
        }
        img = DynamicImage::ImageRgba8(rgba);
    }

    // 5. 水印
    if let Some(wm) = &session.watermark {
        apply_watermark(&mut img, wm)?;
    }

    Ok(img)
}

/// 保存（支持 jpg/png/webp；png 忽略质量参数）
pub fn save_image(img: &DynamicImage, out: &OutputCfg) -> Result<(), String> {
    let path = Path::new(&out.dest);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    let fmt = if out.format == "same" {
        path.extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_lowercase())
            .unwrap_or_else(|| "png".into())
    } else {
        out.format.clone()
    };
    let q = out.quality.clamp(1, 100);
    match fmt.as_str() {
        "jpg" | "jpeg" => {
            let rgb = flatten_rgb(img);
            let file = std::fs::File::create(path).map_err(ioerr)?;
            let mut writer = std::io::BufWriter::new(file);
            let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut writer, q);
            let result = rgb.write_with_encoder(enc).map_err(|e| format!("编码失败: {e}"));
            use std::io::Write;
            let _ = writer.flush();
            result
        }
        "webp" => img
            .save_with_format(path, image::ImageFormat::WebP)
            .map_err(|e| format!("编码失败: {e}")),
        _ => img.save(path).map_err(|e| format!("编码失败: {e}")),
    }
}

/// RGBA 合成到白底（JPEG 不支持透明）
pub fn flatten_rgb(img: &DynamicImage) -> image::RgbImage {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let mut rgb = image::RgbImage::new(w, h);
    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3] as f32 / 255.0;
        let blend = |c: u8| -> u8 { (c as f32 * a + 255.0 * (1.0 - a)) as u8 };
        rgb.put_pixel(x, y, image::Rgb([blend(px[0]), blend(px[1]), blend(px[2])]));
    }
    rgb
}

fn ioerr(e: std::io::Error) -> String {
    format!("IO 错误: {e}")
}

// ============ 标注绘制 ============

fn parse_hex_color(s: &str) -> Rgba<u8> {
    let h = s.trim_start_matches('#');
    let (r, g, b, a) = match h.len() {
        6 => (
            u8::from_str_radix(&h[0..2], 16).unwrap_or(255),
            u8::from_str_radix(&h[2..4], 16).unwrap_or(255),
            u8::from_str_radix(&h[4..6], 16).unwrap_or(255),
            255,
        ),
        8 => (
            u8::from_str_radix(&h[0..2], 16).unwrap_or(255),
            u8::from_str_radix(&h[2..4], 16).unwrap_or(255),
            u8::from_str_radix(&h[4..6], 16).unwrap_or(255),
            u8::from_str_radix(&h[6..8], 16).unwrap_or(255),
        ),
        _ => (255, 255, 255, 255),
    };
    Rgba([r, g, b, a])
}

pub fn parse_hex_color_pub(s: &str) -> Rgba<u8> {
    parse_hex_color(s)
}

/// 单像素 alpha 混合
fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, color: Rgba<u8>, alpha: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let a = (alpha * color[3] as f32 / 255.0).clamp(0.0, 1.0);
    if a <= 0.0 {
        return;
    }
    let ai = (a * 255.0) as u32;
    let inv = 255 - ai;
    let p = img.get_pixel_mut(x as u32, y as u32);
    p[0] = ((color[0] as u32 * ai + p[0] as u32 * inv) / 255) as u8;
    p[1] = ((color[1] as u32 * ai + p[1] as u32 * inv) / 255) as u8;
    p[2] = ((color[2] as u32 * ai + p[2] as u32 * inv) / 255) as u8;
    p[3] = (p[3] as f32 + (255.0 - p[3] as f32) * a) as u8;
}

/// 以圆形笔刷沿直线绘制（支持线宽，端点平滑）
fn stroke_line(
    img: &mut RgbaImage,
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    color: Rgba<u8>,
    width: f32,
) {
    let dx = x1 - x0;
    let dy = y1 - y0;
    let dist = (dx * dx + dy * dy).sqrt();
    let steps = dist.max(1.0).ceil() as i32;
    let r = (width.max(1.0) / 2.0).ceil() as i32;
    let r2 = (r * r) as f32;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let cx = (x0 + dx * t).round() as i32;
        let cy = (y0 + dy * t).round() as i32;
        for oy in -r..=r {
            for ox in -r..=r {
                if (ox * ox + oy * oy) as f32 <= r2 {
                    blend_pixel(img, cx + ox, cy + oy, color, 1.0);
                }
            }
        }
    }
}

pub fn draw_shape(img: &mut RgbaImage, shape: &Shape) {
    let color = parse_hex_color(&shape.color);
    let lw = shape.width.max(1.0);
    match shape.kind.as_str() {
        "rect" => {
            if shape.points.len() >= 2 {
                let (x0, y0) = shape.points[0];
                let (x1, y1) = shape.points[1];
                let (ax, ay) = (x0.min(x1), y0.min(y1));
                let (bx, by) = (x0.max(x1), y0.max(y1));
                stroke_line(img, ax, ay, bx, ay, color, lw);
                stroke_line(img, bx, ay, bx, by, color, lw);
                stroke_line(img, bx, by, ax, by, color, lw);
                stroke_line(img, ax, by, ax, ay, color, lw);
            }
        }
        "ellipse" => {
            if shape.points.len() >= 2 {
                let (x0, y0) = shape.points[0];
                let (x1, y1) = shape.points[1];
                let cx = ((x0 + x1) / 2.0) as i32;
                let cy = ((y0 + y1) / 2.0) as i32;
                let rx = ((x1 - x0).abs() / 2.0).max(1.0) as i32;
                let ry = ((y1 - y0).abs() / 2.0).max(1.0) as i32;
                draw_hollow_ellipse_mut(img, (cx, cy), rx, ry, color);
                if lw > 1.5 {
                    let extra = (lw / 2.0) as i32;
                    for k in 1..=extra {
                        draw_hollow_ellipse_mut(img, (cx, cy), rx + k, ry + k, color);
                    }
                }
            }
        }
        "arrow" | "line" => {
            if shape.points.len() >= 2 {
                let (x0, y0) = shape.points[0];
                let (x1, y1) = shape.points[1];
                stroke_line(img, x0, y0, x1, y1, color, lw);
                if shape.kind == "arrow" {
                    let ang = (y1 - y0).atan2(x1 - x0);
                    let hl = (lw * 4.0).clamp(8.0, 40.0);
                    for da in [150_f32.to_radians(), -150_f32.to_radians()] {
                        let hx = x1 + hl * (ang + da).cos();
                        let hy = y1 + hl * (ang + da).sin();
                        stroke_line(img, x1, y1, hx, hy, color, lw);
                    }
                }
            }
        }
        "pen" => {
            for w in shape.points.windows(2) {
                stroke_line(img, w[0].0, w[0].1, w[1].0, w[1].1, color, lw);
            }
        }
        "text" => {
            if let Some(text) = &shape.text {
                let (x, y) = shape.points.first().copied().unwrap_or((10.0, 10.0));
                let size = shape.font_size.unwrap_or(32.0);
                draw_text(img, text, x, y, size, &shape.color);
            }
        }
        _ => {}
    }
}

// ============ 文字渲染（ab_glyph + 系统字体） ============

static FONT_BYTES: OnceLock<Vec<u8>> = OnceLock::new();

fn load_font() -> Option<FontRef<'static>> {
    const CANDIDATES: [&str; 5] = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\msyhbd.ttc",
        "C:\\Windows\\Fonts\\simsun.ttc",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
    ];
    let bytes = FONT_BYTES.get_or_init(|| {
        for p in CANDIDATES {
            if let Ok(b) = std::fs::read(p) {
                // .ttc 集合字体 ab_glyph 只取首个 face
                if !b.is_empty() {
                    return b;
                }
            }
        }
        Vec::new()
    });
    if bytes.is_empty() {
        return None;
    }
    FontRef::try_from_slice(bytes.as_slice()).ok()
}

/// 在图上绘制文字（左上角锚点）
pub fn draw_text(img: &mut RgbaImage, text: &str, x: f32, y: f32, size: f32, color_hex: &str) {
    let Some(font) = load_font() else {
        return;
    };
    let color = parse_hex_color(color_hex);
    let scale = PxScale { x: size, y: size };
    let scaled = font.as_scaled(scale);
    let baseline = y + scaled.ascent();
    let mut caret = x;
    for ch in text.chars() {
        let glyph = scaled.scaled_glyph(ch);
        let glyph_id = glyph.id;
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, coverage| {
                let px = caret + bb.min.x + gx as f32;
                let py = baseline + bb.min.y + gy as f32;
                blend_pixel(img, px.round() as i32, py.round() as i32, color, coverage);
            });
        }
        caret += scaled.h_advance(glyph_id);
    }
}

/// 粗略测量文字尺寸（与 draw_text 同字体管线）
pub fn measure_text(text: &str, size: f32) -> (f32, f32) {
    let Some(font) = load_font() else {
        return (text.chars().count() as f32 * size * 0.6, size);
    };
    let scaled = font.as_scaled(PxScale { x: size, y: size });
    let mut w = 0f32;
    for ch in text.chars() {
        let g = scaled.scaled_glyph(ch);
        w += scaled.h_advance(g.id);
    }
    (w, scaled.ascent() - scaled.descent())
}

// ============ 水印 ============

pub fn apply_watermark(img: &mut DynamicImage, wm: &WatermarkCfg) -> Result<(), String> {
    let (iw, ih) = img.dimensions();
    let (fw, fh) = (iw as f32, ih as f32);
    let margin = wm.margin.clamp(0.0, 0.2) * fw.min(fh);

    let place = |tw: f32, th: f32| -> (f32, f32) {
        let mx = margin;
        let my = margin;
        match wm.position.as_str() {
            "tl" => (mx, my),
            "tc" => ((fw - tw) / 2.0, my),
            "tr" => (fw - tw - mx, my),
            "ml" => (mx, (fh - th) / 2.0),
            "mc" => ((fw - tw) / 2.0, (fh - th) / 2.0),
            "mr" => (fw - tw - mx, (fh - th) / 2.0),
            "bl" => (mx, fh - th - my),
            "bc" => ((fw - tw) / 2.0, fh - th - my),
            "br" => (fw - tw - mx, fh - th - my),
            _ => ((fw - tw) / 2.0, (fh - th) / 2.0),
        }
    };

    if let Some(text) = &wm.text {
        if !text.is_empty() {
            let size = wm.font_size.max(8.0);
            let (tw, th) = measure_text(text, size);
            let (wx, wy) = place(tw, th);
            let mut layer = ImageBuffer::from_pixel(iw, ih, Rgba([0, 0, 0, 0]));
            draw_text(&mut layer, text, wx, wy, size, &wm.color);
            let a = wm.opacity.clamp(0.0, 1.0);
            let mut rgba = img.to_rgba8();
            for (p, l) in rgba.pixels_mut().zip(layer.pixels()) {
                let alpha = (l[3] as f32 / 255.0 * a).clamp(0.0, 1.0);
                if alpha > 0.0 {
                    let ai = (alpha * 255.0) as u32;
                    let inv = 255 - ai;
                    p[0] = ((l[0] as u32 * ai + p[0] as u32 * inv) / 255) as u8;
                    p[1] = ((l[1] as u32 * ai + p[1] as u32 * inv) / 255) as u8;
                    p[2] = ((l[2] as u32 * ai + p[2] as u32 * inv) / 255) as u8;
                }
            }
            *img = DynamicImage::ImageRgba8(rgba);
            return Ok(());
        }
    }

    if let Some(wp) = &wm.image {
        let wm_img = decode_oriented(wp)?;
        let (sw, sh) = wm_img.dimensions();
        let target_w = (fw * wm.image_scale.clamp(0.02, 1.0)).max(1.0) as u32;
        let target_h = ((sh as f32 * target_w as f32 / sw.max(1) as f32) as u32).max(1);
        let wm_rgba = wm_img
            .resize_exact(target_w, target_h, image::imageops::FilterType::Lanczos3)
            .to_rgba8();
        let (ww, wh) = wm_rgba.dimensions();
        let (fwx, fwy) = place(ww as f32, wh as f32);
        let (wx, wy) = (fwx.max(0.0) as u32, fwy.max(0.0) as u32);
        let a = wm.opacity.clamp(0.0, 1.0);
        let mut rgba = img.to_rgba8();
        if wm.position == "tile" {
            let step_x = (ww + ww / 2).max(1);
            let step_y = (wh + wh / 2).max(1);
            let mut ty = 0u32;
            let mut row = 0u32;
            while ty < ih {
                let mut tx = (row % 2) * (step_x / 2);
                while tx < iw {
                    blend_image(&mut rgba, &wm_rgba, tx, ty, a);
                    tx += step_x;
                }
                ty += step_y;
                row += 1;
            }
        } else {
            blend_image(&mut rgba, &wm_rgba, wx, wy, a);
        }
        *img = DynamicImage::ImageRgba8(rgba);
    }
    Ok(())
}

fn blend_image(base: &mut RgbaImage, top: &RgbaImage, x0: u32, y0: u32, opacity: f32) {
    for (dy, row) in top.enumerate_rows() {
        for (dx, _, p) in row {
            let bx = x0 + dx;
            let by = y0 + dy;
            if bx >= base.width() || by >= base.height() {
                continue;
            }
            let a = (p[3] as f32 / 255.0 * opacity).clamp(0.0, 1.0);
            if a <= 0.0 {
                continue;
            }
            let ai = (a * 255.0) as u32;
            let inv = 255 - ai;
            let b = base.get_pixel_mut(bx, by);
            b[0] = ((p[0] as u32 * ai + b[0] as u32 * inv) / 255) as u8;
            b[1] = ((p[1] as u32 * ai + b[1] as u32 * inv) / 255) as u8;
            b[2] = ((p[2] as u32 * ai + b[2] as u32 * inv) / 255) as u8;
            b[3] = (b[3] as f32 + (255.0 - b[3] as f32) * a) as u8;
        }
    }
}
