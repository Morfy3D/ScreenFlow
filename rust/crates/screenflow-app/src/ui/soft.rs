//! Um desenhista de software para o egui: transforma a saída de um quadro (triângulos com cor e textura) em pixels, sem
//! placa de vídeo. Serve para fotografar as telas em teste (Linux ou o CI do Windows) e comparar com as fotos da 1.8.5.
//! Mistura em espaço gama com alfa pré-multiplicado, como o desenhista wgpu do egui.

use egui::epaint::{ClippedPrimitive, Primitive, Vertex};
use egui::{Color32, ColorImage, TextureId, TexturesDelta};
use std::collections::HashMap;

/// As texturas que o egui pediu, e a imagem final.
#[derive(Default)]
pub struct SoftRenderer {
    textures: HashMap<TextureId, ColorImage>,
}

impl SoftRenderer {
    /// Aplica as mudanças de textura de um quadro.
    pub fn update(&mut self, delta: &TexturesDelta) {
        for (id, change) in delta.set.iter().flat_map(|(id, changes)| changes.iter().map(move |c| (id, c))) {
            let egui::ImageData::Color(image) = &change.image;
            match change.pos {
                None => {
                    self.textures.insert(*id, (**image).clone());
                }
                Some([x0, y0]) => {
                    let Some(target) = self.textures.get_mut(id) else { continue };
                    let width = target.width();
                    for y in 0..image.height() {
                        for x in 0..image.width() {
                            let (tx, ty) = (x0 + x, y0 + y);
                            if tx < width && ty < target.height() {
                                target.pixels_mut()[ty * width + tx] = image.pixels()[y * image.width() + x];
                            }
                        }
                    }
                }
            }
        }
    }

    /// Esquece as texturas liberadas no quadro (depois de desenhar).
    pub fn free(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.textures.remove(id);
        }
    }

    /// Desenha os triângulos numa imagem de `size` pixels (o fundo começa transparente).
    pub fn render(&self, primitives: &[ClippedPrimitive], pixels_per_point: f32, size: [usize; 2]) -> ColorImage {
        let [width, height] = size;
        let mut target = vec![[0f32; 4]; width * height];
        for primitive in primitives {
            let Primitive::Mesh(mesh) = &primitive.primitive else { continue };
            let clip = primitive.clip_rect;
            let clip_x0 = ((clip.min.x * pixels_per_point).round().max(0.0)) as usize;
            let clip_y0 = ((clip.min.y * pixels_per_point).round().max(0.0)) as usize;
            let clip_x1 = ((clip.max.x * pixels_per_point).round().max(0.0) as usize).min(width);
            let clip_y1 = ((clip.max.y * pixels_per_point).round().max(0.0) as usize).min(height);
            let texture = self.textures.get(&mesh.texture_id);
            for tri in mesh.indices.as_chunks::<3>().0 {
                let v = [&mesh.vertices[tri[0] as usize], &mesh.vertices[tri[1] as usize], &mesh.vertices[tri[2] as usize]];
                let p: Vec<(f32, f32)> = v.iter().map(|v| (v.pos.x * pixels_per_point, v.pos.y * pixels_per_point)).collect();
                let area = edge(p[0], p[1], p[2]);
                if area.abs() < 1e-9 {
                    continue;
                }
                let min_x = (p.iter().map(|q| q.0).fold(f32::MAX, f32::min).floor().max(clip_x0 as f32)) as usize;
                let max_x = (p.iter().map(|q| q.0).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(clip_x1);
                let min_y = (p.iter().map(|q| q.1).fold(f32::MAX, f32::min).floor().max(clip_y0 as f32)) as usize;
                let max_y = (p.iter().map(|q| q.1).fold(f32::MIN, f32::max).ceil().max(0.0) as usize).min(clip_y1);
                for y in min_y..max_y {
                    for x in min_x..max_x {
                        let c = (x as f32 + 0.5, y as f32 + 0.5);
                        let w0 = edge(p[1], p[2], c) / area;
                        let w1 = edge(p[2], p[0], c) / area;
                        let w2 = 1.0 - w0 - w1;
                        if w0 < -1e-6 || w1 < -1e-6 || w2 < -1e-6 {
                            continue;
                        }
                        let color = shade(&v, [w0, w1, w2], texture);
                        let dst = &mut target[y * width + x];
                        let k = 1.0 - color[3];
                        for i in 0..4 {
                            dst[i] = color[i] + dst[i] * k;
                        }
                    }
                }
            }
        }
        let pixels = target
            .iter()
            .map(|p| {
                let q = |x: f32| (x * 255.0).round().clamp(0.0, 255.0) as u8;
                Color32::from_rgba_premultiplied(q(p[0]), q(p[1]), q(p[2]), q(p[3]))
            })
            .collect();
        ColorImage::new(size, pixels)
    }
}

fn edge(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0)
}

fn channels(c: Color32) -> [f32; 4] {
    [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0, c.a() as f32 / 255.0]
}

fn shade(v: &[&Vertex; 3], w: [f32; 3], texture: Option<&ColorImage>) -> [f32; 4] {
    let mut color = [0f32; 4];
    let (mut u, mut t) = (0f32, 0f32);
    for i in 0..3 {
        let c = channels(v[i].color);
        for k in 0..4 {
            color[k] += c[k] * w[i];
        }
        u += v[i].uv.x * w[i];
        t += v[i].uv.y * w[i];
    }
    if let Some(texture) = texture {
        let sample = bilinear(texture, u, t);
        for k in 0..4 {
            color[k] *= sample[k];
        }
    }
    color
}

fn bilinear(texture: &ColorImage, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (texture.width(), texture.height());
    let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let (x0, y0) = (x.floor() as usize, y.floor() as usize);
    let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
    let (fx, fy) = (x - x0 as f32, y - y0 as f32);
    let px = |x: usize, y: usize| channels(texture.pixels()[y * w + x]);
    let (a, b, c, d) = (px(x0, y0), px(x1, y0), px(x0, y1), px(x1, y1));
    let mut out = [0f32; 4];
    for k in 0..4 {
        out[k] = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
    }
    out
}
