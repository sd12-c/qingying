//! 第二阶段自检：PDF 编解码闭环 + 完整编辑导出管线（cargo test --lib selftest）

#[cfg(test)]
mod tests {
    use crate::image_engine::*;
    use image::GenericImageView;
    use std::path::PathBuf;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join("qingying_selftest");
        std::fs::create_dir_all(&d).unwrap();
        d.join(name)
    }

    fn make_image(path: &PathBuf, w: u32, h: u32) {
        let mut img = image::RgbImage::new(w, h);
        for (x, y, px) in img.enumerate_pixels_mut() {
            *px = image::Rgb([(x % 256) as u8, (y % 256) as u8, ((x + y) % 256) as u8]);
        }
        img.save(path).unwrap();
    }

    #[test]
    fn pdf_roundtrip() {
        let src = tmp("pdf_src.png");
        let dest = tmp("out.pdf");
        let out_dir = tmp("pdf_out");
        make_image(&src, 120, 80);

        crate::pdf_ops::images_to_pdf(crate::pdf_ops::PdfBuildCfg {
            files: vec![src.to_string_lossy().to_string()],
            page: "a4".into(),
            margin: 10.0,
            dest: dest.to_string_lossy().to_string(),
        })
        .expect("生成 PDF 失败");

        let bytes = std::fs::read(&dest).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"), "PDF 头无效");
        assert!(bytes.ends_with(b"%%EOF\n"), "PDF 尾无效");
        // xref 起点指向有效的 xref 表
        let text = String::from_utf8_lossy(&bytes);
        let startxref = text
            .rsplit("startxref\n")
            .next()
            .unwrap()
            .split('\n')
            .next()
            .unwrap()
            .trim()
            .parse::<usize>()
            .unwrap();
        assert_eq!(&bytes[startxref..startxref + 4], b"xref", "xref 偏移错误");

        let extracted = crate::pdf_ops::pdf_extract_images(crate::pdf_ops::PdfExtractCfg {
            pdf: dest.to_string_lossy().to_string(),
            out_dir: out_dir.to_string_lossy().to_string(),
        })
        .expect("PDF 拆图失败");
        assert_eq!(extracted.len(), 1, "应提取 1 张图片");
        let decoded = image::open(&extracted[0]).expect("提取的 JPEG 无法解码");
        assert_eq!(decoded.dimensions(), (120, 80), "提取图片尺寸不符");
    }

    #[test]
    fn edit_pipeline_all_features() {
        let src = tmp("edit_src.png");
        let dest = tmp("edit_out.png");
        make_image(&src, 160, 120);

        let session = EditSession {
            path: src.to_string_lossy().to_string(),
            crop: Some(CropRect { x: 10, y: 10, w: 120, h: 90 }),
            rotate: 0,
            flip_h: false,
            flip_v: false,
            filters: Some(FilterChain {
                brightness: 1.1,
                saturate: 1.2,
                sepia: 0.2,
                temp: 20.0,
                sharpen: 30.0,
                ..Default::default()
            }),
            watermark: Some(WatermarkCfg {
                text: Some("清映测试".into()),
                image: None,
                position: "br".into(),
                opacity: 0.6,
                color: "#FFFFFF".into(),
                font_size: 24.0,
                margin: 0.04,
                image_scale: 0.2,
            }),
            annotations: vec![
                Shape {
                    kind: "rect".into(),
                    points: vec![(5.0, 5.0), (40.0, 30.0)],
                    color: "#FF0000".into(),
                    width: 3.0,
                    text: None,
                    font_size: None,
                },
                Shape {
                    kind: "ellipse".into(),
                    points: vec![(20.0, 20.0), (60.0, 50.0)],
                    color: "#00FF00".into(),
                    width: 2.0,
                    text: None,
                    font_size: None,
                },
                Shape {
                    kind: "arrow".into(),
                    points: vec![(10.0, 60.0), (80.0, 60.0)],
                    color: "#0000FF".into(),
                    width: 3.0,
                    text: None,
                    font_size: None,
                },
                Shape {
                    kind: "text".into(),
                    points: vec![(10.0, 10.0)],
                    color: "#FFFFFF".into(),
                    width: 2.0,
                    text: Some("标注文字".into()),
                    font_size: Some(20.0),
                },
            ],
            output: OutputCfg {
                dest: dest.to_string_lossy().to_string(),
                format: "png".into(),
                quality: 92,
            },
        };

        let img = apply_session(&session).expect("编辑管线执行失败");
        assert_eq!(img.dimensions(), (120, 90), "裁剪后尺寸不符");
        save_image(&img, &session.output).expect("导出失败");
        let saved = image::open(&dest).expect("导出文件无法解码");
        assert_eq!(saved.dimensions(), (120, 90));
    }

    #[test]
    fn text_rendering_produces_pixels() {
        // 验证系统字体能被 ab_glyph 加载且文字真正落到像素上（水印 / 文字标注依赖）
        let mut img = image::RgbaImage::from_pixel(240, 80, image::Rgba([0, 0, 0, 255]));
        draw_text(&mut img, "清映测试 ABC 123", 10.0, 10.0, 32.0, "#FFFFFF");
        let changed = img
            .pixels()
            .filter(|p| p[0] > 10 || p[1] > 10 || p[2] > 10)
            .count();
        assert!(changed > 100, "文字未渲染（字体加载失败？），非背景像素 = {changed}");
        let (w, h) = measure_text("清映测试", 32.0);
        assert!(w > 20.0 && h > 5.0, "文字测量异常: {w} x {h}");
    }

    #[test]
    fn stitch_and_jpeg_export() {
        let a = tmp("stitch_a.png");
        let b = tmp("stitch_b.png");
        let dest = tmp("stitch_out.jpg");
        make_image(&a, 60, 40);
        make_image(&b, 60, 30);

        let out = crate::batch::stitch_images(crate::batch::StitchCfg {
            files: vec![a.to_string_lossy().to_string(), b.to_string_lossy().to_string()],
            direction: "vertical".into(),
            gap: 8,
            background: "#FFFFFF".into(),
            dest: dest.to_string_lossy().to_string(),
        })
        .expect("拼接失败");
        let img = image::open(out).expect("拼接结果无法解码");
        assert_eq!(img.dimensions(), (60, 78), "拼接尺寸应为 40+8+30");
    }
}
