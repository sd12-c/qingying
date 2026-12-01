//! PDF 互转：图片合成 PDF（自写 PDF writer，JPEG 直嵌）/ PDF 拆图（提取内嵌图片流）
//!
//! 不依赖 printpdf / pdf crate：前者与 image 0.25 存在版本冲突，后者 XObject 为私有类型。
//! 自写实现输出标准 PDF 1.4，单页一图，JPEG 流原样嵌入，体积小、兼容性好。

use flate2::read::ZlibDecoder;
use image::GenericImageView;
use serde::Deserialize;
use std::io::{Cursor, Read};
use std::path::Path;

const MM_TO_PT: f64 = 72.0 / 25.4;

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PdfBuildCfg {
    pub files: Vec<String>,
    /// fit = 页面随图片比例 | a4
    pub page: String,
    /// 边距（毫米）
    pub margin: f64,
    pub dest: String,
}

#[tauri::command(async)]
pub fn images_to_pdf(cfg: PdfBuildCfg) -> Result<String, String> {
    if cfg.files.is_empty() {
        return Err("未选择图片".into());
    }
    let margin_pt = cfg.margin.max(0.0) * MM_TO_PT;
    let mm_per_px = 25.4 / 96.0;

    struct Page {
        w_pt: f64,
        h_pt: f64,
        draw: (f64, f64, f64, f64), // (dw, dh, x, y) in pt
        jpeg: Vec<u8>,
        px_w: u32,
        px_h: u32,
    }

    let mut pages: Vec<Page> = Vec::new();
    for f in &cfg.files {
        let img = crate::image_engine::decode_oriented(f)?;
        let (pw, ph) = img.dimensions();
        let rgb = crate::image_engine::flatten_rgb(&img);
        let mut jpeg = Vec::new();
        let mut cursor = Cursor::new(&mut jpeg);
        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 90);
        rgb.write_with_encoder(enc)
            .map_err(|e| format!("JPEG 编码失败: {e}"))?;
        drop(cursor);

        let (page_w_pt, page_h_pt) = if cfg.page == "a4" {
            (210.0 * MM_TO_PT, 297.0 * MM_TO_PT)
        } else {
            (
                (pw as f64 * mm_per_px + cfg.margin.max(0.0) * 2.0) * MM_TO_PT,
                (ph as f64 * mm_per_px + cfg.margin.max(0.0) * 2.0) * MM_TO_PT,
            )
        };
        let avail_w = (page_w_pt - margin_pt * 2.0).max(1.0);
        let avail_h = (page_h_pt - margin_pt * 2.0).max(1.0);
        let ratio = pw as f64 / ph.max(1) as f64;
        let (dw, dh) = if avail_w / avail_h > ratio {
            (avail_h * ratio, avail_h)
        } else {
            (avail_w, avail_w / ratio)
        };
        let x = (page_w_pt - dw) / 2.0;
        let y = (page_h_pt - dh) / 2.0;
        pages.push(Page { w_pt: page_w_pt, h_pt: page_h_pt, draw: (dw, dh, x, y), jpeg, px_w: pw, px_h: ph });
    }

    let n = pages.len();
    let size = 2 + n * 3; // catalog + pages + (page, content, image) * n
    let mut buf: Vec<u8> = Vec::with_capacity(1024 + pages.iter().map(|p| p.jpeg.len()).sum::<usize>());
    let mut offsets: Vec<usize> = Vec::with_capacity(size);

    fn push_obj(buf: &mut Vec<u8>, offsets: &mut Vec<usize>, num: usize, body: &[u8]) {
        offsets.push(buf.len());
        buf.extend_from_slice(format!("{num} 0 obj\n").as_bytes());
        buf.extend_from_slice(body);
        buf.extend_from_slice(b"\nendobj\n");
    }

    buf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
    push_obj(&mut buf, &mut offsets, 1, b"<< /Type /Catalog /Pages 2 0 R >>");

    let mut kids = String::from("<< /Type /Pages /Kids [");
    for i in 0..n {
        kids.push_str(&format!("{} 0 R ", 3 + i * 3));
    }
    kids.push_str(&format!("] /Count {n} >>"));
    push_obj(&mut buf, &mut offsets, 2, kids.as_bytes());

    for (i, p) in pages.iter().enumerate() {
        let page_num = 3 + i * 3;
        let content_num = page_num + 1;
        let image_num = page_num + 2;

        let page_obj = format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {w:.2} {h:.2}] \
             /Resources << /XObject << /Im0 {img} 0 R >> >> /Contents {cont} 0 R >>",
            w = p.w_pt,
            h = p.h_pt,
            img = image_num,
            cont = content_num,
        );
        push_obj(&mut buf, &mut offsets, page_num, page_obj.as_bytes());

        let content = format!(
            "q\n{dw:.3} 0 0 {dh:.3} {x:.3} {y:.3} cm\n/Im0 Do\nQ\n",
            dw = p.draw.0,
            dh = p.draw.1,
            x = p.draw.2,
            y = p.draw.3,
        );
        let mut obj: Vec<u8> = format!("<< /Length {} >>\nstream\n", content.len()).into_bytes();
        obj.extend_from_slice(content.as_bytes());
        obj.extend_from_slice(b"endstream");
        push_obj(&mut buf, &mut offsets, content_num, &obj);

        let mut img_obj: Vec<u8> = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} \
             /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {len} >>\nstream\n",
            w = p.px_w,
            h = p.px_h,
            len = p.jpeg.len(),
        )
        .into_bytes();
        img_obj.extend_from_slice(&p.jpeg);
        img_obj.extend_from_slice(b"\nendstream");
        push_obj(&mut buf, &mut offsets, image_num, &img_obj);
    }

    let xref_pos = buf.len();
    buf.extend_from_slice(format!("xref\n0 {size}\n").as_bytes());
    buf.extend_from_slice(b"0000000000 65535 f \n");
    for off in &offsets {
        buf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    buf.extend_from_slice(
        format!("trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n").as_bytes(),
    );

    let path = Path::new(&cfg.dest);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    }
    std::fs::write(path, &buf).map_err(|e| format!("写出 PDF 失败: {e}"))?;
    Ok(cfg.dest)
}

