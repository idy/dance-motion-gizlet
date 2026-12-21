//! Night & studio backdrops for Neon, Chalk, Rig, Mech, G1, Tesla, Male, and Female skins.
use super::{fade, hash, noise, rgb, tint, Color, Skin};
use Skin::*;

pub(super) const WIDTH: usize = 880;
pub(super) const HEIGHT: usize = 480;
const HORIZON: usize = 266;

fn glow(distance: f32, width: f32) -> f32 {
    1. / (1. + (distance / width).powi(2))
}

fn light(c: Color, lamp: u32, power: f32) -> Color {
    let l = rgb(lamp);
    let ch = |a: u8, b: u8| (a as f32 + power * b as f32).min(255.) as u8;
    Color {
        r: ch(c.r, l.r),
        g: ch(c.g, l.g),
        b: ch(c.b, l.b),
        a: 255,
    }
}

fn stars(px: &mut [Color], skin: Skin) {
    let chalk = skin == Chalk;
    for k in 0..480 {
        let x = (12. + (hash(k, 7) + 0.5) * 854.) as i32;
        let y = (12. + (hash(k, 8) + 0.5) * 194.) as i32;
        let (cy, r) = match skin {
            Neon => (154, 70),
            Tesla => (153, 60),
            Mech => (163, 85),
            Chalk => (106, 34),
            _ => (0, 0),
        };
        if (x - 636).pow(2) + (y - cy).pow(2) < r * r {
            continue;
        }
        let sparkle = if k < 25 { 1. } else { 0.16 };
        let power = (0.65 + hash(k, 9))
            * if y < 45 || (x < 320 && y < 165) {
                0.38
            } else {
                1.
            };
        let arm = if chalk { 7 } else { 4 };
        let r = if k < 25 { arm } else { 1 };
        let lamp = if chalk && k % 2 == 0 {
            0xffc962
        } else {
            0xabdeff
        };
        for j in -r..=r {
            for i in -r..=r {
                let d = (i * i + j * j) as f32;
                let t = if d == 0. {
                    1.
                } else if i == 0 || j == 0 {
                    sparkle / (1. + d * 0.38)
                } else {
                    sparkle / (1. + d * 2.)
                };
                let c = &mut px[(y + j) as usize * WIDTH + (x + i) as usize];
                *c = light(*c, lamp, power * t);
            }
        }
    }
}

