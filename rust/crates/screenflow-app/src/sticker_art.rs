//! As figurinhas na tela: abre o arquivo `.sfst` (os quadros em PNG/JPEG, cada um trocando só um retângulo do anterior),
//! monta os quadros inteiros e guarda as texturas, para a grade do painel e a prévia (animando).

use egui::{ColorImage, Context, TextureHandle, TextureOptions};
use screenflow_media::sticker::{Sticker, StickerFrameFormat, frame_at};
use screenflow_media::sticker_library::StickerLibrary;
use std::collections::HashMap;

/// Os quadros já montados de uma figurinha.
pub struct Decoded {
    pub frames: Vec<ColorImage>,
    pub delays_ms: Vec<i32>,
    pub loops: i32,
}

/// Monta os quadros da figurinha, reduzidos para caber em `max_side` pixels. Nada se o arquivo não abrir.
pub fn decode(data: &[u8], max_side: u32) -> Option<Decoded> {
    let sticker = Sticker::try_read(data)?;
    let (w, h) = (sticker.width as u32, sticker.height as u32);
    let mut canvas = image::RgbaImage::new(w, h);
    let scale = (max_side as f32 / w.max(h) as f32).min(1.0);
    let (tw, th) = (((w as f32 * scale).round() as u32).max(1), ((h as f32 * scale).round() as u32).max(1));
    let mut frames = Vec::with_capacity(sticker.frames.len());
    let mut delays_ms = Vec::with_capacity(sticker.frames.len());
    for frame in &sticker.frames {
        let patch = patch(frame.format, &frame.color, &frame.alpha)?;
        if patch.width() != frame.width as u32 || patch.height() != frame.height as u32 {
            return None;
        }
        for (px, py, pixel) in patch.enumerate_pixels() {
            let (x, y) = (frame.x as u32 + px, frame.y as u32 + py);
            if x < w && y < h {
                canvas.put_pixel(x, y, *pixel);
            }
        }
        let shown = if scale < 1.0 { image::imageops::resize(&canvas, tw, th, image::imageops::FilterType::Triangle) } else { canvas.clone() };
        frames.push(ColorImage::from_rgba_unmultiplied([shown.width() as usize, shown.height() as usize], shown.as_raw()));
        delays_ms.push(frame.delay_ms);
    }
    Some(Decoded { frames, delays_ms, loops: sticker.loops })
}

/// Um quadro em RGBA: o PNG já com a transparência, o JPEG opaco, ou o JPEG com a transparência num PNG cinza.
fn patch(format: StickerFrameFormat, color: &[u8], alpha: &[u8]) -> Option<image::RgbaImage> {
    match format {
        StickerFrameFormat::Png => Some(image::load_from_memory_with_format(color, image::ImageFormat::Png).ok()?.to_rgba8()),
        StickerFrameFormat::Jpeg => Some(image::load_from_memory_with_format(color, image::ImageFormat::Jpeg).ok()?.to_rgba8()),
        StickerFrameFormat::JpegAlpha => {
            let mut rgba = image::load_from_memory_with_format(color, image::ImageFormat::Jpeg).ok()?.to_rgba8();
            let mask = image::load_from_memory_with_format(alpha, image::ImageFormat::Png).ok()?.to_luma8();
            if mask.dimensions() != rgba.dimensions() {
                return None;
            }
            for (pixel, a) in rgba.pixels_mut().zip(mask.pixels()) {
                pixel.0[3] = a.0[0];
            }
            Some(rgba)
        }
    }
}

/// Uma figurinha pronta para desenhar.
pub struct Art {
    pub textures: Vec<TextureHandle>,
    pub delays_ms: Vec<i32>,
    pub loops: i32,
}

impl Art {
    /// O quadro do momento (`elapsed_ms` desde que começou a tocar).
    pub fn frame(&self, elapsed_ms: i64) -> &TextureHandle {
        &self.textures[frame_at(&self.delays_ms, self.loops, elapsed_ms).min(self.textures.len() - 1)]
    }

