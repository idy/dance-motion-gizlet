//! Stylized Motion stickman rendering (Ink, Neon, Chalk, Rig), real-time water
//! reflections, concentric beat stage rings, reactive horizon spectrum, spotlights,
//! and hit particle bursts.
use crate::skin::{blend, faded, point, rect, rgb, Skin, StageLens, INK, PAPER, RED};
use motion::{
    ffi::{self as rl, Color, Vector2 as V},
    Pose,
};
use std::f32::consts::{FRAC_PI_2, TAU};

pub fn line(p: V, q: V, width: f32, c: Color) {
    unsafe { rl::DrawLineEx(p, q, width, c) }
}

pub fn disk(p: V, r: f32, c: Color) {
    if r <= 0.25 {
        return;
    }
    unsafe { rl::DrawCircleSector(p, r, 0., 360., if r > 10. { 24 } else { 12 }, c) }
}

fn lerp_v(p: V, q: V, t: f32) -> V {
    point(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t)
}

fn shift(p: V, x: f32, y: f32) -> V {
    point(p.x + x, p.y + y)
}

fn stroke(a: V, b: V, w: f32, v: f32, c: Color) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let r = 0.5 / dx.hypot(dy).max(0.01);
    let offset = |p: V, d: f32| shift(p, dy * r * d, -dx * r * d);
    unsafe {
        rl::DrawTriangle(offset(a, -w), offset(b, -v), offset(a, w), c);
        rl::DrawTriangle(offset(a, w), offset(b, -v), offset(b, v), c);
    }
}

fn ribbon(head: V, u: f32, sign: f32, t: f32, alpha: f32) {
    for k in [0., 1.] {
        let mut last = shift(head, -sign * 0.06 * u, -0.012 * u);
        for i in 1..=26 {
            let f = i as f32 / 26.;
            let p = shift(
                head,
                -sign * (0.06 + f * (0.76 + 0.24 * k)) * u,
                u * (-0.012
                    + f * (-0.08 + 0.20 * k)
                    + 0.118 * (f * 6.7 - t * TAU * 2. + k * 0.78).sin() * f.sqrt()),
            );
            let d = (1. - f).sqrt() * 0.041 * u;
            let col = if k > 0. { rgb(0xdd3e24) } else { rgb(0x9f2a1c) };
            stroke(last, p, d + 0.0025 * u, d, faded(col, (255. * alpha) as u8));
            last = p;
        }
    }
}

/// Prefiltered stage halo / water ripple texture placed beneath the dancer's feet.
pub struct StageRipple(rl::Texture2D);

impl StageRipple {
    pub fn new() -> Self {
        let (w, h) = (384, 96);
        let mut pixels = Vec::with_capacity(w * h);
        for j in 0..h {
            for i in 0..w {
                let x = (2. * (i as f32 + 0.5) / w as f32) - 1.;
                let y = (2. * (j as f32 + 0.5) / h as f32) - 1.;
                let d = (x * x + (y * 1.35).powi(2)).sqrt();
                let ring = |r: f32, s: f32| (1. - (d - r).abs() / s).max(0.);
                let mut value = (1. - d).max(0.) * 0.30 + ring(0.68, 0.048) * 0.96;
                if x.abs() < 0.72 || y.abs() < 0.16 {
                    value += ring(0.845, 0.024) * 0.56;
                }
                value += ring(0.68, 0.28) * 0.26;
                if y > 0. {
                    value += ring(0.50, 0.025) * 0.28;
                }
                pixels.push(faded(rgb(0xffffff), (value.min(1.) * 255.) as u8));
            }
        }
        let image = rl::Image {
            data: pixels.as_mut_ptr().cast(),
            width: w as i32,
            height: h as i32,
            mipmaps: 1,
            format: rl::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32,
        };
        unsafe {
            let t = rl::LoadTextureFromImage(image);
            rl::SetTextureFilter(t, rl::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
            Self(t)
        }
    }

    pub fn draw(&self, cx: f32, floor_y: f32, radius_x: f32, color: Color, alpha: f32) {
        let w = radius_x * 2.0;
        let h = radius_x * 0.44;
        let tint = faded(color, (alpha.clamp(0.0, 1.0) * 255.0) as u8);
        unsafe {
            rl::DrawTexturePro(
                self.0,
                rect(0., 0., 384., 96.),
                rect(cx - w * 0.5, floor_y - h * 0.5, w, h),
                point(0., 0.),
                0.,
                tint,
            );
        }
    }
}

impl Drop for StageRipple {
    fn drop(&mut self) {
        unsafe { rl::UnloadTexture(self.0) }
    }
}

/// Expanding stage shockwave & particle sparks for beat hits, combos, and Finish Move!
#[derive(Clone, Copy)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
    size: f32,
    color: Color,
    star: bool,
}

