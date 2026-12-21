//! Atmospheric procedural backdrops matched to all nine Motion skins.
//! Adapted from gizlet/motion's gallery paintings, framed cleanly for a full-bleed dance stage.
use crate::skin::{point, rect, rgb, Skin};
use motion::ffi::{self as rl, Color};

#[path = "night.rs"]
mod night;

const W: usize = 1408;
const H: usize = 768;
const SUN: f32 = 0.60;
const SHORE: usize = 436;

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
fn fade(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn tint(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| lerp(x as f32, y as f32, t) as u8;
    Color {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
        a: 255,
    }
}
fn hash(x: i32, y: i32) -> f32 {
    let v = (x as u32).wrapping_mul(1597334677) ^ (y as u32).wrapping_mul(3812015801);
    let v = (v ^ (v >> 16)).wrapping_mul(0x7feb352d);
    (v ^ (v >> 15)) as f32 / u32::MAX as f32 - 0.5
}
fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor() as i32, y.floor() as i32);
    let s = fade(x - i as f32);
    let row = |j| lerp(hash(i, j), hash(i + 1, j), s);
    lerp(row(j), row(j + 1), fade(y - j as f32))
}

fn pine(px: &mut [Color], x: i32, y: i32, h: i32, ink: Color, alpha: f32) {
    for i in 0..h {
        let f = i as f32 / h as f32;
        let lean = (hash(x, y) * f * f * h as f32 * 0.21) as i32;
        let span = if f > 0.21 {
            (h - i) as f32 * 0.24 * (0.78 + hash(x, i / 2))
        } else {
            0.
        };
        for d in -(span as i32)..=span as i32 {
            let col = x + d + lean;
            if !(0..W as i32).contains(&col) {
                continue;
            }
            let row = y - i + (d.abs() as f32 * (0.37 + hash(x + d, i))) as i32;
            if !(0..H as i32).contains(&row) {
                continue;
            }
            let c = &mut px[row as usize * W + col as usize];
            let a = if d == 0 {
                0.96
            } else {
                0.66 + hash(i + d, x) * 0.64
            };
            *c = tint(*c, ink, alpha * a);
        }
    }
}

fn hills(
    px: &mut [Color],
    layer: i32,
    outline: &[(i32, i32)],
    strength: f32,
    mist: f32,
    trees: f32,
) {
    let ink = tint(rgb(0x52685e), rgb(0x092b2a), strength);
    let mut ridge = [0.; W];
    let k = layer as f32 * 97.;
    for segment in outline.windows(2) {
        let ((a, b), (c, d)) = (segment[0], segment[1]);
        for i in a..c {
            let x = i as f32;
            let t = (i - a) as f32 / (c - a) as f32;
            let top = lerp(b as f32, d as f32, lerp(t, fade(t), 0.46))
                + noise(x / 47., k) * 33.
                + noise(x / 16., k) * 14.
                + noise(x / 5., k) * 6.
                + hash(i, layer) * 3.;
            ridge[i as usize] = top;
            for j in (top.max(0.0) as usize)..SHORE {
                let y = j as f32;
                let depth = y - top;
                let u = x + depth * 0.16;
                let stone = noise(u / 18., y / 56. + k) * 0.34
                    + noise(u / 4., y / 34. + k) * 0.16
                    + hash(i, layer) * 0.064;
                let fog = noise(x / 140., y / 25. + k) * 40.;
                let wet = fade(1. - (depth + fog) / mist);
                let a = (strength * (0.13 + wet * (0.92 + stone))).clamp(0., 1.);
                let color = &mut px[j * W + i as usize];
                *color = tint(*color, ink, a);
            }
        }
    }
    if trees > 0. {
        for (i, &top) in ridge.iter().enumerate() {
            let r = hash(i as i32, layer + 31);
            if r < 0.18 || top > 432. {
                continue;
            }
            let size = (0.5 + hash(i as i32, layer + 102)).powi(3);
            let h = 4. + trees * size * (0.8 + noise(i as f32 / 32., k));
            pine(px, i as i32, top as i32 + 2, h as i32, ink, strength);
        }
    }
}