fn sky(px: &mut [Color], skin: Skin) {
    let (high, low) = match skin {
        Neon => (0x090921, 0x7b237e),
        Chalk => (0x101635, 0x504f9f),
        Rig => (0x030d20, 0x245873),
        Mech => (0x07111d, 0x365975),
        G1 => (0x010d29, 0x1457b4),
        _ => (0x070b14, 0x6a7786),
    };
    for i in 0..WIDTH {
        let x = i as f32;
        let u = x - 636.;
        let clear = 1. - glow(x - 480., 98.) * 0.84;
        let wave = (x * 0.012).sin() * 31. + (x * 0.024).cos() * 9.;
        let aurora = 123. + wave + noise(x / 72., 8.) * 23.;
        let fold = 0.66 + noise(x / 14., 17.) * 0.39 + noise(x / 4., 3.) * 0.32;
        for j in 0..HORIZON {
            let y = j as f32;
            let t = y / HORIZON as f32;
            let cloud = noise(x / 112., y / 28.) * 0.11 + noise(x / 38., y / 7.) * 0.045;
            let mut c = tint(rgb(high), rgb(low), fade(t + cloud) * 0.92);
            match skin {
                Neon => {
                    let r = (u * u + (y - 154.).powi(2)).sqrt();
                    let glow_sun = glow(r - 68., 29.) * 0.41 + glow(r, 113.) * 0.36;
                    c = light(c, 0xff216a, glow_sun * (0.95 + cloud * 3.));
                    c = light(
                        c,
                        0x584af8,
                        glow(x - 340., 122.) * glow(y - 189., 53.) * 0.43,
                    );
                    let stripe = ((y - 103.).max(0.) * 0.105).fract();
                    let gap = ((y - 110.) / 181.).clamp(0., 0.8);
                    if r < 69. && stripe >= gap {
                        let disk = tint(rgb(0xffd87e), rgb(0xfe1980), fade((y - 84.) / 111.));
                        c = tint(c, disk, fade(69. - r));
                    }
                }
                Chalk => {
                    let v = y - 106.;
                    let r = (u * u + v * v).sqrt();
                    let shadow = ((u - 12.).powi(2) + (v + 8.).powi(2)).sqrt();
                    c = light(
                        c,
                        0xffd276,
                        glow(r, 46.) * 0.32 + fade(32. - r) * fade(shadow - 29.) * 1.2,
                    );
                    for (a, b) in [(376., 77.), (724., 147.), (423., 128.)] {
                        let dx = x - a;
                        if dx > 0. && dx < 58. {
                            c = light(c, 0xffddae, (1. - dx / 58.) * glow(y - b + dx * 0.48, 0.57));
                        }
                    }
                }
                Rig => {
                    let d = y - aurora;
                    let ribbon = glow(d, if d < 0. { 44. } else { 5. }) * fold;
                    let veil = glow(d - 42. - wave * 0.38, 22.) * fold;
                    let a = fade((y - 15.) / 95.)
                        * (0.2 + fade((x - 295.) / 112.) * 0.88 + cloud)
                        * clear;
                    c = light(c, 0x25ffa7, a * ribbon);
                    c = light(c, 0x477dfe, (0.13 + a * 0.32) * veil);
                }
                Mech => {
                    let v = y - 163.;
                    let r = (u * u + v * v).sqrt();
                    let ring = ((u * 0.93 - v * 0.37).powi(2)
                        + ((u * 0.37 + v * 0.93) * 5.1).powi(2))
                    .sqrt();
                    c = light(c, 0xff6431, glow(r - 83., 27.) * 0.61);
                    if r < 84. {
                        let d = (1. - r / 84.).sqrt();
                        c = tint(rgb(0x0c1e31), rgb(0x974032), fade((u - v) / 143. + cloud));
                        c = light(c, 0xffbb73, fade(1. - d * 2.8) * (0.8 + u * 0.004));
                    }
                    if v + u * 0.4 > 0. || r > 84. {
                        c = light(
                            c,
                            0xffb877,
                            (glow(ring - 136., 2.6) * 0.77 + glow(ring - 125., 6.) * 0.55) * clear,
                        );
                    }
                }
                Tesla => {
                    let v = y - 153.;
                    let r = (u * u + v * v).sqrt();
                    let flare = glow(v + 56., 1.2) * glow(u - 16., 53.);
                    let corona = glow(r - 57., 3.5) * 0.61 + glow(r - 57., 24.) * 0.76;
                    c = light(c, 0xff3928, corona);
                    c = tint(c, rgb(0x0a111d), fade(57. - r));
                    c = light(c, 0xffe4c9, flare * 0.78 + glow(r - 57., 1.) * 0.72);
                }
                _ => {
                    let beam = 0x42dfff;
                    for (src, lean) in [(363., -0.34), (650., 0.41), (693., 0.48)] {
                        let dx = x - src - (252. - y) * lean;
                        c = light(c, beam, t * (glow(dx, 1.) * 0.68 + glow(dx, 17.) * 0.27));
                    }
                }
            }
            px[j * WIDTH + i] = c;
        }
    }
    stars(px, skin);
}

fn mountains(px: &mut [Color], skin: Skin) {
    let (rock, rim) = match skin {
        Neon => (0x160c34, 0xfe3899),
        Rig => (0x061525, 0x70d0e9),
        Mech => (0x071220, 0xfbbb7b),
        Chalk => (0x141e46, 0x7a85de),
        G1 => (0x071939, 0x169cff),
        _ => (0x09121f, 0xb3dbff),
    };
    for k in 0..3 {
        let f = k as f32;
        for i in 0..WIDTH {
            let x = i as f32;
            let valley = glow(x - 507., 155.);
            let phase = match skin {
                Neon => 14.,
                Chalk => 19.,
                Rig => 22.,
                Mech => 48.,
                G1 => 37.,
                _ => 16.,
            };
            let rough = noise(x / 89., f + phase) * 56.
                + noise(x / 23., f + 44.) * 13.
                + noise(x / 4., f) * 5.;
            let hills = if skin == Chalk {
                (x * 0.018 + f * 1.8).sin() * 20.
            } else {
                rough
            };
            let top = 181. + f * 26. + valley * 40. + hills + glow(x - 636., 107.) * 19.;
            for j in (top.max(0.0) as usize)..HORIZON {
                let depth = j as f32 - top;
                let haze = 0.19 + 0.34 * fade(depth / 70.);
                let c = &mut px[j * WIDTH + i];
                let body = tint(*c, rgb(rock), 0.95 - haze * (1. - f * 0.32));
                *c = light(
                    body,
                    rim,
                    glow(depth, if skin == Chalk { 1.3 } else { 0.65 }) * (0.08 + 0.12 * f),
                );
            }
        }
    }
}