#[derive(Clone, Copy)]
struct ShockRing {
    cx: f32,
    cy: f32,
    radius: f32,
    max_radius: f32,
    life: f32,
    max_life: f32,
    color: Color,
}

pub struct Effects {
    particles: Vec<Particle>,
    rings: Vec<ShockRing>,
    seed: u32,
}

impl Effects {
    pub fn new() -> Self {
        Self {
            particles: Vec::with_capacity(140),
            rings: Vec::with_capacity(16),
            seed: 0x5EED_DA7C,
        }
    }

    fn rand(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.seed >> 8) as f32) / ((1u32 << 24) as f32)
    }

    pub fn burst(&mut self, cx: f32, cy: f32, color: Color, count: usize, speed: f32, star: bool) {
        for _ in 0..count {
            if self.particles.len() >= 140 {
                self.particles.remove(0);
            }
            let a = self.rand() * TAU;
            let spd = speed * (0.42 + self.rand() * 0.85);
            let life = 0.42 + self.rand() * 0.46;
            let rx = self.rand();
            let ry = self.rand();
            let rsz = self.rand();
            self.particles.push(Particle {
                x: cx + (rx - 0.5) * 14.0,
                y: cy + (ry - 0.5) * 10.0,
                vx: a.cos() * spd,
                vy: a.sin() * spd - speed * 0.25,
                life,
                max_life: life,
                size: 2.6 + rsz * 4.4,
                color,
                star,
            });
        }
    }

    pub fn shockwave(&mut self, cx: f32, cy: f32, max_radius: f32, color: Color) {
        if self.rings.len() >= 12 {
            self.rings.remove(0);
        }
        self.rings.push(ShockRing {
            cx,
            cy,
            radius: max_radius * 0.25,
            max_radius,
            life: 0.55,
            max_life: 0.55,
            color,
        });
    }

    pub fn tick(&mut self, dt: f32) {
        let mut i = 0;
        while i < self.particles.len() {
            let p = &mut self.particles[i];
            p.life -= dt;
            if p.life <= 0.0 {
                self.particles.swap_remove(i);
                continue;
            }
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= (1.0 - dt * 1.9).max(0.0);
            p.vy += 170.0 * dt;
            i += 1;
        }
        let mut j = 0;
        while j < self.rings.len() {
            let r = &mut self.rings[j];
            r.life -= dt;
            if r.life <= 0.0 {
                self.rings.swap_remove(j);
                continue;
            }
            let t = 1.0 - r.life / r.max_life;
            let ease = 1.0 - (1.0 - t) * (1.0 - t);
            r.radius = r.max_radius * (0.28 + 0.72 * ease);
            j += 1;
        }
    }

    pub fn draw_floor_rings(&self, ripple: &StageRipple) {
        for r in &self.rings {
            let alpha = (r.life / r.max_life).powf(1.3) * 0.85;
            ripple.draw(r.cx, r.cy, r.radius, r.color, alpha);
        }
    }

    pub fn draw_particles(&self) {
        for p in &self.particles {
            let t = (p.life / p.max_life).clamp(0.0, 1.0);
            let alpha = (t * t * 235.0) as u8;
            let c = faded(p.color, alpha);
            let s = p.size * (0.45 + 0.55 * t);
            if p.star {
                line(
                    point(p.x - s * 1.5, p.y),
                    point(p.x + s * 1.5, p.y),
                    s * 0.45,
                    c,
                );
                line(
                    point(p.x, p.y - s * 1.5),
                    point(p.x, p.y + s * 1.5),
                    s * 0.45,
                    c,
                );
                disk(point(p.x, p.y), s * 0.55, faded(PAPER, alpha));
            } else {
                disk(point(p.x, p.y), s, c);
            }
        }
    }
}