fn lake(px: &mut [Color]) {
    for j in SHORE..H {
        let z = (j - SHORE) as f32;
        let base = tint(rgb(0x325a57), rgb(0x112527), fade(z / 320.));
        let depth = fade(z / 56.);
        let skew = hash(42, j as i32);
        for i in 0..W {
            let x = i as f32;
            let waves =
                noise(x / 37., z / 1.8) * 0.69 + noise(x / 105., z / 4.5) * 0.49 + skew * 0.19;
            let ripple = waves * (4. + z * 0.57);
            let row =
                (SHORE as f32 - 1. - z * 1.05 + ripple).clamp(0., (SHORE - 1) as f32) as usize;
            let col = (x + ripple * 0.42).clamp(0., (W - 1) as f32) as usize;
            let reflection = px[row * W + col];
            let dark = fade((z + waves * 16.) / 68.);
            let light = (1. - dark) * (0.86 + waves * 0.24) + 0.07 * (1. - z / 360.);
            let mut c = tint(base, reflection, light);
            let gleam = fade(1. - (x - SUN * W as f32 + skew * 49.).abs() / (51. + z * 0.4));
            let copper = gleam * (0.19 + fade((waves - 0.09) * 3.2) * 0.75) * (1. - fade(z / 216.));
            c = tint(c, rgb(0xff8744), copper * (1. - depth * 0.58));
            let glint = fade((waves - 0.23) * 4.2) * (0.41 - 0.31 * depth);
            px[j * W + i] = tint(c, rgb(0xfef1ca), glint);
        }
    }
}

fn bake_ink() -> Vec<Color> {
    let mut px = vec![rgb(0); W * H];
    for j in 0..SHORE {
        let y = j as f32;
        for i in 0..W {
            let x = i as f32;
            let fiber = noise(x / 44., y / 39.) * 0.19 + noise(x / 9., y / 3.) * 0.11;
            let paper = tint(rgb(0xece4d3), rgb(0xfffcf0), 0.41 + y / 750. + fiber);
            let r = ((x - SUN * W as f32).powi(2) + (y - 221.).powi(2)).sqrt();
            let sun = tint(
                rgb(0xc8311d),
                rgb(0xfb8851),
                ((y - 79.) / 306. + fiber).clamp(0., 1.),
            );
            let pigment = fade((148. - r + hash(i as i32, j as i32) * 3. + fiber * 9.) / 3.);
            px[j * W + i] = tint(paper, sun, pigment);
        }
    }
    hills(
        &mut px,
        0,
        &[
            (0, 228),
            (137, 274),
            (221, 222),
            (271, 263),
            (342, 250),
            (426, 296),
            (517, 262),
            (547, 270),
            (605, 225),
            (637, 269),
            (673, 258),
            (738, 308),
            (831, 330),
            (953, 313),
            (1006, 266),
            (1038, 277),
            (1080, 208),
            (1119, 218),
            (1160, 155),
            (1198, 225),
            (1250, 173),
            (1290, 221),
            (1347, 142),
            (1408, 155),
        ],
        0.24,
        137.,
        0.,
    );
    hills(
        &mut px,
        1,
        &[
            (0, 280),
            (104, 305),
            (182, 257),
            (251, 288),
            (297, 270),
            (372, 315),
            (437, 286),
            (495, 305),
            (559, 281),
            (646, 347),
            (695, 326),
            (830, 385),
            (943, 351),
            (1017, 320),
            (1064, 327),
            (1128, 251),
            (1156, 276),
            (1192, 213),
            (1234, 246),
            (1280, 176),
            (1357, 217),
            (1408, 185),
        ],
        0.42,
        126.,
        8.,
    );
    hills(
        &mut px,
        2,
        &[
            (0, 266),
            (102, 279),
            (159, 258),
            (250, 314),
            (301, 295),
            (425, 370),
            (462, 346),
            (560, 370),
            (611, 358),
            (724, 405),
            (842, 426),
            (990, 373),
            (1033, 382),
            (1110, 315),
            (1148, 324),
            (1201, 262),
            (1288, 298),
            (1381, 211),
            (1408, 231),
        ],
        0.63,
        101.,
        18.,
    );
    hills(
        &mut px,
        3,
        &[
            (0, 320),
            (160, 293),
            (260, 341),
            (316, 327),
            (409, 375),
            (532, 407),
            (587, 395),
            (682, 445),
            (913, 451),
            (1002, 417),
            (1059, 398),
            (1112, 363),
            (1168, 348),
            (1253, 314),
            (1334, 275),
            (1408, 259),
        ],
        0.78,
        89.,
        27.,
    );
    hills(
        &mut px,
        4,
        &[
            (0, 313),
            (93, 335),
            (137, 320),
            (224, 353),
            (290, 360),
            (379, 397),
            (437, 412),
            (511, 448),
            (985, 453),
            (1103, 411),
            (1163, 401),
            (1243, 367),
            (1280, 342),
            (1375, 316),
            (1408, 328),
        ],
        0.97,
        139.,
        49.,
    );
    for j in 250..SHORE {
        for i in 0..W {
            let x = i as f32;
            let y = j as f32;
            let valley = fade(1. - (x - 812.).abs() / 365.);
            let a = valley * fade((y - 303. + noise(x / 115., y / 14.) * 17.) / 131.);
            let c = &mut px[j * W + i];
            *c = tint(*c, rgb(0xfffaf0), a * 0.93);
        }
    }
    for (x, y, size) in [
        (1027, 127, 12.),
        (1063, 107, 9.),
        (1098, 120, 6.),
        (1124, 87, 5.),
        (1150, 100, 4.),
    ] {
        for dx in -(size as i32)..=size as i32 {
            let u = dx as f32 / size;
            let f = u.abs();
            let arc = (1. - (f - 0.8).powi(2) * 1.56) * 0.31 + u * 0.11;
            let row = y as f32 - size * arc;
            for j in row as usize - 1..=row as usize + 2 {
                let d = (row - j as f32).abs();
                let a = (0.82 + size * 0.082 * (1. - f) - d).clamp(0., 0.91) * (1. - f.powi(4));
                let c = &mut px[j * W + (x + dx) as usize];
                *c = tint(*c, rgb(0x152424), a);
            }
        }
    }
    lake(&mut px);
    for (i, c) in px.iter_mut().enumerate() {
        let n = (hash(i as i32, 86) + hash(i as i32, 77)) * if i < W * SHORE { 13. } else { 7. };
        c.r = c.r.saturating_add_signed(n as i8);
        c.g = c.g.saturating_add_signed(n as i8);
        c.b = c.b.saturating_add_signed(n as i8);
    }
    px
}

