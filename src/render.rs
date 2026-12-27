//! Isometric preview renderer: a small z-buffer triangle rasterizer over
//! the same boxes that go into the GLB, using the same baked three-face
//! shading, so the PNG is an honest picture of the model.

use crate::png::encode_png;
use crate::scene::{mix64, shade, Box3, Rgb, Scene};

pub const PREVIEW_WIDTH: u32 = 1024;
pub const PREVIEW_HEIGHT: u32 = 768;

pub struct Preview {
    pub png: Vec<u8>,
    pub colors: usize,
    pub width: u32,
    pub height: u32,
}

/// Project internal coordinates to isometric screen space (2:1 dimetric).
/// Depth grows toward the camera along (1, 1, 1), so the visible faces
/// are +x, +y, and +z.
fn project(p: [f32; 3]) -> (f32, f32, f32) {
    (p[0] - p[1], (p[0] + p[1]) * 0.5 - p[2], p[0] + p[1] + p[2])
}

/// The three camera-facing quads of a box, with their shade indices.
fn visible_faces(b: &Box3) -> [([[f32; 3]; 4], usize); 3] {
    let [x0, y0, z0] = b.min;
    let [x1, y1, z1] = b.max;
    [
        // +z top
        ([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], 0),
        // +x
        ([[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], 1),
        // +y
        ([[x1, y1, z0], [x0, y1, z0], [x0, y1, z1], [x1, y1, z1]], 2),
    ]
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [
        (f32::from(a[0]) * (1.0 - t) + f32::from(b[0]) * t).round() as u8,
        (f32::from(a[1]) * (1.0 - t) + f32::from(b[1]) * t).round() as u8,
        (f32::from(a[2]) * (1.0 - t) + f32::from(b[2]) * t).round() as u8,
    ]
}

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<Rgb>,
    depth: Vec<f32>,
}

impl Canvas {
    fn new(width: u32, height: u32, bg: Rgb) -> Self {
        let (width, height) = (width as usize, height as usize);
        Canvas {
            width,
            height,
            pixels: vec![bg; width * height],
            depth: vec![f32::NEG_INFINITY; width * height],
        }
    }

    fn set(&mut self, x: i32, y: i32, color: Rgb) {
        if x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height {
            self.pixels[y as usize * self.width + x as usize] = color;
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, radius: f32, color: Rgb) {
        let x0 = (cx - radius).floor() as i32;
        let x1 = (cx + radius).ceil() as i32;
        let y0 = (cy - radius).floor() as i32;
        let y1 = (cy + radius).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 + 0.5 - cx;
                let dy = y as f32 + 0.5 - cy;
                if dx * dx + dy * dy <= radius * radius {
                    self.set(x, y, color);
                }
            }
        }
    }

    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, color: Rgb) {
        let x0 = (cx - rx).floor() as i32;
        let x1 = (cx + rx).ceil() as i32;
        let y0 = (cy - ry).floor() as i32;
        let y1 = (cy + ry).ceil() as i32;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, color);
                }
            }
        }
    }

    fn triangle(&mut self, pts: [(f32, f32, f32); 3], color: Rgb) {
        let (x0, y0, d0) = pts[0];
        let (x1, y1, d1) = pts[1];
        let (x2, y2, d2) = pts[2];
        let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area.abs() < 1e-9 {
            return;
        }
        let min_x = x0.min(x1).min(x2).floor() as i32;
        let max_x = x0.max(x1).max(x2).ceil() as i32;
        let min_y = y0.min(y1).min(y2).floor() as i32;
        let max_y = y0.max(y1).max(y2).ceil() as i32;
        for py in min_y..=max_y {
            if py < 0 || py as usize >= self.height {
                continue;
            }
            for px in min_x..=max_x {
                if px < 0 || px as usize >= self.width {
                    continue;
                }
                let cx = px as f32 + 0.5;
                let cy = py as f32 + 0.5;
                let w0 = ((x1 - cx) * (y2 - cy) - (y1 - cy) * (x2 - cx)) / area;
                let w1 = ((x2 - cx) * (y0 - cy) - (y2 - cy) * (x0 - cx)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-9 || w1 < -1e-9 || w2 < -1e-9 {
                    continue;
                }
                let depth = w0 * d0 + w1 * d1 + w2 * d2;
                let idx = py as usize * self.width + px as usize;
                if depth > self.depth[idx] + 1e-5 {
                    self.depth[idx] = depth;
                    self.pixels[idx] = color;
                }
            }
        }
    }
}