// ============ PDF 拆图 ============

#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PdfExtractCfg {
    pub pdf: String,
    pub out_dir: String,
}

#[tauri::command(async)]
pub fn pdf_extract_images(cfg: PdfExtractCfg) -> Result<Vec<String>, String> {
    let data = std::fs::read(&cfg.pdf).map_err(|e| format!("打开 PDF 失败: {e}"))?;
    std::fs::create_dir_all(&cfg.out_dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let mut out_files = Vec::new();
    let mut idx = 0usize;
    let mut pos = 0usize;

    while let Some(rel) = find_bytes(&data[pos..], b"stream") {
        let kw = pos + rel;
        let mut s = kw + 6;
        if data.get(s) == Some(&b'\r') {
            s += 1;
        }
        if data.get(s) == Some(&b'\n') {
            s += 1;
        }
        let Some(erel) = find_bytes(&data[s..], b"endstream") else {
            break;
        };
        let mut e = s + erel;
        while e > s && (data[e - 1] == b'\n' || data[e - 1] == b'\r') {
            e -= 1;
        }
        let chunk = &data[s..e];
        let dict = object_dict(&data, kw);

        // 1) JPEG 直嵌（DCTDecode）
        if chunk.starts_with(&[0xFF, 0xD8]) {
            let end = jpeg_end(chunk);
            let jpeg = &chunk[..end];
            if jpeg.len() > 128 {
                idx += 1;
                let p = Path::new(&cfg.out_dir).join(format!("pdf_{idx:03}.jpg"));
                std::fs::write(&p, jpeg).map_err(|e| format!("写出失败: {e}"))?;
                out_files.push(p.to_string_lossy().to_string());
            }
        }
        // 2) FlateDecode 原始像素（DeviceRGB / DeviceGray, 8bpc）
        else if contains(&dict, b"/FlateDecode") {
            if let (Some(w), Some(h), Some(bpc)) = (
                dict_num(&dict, b"/Width"),
                dict_num(&dict, b"/Height"),
                dict_num(&dict, b"/BitsPerComponent").or(Some(8)),
            ) {
                let gray = contains(&dict, b"/DeviceGray");
                let comps: u32 = if gray { 1 } else { 3 };
                let mut decoded = Vec::new();
                let mut dec = ZlibDecoder::new(chunk);
                if dec.read_to_end(&mut decoded).is_ok() && bpc == 8 {
                    let expected = w as usize * h as usize * comps as usize;
                    if decoded.len() >= expected && expected > 0 {
                        let pixels = decoded[..expected].to_vec();
                        let dyn_img = if gray {
                            image::GrayImage::from_raw(w, h, pixels)
                                .map(image::DynamicImage::ImageLuma8)
                        } else {
                            image::RgbImage::from_raw(w, h, pixels)
                                .map(image::DynamicImage::ImageRgb8)
                        };
                        if let Some(dyn_img) = dyn_img {
                            idx += 1;
                            let p = Path::new(&cfg.out_dir).join(format!("pdf_{idx:03}.png"));
                            dyn_img.save(&p).map_err(|e| format!("写出失败: {e}"))?;
                            out_files.push(p.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
        pos = s + erel + 9;
    }

    if out_files.is_empty() {
        return Err("未在该 PDF 中找到可提取的内嵌图片（仅支持 DCTDecode / FlateDecode 图片流）".into());
    }
    Ok(out_files)
}

fn find_bytes(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

fn contains(hay: &[u8], needle: &[u8]) -> bool {
    find_bytes(hay, needle).is_some()
}

fn jpeg_end(chunk: &[u8]) -> usize {
    for i in (1..chunk.len()).rev() {
        if chunk[i - 1] == 0xFF && chunk[i] == 0xD9 {
            return i + 1;
        }
    }
    chunk.len()
}

/// 从 stream 关键字向前回溯到该对象的字典起点
fn object_dict<'a>(data: &'a [u8], kw: usize) -> &'a [u8] {
    let start = kw.saturating_sub(4096);
    let window = &data[start..kw];
    // 优先取最近的 "<<"，否则取最近的 "obj"
    let mut best = start;
    if let Some(i) = rfind(window, b"<<") {
        best = start + i;
    } else if let Some(i) = rfind(window, b"obj") {
        best = start + i + 3;
    }
    &data[best..kw]
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len())
        .rev()
        .find(|&i| &hay[i..i + needle.len()] == needle)
}

fn dict_num(dict: &[u8], key: &[u8]) -> Option<u32> {
    let i = find_bytes(dict, key)?;
    let rest = &dict[i + key.len()..];
    let mut j = 0usize;
    while j < rest.len() && rest[j].is_ascii_whitespace() {
        j += 1;
    }
    let mut n: u32 = 0;
    let mut any = false;
    while j < rest.len() && rest[j].is_ascii_digit() {
        n = n.saturating_mul(10).saturating_add((rest[j] - b'0') as u32);
        any = true;
        j += 1;
    }
    if any {
        Some(n)
    } else {
        None
    }
}