pub struct Landscape {
    texture: Option<rl::Texture2D>,
    recent: Vec<(Skin, Vec<Color>)>,
}

impl Drop for Landscape {
    fn drop(&mut self) {
        if let Some(tex) = self.texture.take() {
            unsafe { rl::UnloadTexture(tex) }
        }
    }
}

impl Landscape {
    pub fn new() -> Self {
        Self {
            texture: None,
            recent: Vec::with_capacity(4),
        }
    }

    fn select(&mut self, skin: Skin) -> rl::Texture2D {
        if let Some(tex) = self.texture {
            if self.recent.first().is_some_and(|(k, _)| *k == skin) {
                return tex;
            }
        }
        if let Some(i) = self.recent.iter().position(|(key, _)| *key == skin) {
            self.recent[..=i].rotate_right(1);
        } else {
            self.recent.truncate(3);
            let pixels = if skin == Skin::Ink {
                bake_ink()
            } else {
                night::bake(skin)
            };
            self.recent.insert(0, (skin, pixels));
        }
        let (width, height) = if skin == Skin::Ink {
            (W, H)
        } else {
            (night::WIDTH, night::HEIGHT)
        };
        let image = rl::Image {
            data: self.recent[0].1.as_mut_ptr().cast(),
            width: width as i32,
            height: height as i32,
            mipmaps: 1,
            format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        };
        unsafe {
            if let Some(tex) = self.texture {
                if tex.width == image.width && tex.height == image.height {
                    rl::UpdateTexture(tex, image.data);
                    return tex;
                }
                rl::UnloadTexture(tex);
            }
            let tex = rl::LoadTextureFromImage(image);
            rl::SetTextureFilter(tex, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            self.texture = Some(tex);
            tex
        }
    }

    pub fn paint(&mut self, w: f32, h: f32, skin: Skin, sway_x: f32) {
        let tex = self.select(skin);
        let width = (tex.height as f32 * w / h).min(tex.width as f32);
        let height = width * h / w;
        let pan = (SUN + sway_x * 0.04).clamp(0.0, 1.0);
        unsafe {
            rl::DrawTexturePro(
                tex,
                rect(
                    (tex.width as f32 - width) * pan,
                    (tex.height as f32 - height) * 0.56,
                    width,
                    height,
                ),
                rect(0., 0., w, h),
                point(0., 0.),
                0.,
                rgb(0xffffff),
            )
        }
    }
}