/// Deterministic background decoration per theme: stars and a crescent
/// moon at night, a sun by day, falling snow in winter.
fn decorate(canvas: &mut Canvas, scene: &Scene) {
    let theme = scene.theme;
    let w = canvas.width as f32;
    let h = canvas.height as f32;
    let dim = mix(theme.bg, theme.bg_decor, 0.45);
    match theme.name {
        "harbor-night" => {
            for i in 0..160u64 {
                let hash = mix64(scene.seed ^ i.wrapping_mul(0x9e37_79b9) ^ 0x57a2);
                let x = (hash % 10000) as f32 / 10000.0 * w;
                let y = ((hash >> 20) % 10000) as f32 / 10000.0 * h * 0.72;
                let color = if hash % 3 == 0 { theme.bg_decor } else { dim };
                canvas.set(x as i32, y as i32, color);
                if hash % 7 == 0 {
                    canvas.set(x as i32 + 1, y as i32, color);
                    canvas.set(x as i32, y as i32 + 1, color);
                }
            }
            canvas.disc(w * 0.86, h * 0.13, h * 0.045, theme.bg_decor);
            canvas.disc(
                w * 0.86 + h * 0.028,
                h * 0.13 - h * 0.012,
                h * 0.04,
                theme.bg,
            );
        }
        "forest-day" | "desert" | "autumn" => {
            canvas.disc(
                w * 0.88,
                h * 0.14,
                h * 0.075,
                mix(theme.bg, theme.bg_decor, 0.55),
            );
            canvas.disc(w * 0.88, h * 0.14, h * 0.052, theme.bg_decor);
            if theme.name == "forest-day" {
                let cloud = [255, 255, 255];
                canvas.ellipse(w * 0.16, h * 0.12, w * 0.07, h * 0.028, cloud);
                canvas.ellipse(w * 0.2, h * 0.1, w * 0.05, h * 0.024, cloud);
                canvas.ellipse(w * 0.62, h * 0.08, w * 0.055, h * 0.022, cloud);
            }
        }
        "snow" => {
            for i in 0..220u64 {
                let hash = mix64(scene.seed ^ i.wrapping_mul(0x85eb_ca6b) ^ 0x5907);
                let x = (hash % 10000) as f32 / 10000.0 * w;
                let y = ((hash >> 20) % 10000) as f32 / 10000.0 * h;
                canvas.set(x as i32, y as i32, theme.bg_decor);
                if hash % 5 == 0 {
                    canvas.set(x as i32 + 1, y as i32, theme.bg_decor);
                    canvas.set(x as i32, y as i32 + 1, theme.bg_decor);
                    canvas.set(x as i32 + 1, y as i32 + 1, theme.bg_decor);
                }
            }
        }
        _ => {}
    }
}

