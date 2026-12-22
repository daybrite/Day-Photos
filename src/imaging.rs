//! Non-destructive renders. Always start from the immutable source.
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageReader, Limits, codecs::jpeg::JpegEncoder,
    imageops::FilterType,
};
use std::io::Cursor;

pub const FILE_LIMIT: usize = 64 * 1024 * 1024;
pub fn decode(bytes: &[u8]) -> Option<DynamicImage> {
    if bytes.len() > FILE_LIMIT {
        return None;
    }
    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(16_384);
    limits.max_image_height = Some(16_384);
    limits.max_alloc = Some(192 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > 32_000_000 || decoder.total_bytes() > 128 * 1024 * 1024 {
        return None;
    }
    let orientation = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).ok()?;
    if let Some(o) = orientation {
        img.apply_orientation(o)
    }
    Some(img)
}
pub fn jpeg(img: &DynamicImage, quality: u8) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    JpegEncoder::new_with_quality(&mut data, quality)
        .encode_image(&img.to_rgb8())
        .ok()?;
    Some(data)
}
pub fn thumb(img: &DynamicImage) -> Option<Vec<u8>> {
    jpeg(&img.resize_to_fill(256, 256, FilterType::Triangle), 82)
}
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Edit {
    pub crop: usize,
    pub filter: usize,
    pub size: usize,
    pub turns: u8,
}
impl Edit {
    fn crop_box(self, w: u32, h: u32) -> (u32, u32) {
        if self.crop == 0 {
            return (w, h);
        }
        let (x, y) = match self.crop {
            1 => (1, 1),
            2 => (4, 3),
            _ => (16, 9),
        };
        let cw = w.min(h * x / y).max(1);
        let ch = h.min(w * y / x).max(1);
        (cw, ch)
    }
    pub fn dimensions(self, w: u32, h: u32) -> (u32, u32) {
        let (w, h) = if self.turns % 2 == 1 { (h, w) } else { (w, h) };
        let (w, h) = self.crop_box(w, h);
        let divisor = 1 << self.size.min(2);
        ((w / divisor).max(1), (h / divisor).max(1))
    }
    pub fn render(self, mut img: DynamicImage) -> DynamicImage {
        let (tw, th) = self.dimensions(img.width(), img.height());
        img = match self.turns % 4 {
            1 => img.rotate90(),
            2 => img.rotate180(),
            3 => img.rotate270(),
            _ => img,
        };
        let (w, h) = img.dimensions();
        if self.crop != 0 {
            let (cw, ch) = self.crop_box(w, h);
            img = img.crop_imm((w - cw) / 2, (h - ch) / 2, cw, ch);
        }
        if self.size != 0 {
            img = img.resize_exact(tw, th, FilterType::Triangle)
        }
        match self.filter {
            1 => img.grayscale(),
            2 => img.adjust_contrast(24.),
            3 => img.brighten(28),
            _ => img,
        }
    }
}
// Artwork SPDX-License-Identifier: CC-BY-SA-4.0, The Daybrite Project.
// Original procedural demo scenes. No sample image assets or user photos are shipped.
pub fn sample(index: usize, w: u32) -> DynamicImage {
    let palettes = [
        ([33, 66, 115], [245, 164, 115], [22, 45, 65]),
        ([30, 108, 141], [252, 224, 161], [16, 80, 88]),
        ([83, 63, 131], [239, 139, 150], [42, 31, 74]),
        ([76, 139, 173], [213, 234, 239], [25, 62, 96]),
        ([160, 71, 44], [255, 197, 111], [83, 38, 48]),
        ([30, 85, 81], [191, 220, 162], [21, 54, 60]),
    ];
    let (top, sky, land) = palettes[index % 6];
    let h = w * 3 / 4;
    let mut rgb = image::RgbImage::new(w, h);
    let seed = index as f32 * 1.71;
    for x in 0..w {
        let u = x as f32 / w as f32;
        let ridges: [f32; 4] = std::array::from_fn(|j| {
            let t = seed + j as f32 * 4.17;
            0.53 + j as f32 * 0.12
                + 0.094 * (u * 6. + t).sin()
                + 0.043 * (u * 14. - t).cos()
                + 0.012 * (u * 54. + t).sin()
        });
        for y in 0..h {
            let v = y as f32 / h as f32;
            let blend = |a: [i32; 3], b: [i32; 3], f: f32| -> [i32; 3] {
                std::array::from_fn(|i| (a[i] as f32 * (1. - f) + b[i] as f32 * f) as i32)
            };
            let mut color = blend(top, sky, (v * 1.55).min(1.));
            if ((u - 0.5 - 0.22 * seed.sin()) * 1.333).powi(2) + (v - 0.34).powi(2) < 0.008 {
                color = [255, 246, 200]
            }
            for (j, r) in ridges.iter().enumerate() {
                if v > *r {
                    color = blend(sky, land, 0.43 + 0.19 * j as f32)
                }
            }
            rgb.put_pixel(x, y, image::Rgb(color.map(|v| v as u8)));
        }
    }
    DynamicImage::ImageRgb8(rgb)
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Synthetic JPEGs for a disposable simulator. Only write into a new directory.
    #[test]
    #[ignore = "fixture generator for a separate PhotoKit simulator"]
    fn simulator_fixtures() {
        let path = std::path::Path::new("build/simulator-photos");
        std::fs::create_dir(path).unwrap();
        for i in 0..256 {
            let bytes = jpeg(&sample(i, 320), 90).unwrap();
            std::fs::write(path.join(format!("sample-{i:03}.jpg")), bytes).unwrap();
        }
        std::fs::write(
            path.join("LICENSE.txt"),
            "Procedural landscapes by The Daybrite Project. SPDX-License-Identifier: CC-BY-SA-4.0",
        )
        .unwrap();
    }
    #[test]
    #[ignore = "allocates a 24-megapixel synthetic image"]
    fn large_still() {
        // Sparse horizontal color bands keep this a decode and transform test,
        // independent of random fixture entropy and real photo contents.
        let mut rgb = image::RgbImage::new(6000, 4000);
        for (row, pixels) in rgb
            .as_mut()
            .as_chunks_mut::<18000>()
            .0
            .iter_mut()
            .enumerate()
        {
            pixels.fill((row / 16) as u8);
        }
        let encoded = jpeg(&DynamicImage::ImageRgb8(rgb), 88).unwrap();
        let start = std::time::Instant::now();
        let image = decode(&encoded).unwrap();
        assert_eq!(image.dimensions(), (6000, 4000));
        let decoded = start.elapsed();
        let preview = image.thumbnail(1280, 1280);
        assert_eq!(preview.dimensions(), (1280, 853));
        let edit = Edit {
            crop: 1,
            size: 2,
            filter: 1,
            turns: 0,
        };
        let result = edit.render(image);
        assert_eq!(result.dimensions(), (1000, 1000));
        assert_eq!(
            decode(&jpeg(&result, 94).unwrap()).unwrap().dimensions(),
            (1000, 1000)
        );
        eprintln!(
            "24 MP synthetic JPEG decode {:?}, total with preview and render {:?}",
            decoded,
            start.elapsed()
        );
    }

    #[test]
    fn crop_rotate_resize() {
        let img = sample(1, 400);
        let out = Edit {
            turns: 1,
            crop: 2,
            filter: 1,
            size: 1,
        }
        .render(img);
        assert_eq!(out.dimensions(), (150, 112));
        assert_eq!(out.color(), image::ColorType::L8);
        assert!(decode(&jpeg(&out, 90).unwrap()).is_some());
        assert!(decode(b"invalid image").is_none());
    }
}
