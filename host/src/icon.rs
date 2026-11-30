use png::{BitDepth, ColorType, Decoder, Encoder, Transformations};
use std::{error::Error, io::Cursor};

// Five-by-seven block capitals, drawn at integer scale for small shell icons.
const CAPITALS: [[u8; 7]; 26] = [
    [14, 17, 17, 31, 17, 17, 17], // A
    [30, 17, 17, 30, 17, 17, 30],
    [14, 17, 16, 16, 16, 17, 14],
    [30, 17, 17, 17, 17, 17, 30],
    [31, 16, 16, 30, 16, 16, 31],
    [31, 16, 16, 30, 16, 16, 16],
    [14, 17, 16, 23, 17, 17, 15],
    [17, 17, 17, 31, 17, 17, 17],
    [31, 4, 4, 4, 4, 4, 31],
    [7, 2, 2, 2, 2, 18, 12],
    [17, 18, 20, 24, 20, 18, 17],
    [16, 16, 16, 16, 16, 16, 31],
    [17, 27, 21, 21, 17, 17, 17],
    [17, 25, 21, 19, 17, 17, 17],
    [14, 17, 17, 17, 17, 17, 14],
    [30, 17, 17, 30, 16, 16, 16],
    [14, 17, 17, 17, 21, 18, 13],
    [30, 17, 17, 30, 20, 18, 17],
    [15, 16, 16, 14, 1, 1, 30],
    [31, 4, 4, 4, 4, 4, 4],
    [17, 17, 17, 17, 17, 17, 14],
    [17, 17, 17, 17, 17, 10, 4],
    [17, 17, 17, 21, 21, 27, 17],
    [17, 17, 10, 4, 10, 17, 17],
    [17, 17, 10, 4, 4, 4, 4],
    [31, 1, 2, 4, 8, 16, 31], // Z
];

pub struct Icon {
    pub rgba: Vec<u8>,
    pub size: u32,
}

impl Icon {
    pub fn decode(data: &[u8]) -> Result<Self, Box<dyn Error>> {
        if data.len() > 1024 * 1024 {
            return Err("Icon exceeds 1 MiB.".into());
        }
        let mut decoder = Decoder::new(Cursor::new(data));
        decoder.set_transformations(Transformations::normalize_to_color8());
        let mut reader = decoder.read_info()?;
        let info = reader.info();
        if info.width != info.height || !(16..=256).contains(&info.width) {
            return Err("Choose a square PNG icon between 16 and 256 pixels.".into());
        }
        let mut buf = vec![0; reader.output_buffer_size().ok_or("Invalid icon size")?];
        let frame = reader.next_frame(&mut buf)?;
        let mut rgba = Vec::with_capacity((frame.width * frame.height * 4) as usize);
        for p in buf[..frame.buffer_size()].chunks_exact(frame.color_type.samples()) {
            rgba.extend_from_slice(&match frame.color_type {
                ColorType::Rgba => [p[0], p[1], p[2], p[3]],
                ColorType::Rgb => [p[0], p[1], p[2], 255],
                ColorType::GrayscaleAlpha => [p[0], p[0], p[0], p[1]],
                ColorType::Grayscale => [p[0], p[0], p[0], 255],
                ColorType::Indexed => return Err("Palette expansion failed.".into()),
            });
        }
        Ok(Self {
            rgba,
            size: frame.width,
        })
    }

    pub fn initial(name: &str, id: &str) -> Self {
        let initial = name
            .chars()
            .find(|c| c.is_alphabetic())
            .filter(|c| c.is_ascii_alphabetic())
            .or_else(|| id.chars().next().filter(|c| c.is_ascii_alphabetic()))
            .unwrap_or('R')
            .to_ascii_uppercase() as usize;
        let rows = CAPITALS[initial - 'A' as usize];
        const SIZE: usize = 64;
        const SCALE: usize = 6;
        let mut rgba = [24, 50, 78, 255].repeat(SIZE * SIZE);
        for (row, bits) in rows.into_iter().enumerate() {
            for column in 0..5 {
                if bits & (1 << (4 - column)) == 0 {
                    continue;
                }
                for y in 11 + row * SCALE..11 + (row + 1) * SCALE {
                    for x in 17 + column * SCALE..17 + (column + 1) * SCALE {
                        let offset = 4 * (y * SIZE + x);
                        rgba[offset..offset + 4].copy_from_slice(&[255, 255, 255, 255]);
                    }
                }
            }
        }
        Self {
            rgba,
            size: SIZE as u32,
        }
    }

    #[cfg(target_os = "macos")]
    pub fn icns(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        // ic08 is a 256px PNG. Upscale fallback artwork without platform tools.
        let mut pixels = Vec::with_capacity(256 * 256 * 4);
        for y in 0..256 {
            for x in 0..256 {
                let at = ((y * self.size / 256 * self.size + x * self.size / 256) * 4) as usize;
                pixels.extend_from_slice(&self.rgba[at..at + 4]);
            }
        }
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, 256, 256);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        encoder.write_header()?.write_image_data(&pixels)?;
        let mut result = b"icns".to_vec();
        result.extend_from_slice(&((png.len() + 16) as u32).to_be_bytes());
        result.extend_from_slice(b"ic08");
        result.extend_from_slice(&((png.len() + 8) as u32).to_be_bytes());
        result.extend(png);
        Ok(result)
    }

    #[cfg(windows)]
    pub fn ico(&self) -> Result<Vec<u8>, Box<dyn Error>> {
        let mut png = Vec::new();
        let mut encoder = Encoder::new(&mut png, self.size, self.size);
        encoder.set_color(ColorType::Rgba);
        encoder.set_depth(BitDepth::Eight);
        encoder.write_header()?.write_image_data(&self.rgba)?;
        // ICO permits a PNG payload. A dimension byte of zero represents 256.
        let dim = self.size as u8;
        let mut ico = vec![0, 0, 1, 0, 1, 0, dim, dim, 0, 0, 1, 0, 32, 0];
        ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
        ico.extend_from_slice(&22u32.to_le_bytes());
        ico.extend_from_slice(&png);
        Ok(ico)
    }
}

#[cfg(test)]
mod tests {
    use super::Icon;

    #[test]
    fn fallback_uses_the_display_initial_with_the_id_as_backup() {
        let i = Icon::initial("Inkplate", "art-editor");
        let s = Icon::initial("Strata", "art-editor");
        assert_ne!(i.rgba, s.rgba);
        assert_eq!(i.rgba, Icon::initial("  ★ inkplate", "art-editor").rgba);
        assert_eq!(i.rgba, Icon::initial("画像編集", "inkplate").rgba);
        let pixel = |x: usize, y: usize| &i.rgba[(64 * y + x) * 4..][..4];
        assert_eq!(pixel(19, 13), [255, 255, 255, 255]);
        assert_eq!(pixel(19, 19), [24, 50, 78, 255]);
        assert_eq!(pixel(31, 19), [255, 255, 255, 255]);
    }
}