/// Subtle, musical concert atmosphere layered harmoniously on top of the skin's painting:
/// sweeping spotlights on Fever/Finish Move + gentle translucent equalizer along the horizon!
pub fn draw_stage_atmosphere(
    w: f32,
    h: f32,
    skin: Skin,
    beat: f32,
    pulse: f32,
    fever: f32,
    finish_active: bool,
) {
    let accent = if finish_active {
        rgb(0xffd66b)
    } else {
        skin.accent()
    };
    let secondary = skin.secondary();

    // Soft feathered volumetric concert spotlights (dark skins only; daylight Ink stays painterly & pure!)
    let beam_power = (0.14 + fever * 0.50 + if finish_active { 0.36 } else { 0.0 }).clamp(0.0, 1.0);
    if beam_power > 0.08 && !skin.is_light() {
        let base_alpha = 26.0 * beam_power * (0.78 + 0.22 * pulse);
        for (i, origin_x) in [w * 0.14, w * 0.86].into_iter().enumerate() {
            let sway = (beat * 0.42 + i as f32 * 1.9).sin() * 0.20;
            let target_x = w * (0.48 + sway + if i == 0 { 0.05 } else { -0.05 });
            let col_base = if i == 0 { accent } else { secondary };
            // 4 nested soft cones extending off bottom so there is NEVER a hard horizontal cutoff
            for (spread_k, alpha_k) in
                [(1.65f32, 0.24f32), (1.20, 0.28), (0.80, 0.30), (0.44, 0.26)]
            {
                let spread = w * (0.12 + 0.03 * pulse) * spread_k;
                let a = (base_alpha * alpha_k).clamp(2.0, 28.0) as u8;
                unsafe {
                    rl::DrawTriangle(
                        point(origin_x, -24.0),
                        point(target_x - spread, h + 48.0),
                        point(target_x + spread, h + 48.0),
                        faded(col_base, a),
                    );
                }
            }
        }
    }

    // Gentle audio-reactive equalizer bars along the horizon (keeping vertex budget tiny!)
    let horizon_y = h * 0.562;
    let bars = 24;
    let bar_w = (w * 0.76) / bars as f32;
    let start_x = w * 0.12;
    let max_bar_h = h * (0.036 + 0.032 * fever + if finish_active { 0.022 } else { 0.0 });
    for i in 0..bars {
        let fi = i as f32 / (bars - 1) as f32;
        let center_falloff = 1.0 - (fi * 2.0 - 1.0).abs().powf(1.4) * 0.55;
        let wave = ((beat * 2.2 + fi * 9.5).sin() * 0.5 + 0.5) * 0.55
            + ((beat * 4.4 - fi * 14.0).cos() * 0.5 + 0.5) * 0.45;
        let bh =
            (max_bar_h * center_falloff * (0.28 + 0.72 * wave) * (0.65 + 0.55 * pulse)).max(3.0);
        let x = start_x + i as f32 * bar_w + bar_w * 0.22;
        let bw = (bar_w * 0.52).max(2.0);
        let col = blend(accent, secondary, fi);
        let a = if skin.is_light() { 34 } else { 46 };
        unsafe {
            rl::DrawRectangleRec(rect(x, horizon_y - bh, bw, bh), faded(col, a));
            // Crisp bright tip cap
            rl::DrawRectangleRec(
                rect(x, horizon_y - bh, bw, 2.0),
                faded(col, a.saturating_mul(2)),
            );
            // Soft water reflection of equalizer bar
            rl::DrawRectangleRec(rect(x, horizon_y + 2.0, bw, bh * 0.44), faded(col, a / 2));
        }
    }
}