fn city(px: &mut [Color], skin: Skin) {
    let (glass, led, window) = match skin {
        G1 => (0x071538, 0x17bfff, 0x73f5ff),
        Neon => (0x140c34, 0xff2a94, 0x6da4ff),
        _ => (0x090c1a, 0xff4545, 0xffd4a3),
    };
    for layer in 0..3 {
        let mut i = 0;
        while i < WIDTH as i32 {
            let scale = match skin {
                Neon => 0.54,
                Tesla => 0.37,
                _ => 1.,
            };
            let width = match skin {
                Tesla => 17,
                Neon => 5,
                _ => 8,
            } + ((hash(i, layer + 51) + 0.5) * 18.) as i32;
            let cluster = glow(i as f32 - 343., 45.) + glow(i as f32 - 647., 68.);
            let height = 8.
                + scale * (0.55 + hash(i, layer + 18)) * (36. + 117. * cluster)
                    / (1. + layer as f32 * 0.8);
            let start = HORIZON.saturating_sub(height as usize);
            let spire = height > 54.;
            for x in i..(i + width).min(WIDTH as i32) {
                let center = x - i - width / 2;
                let mast = if spire && center.abs() < 2 { 11 } else { 0 };
                for j in start.saturating_sub(mast)..HORIZON {
                    let c = &mut px[j * WIDTH + x as usize];
                    *c = tint(*c, rgb(glass), 0.63 + 0.16 * layer as f32);
                    if (x == i || j == start.saturating_sub(mast)) && hash(i, layer + 23) > 0.16 {
                        *c = light(*c, led, 0.64);
                    } else if (x - i) % 3 == 1 && j % 4 == 1 && hash(x, j as i32) > 0.14 {
                        *c = light(*c, window, 0.5 + hash(i, j as i32));
                    }
                }
            }
            i += width + 1;
        }
    }
}

fn reflection(px: &mut [Color], skin: Skin) {
    let (base, shine) = match skin {
        Neon => (0x120e32, 0xfc2aaf),
        Rig => (0x04172a, 0x29eece),
        Mech => (0x081727, 0xff823d),
        G1 => (0x071731, 0x29bbff),
        Tesla => (0x0d111c, 0xfe484a),
        _ => (0x171b43, 0xffcc76),
    };
    for j in HORIZON..HEIGHT {
        let z = (j - HORIZON) as f32;
        let darkness = fade(z / 210.);
        let deep = tint(rgb(base), rgb(0x040914), darkness * 0.74);
        let skew = hash(j as i32, 14);
        for i in 0..WIDTH {
            let x = i as f32;
            let wave = noise(x / 31., z) * 0.72 + noise(x / 85., z / 4.) * 0.48 + skew * 0.12;
            let row = ((HORIZON as f32 - 1.) - z * 1.25 + wave * (9. + z * 0.6))
                .clamp(0., (HORIZON - 1) as f32) as usize;
            let col = (x + wave * (8. + z * 0.17)).clamp(0., (WIDTH - 1) as f32) as usize;
            let r = px[row * WIDTH + col];
            let mut c = tint(deep, r, glow(z, 42.) * (0.68 + wave * 0.64));
            let shaft = glow(x - 636. + 16. * skew, 30. + z * 0.34);
            let lamp = shaft * glow(z, 54.) * (0.18 + fade(wave * 3.) * 0.46);
            c = light(c, shine, lamp + glow(z, 0.95) * 0.41);
            px[j * WIDTH + i] = light(
                c,
                0x849bff,
                fade((wave - 0.19) * 4.) * 0.12 * (1. - darkness),
            );
        }
    }
}

fn studio(px: &mut [Color], skin: Skin) {
    let (base, rim, spot) = if skin == Male {
        (0x08171f, 0x44858c, 0x5ed6cb)
    } else {
        (0x161227, 0x806195, 0xff9f98)
    };
    for j in 0..HEIGHT {
        let y = j as f32;
        for i in 0..WIDTH {
            let x = i as f32 - 480.;
            let d = (x * x + ((y - 275.) * 7.6).powi(2)).sqrt();
            let rays = noise(x / (y + 230.) * 23., 13.);
            let beam = glow(x, 118. + y * 0.48) * (0.27 + 0.09 * rays) * fade((310. - y) / 89.);
            let pool =
                glow(d, 118.) * 0.42 + glow(d - 188., 3.8) * 0.25 + glow(d - 202., 2.1) * 0.15;
            let border = glow(x.abs() + y * 0.36 - 335., 71.) * fade((278. - y) / 180.);
            let c = light(rgb(base), rim, beam + border * 0.28);
            px[j * WIDTH + i] = light(c, spot, pool + glow(y - 262., 22.) * 0.08);
        }
    }
}

pub(super) fn bake(skin: Skin) -> Vec<Color> {
    let mut px = vec![rgb(0); WIDTH * HEIGHT];
    if matches!(skin, Male | Female) {
        studio(&mut px, skin);
    } else {
        sky(&mut px, skin);
        mountains(&mut px, skin);
        if matches!(skin, Neon | G1 | Tesla) {
            city(&mut px, skin);
        }
        reflection(&mut px, skin);
    }
    for (i, c) in px.iter_mut().enumerate() {
        let grit = (hash(i as i32, 11) * if skin == Chalk { 9. } else { 3.5 }) as i8;
        c.r = c.r.saturating_add_signed(grit);
        c.g = c.g.saturating_add_signed(grit);
        c.b = c.b.saturating_add_signed(grit);
    }
    px
}