fn render_indexed(scene: &Scene, width: u32, height: u32) -> (Vec<Rgb>, Vec<u8>) {
    // Fit the projected bounds of every box into the canvas with a margin.
    let (mut min_x, mut min_y) = (f32::INFINITY, f32::INFINITY);
    let (mut max_x, mut max_y) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
    for b in &scene.boxes {
        for x in [b.min[0], b.max[0]] {
            for y in [b.min[1], b.max[1]] {
                for z in [b.min[2], b.max[2]] {
                    let (sx, sy, _) = project([x, y, z]);
                    min_x = min_x.min(sx);
                    max_x = max_x.max(sx);
                    min_y = min_y.min(sy);
                    max_y = max_y.max(sy);
                }
            }
        }
    }
    let margin = 40.0;
    let scale = ((width as f32 - margin * 2.0) / (max_x - min_x))
        .min((height as f32 - margin * 2.0) / (max_y - min_y));
    let offset_x = (width as f32 - (max_x - min_x) * scale) / 2.0 - min_x * scale;
    let offset_y = (height as f32 - (max_y - min_y) * scale) / 2.0 - min_y * scale;
    let to_screen = |p: [f32; 3]| {
        let (sx, sy, depth) = project(p);
        (sx * scale + offset_x, sy * scale + offset_y, depth)
    };

    let mut canvas = Canvas::new(width, height, scene.theme.bg);
    decorate(&mut canvas, scene);

    // Soft ground shadow under the plinth.
    let (shadow_cx, shadow_cy, _) = to_screen([0.0, 0.0, -2.3]);
    let shadow_rx = (max_x - min_x) * scale * 0.46;
    canvas.ellipse(
        shadow_cx,
        shadow_cy + 6.0,
        shadow_rx,
        shadow_rx * 0.16,
        mix(scene.theme.bg, [0, 0, 0], 0.28),
    );

    for b in &scene.boxes {
        for (corners, shade_idx) in visible_faces(b) {
            let color = shade(b.color, shade_idx);
            let pts: Vec<(f32, f32, f32)> = corners.iter().map(|&c| to_screen(c)).collect();
            canvas.triangle([pts[0], pts[1], pts[2]], color);
            canvas.triangle([pts[0], pts[2], pts[3]], color);
        }
    }

    // Build the palette in first-occurrence scan order (deterministic);
    // the hash map is only a lookup, never iterated for output.
    let mut palette: Vec<Rgb> = Vec::new();
    let mut lookup: std::collections::HashMap<Rgb, u8> = std::collections::HashMap::new();
    let mut indices = Vec::with_capacity(canvas.pixels.len());
    for pixel in &canvas.pixels {
        let idx = match lookup.get(pixel) {
            Some(&i) => i,
            None => {
                let i = palette.len() as u8;
                palette.push(*pixel);
                lookup.insert(*pixel, i);
                i
            }
        };
        indices.push(idx);
    }
    debug_assert!(palette.len() <= 256, "palette overflow: {}", palette.len());
    (palette, indices)
}

pub fn render_preview(scene: &Scene, width: u32, height: u32) -> Preview {
    let (palette, indices) = render_indexed(scene, width, height);
    let seed_text = scene.seed.to_string();
    let size_text = scene.size.to_string();
    let png = encode_png(
        width,
        height,
        &palette,
        &indices,
        &[
            ("Seed", &seed_text),
            ("Theme", scene.theme.name),
            ("Size", &size_text),
            (
                "Software",
                concat!("dioramafit ", env!("CARGO_PKG_VERSION")),
            ),
        ],
    );
    Preview {
        png,
        colors: palette.len(),
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{generate, theme_by_name, THEMES};

    #[test]
    fn preview_palette_fits_and_scene_is_visible() {
        for theme in &THEMES {
            let scene = generate(42, theme, 11);
            let (palette, indices) = render_indexed(&scene, 512, 384);
            assert!(
                palette.len() <= 256,
                "{} palette {}",
                theme.name,
                palette.len()
            );
            let bg_idx = palette.iter().position(|c| *c == theme.bg).unwrap() as u8;
            let non_bg = indices.iter().filter(|&&i| i != bg_idx).count();
            let fraction = non_bg as f32 / indices.len() as f32;
            assert!(
                fraction > 0.15,
                "{} scene covers only {fraction:.2} of the preview",
                theme.name
            );
        }
    }

    #[test]
    fn preview_png_is_deterministic() {
        let scene = generate(42, theme_by_name("harbor-night").unwrap(), 11);
        let a = render_preview(&scene, PREVIEW_WIDTH, PREVIEW_HEIGHT);
        let b = render_preview(&scene, PREVIEW_WIDTH, PREVIEW_HEIGHT);
        assert_eq!(a.png, b.png);
        assert_eq!(&a.png[0..8], b"\x89PNG\r\n\x1a\n");
        assert!(a.colors <= 256);
    }
}