/// Draw the stylized Motion dancer (Ink, Neon, Chalk, Rig) plus optional live water reflection!
pub fn draw_stylized_figure(
    pose: Pose,
    lens: StageLens,
    skin: Skin,
    w: f32,
    h: f32,
    reflect_water: bool,
) {
    let (s, c) = lens.angle.to_radians().sin_cos();
    let u = (h * lens.scale_frac / 1.78).min(w * 0.32);
    let baseline = h * lens.base_frac;
    let x0 = w * lens.x_frac;

    // Project 3D pose with subtle perspective so turns feel genuinely 3D!
    let project = |mirror_y: bool| -> [V; 21] {
        pose.map(|[x, y, z]| {
            let rx = x as f32 * c - z as f32 * s;
            let rz = x as f32 * s + z as f32 * c;
            let persp = 4.6 / (4.6 - rz).max(1.8);
            let py = if mirror_y {
                baseline + y as f32 * u * 0.52 * persp
            } else {
                baseline - y as f32 * u * persp
            };
            point(x0 + rx * u * persp, py)
        })
    };

    // Real-time upside-down translucent lake reflection for water worlds!
    if reflect_water && skin.has_water() {
        let rp = project(true);
        let refl_col = match skin {
            Skin::Ink => faded(rgb(0x142624), 46),
            Skin::Neon => faded(rgb(0x5ef8ff), 44),
            Skin::Chalk => faded(rgb(0xe8ecff), 36),
            Skin::Rig => faded(rgb(0x56f0cf), 40),
            _ => faded(PAPER, 36),
        };
        let draw_refl = |ids: &[usize], widths: &[f32]| {
            for i in 1..ids.len() {
                stroke(
                    rp[ids[i - 1]],
                    rp[ids[i]],
                    widths[i - 1] * u * 0.85,
                    widths[i] * u * 0.85,
                    refl_col,
                );
            }
        };
        draw_refl(&[0, 1, 2, 3, 4], &[0.13, 0.09, 0.12, 0.05, 0.05]);
        for k in [5, 9] {
            draw_refl(
                &[2, k, k + 1, k + 2, k + 3],
                &[0.06, 0.07, 0.05, 0.03, 0.02],
            );
            draw_refl(
                &[0, k + 8, k + 9, k + 10, k + 11],
                &[0.09, 0.10, 0.07, 0.04, 0.025],
            );
        }
        disk(rp[4], u * 0.10, refl_col);
    }

    let p = project(false);

    // Subtle ground brush shadow under feet
    for i in 0..3 {
        let span = u * (0.66 - i as f32 * 0.15);
        stroke(
            point(x0 - span, baseline),
            point(x0 + span, baseline),
            u * (0.015 + i as f32 * 0.006),
            0.4,
            faded(if skin.is_light() { INK } else { rgb(0x040914) }, 42),
        );
    }

    let head = p[4];
    let sign = if s > 0.2 { -1. } else { 1. };
    if skin == Skin::Ink {
        let reach = if sign > 0. {
            head.x - 10.
        } else {
            w - head.x - 10.
        };
        ribbon(head, u.min(reach.max(0.) / 1.05), sign, lens.phase, 1.0);
    }

    let front = (pose[5][0] - pose[9][0]) as f32 * s + (pose[5][2] - pose[9][2]) as f32 * c > 0.;
    let (near, far) = if front { (5, 9) } else { (9, 5) };

    let pulse_glow = 1.0 + lens.pulse * 0.28;
    let limb = |ids: &[usize], widths: &[f32], color: Color| {
        for i in 1..ids.len() {
            let (a, b) = (p[ids[i - 1]], p[ids[i]]);
            let (wa, wb) = (widths[i - 1] * u, widths[i] * u);
            match skin {
                Skin::Ink => {
                    stroke(a, b, wa, wb, color);
                    disk(a, wa * 0.49, color);
                    disk(b, wb * 0.48, color);
                    let side = if i % 2 == 0 { -1. } else { 1. };
                    let offset = (b.y - a.y).atan2(b.x - a.x) + FRAC_PI_2;
                    let q = shift(
                        a,
                        wa * 0.61 * offset.cos() * side,
                        wa * 0.61 * offset.sin() * side,
                    );
                    line(q, lerp_v(q, b, 0.36), 0.9, faded(color, 158));
                    if wa > 7. {
                        let brush = lerp_v(q, a, 0.35);
                        stroke(
                            lerp_v(brush, b, 0.18),
                            lerp_v(brush, b, 0.66),
                            1.15,
                            0.12,
                            faded(PAPER, 56),
                        );
                    }
                }
                Skin::Rig => line(a, b, (u * 0.028).max(2.2), color),
                Skin::Chalk => {
                    let width = 0.062 * u;
                    line(a, b, width, color);
                    disk(a, width * 0.5, color);
                    disk(b, width * 0.5, color);
                }
                Skin::Neon => {
                    line(a, b, u * 0.112 * pulse_glow, faded(color, 34));
                    line(a, b, u * 0.056 * pulse_glow, faded(color, 98));
                    line(a, b, u * 0.026, color);
                    disk(a, u * 0.014, color);
                    disk(b, u * 0.014, color);
                }
                _ => {
                    let width = 0.060 * u;
                    line(a, b, width, color);
                    disk(a, width * 0.5, color);
                    disk(b, width * 0.5, color);
                }
            }
        }
    };

    let color = |idx: usize, on: bool| match skin {
        Skin::Ink => {
            if on {
                rgb(0x141818)
            } else {
                rgb(0x323836)
            }
        }
        Skin::Rig => {
            if idx == 5 {
                rgb(0x4be8c1)
            } else {
                rgb(0xff945c)
            }
        }
        Skin::Neon => {
            if on {
                rgb(0x79faff)
            } else {
                rgb(0xcb9bff)
            }
        }
        _ => {
            if on {
                PAPER
            } else {
                rgb(0xbfc6da)
            }
        }
    };

    let core = if skin == Skin::Ink {
        rgb(0x151917)
    } else {
        rgb(0xd9f7ff)
    };

    for k in [far, near] {
        if k == near {
            limb(&[0, 1, 2, 3, 4], &[0.142, 0.098, 0.134, 0.049, 0.052], core);
        }
        let col = color(k, k == near);
        limb(
            &[2, k, k + 1, k + 2, k + 3],
            &[0.069, 0.078, 0.052, 0.034, 0.022],
            col,
        );
        limb(
            &[0, k + 8, k + 9, k + 10, k + 11],
            &[0.098, 0.109, 0.073, 0.045, 0.028],
            col,
        );
    }

    if skin == Skin::Rig {
        for q in p {
            disk(q, u * 0.027, PAPER);
        }
    }

    let radius = if skin == Skin::Chalk {
        0.135 * u
    } else {
        0.112 * u
    };
    disk(head, radius, core);

    if skin == Skin::Ink {
        stroke(
            shift(head, -radius, -u * 0.01),
            shift(head, radius, -u * 0.025),
            u * 0.029,
            u * 0.04,
            RED,
        );
    } else if skin == Skin::Chalk {
        for x in [-0.29, 0.29] {
            if c > -0.15 {
                let eye = shift(head, radius * (x * c - s * 0.65), 0.);
                line(
                    shift(eye, 0., -radius * 0.15),
                    shift(eye, 0., radius * 0.15),
                    radius * 0.16,
                    INK,
                );
            }
        }
        let q = shift(head, -radius * 0.25, -radius * 1.05);
        let gold = rgb(0xffc451);
        for x in [-0.42, 0., 0.42] {
            stroke(
                shift(q, x * radius * 0.52, 0.),
                shift(q, x * radius, -radius * if x == 0. { 0.68 } else { 0.51 }),
                radius * 0.55,
                0.5,
                gold,
            );
        }
    } else if skin == Skin::Neon {
        // Outer luminous halo on Neon head
        disk(head, radius * 1.18 * pulse_glow, faded(rgb(0x79faff), 46));
        disk(head, radius, core);
        disk(head, radius * 0.84, rgb(0x20233d));
        for x in [-0.025, 0.025] {
            let pt = shift(head, (x - 0.045 * s) * u, 0.);
            line(pt, shift(pt, 0., u * 0.035), u * 0.012, core);
        }
    }
}