    pub fn animated(&self) -> bool {
        self.textures.len() > 1
    }
}

/// As figurinhas já abertas (pelo id). Abre poucas por quadro, para a janela não travar com um pacote grande.
#[derive(Default)]
pub struct ArtCache {
    items: HashMap<String, Option<Art>>,
    opened_this_frame: (u64, usize),
}

/// Quantas figurinhas abrem num quadro só.
const PER_FRAME: usize = 4;
/// O lado das miniaturas em pixels (a célula tem 98 pontos; com a escala de 150% a 192 fica nítida).
const SIDE: u32 = 192;

impl ArtCache {
    /// A figurinha `id` (nada enquanto não abriu, ou se o arquivo estiver estragado).
    pub fn get(&mut self, ctx: &Context, library: &StickerLibrary, id: &str) -> Option<&Art> {
        if !self.items.contains_key(id) {
            let pass = ctx.cumulative_pass_nr();
            if self.opened_this_frame.0 != pass {
                self.opened_this_frame = (pass, 0);
            }
            if self.opened_this_frame.1 >= PER_FRAME {
                ctx.request_repaint();
                return None;
            }
            self.opened_this_frame.1 += 1;
            let art = library.read(id).and_then(|data| decode(&data, SIDE)).map(|decoded| Art {
                textures: decoded
                    .frames
                    .into_iter()
                    .enumerate()
                    .map(|(i, image)| ctx.load_texture(format!("figurinha-{id}-{i}"), image, TextureOptions::LINEAR))
                    .collect(),
                delays_ms: decoded.delays_ms,
                loops: decoded.loops,
            });
            self.items.insert(id.to_owned(), art);
        }
        self.items.get(id).and_then(Option::as_ref)
    }

    /// Esquece uma figurinha (apagada ou trocada).
    pub fn forget(&mut self, id: &str) {
        self.items.remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use screenflow_media::sticker::StickerFrame;

    fn png(w: u32, h: u32, rgba: [u8; 4]) -> Vec<u8> {
        let image = image::RgbaImage::from_pixel(w, h, image::Rgba(rgba));
        let mut out = std::io::Cursor::new(Vec::new());
        image.write_to(&mut out, image::ImageFormat::Png).unwrap();
        out.into_inner()
    }

    #[test]
    fn frames_patch_only_their_rectangle() {
        let frames = [
            StickerFrame { delay_ms: 100, x: 0, y: 0, width: 64, height: 64, format: StickerFrameFormat::Png, color: png(64, 64, [255, 0, 0, 255]), alpha: Vec::new() },
            StickerFrame { delay_ms: 100, x: 32, y: 32, width: 32, height: 32, format: StickerFrameFormat::Png, color: png(32, 32, [0, 0, 255, 128]), alpha: Vec::new() },
        ];
        let data = Sticker::write(64, 64, &frames, 0, &[], 0).expect("figurinha");
        let decoded = decode(&data, 192).expect("abre");
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.delays_ms, vec![100, 100]);
        let second = &decoded.frames[1];
        assert_eq!(second.resolution(), [64, 64]);
        assert_eq!(second.pixels()[0].to_srgba_unmultiplied(), [255, 0, 0, 255]);
        let corner = second.pixels()[63 * 64 + 63].to_srgba_unmultiplied();
        assert_eq!((corner[2], corner[3]), (255, 128));
    }

    #[test]
    fn large_stickers_are_reduced_and_broken_ones_refused() {
        let frames = [StickerFrame { delay_ms: 0, x: 0, y: 0, width: 320, height: 160, format: StickerFrameFormat::Png, color: png(320, 160, [9, 9, 9, 255]), alpha: Vec::new() }];
        let data = Sticker::write(320, 160, &frames, 0, &[], 0).expect("figurinha");
        assert_eq!(decode(&data, 96).expect("abre").frames[0].resolution(), [96, 48]);
        assert!(decode(&data[..data.len() - 5], 96).is_none());
    }
}
