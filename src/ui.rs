//! Arcade-grade rhythm dance UI (slanted kinetic banners, hero 9-skin character
//! carousel, holographic 8-beat Audition rhythm rail with 3D-beveled arrow gems,
//! sunburst judgments, and desktop keyboard/mouse + Gizlet handheld parity).
use crate::{
    art::{disk, line},
    audio::TrackMeta,
    chart::{Cue, Grade, SaveData, Session, StepArrow, DIFFICULTIES, PHRASE_BEATS, STRIKE_OFFSET},
    skin::{blend, faded, point, rect, rgb, rgba, Skin, INK, PAPER, RED},
};
use motion::ffi::{self as rl, Color};
use rayui::{
    paint::Painter,
    platform::fonts::Weight::{Bold, Display, Regular},
};

pub fn scale_for(w: f32, h: f32) -> f32 {
    (w / 1024.0).min(h / 768.0).clamp(0.58, 1.45)
}

fn on_accent(c: Color) -> Color {
    let luma = 0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32;
    if luma < 148.0 {
        PAPER
    } else {
        INK
    }
}

fn rrect(x: f32, y: f32, w: f32, h: f32, round: f32, c: Color) {
    unsafe { rl::DrawRectangleRounded(rect(x, y, w, h), round, 8, c) }
}

fn rrect_outline(x: f32, y: f32, w: f32, h: f32, round: f32, thick: f32, c: Color) {
    unsafe { rl::DrawRectangleRoundedLinesEx(rect(x, y, w, h), round, 8, thick, c) }
}

/// Slanted parallelogram arcade ribbon (top shifted right by `skew`).
fn skew_quad(x: f32, y: f32, w: f32, h: f32, skew: f32, c: Color) {
    let tl = point(x + skew, y);
    let tr = point(x + w + skew, y);
    let br = point(x + w, y + h);
    let bl = point(x, y + h);
    unsafe {
        rl::DrawTriangle(tl, bl, br, c);
        rl::DrawTriangle(tl, br, tr, c);
    }
}

fn skew_outline(x: f32, y: f32, w: f32, h: f32, skew: f32, thick: f32, c: Color) {
    let tl = point(x + skew, y);
    let tr = point(x + w + skew, y);
    let br = point(x + w, y + h);
    let bl = point(x, y + h);
    line(tl, tr, thick, c);
    line(tr, br, thick, c);
    line(br, bl, thick, c);
    line(bl, tl, thick, c);
}

/// Crisp bold arcade text with subtle dark shadow outline (readable over ANY background!).
fn arcade_text_center(
    ui: &mut Painter,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    weight: rayui::platform::fonts::Weight,
    color: Color,
    shadow_alpha: u8,
) {
    let off = (size * 0.06).clamp(1.2, 3.2);
    let sh = rgba(0x070d16, shadow_alpha);
    ui.text_center(text, x + off, y + off, size, weight, sh);
    ui.text_center(text, x - off * 0.45, y + off * 0.45, size, weight, sh);
    ui.text_center(text, x, y, size, weight, color);
}

fn arcade_text_mid(
    ui: &mut Painter,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    weight: rayui::platform::fonts::Weight,
    color: Color,
    shadow_alpha: u8,
) {
    let off = (size * 0.06).clamp(1.2, 3.0);
    let sh = rgba(0x070d16, shadow_alpha);
    ui.text_mid(text, x + off, y + off, size, weight, sh);
    ui.text_mid(text, x, y, size, weight, color);
}

fn arcade_text_right(
    ui: &mut Painter,
    text: &str,
    x: f32,
    y: f32,
    size: f32,
    weight: rayui::platform::fonts::Weight,
    color: Color,
    shadow_alpha: u8,
) {
    let off = (size * 0.06).clamp(1.2, 3.0);
    let sh = rgba(0x070d16, shadow_alpha);
    ui.text_right(text, x + off, y + off, size, weight, sh);
    ui.text_right(text, x, y, size, weight, color);
}

fn hit_rect(mx: f32, my: f32, x: f32, y: f32, w: f32, h: f32) -> bool {
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

/// Interactive desktop mouse actions returned by Lobby / Picker / Pause / Results hit tests.
#[derive(Clone, Copy, Debug)]
pub enum LobbyAction {
    SelectTrack(usize),
    SelectDiff(usize),
    StartDance,
    PrevSkin,
    NextSkin,
    SelectSkin(usize),
    OpenPicker,
    ToggleAuto,
}

fn draw_wordmark(
    ui: &mut Painter,
    x: f32,
    y: f32,
    k: f32,
    fg: Color,
    accent: Color,
    beat: f32,
    zh: bool,
) {
    let mark = |u: f32, q: f32| point(x + u * k, y + q * k);
    for (u, a, b, d) in [
        (0., 10., 6., -10.),
        (6., -10., 10., 5.),
        (10., 5., 21., -10.),
        (21., -10., 15., 10.),
    ] {
        line(mark(u, a), mark(b, d), 4.6 * k, accent);
    }
    let title = if zh { "舞动节拍" } else { "DANCE MOTION" };
    if fg.r > 200 {
        arcade_text_mid(
            ui,
            title,
            x + 30. * k,
            y - 1. * k,
            28. * k,
            Display,
            fg,
            195,
        );
    } else {
        ui.text_mid(title, x + 30. * k, y - 1. * k, 28. * k, Display, fg);
    }
    // Kinetic mini beat-pulse accent strip under the title
    let pulse = (beat * 3.14159).sin().abs();
    skew_quad(
        x + 30. * k,
        y + 16. * k,
        (92. + 22. * pulse) * k,
        3.5 * k,
        6. * k,
        accent,
    );
}

fn draw_key_chip(
    ui: &mut Painter,
    x: f32,
    y: f32,
    key: &str,
    label: &str,
    k: f32,
    accent: Color,
) -> f32 {
    let badge_w = (ui.measure(key, 13.5 * k, Bold) + 14. * k).max(24. * k);
    let badge_h = 22. * k;
    skew_quad(x, y - badge_h * 0.5, badge_w, badge_h, 5. * k, accent);
    ui.text_center(
        key,
        x + badge_w * 0.5 + 2.5 * k,
        y,
        13.5 * k,
        Bold,
        on_accent(accent),
    );
    let tw = ui.measure(label, 14.5 * k, Bold);
    arcade_text_mid(
        ui,
        label,
        x + badge_w + 8. * k,
        y,
        14.5 * k,
        Bold,
        PAPER,
        185,
    );
    badge_w + 8. * k + tw
}

/// Shared Lobby layout coordinates so drawing and mouse hit-testing stay 100% aligned!
struct LobbyGeo {
    k: f32,
    pad: f32,
    track_x: f32,
    track_y: f32,
    track_w: f32,
    track_h: f32,
    track_gap: f32,
    diff_y: f32,
    diff_w: f32,
    diff_h: f32,
    diff_gap: f32,
    start_x: f32,
    start_y: f32,
    start_w: f32,
    start_h: f32,
    auto_x: f32,
    auto_y: f32,
    auto_w: f32,
    auto_h: f32,
    skin_cx: f32,
    skin_y: f32,
    skin_bar_w: f32,
    skin_bar_h: f32,
    dots_y: f32,
    dot_step: f32,
}

fn lobby_geo(w: f32, h: f32) -> LobbyGeo {
    let k = scale_for(w, h);
    let pad = 26. * k;
    let track_w = (w * 0.39).clamp(270. * k, 404. * k);
    let track_h = (h * 0.082).clamp(48. * k, 62. * k);
    let track_gap = 9. * k;
    let track_y = 82. * k;
    let diff_y = track_y + 4.0 * (track_h + track_gap) + 28. * k;
    let diff_gap = 7. * k;
    let diff_w = (track_w - diff_gap * 4.0) / 5.0;
    let diff_h = 50. * k;
    let start_y = diff_y + diff_h + 68. * k;
    let start_h = 52. * k;
    let start_w = track_w * 0.63;
    let auto_w = track_w - start_w - 12. * k;
    let skin_cx = w * 0.725;
    let skin_bar_w = (w * 0.42).clamp(245. * k, 370. * k);
    let skin_bar_h = 44. * k;
    let skin_y = h - 130. * k;
    let dots_y = skin_y + skin_bar_h + 20. * k;
    let dot_step = (skin_bar_w / 9.0).clamp(26. * k, 40. * k);
    LobbyGeo {
        k,
        pad,
        track_x: pad,
        track_y,
        track_w,
        track_h,
        track_gap,
        diff_y,
        diff_w,
        diff_h,
        diff_gap,
        start_x: pad,
        start_y,
        start_w,
        start_h,
        auto_x: pad + start_w + 12. * k,
        auto_y: start_y,
        auto_w,
        auto_h: start_h,
        skin_cx,
        skin_y,
        skin_bar_w,
        skin_bar_h,
        dots_y,
        dot_step,
    }
}

fn track_window(total: usize, selected: usize) -> (usize, usize) {
    let max_vis = 4usize;
    if total <= max_vis {
        return (0, total);
    }
    let start = selected.saturating_sub(1).min(total - max_vis);
    (start, start + max_vis)
}

pub fn hit_test_lobby(
    w: f32,
    h: f32,
    track_count: usize,
    selected_track: usize,
    mx: f32,
    my: f32,
) -> Option<LobbyAction> {
    let g = lobby_geo(w, h);
    let (win_start, win_end) = track_window(track_count, selected_track);
    for (slot, idx) in (win_start..win_end).enumerate() {
        let ry = g.track_y + slot as f32 * (g.track_h + g.track_gap);
        if hit_rect(mx, my, g.track_x, ry, g.track_w + 22. * g.k, g.track_h) {
            return Some(LobbyAction::SelectTrack(idx));
        }
    }
    for i in 0..DIFFICULTIES.len() {
        let dx = g.track_x + i as f32 * (g.diff_w + g.diff_gap);
        if hit_rect(mx, my, dx, g.diff_y, g.diff_w, g.diff_h) {
            return Some(LobbyAction::SelectDiff(i));
        }
    }
    if hit_rect(mx, my, g.start_x, g.start_y, g.start_w, g.start_h) {
        return Some(LobbyAction::StartDance);
    }
    if hit_rect(mx, my, g.auto_x, g.auto_y, g.auto_w, g.auto_h) {
        return Some(LobbyAction::ToggleAuto);
    }
    // Right stage 9-skin carousel hit zones
    let sx = g.skin_cx - g.skin_bar_w * 0.5;
    let arrow_w = 50. * g.k;
    if hit_rect(mx, my, sx, g.skin_y, arrow_w, g.skin_bar_h) {
        return Some(LobbyAction::PrevSkin);
    }
    if hit_rect(
        mx,
        my,
        sx + g.skin_bar_w - arrow_w,
        g.skin_y,
        arrow_w,
        g.skin_bar_h,
    ) {
        return Some(LobbyAction::NextSkin);
    }
    if hit_rect(
        mx,
        my,
        sx + arrow_w,
        g.skin_y,
        g.skin_bar_w - arrow_w * 2.0,
        g.skin_bar_h,
    ) {
        return Some(LobbyAction::OpenPicker);
    }
    // 9 skin quick dots below carousel
    let start_dot_x = g.skin_cx - 4.0 * g.dot_step;
    for i in 0..Skin::ALL.len() {
        let dx = start_dot_x + i as f32 * g.dot_step;
        if (mx - dx).abs() <= g.dot_step * 0.48 && (my - g.dots_y).abs() <= 16. * g.k {
            return Some(LobbyAction::SelectSkin(i));
        }
    }
    // Top-right Skin Wall badge
    if mx > w - 180. * g.k && my < 58. * g.k {
        return Some(LobbyAction::OpenPicker);
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub fn draw_lobby(
    ui: &mut Painter,
    w: f32,
    h: f32,
    skin: Skin,
    tracks: &[TrackMeta],
    selected_track: usize,
    selected_diff: usize,
    auto_demo: bool,
    save: &SaveData,
    zh: bool,
    keyboard_mode: bool,
    beat: f32,
    pulse: f32,
) {
    let g = lobby_geo(w, h);
    let k = g.k;
    let fg = skin.fg();
    let accent = skin.accent();
    let header_y = 32. * k;

    draw_wordmark(ui, g.pad, header_y, k, fg, accent, beat, zh);

    // Top-right flashy 9-Skin Wall arcade button (shows real desktop key `O` or handheld `Select`!)
    let wall_label = match (zh, keyboard_mode) {
        (true, true) => "9套形象墙  [O]",
        (true, false) => "9套形象墙  [Select]",
        (false, true) => "9 SKINS  [O]",
        (false, false) => "9 SKINS  [Select]",
    };
    let pill_w = ui.measure(wall_label, 14.5 * k, Bold) + 34. * k;
    let px = w - g.pad - pill_w;
    skew_quad(
        px,
        header_y - 16. * k,
        pill_w,
        32. * k,
        9. * k,
        rgba(0x0c1724, 218),
    );
    skew_outline(
        px,
        header_y - 16. * k,
        pill_w,
        32. * k,
        9. * k,
        1.8 * k,
        accent,
    );
    disk(point(px + 18. * k, header_y), 4.5 * k, accent);
    ui.text_mid(wall_label, px + 29. * k, header_y, 14. * k, Bold, PAPER);

    // --- 1. FLOATING SLANTED ARCADE TRACK CAROUSEL (no heavy grey box!) ---
    let sec1 = if zh {
        "STAGE SELECT · 选择舞曲 (↑↓)"
    } else {
        "STAGE SELECT  (Up / Down)"
    };
    if skin.is_light() {
        ui.text_mid(
            sec1,
            g.track_x + 6. * k,
            g.track_y - 16. * k,
            13. * k,
            Bold,
            accent,
        );
    } else {
        arcade_text_mid(
            ui,
            sec1,
            g.track_x + 6. * k,
            g.track_y - 16. * k,
            13. * k,
            Bold,
            accent,
            175,
        );
    }

    let (win_start, win_end) = track_window(tracks.len(), selected_track);
    for (slot, i) in (win_start..win_end).enumerate() {
        let track = &tracks[i];
        let active = i == selected_track;
        let pop_x = if active {
            14. * k + pulse * 4. * k
        } else {
            0.0
        };
        let rx = g.track_x + pop_x;
        let ry = g.track_y + slot as f32 * (g.track_h + g.track_gap);
        let rw = g.track_w + if active { 10. * k } else { -8. * k };
        let skew = 11. * k;

        // Crisp dark drop shadow under active ribbon
        if active {
            skew_quad(
                rx + 4. * k,
                ry + 5. * k,
                rw,
                g.track_h,
                skew,
                rgba(0x050a12, 110),
            );
        }
        let body = if active {
            blend(rgba(0x0e1d30, 236), accent, 0.24)
        } else if skin.is_light() {
            rgba(0x132220, 196)
        } else {
            rgba(0x0c1728, 178)
        };
        skew_quad(rx, ry, rw, g.track_h, skew, body);

        // Glowing slanted left edge stripe
        skew_quad(
            rx,
            ry,
            if active { 8. * k } else { 4. * k },
            g.track_h,
            skew,
            if active { accent } else { faded(accent, 115) },
        );
        if active {
            skew_outline(rx, ry, rw, g.track_h, skew, 2.2 * k, accent);
        } else {
            skew_outline(rx, ry, rw, g.track_h, skew, 1.0 * k, faded(PAPER, 42));
        }

        // Song title & BPM/vibe
        ui.text_mid(
            track.title(zh),
            rx + 24. * k,
            ry + g.track_h * 0.36,
            if active { 20.5 * k } else { 17.5 * k },
            if active { Display } else { Bold },
            if active { PAPER } else { faded(PAPER, 210) },
        );
        ui.text_mid(
            &format!(
                "{}{}  ·  {:.0} BPM",
                if track.is_local {
                    if zh {
                        "[本地] "
                    } else {
                        "[LOCAL] "
                    }
                } else {
                    ""
                },
                track.vibe(zh),
                track.bpm
            ),
            rx + 22. * k,
            ry + g.track_h * 0.72,
            12.2 * k,
            Bold,
            if active {
                blend(accent, PAPER, 0.32)
            } else {
                rgb(0x9fb6cc)
            },
        );

        // Best rank or live mini bouncing equalizer on the right end
        let rec_key = SaveData::key(track, selected_diff);
        if let Some(rec) = save.records.get(&rec_key) {
            let ex = rx + rw - 14. * k;
            ui.text_right(
                &rec.rank,
                ex,
                ry + g.track_h * 0.38,
                22. * k,
                Display,
                rgb(0xffda6b),
            );
            ui.text_right(
                &format!("{}", rec.score),
                ex,
                ry + g.track_h * 0.74,
                11. * k,
                Bold,
                rgb(0xc6d8e8),
            );
        } else if active {
            // 4 live dancing mini EQ bars inside the active track ribbon!
            let eq_x = rx + rw - 38. * k;
            let eq_base = ry + g.track_h * 0.74;
            for b in 0..4 {
                let h_bar = (6.
                    + 18. * ((beat * 3.2 + b as f32 * 1.4).sin().abs()) * (0.65 + 0.35 * pulse))
                    * k;
                unsafe {
                    rl::DrawRectangleRec(
                        rect(eq_x + b as f32 * 6.5 * k, eq_base - h_bar, 4. * k, h_bar),
                        accent,
                    );
                }
            }
        }
    }

    // --- 2. SLANTED 5-TIER ARCADE DIFFICULTY CHIPS ---
    let sec2 = if zh {
        "DIFFICULTY · 5档递进难度 (←→)"
    } else {
        "DIFFICULTY  (Left / Right · 5 Tiers)"
    };
    if skin.is_light() {
        ui.text_mid(
            sec2,
            g.track_x + 6. * k,
            g.diff_y - 14. * k,
            13. * k,
            Bold,
            accent,
        );
    } else {
        arcade_text_mid(
            ui,
            sec2,
            g.track_x + 6. * k,
            g.diff_y - 14. * k,
            13. * k,
            Bold,
            accent,
            175,
        );
    }

    let diff = DIFFICULTIES[selected_diff];
    for (i, d) in DIFFICULTIES.iter().enumerate() {
        let dx = g.track_x + i as f32 * (g.diff_w + g.diff_gap);
        let active = i == selected_diff;
        let tier_col = match i {
            0 => rgb(0x4cf0c8),
            1 => rgb(0x63c8ff),
            2 => rgb(0xffd054),
            3 => rgb(0xff5e7a),
            _ => rgb(0xd478ff),
        };
        let skew = 8. * k;
        let lift = if active { -4. * k } else { 0.0 };
        if active {
            skew_quad(
                dx + 3. * k,
                g.diff_y + 4. * k,
                g.diff_w,
                g.diff_h,
                skew,
                rgba(0x04080f, 120),
            );
        }
        skew_quad(
            dx,
            g.diff_y + lift,
            g.diff_w,
            g.diff_h,
            skew,
            if active {
                tier_col
            } else {
                rgba(0x101e2f, 205)
            },
        );
        skew_outline(
            dx,
            g.diff_y + lift,
            g.diff_w,
            g.diff_h,
            skew,
            if active { 2.2 * k } else { 1.2 * k },
            if active { PAPER } else { faded(tier_col, 145) },
        );
        ui.text_center(
            &format!("Lv.{}", i + 1),
            dx + g.diff_w * 0.5 + skew * 0.5,
            g.diff_y + lift + g.diff_h * 0.34,
            16. * k,
            Display,
            if active { INK } else { tier_col },
        );
        ui.text_center(
            if zh { d.zh } else { d.en },
            dx + g.diff_w * 0.5 + skew * 0.4,
            g.diff_y + lift + g.diff_h * 0.72,
            11.2 * k,
            Bold,
            if active { INK } else { faded(PAPER, 225) },
        );
    }

    // Crisp floating 1-line difficulty badge strip
    let info_y = g.diff_y + g.diff_h + 12. * k;
    let info_h = 44. * k;
    skew_quad(
        g.track_x,
        info_y,
        g.track_w,
        info_h,
        9. * k,
        rgba(0x0c1724, 212),
    );
    skew_outline(
        g.track_x,
        info_y,
        g.track_w,
        info_h,
        9. * k,
        1.2 * k,
        faded(accent, 115),
    );
    let stars = "★".repeat(diff.stars as usize) + &"☆".repeat(5 - diff.stars as usize);
    let key_tip = match (diff.index, zh, keyboard_mode) {
        (0 | 1, true, true) => "方向键输入 → 第8拍按 空格 (容错高!)",
        (0 | 1, true, false) => "方向键输入 → 第8拍按 A (容错高!)",
        (2, true, true) => "方向键 + Q/E 6键连击 → 第8拍按 空格",
        (2, true, false) => "方向键 + L1/R1 6键连击 → 第8拍按 A",
        (3, true, true) => "6键 + 红框反键 (看红按反方向!) → 空格",
        (3, true, false) => "6键 + 红框反键 (看红按反方向!) → A",
        (_, true, true) => "8键全开 (方向+Q/E+I/U) + 双反键巅峰!",
        (_, true, false) => "8键全开 (方向+L1/R1+X/Y) + 双反键巅峰!",
        (0 | 1, false, _) => "4 Keys · Relaxed 8-beat flow -> Hit Space / A",
        (2, false, true) => "6 Keys (Arrows + Q/E) -> Hit Space on Beat 8",
        (2, false, false) => "6 Keys (D-pad + L1/R1) -> Hit A on Beat 8",
        (3, false, _) => "6 Keys + Red Reverse (press opposite!)",
        (_, false, true) => "All 8 Keys (Arrows+Q/E+I/U) + Double Reverse!",
        (_, false, false) => "All 8 Keys (D-pad+L1/R1+X/Y) + Double Reverse!",
    };
    ui.text_mid(
        &format!(
            "Lv.{} {}   {}",
            diff.index + 1,
            if zh { diff.zh } else { diff.en },
            stars
        ),
        g.track_x + 18. * k,
        info_y + 14. * k,
        13.2 * k,
        Bold,
        rgb(0xffda6b),
    );
    ui.text_mid(
        key_tip,
        g.track_x + 16. * k,
        info_y + 32. * k,
        12.0 * k,
        Regular,
        rgb(0xdce8f4),
    );

    // --- 3. PULSING ARCADE "PLAY / 开始热舞" CTA + AUTO-DEMO TOGGLE ---
    let cta_grow = pulse * 3.0 * k;
    let cta_skew = 12. * k;
    skew_quad(
        g.start_x + 4. * k,
        g.start_y + 5. * k,
        g.start_w,
        g.start_h,
        cta_skew,
        rgba(0x050910, 125),
    );
    skew_quad(
        g.start_x - cta_grow * 0.5,
        g.start_y - cta_grow * 0.5,
        g.start_w + cta_grow,
        g.start_h + cta_grow,
        cta_skew,
        accent,
    );
    skew_outline(
        g.start_x - cta_grow * 0.5,
        g.start_y - cta_grow * 0.5,
        g.start_w + cta_grow,
        g.start_h + cta_grow,
        cta_skew,
        2.2 * k,
        PAPER,
    );
    let cta_txt = match (zh, keyboard_mode) {
        (true, true) => "开始热舞   [空格]",
        (true, false) => "开始热舞   [A]",
        (false, true) => "DANCE!   [SPACE]",
        (false, false) => "DANCE!   [A]",
    };
    let cta_fg = on_accent(accent);
    let tw = ui.measure(cta_txt, 18.5 * k, Display);
    let tri_s = 7.5 * k;
    let cx_cta = g.start_x + g.start_w * 0.5 + cta_skew * 0.5;
    let cy_cta = g.start_y + g.start_h * 0.5;
    let tx = cx_cta - tw * 0.5 - 10. * k;
    unsafe {
        rl::DrawTriangle(
            point(tx - tri_s * 0.6, cy_cta - tri_s),
            point(tx - tri_s * 0.6, cy_cta + tri_s),
            point(tx + tri_s * 1.1, cy_cta),
            cta_fg,
        );
    }
    ui.text_center(cta_txt, cx_cta + 8. * k, cy_cta, 18.5 * k, Display, cta_fg);

    // Auto-dance toggle chip beside CTA
    let auto_bg = if auto_demo {
        rgb(0xffcb45)
    } else {
        rgba(0x0e1c2c, 215)
    };
    skew_quad(g.auto_x, g.auto_y, g.auto_w, g.auto_h, cta_skew, auto_bg);
    skew_outline(
        g.auto_x,
        g.auto_y,
        g.auto_w,
        g.auto_h,
        cta_skew,
        1.8 * k,
        if auto_demo { PAPER } else { rgb(0xffcb45) },
    );
    let auto_top = if zh {
        if auto_demo {
            "演示: 开"
        } else {
            "演示: 关"
        }
    } else if auto_demo {
        "AUTO: ON"
    } else {
        "AUTO: OFF"
    };
    let auto_key = if keyboard_mode { "[U]" } else { "[Y]" };
    ui.text_center(
        auto_top,
        g.auto_x + g.auto_w * 0.5 + cta_skew * 0.5,
        g.auto_y + g.auto_h * 0.36,
        14. * k,
        Bold,
        if auto_demo { INK } else { rgb(0xffda6b) },
    );
    ui.text_center(
        auto_key,
        g.auto_x + g.auto_w * 0.5 + cta_skew * 0.4,
        g.auto_y + g.auto_h * 0.72,
        11.5 * k,
        Bold,
        if auto_demo { INK } else { rgb(0xb8cde0) },
    );

    // --- 4. HERO 9-SKIN CHARACTER CAROUSEL RIGHT BELOW THE DANCER! ---
    let sx = g.skin_cx - g.skin_bar_w * 0.5;
    let sk = 10. * k;
    skew_quad(
        sx + 3. * k,
        g.skin_y + 4. * k,
        g.skin_bar_w,
        g.skin_bar_h,
        sk,
        rgba(0x050910, 125),
    );
    skew_quad(
        sx,
        g.skin_y,
        g.skin_bar_w,
        g.skin_bar_h,
        sk,
        rgba(0x0b1625, 224),
    );
    skew_outline(
        sx,
        g.skin_y,
        g.skin_bar_w,
        g.skin_bar_h,
        sk,
        2.0 * k,
        accent,
    );

    // Left / Right clickable arrows on the carousel
    let aw = 46. * k;
    skew_quad(sx, g.skin_y, aw, g.skin_bar_h, sk, faded(accent, 55));
    skew_quad(
        sx + g.skin_bar_w - aw,
        g.skin_y,
        aw,
        g.skin_bar_h,
        sk,
        faded(accent, 55),
    );
    ui.text_center(
        "◀",
        sx + aw * 0.5 + sk * 0.5,
        g.skin_y + g.skin_bar_h * 0.5,
        17. * k,
        Bold,
        PAPER,
    );
    ui.text_center(
        "▶",
        sx + g.skin_bar_w - aw * 0.5 + sk * 0.5,
        g.skin_y + g.skin_bar_h * 0.5,
        17. * k,
        Bold,
        PAPER,
    );

    // Center active skin name + key badge
    let skin_title = format!("{}  ({}/9)", skin.label(zh), skin.index() + 1);
    ui.text_center(
        &skin_title,
        g.skin_cx + sk * 0.5,
        g.skin_y + g.skin_bar_h * 0.37,
        18. * k,
        Display,
        PAPER,
    );
    let skin_hint = match (zh, keyboard_mode) {
        (true, true) => "按 I 换肤  ·  点击切换  ·  O 展开形象墙",
        (true, false) => "按 X 换肤  ·  Select 展开9套形象墙",
        (false, true) => "Press I or Click to Swap Skin · O Gallery",
        (false, false) => "Press X to Swap Skin · Select Gallery",
    };
    ui.text_center(
        skin_hint,
        g.skin_cx + sk * 0.4,
        g.skin_y + g.skin_bar_h * 0.75,
        11.2 * k,
        Bold,
        blend(accent, PAPER, 0.35),
    );

    // 9 interactive color dots directly underneath so all 9 skins are immediately visible & clickable!
    let start_dot_x = g.skin_cx - 4.0 * g.dot_step;
    for (i, s) in Skin::ALL.into_iter().enumerate() {
        let dx = start_dot_x + i as f32 * g.dot_step;
        let is_cur = s == skin;
        let col = s.accent();
        if is_cur {
            disk(point(dx, g.dots_y), 10.5 * k, faded(col, 90));
            disk(point(dx, g.dots_y), 7.5 * k, PAPER);
            disk(point(dx, g.dots_y), 5.5 * k, col);
        } else {
            disk(point(dx, g.dots_y), 5.8 * k, rgba(0x0c1624, 210));
            disk(point(dx, g.dots_y), 4.2 * k, faded(col, 210));
        }
    }

    // --- 5. BOTTOM ARCADE KEY BAR (accurately reflects Desktop Keyboard vs Handheld Controller!) ---
    let bar_y = h - 24. * k;
    let mut bx = g.pad;
    let gap_p = 18. * k;
    let items: [(&str, &str); 5] = if keyboard_mode {
        [
            ("Space", if zh { "开始热舞" } else { "Dance" }),
            ("I", if zh { "换肤(9套)" } else { "Skin (9)" }),
            ("O", if zh { "形象墙" } else { "Gallery" }),
            ("Q / E", if zh { "旋转视角" } else { "Orbit" }),
            ("J", if zh { "退出" } else { "Quit" }),
        ]
    } else {
        [
            ("A", if zh { "开始热舞" } else { "Dance" }),
            ("X", if zh { "换肤(9套)" } else { "Skin (9)" }),
            ("Select", if zh { "形象墙" } else { "Gallery" }),
            ("L1 R1", if zh { "旋转视角" } else { "Orbit" }),
            ("B", if zh { "退出" } else { "Quit" }),
        ]
    };
    for (key, label) in items {
        let used = draw_key_chip(ui, bx, bar_y, key, label, k, accent);
        bx += used + gap_p;
        if bx > w - 80. * k {
            break;
        }
    }
}

/// Draw crisp vector directional arrow or desktop/controller key glyph inside a 3D arcade gem!
fn draw_cue_glyph(
    ui: &mut Painter,
    cx: f32,
    cy: f32,
    size: f32,
    cue: Cue,
    color: Color,
    keyboard_mode: bool,
) {
    let r = size * 0.30;
    let t = (size * 0.092).max(2.6);
    match cue {
        Cue::Left | Cue::Right | Cue::Up | Cue::Down => {
            let (dx, dy) = match cue {
                Cue::Left => (-1.0f32, 0.0),
                Cue::Right => (1.0, 0.0),
                Cue::Up => (0.0, -1.0),
                Cue::Down => (0.0, 1.0),
                _ => (0.0, 0.0),
            };
            let px = -dy;
            let py = dx;
            let tail = point(cx - dx * r * 0.90, cy - dy * r * 0.90);
            let tip = point(cx + dx * r * 0.98, cy + dy * r * 0.98);
            let shaft_end = point(cx + dx * r * 0.40, cy + dy * r * 0.40);
            let wing1 = point(
                cx + dx * r * 0.05 + px * r * 0.82,
                cy + dy * r * 0.05 + py * r * 0.82,
            );
            let wing2 = point(
                cx + dx * r * 0.05 - px * r * 0.82,
                cy + dy * r * 0.05 - py * r * 0.82,
            );
            line(tail, shaft_end, t, color);
            unsafe {
                rl::DrawTriangle(tip, wing1, wing2, color);
                rl::DrawTriangle(tip, wing2, wing1, color);
            }
        }
        Cue::L1 | Cue::R1 | Cue::X | Cue::Y => {
            ui.text_center(
                cue.display_label(keyboard_mode),
                cx,
                cy,
                size * 0.46,
                Display,
                color,
            );
        }
    }
}

/// Draw the full live Arcade HUD + Holographic 8-Beat Audition Rhythm Rail!
pub fn draw_play_hud(
    ui: &mut Painter,
    w: f32,
    h: f32,
    skin: Skin,
    session: &Session,
    skin_toast: Option<(Skin, f32)>,
    zh: bool,
    keyboard_mode: bool,
) {
    let k = scale_for(w, h);
    let fg = skin.fg();
    let accent = skin.accent();
    let pad = 22. * k;
    let top_y = 26. * k;

    // 1. Top-left slanted arcade song ribbon
    let track_title = session.track.title(zh);
    let diff_tag = format!(
        "Lv.{} {}",
        session.diff.index + 1,
        if zh { session.diff.zh } else { session.diff.en }
    );
    if skin.is_light() {
        ui.text_mid(track_title, pad, top_y, 23. * k, Display, fg);
    } else {
        arcade_text_mid(ui, track_title, pad, top_y, 23. * k, Display, fg, 190);
    }
    let sub_y = top_y + 26. * k;
    let pill_w = ui.measure(&diff_tag, 13. * k, Bold) + 22. * k;
    skew_quad(pad, sub_y - 11. * k, pill_w, 22. * k, 6. * k, accent);
    ui.text_center(
        &diff_tag,
        pad + pill_w * 0.5 + 3. * k,
        sub_y,
        13. * k,
        Bold,
        on_accent(accent),
    );
    ui.text_mid(
        &format!("{:.0} BPM", session.track.bpm),
        pad + pill_w + 14. * k,
        sub_y,
        13.5 * k,
        Bold,
        fg,
    );

    // Neon song progress bar
    let prog_y = sub_y + 17. * k;
    let prog_w = 196. * k;
    let prog = (session.song_time / session.track.duration_sec()).clamp(0.0, 1.0) as f32;
    skew_quad(pad, prog_y, prog_w, 5. * k, 4. * k, faded(fg, 52));
    skew_quad(
        pad,
        prog_y,
        (prog_w * prog).max(8. * k),
        5. * k,
        4. * k,
        accent,
    );

    // Move showcase callout (signature Motion aesthetic!)
    let move_y = h * 0.215;
    skew_quad(pad, move_y - 2. * k, 22. * k, 3.5 * k, 4. * k, accent);
    ui.text_mid(
        &format!(
            "{}  {:02}/{:02}",
            if zh { "舞步" } else { "MOVE" },
            (session.current_idx + 1).min(session.phrases.len()),
            session.phrases.len()
        ),
        pad + 30. * k,
        move_y,
        13.5 * k,
        Bold,
        fg,
    );
    let move_name = if zh {
        session.active_move_zh
    } else {
        session.active_move_en
    };
    if skin.is_light() {
        ui.text_mid(move_name, pad, move_y + 28. * k, 24. * k, Display, fg);
    } else {
        arcade_text_mid(
            ui,
            move_name,
            pad,
            move_y + 28. * k,
            24. * k,
            Display,
            fg,
            175,
        );
    }
    if session.auto {
        let label = if zh { "AUTO · 演示" } else { "AUTO DANCE" };
        let aw = ui.measure(label, 12.5 * k, Bold) + 20. * k;
        let ay = move_y + 56. * k;
        skew_quad(pad, ay - 11. * k, aw, 22. * k, 6. * k, rgba(0x13201e, 215));
        ui.text_center(
            label,
            pad + aw * 0.5 + 3. * k,
            ay,
            12. * k,
            Bold,
            rgb(0xffcb45),
        );
    }

    // 2. Top-right: Arcade Score + Fever Combo Counter + Skin Swap Hint
    let right_x = w - pad;
    if skin.is_light() {
        ui.text_right(
            &format!("{:07}", session.display_score.round() as u32),
            right_x,
            top_y + 2. * k,
            32. * k,
            Display,
            fg,
        );
    } else {
        arcade_text_right(
            ui,
            &format!("{:07}", session.display_score.round() as u32),
            right_x,
            top_y + 2. * k,
            32. * k,
            Display,
            fg,
            195,
        );
    }
    let skin_key = if keyboard_mode { "O" } else { "Select" };
    ui.text_right(
        &format!(
            "{} {:.1}%  ·  {} [{}]",
            if zh { "准度" } else { "ACC" },
            session.accuracy(),
            skin.label(zh),
            skin_key
        ),
        right_x,
        top_y + 31. * k,
        13. * k,
        Bold,
        faded(fg, 215),
    );
    if session.combo >= 2 {
        let combo_y = top_y + 72. * k;
        let pop = 1.0 + session.flash_timer * 0.20;
        let combo_col = if skin.is_light() {
            if session.perfect_chain >= 2 {
                rgb(0xc8321c)
            } else {
                accent
            }
        } else if session.perfect_chain >= 2 {
            rgb(0xffde66)
        } else {
            accent
        };
        arcade_text_right(
            ui,
            &format!("{} COMBO", session.combo),
            right_x,
            combo_y,
            29. * k * pop,
            Display,
            combo_col,
            if skin.is_light() { 80 } else { 195 },
        );
        // Fever gauge ribbon beneath combo
        let fw = 128. * k;
        let fx = right_x - fw;
        let fy = combo_y + 22. * k;
        skew_quad(fx, fy, fw, 6. * k, 5. * k, rgba(0x0b1524, 150));
        let fill_col = if session.fever >= 0.85 {
            rgb(0xffd65c)
        } else {
            accent
        };
        skew_quad(
            fx,
            fy,
            (fw * session.fever).max(6. * k),
            6. * k,
            5. * k,
            fill_col,
        );
    }

    // 3. Count-in dramatic arcade numbers (3 - 2 - 1 - GO!)
    if session.in_count_in() {
        let beat_num = session.beat.floor() as i32;
        let frac = (session.beat - beat_num as f64) as f32;
        let label = match beat_num {
            0 => "3",
            1 => "2",
            2 => "1",
            _ => "GO!",
        };
        let scale = 1.0 + (1.0 - frac).powi(3) * 0.42;
        let col = if beat_num >= 3 { rgb(0xffde66) } else { accent };
        arcade_text_center(
            ui,
            label,
            w * 0.5,
            h * 0.19,
            68. * k * scale,
            Display,
            col,
            210,
        );
        let ready_tip = match (zh, keyboard_mode) {
            (true, true) => "跟着节拍输入方向键，第 8 拍进圈按 空格 !",
            (true, false) => "跟着节拍输入方向键，第 8 拍进圈按 A !",
            (false, true) => "Enter arrows on the groove -> hit SPACE on Beat 8!",
            (false, false) => "Enter arrows on the groove -> hit A on Beat 8!",
        };
        arcade_text_center(ui, ready_tip, w * 0.5, h * 0.28, 16.5 * k, Bold, PAPER, 195);
    }

    // 4. Dramatic Arcade Sunburst Judgment Splash (NO flat grey web pill!)
    if let Some(v) = session.verdict {
        if v.age < 1.15 {
            let t = (v.age / 1.15).clamp(0.0, 1.0);
            let alpha = ((1.0 - t * t) * 255.0) as u8;
            let pop = 1.0 + (1.0 - (v.age * 8.0).min(1.0)).powi(2) * 0.34;
            let lift = t * 16. * k;
            let base_col = match v.grade {
                Grade::Perfect => rgb(0xffdf5c),
                Grade::Great => rgb(0x52f2d2),
                Grade::Cool => rgb(0x70c8ff),
                Grade::Bad => rgb(0xbe9eff),
                Grade::Miss => rgb(0xff5874),
            };
            let text = if v.grade == Grade::Perfect && v.perfect_chain >= 2 {
                format!("PERFECT  ×{}!", v.perfect_chain)
            } else {
                format!("{}!", v.grade.label())
            };
            let cy = 54. * k - lift * 0.5;
            // Subtle sunburst flash behind PERFECT / FINISH!
            if v.grade == Grade::Perfect && v.age < 0.55 {
                let flash = (1.0 - v.age / 0.55).powi(2);
                let rw = (150. + 55. * (1.0 - flash)) * k;
                skew_quad(
                    w * 0.5 - rw,
                    cy - 3. * k,
                    rw * 2.0,
                    6. * k,
                    18. * k,
                    faded(base_col, (flash * 145.0) as u8),
                );
            }
            let text_col = if skin.is_light() && v.grade == Grade::Perfect {
                rgb(0xd64818)
            } else {
                base_col
            };
            arcade_text_center(
                ui,
                &text,
                w * 0.5,
                cy,
                40. * k * pop,
                Display,
                faded(text_col, alpha),
                (alpha as f32 * 0.85) as u8,
            );
            if v.points_gained > 0 {
                let sub = if v.finish_bonus {
                    format!("★ FINISH MOVE  +{} ★", v.points_gained)
                } else {
                    format!("+{}", v.points_gained)
                };
                arcade_text_center(
                    ui,
                    &sub,
                    w * 0.5,
                    cy + 29. * k,
                    15.5 * k,
                    Bold,
                    faded(if skin.is_light() { INK } else { PAPER }, alpha),
                    (alpha as f32 * if skin.is_light() { 0.25 } else { 0.80 }) as u8,
                );
            }
        }
    }

    // Mid-dance Skin Switch Toast!
    if let Some((sw_skin, age)) = skin_toast {
        if age < 1.35 {
            let a = ((1.0 - (age / 1.35).powi(2)) * 255.0) as u8;
            let msg = format!(
                "{}: {} ({}/9)",
                if zh { "形象切换" } else { "SKIN" },
                sw_skin.label(zh),
                sw_skin.index() + 1
            );
            let tw = ui.measure(&msg, 14.5 * k, Bold) + 28. * k;
            let ty = h * 0.145;
            skew_quad(
                w * 0.5 - tw * 0.5,
                ty - 13. * k,
                tw,
                26. * k,
                8. * k,
                faded(rgb(0x0b1625), (a as f32 * 0.85) as u8),
            );
            ui.text_center(
                &msg,
                w * 0.5 + 4. * k,
                ty,
                14. * k,
                Bold,
                faded(sw_skin.accent(), a),
            );
        }
    }

    // 5. BOTTOM HOLOGRAPHIC AUDITION RHYTHM RAIL!
    draw_audition_rail(ui, w, h, k, skin, session, zh, keyboard_mode);
}

fn draw_audition_rail(
    ui: &mut Painter,
    w: f32,
    h: f32,
    k: f32,
    skin: Skin,
    session: &Session,
    zh: bool,
    keyboard_mode: bool,
) {
    let Some(phrase) = session.current_phrase() else {
        return;
    };
    let accent = if phrase.finish_move {
        rgb(0xffd65c)
    } else {
        skin.accent()
    };

    let shake = if session.shake_timer > 0.0 {
        (session.shake_timer * 60.0).sin() * 9.0 * k * (session.shake_timer / 0.22)
    } else {
        0.0
    };

    let rail_w = (w * 0.88).clamp(540. * k, 870. * k);
    let rail_h = 148. * k;
    let rail_x = (w - rail_w) * 0.5 + shake;
    let rail_y = h - rail_h - 14. * k;
    let skew = 16. * k;

    // Sleek slanted holographic stage rail (NO flat web card!)
    let rail_bg = if phrase.finish_move {
        rgba(0x1f1407, 212)
    } else if skin.is_light() {
        rgba(0x0f1d1b, 214)
    } else {
        rgba(0x07101f, 204)
    };
    skew_quad(rail_x - skew * 0.5, rail_y, rail_w, rail_h, skew, rail_bg);

    // Top & bottom neon laser edge rails
    let rim_col = if session.shake_timer > 0.04 {
        rgb(0xff4660)
    } else if session.arrows_complete() && !session.bar_resolved {
        rgb(0xffe066)
    } else {
        accent
    };
    line(
        point(rail_x + skew * 0.5, rail_y),
        point(rail_x + rail_w + skew * 0.5, rail_y),
        2.8 * k,
        rim_col,
    );
    line(
        point(rail_x - skew * 0.5, rail_y + rail_h),
        point(rail_x + rail_w - skew * 0.5, rail_y + rail_h),
        1.8 * k,
        faded(rim_col, 130),
    );

    // Golden FINISH MOVE slanted crown ribbon on top rim
    if phrase.finish_move {
        let badge = if zh {
            "★ FINISH MOVE · 炫舞必杀 ★"
        } else {
            "★ FINISH MOVE ★"
        };
        let bw = ui.measure(badge, 14. * k, Bold) + 32. * k;
        skew_quad(
            w * 0.5 - bw * 0.5 - 5. * k,
            rail_y - 16. * k,
            bw,
            25. * k,
            10. * k,
            rgb(0xffcb45),
        );
        ui.text_center(badge, w * 0.5, rail_y - 3.5 * k, 13.8 * k, Bold, INK);
    }

    // --- ROW A: 8-BEAT GROOVE TRACK (beats 0..8, Strike on Beat 8 = phase 7.0!) ---
    let bar_pad = 38. * k;
    let bar_x = rail_x + bar_pad;
    let bar_w = rail_w - bar_pad * 2.0;
    let bar_y = rail_y + 28. * k;
    let bar_h = 12. * k;

    // Groove laser slot
    rrect(
        bar_x,
        bar_y - bar_h * 0.5,
        bar_w,
        bar_h,
        0.5,
        rgba(0x1b3048, 220),
    );
    let strike_frac = (STRIKE_OFFSET / PHRASE_BEATS) as f32; // 7/8 = 0.875
    let sweet_x = bar_x + bar_w * strike_frac;

    // 7 groove beat ticks (beats 1..7) pulsing subtly with the current beat!
    let p_beat = session.phrase_beat() as f32;
    for b in 0..7 {
        let frac = b as f32 / PHRASE_BEATS as f32;
        let tx = bar_x + bar_w * frac;
        let active_tick = (p_beat - b as f32).abs() < 0.28 && !session.in_count_in();
        let is_snare = b % 2 == 1;
        let r = if active_tick {
            5.8 * k
        } else if is_snare {
            4.2 * k
        } else {
            3.0 * k
        };
        let col = if active_tick {
            PAPER
        } else if is_snare {
            faded(accent, 185)
        } else {
            rgba(0x7c97b5, 145)
        };
        disk(point(tx, bar_y), r, col);
    }

    // Luminous Beat 8 Sweet Spot Target Halo!
    let ready = session.arrows_complete() && !session.bar_resolved;
    let zone_w = bar_w * 0.088;
    let zone_col = if ready {
        rgb(0xffe066)
    } else {
        faded(accent, 165)
    };
    rrect(
        sweet_x - zone_w * 0.5,
        bar_y - bar_h * 0.85,
        zone_w,
        bar_h * 1.70,
        0.5,
        faded(zone_col, if ready { 135 } else { 52 }),
    );
    rrect_outline(
        sweet_x - zone_w * 0.5,
        bar_y - bar_h * 0.85,
        zone_w,
        bar_h * 1.70,
        0.5,
        2.2 * k,
        zone_col,
    );
    let pulse_r = if ready {
        4.2 * (session.beat as f32 * 6.283).sin().abs()
    } else {
        0.0
    };
    disk(
        point(sweet_x, bar_y),
        (14.5 + pulse_r) * k,
        faded(zone_col, 55),
    );
    disk(point(sweet_x, bar_y), (7.5 + pulse_r * 0.3) * k, zone_col);

    // Gliding Beat Comet Orb (0..8 beats)
    if !session.in_count_in() {
        let phase = (session.phrase_beat() / PHRASE_BEATS).clamp(0.0, 1.0) as f32;
        let orb_x = bar_x + bar_w * phase;
        let orb_col = if session.orb_hit_flash > 0.0 {
            PAPER
        } else if ready {
            rgb(0xfff18a)
        } else {
            accent
        };
        let trail = (bar_w * 0.13).min(orb_x - bar_x);
        if trail > 2.0 {
            rrect(
                orb_x - trail,
                bar_y - 4. * k,
                trail,
                8. * k,
                0.5,
                faded(orb_col, 110),
            );
        }
        disk(point(orb_x, bar_y), 15.5 * k, faded(orb_col, 72));
        disk(point(orb_x, bar_y), 9.2 * k, orb_col);
        disk(point(orb_x, bar_y), 4.6 * k, PAPER);
    }

    // Pulsing "SPACE!!" / "HIT A!!" callout right over the Beat 8 sweet spot when ready!
    if ready {
        let call = match (zh, keyboard_mode) {
            (true, true) => "敲 空格!",
            (true, false) => "敲 A !",
            (false, true) => "SPACE!",
            (false, false) => "HIT A!",
        };
        arcade_text_center(
            ui,
            call,
            sweet_x,
            bar_y - 22. * k,
            14.5 * k,
            Display,
            rgb(0xfff085),
            200,
        );
    }

    // --- ROW B: 3D-BEVELED ARCADE ARROW GEMS! ---
    let count = phrase.arrows.len().max(1);
    let max_cap = 62. * k;
    let gap = 10. * k;
    let cap = ((bar_w - gap * (count - 1) as f32) / count as f32).min(max_cap);
    let total_w = cap * count as f32 + gap * (count - 1) as f32;
    let start_x = rail_x + (rail_w - total_w) * 0.5;
    let cap_y = rail_y + 52. * k;

    for (i, arrow) in phrase.arrows.iter().copied().enumerate() {
        let x = start_x + i as f32 * (cap + gap);
        let done = i < session.entered;
        let current = i == session.entered && !session.bar_resolved && !session.in_count_in();
        let hit_pop = if session.last_arrow_pop.0 == i {
            session.last_arrow_pop.1
        } else {
            0.0
        };
        draw_gem_cap(
            ui,
            x,
            cap_y,
            cap,
            arrow,
            done,
            current,
            hit_pop,
            accent,
            k,
            zh,
            keyboard_mode,
        );
    }

    // Compact live footer inside rail showing REAL active keys!
    let hint = match (session.diff.index, zh, keyboard_mode) {
        (0 | 1, true, true) => "方向键 / WASD 输入舞步  ·  第8拍敲 空格  ·  O 换肤  ·  P 暂停",
        (0 | 1, true, false) => "方向键输入舞步  ·  第8拍按 A  ·  Select 换肤  ·  Start 暂停",
        (2, true, true) => "方向键 + Q / E 6键炫技  ·  第8拍敲 空格  ·  O 换肤  ·  P 暂停",
        (2, true, false) => "方向键 + L1 / R1 6键炫技  ·  第8拍按 A  ·  Select 换肤",
        (3, true, true) => "红框 [反] 请按相反方向!  ·  方向键 + Q/E  ·  第8拍敲 空格",
        (3, true, false) => "红框 [反] 请按相反方向!  ·  方向键 + L1/R1  ·  第8拍按 A",
        (_, true, true) => "全8键 (方向 + Q/E + I/U) + 红框反键!  ·  第8拍敲 空格",
        (_, true, false) => "全8键 (方向 + L1/R1 + X/Y) + 红框反键!  ·  第8拍按 A",
        (0 | 1, false, true) => "Arrows / WASD  ·  Beat 8 SPACE  ·  O Skin  ·  P Pause",
        (0 | 1, false, false) => "D-pad  ·  Beat 8 A  ·  Select Skin  ·  Start Pause",
        (2, false, true) => "Arrows + Q/E  ·  Beat 8 SPACE  ·  O Skin  ·  P Pause",
        (2, false, false) => "D-pad + L1/R1  ·  Beat 8 A  ·  Select Skin",
        (3, false, true) => "RED = Press OPPOSITE!  ·  Arrows + Q/E  ·  Beat 8 SPACE",
        (3, false, false) => "RED = Press OPPOSITE!  ·  D-pad + L1/R1  ·  Beat 8 A",
        (_, false, true) => "All 8 Keys (Arrows + Q/E + I/U) + Red Reverse!  ·  Beat 8 SPACE",
        (_, false, false) => "All 8 Keys (D-pad + L1/R1 + X/Y) + Red Reverse!  ·  Beat 8 A",
    };
    ui.text_center(
        hint,
        rail_x + rail_w * 0.5,
        rail_y + rail_h - 15. * k,
        12.2 * k,
        Bold,
        rgba(0xd6e6f5, 200),
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_gem_cap(
    ui: &mut Painter,
    x: f32,
    y: f32,
    size: f32,
    arrow: StepArrow,
    done: bool,
    current: bool,
    hit_pop: f32,
    accent: Color,
    k: f32,
    zh: bool,
    keyboard_mode: bool,
) {
    let reverse = arrow.reverse;
    let pop = (if current { 3.2 * k } else { 0.0 }) + hit_pop * 6.5 * k;
    let bx = x - pop;
    let by = y - pop - hit_pop * 5.0 * k;
    let bs = size + pop * 2.0;
    let cx = bx + bs * 0.5;
    let cy = by + bs * 0.5;

    let (fill, rim, glyph_col) = if done {
        let done_col = if reverse {
            rgb(0xff9c42)
        } else {
            rgb(0x45f2c4)
        };
        (done_col, PAPER, INK)
    } else if reverse {
        (
            if current {
                rgb(0x88182e)
            } else {
                rgb(0x521422)
            },
            rgb(0xff425e),
            rgb(0xff8498),
        )
    } else if current {
        (blend(rgb(0x1b3758), accent, 0.42), PAPER, PAPER)
    } else {
        (rgba(0x162942, 235), faded(accent, 130), rgb(0xe8f3ff))
    };

    // 3D drop bevel shadow + glowing outer aura on active/just-hit gem!
    if current || hit_pop > 0.05 {
        rrect(
            bx - 4. * k,
            by - 4. * k,
            bs + 8. * k,
            bs + 8. * k,
            0.34,
            faded(if reverse { RED } else { accent }, 92),
        );
    }
    rrect(bx, by + 4. * k, bs, bs, 0.30, rgba(0x03070e, 185));
    // Gem body
    rrect(bx, by, bs, bs, 0.30, fill);
    // Glossy arcade top sheen highlight!
    rrect(
        bx + bs * 0.10,
        by + bs * 0.07,
        bs * 0.80,
        bs * 0.30,
        0.50,
        rgba(0xffffff, if done { 78 } else { 36 }),
    );
    rrect_outline(
        bx,
        by,
        bs,
        bs,
        0.30,
        if current || reverse { 2.6 * k } else { 1.6 * k },
        rim,
    );

    draw_cue_glyph(ui, cx, cy, bs, arrow.shown, glyph_col, keyboard_mode);

    // Classic Audition Red Reverse corner emblem
    if reverse && !done {
        let tag = if zh { "反" } else { "!" };
        let r = 9.0 * k;
        disk(point(bx + bs - 3. * k, by + 3. * k), r + 1.5 * k, PAPER);
        disk(point(bx + bs - 3. * k, by + 3. * k), r, RED);
        ui.text_center(tag, bx + bs - 3. * k, by + 3. * k, 11. * k, Bold, PAPER);
    }
}

/// Shared Skin Picker geometry for drawing + mouse clicks.
pub fn hit_test_skin_picker(w: f32, h: f32, mx: f32, my: f32) -> Option<Option<usize>> {
    let k = scale_for(w, h);
    let pw = 426. * k;
    let ph = 304. * k;
    let px = (w - pw) * 0.5;
    let py = (h - ph) * 0.5;
    if !hit_rect(mx, my, px, py, pw, ph) {
        return Some(None); // Click outside modal closes picker
    }
    let gap = 12. * k;
    let tile_w = (pw - 44. * k - gap * 2.0) / 3.0;
    let tile_h = 54. * k;
    for i in 0..Skin::ALL.len() {
        let col = i % 3;
        let row = i / 3;
        let tx = px + 22. * k + col as f32 * (tile_w + gap);
        let ty = py + 62. * k + row as f32 * (tile_h + gap);
        if hit_rect(mx, my, tx, ty, tile_w, tile_h) {
            return Some(Some(i));
        }
    }
    None
}

/// 3x3 Arcade Skin Picker Wall (supports keyboard, gamepad, AND direct click!)
pub fn draw_skin_picker(
    ui: &mut Painter,
    w: f32,
    h: f32,
    selected: usize,
    zh: bool,
    keyboard_mode: bool,
) {
    let k = scale_for(w, h);
    unsafe { rl::DrawRectangle(0, 0, w as i32, h as i32, rgba(0x050c17, 175)) }
    let pw = 426. * k;
    let ph = 304. * k;
    let px = (w - pw) * 0.5;
    let py = (h - ph) * 0.5;
    let sel_accent = Skin::ALL[selected % Skin::ALL.len()].accent();

    skew_quad(px - 8. * k, py, pw + 16. * k, ph, 14. * k, rgb(0x0f1d2b));
    skew_outline(
        px - 8. * k,
        py,
        pw + 16. * k,
        ph,
        14. * k,
        2.2 * k,
        sel_accent,
    );
    ui.text_center(
        if zh {
            "选择 Motion 舞者形象  (9套)"
        } else {
            "CHOOSE MOTION DANCER SKIN  (9)"
        },
        w * 0.5 + 4. * k,
        py + 32. * k,
        20. * k,
        Display,
        PAPER,
    );
    let gap = 12. * k;
    let tile_w = (pw - 44. * k - gap * 2.0) / 3.0;
    let tile_h = 54. * k;
    for (i, skin) in Skin::ALL.into_iter().enumerate() {
        let col = i % 3;
        let row = i / 3;
        let tx = px + 22. * k + col as f32 * (tile_w + gap);
        let ty = py + 62. * k + row as f32 * (tile_h + gap);
        let focused = i == selected;
        let tint = skin.accent();
        skew_quad(
            tx,
            ty,
            tile_w,
            tile_h,
            7. * k,
            if focused { tint } else { rgb(0x1b2f40) },
        );
        skew_outline(
            tx,
            ty,
            tile_w,
            tile_h,
            7. * k,
            if focused { 2.2 * k } else { 1.1 * k },
            if focused { PAPER } else { faded(tint, 110) },
        );
        disk(
            point(tx + 18. * k, ty + tile_h * 0.5),
            4.6 * k,
            if focused { on_accent(tint) } else { tint },
        );
        ui.text_center(
            skin.label(zh),
            tx + tile_w * 0.5 + 7. * k,
            ty + tile_h * 0.5,
            17.5 * k,
            Bold,
            if focused { on_accent(tint) } else { PAPER },
        );
    }
    let footer = match (zh, keyboard_mode) {
        (true, true) => "方向键 / 鼠标选择    空格 确认    J / O 返回",
        (true, false) => "方向键选择    A 确认    B 返回",
        (false, true) => "Arrows / Click    Space Apply    J / O Back",
        (false, false) => "D-pad Choose    A Apply    B Back",
    };
    ui.text_center(
        footer,
        w * 0.5,
        py + ph - 24. * k,
        14. * k,
        Bold,
        rgb(0xc6d8e8),
    );
}

pub fn draw_pause(
    ui: &mut Painter,
    w: f32,
    h: f32,
    selected: usize,
    offset_ms: i32,
    skin: Skin,
    zh: bool,
) {
    let k = scale_for(w, h);
    let accent = skin.accent();
    unsafe { rl::DrawRectangle(0, 0, w as i32, h as i32, rgba(0x060e1a, 180)) }
    let pw = 370. * k;
    let ph = 294. * k;
    let px = (w - pw) * 0.5;
    let py = (h - ph) * 0.5;
    skew_quad(px - 6. * k, py, pw + 12. * k, ph, 12. * k, rgb(0x0f1d2b));
    skew_outline(px - 6. * k, py, pw + 12. * k, ph, 12. * k, 2.2 * k, accent);
    ui.text_center(
        if zh { "暂停  PAUSED" } else { "PAUSED" },
        w * 0.5 + 4. * k,
        py + 34. * k,
        24. * k,
        Display,
        PAPER,
    );
    let offset_text = if zh {
        format!("音频偏移  {:+} ms  (←→)", offset_ms)
    } else {
        format!("Audio Offset  {:+} ms  (<>)", offset_ms)
    };
    let rows = [
        if zh { "继续跳舞" } else { "Resume" },
        if zh { "重新开始" } else { "Restart" },
        offset_text.as_str(),
        if zh { "返回选曲" } else { "Back to Lobby" },
    ];
    for (i, text) in rows.iter().enumerate() {
        let ry = py + 76. * k + i as f32 * 48. * k;
        let active = i == selected;
        skew_quad(
            px + 26. * k,
            ry,
            pw - 52. * k,
            38. * k,
            8. * k,
            if active { accent } else { rgb(0x1b3042) },
        );
        if active {
            skew_outline(
                px + 26. * k,
                ry,
                pw - 52. * k,
                38. * k,
                8. * k,
                1.8 * k,
                PAPER,
            );
        }
        ui.text_center(
            text,
            w * 0.5 + 4. * k,
            ry + 19. * k,
            17. * k,
            Bold,
            if active { on_accent(accent) } else { PAPER },
        );
    }
}

pub fn draw_results(
    ui: &mut Painter,
    w: f32,
    h: f32,
    skin: Skin,
    session: &Session,
    new_record: bool,
    zh: bool,
    keyboard_mode: bool,
) {
    let k = scale_for(w, h);
    let accent = skin.accent();
    let pad = 28. * k;
    let pw = (w * 0.47).clamp(320. * k, 480. * k);
    let ph = (464. * k).min(h - 104. * k);
    let px = pad;
    let py = (h - ph) * 0.5 - 8. * k;
    let sk = 14. * k;

    skew_quad(px + 5. * k, py + 6. * k, pw, ph, sk, rgba(0x040910, 120));
    skew_quad(px, py, pw, ph, sk, rgba(0x0c1726, 232));
    skew_quad(px, py, 8. * k, ph, sk, accent);
    skew_outline(px, py, pw, ph, sk, 2.0 * k, faded(accent, 185));

    let ix = px + 32. * k;
    ui.text_mid(
        if zh {
            "STAGE CLEAR · 舞台结算"
        } else {
            "STAGE CLEAR"
        },
        ix,
        py + 34. * k,
        14. * k,
        Bold,
        accent,
    );
    ui.text_mid(
        session.track.title(zh),
        ix,
        py + 66. * k,
        28. * k,
        Display,
        PAPER,
    );
    ui.text_mid(
        &format!(
            "Lv.{} {} · {}",
            session.diff.index + 1,
            if zh { session.diff.zh } else { session.diff.en },
            if zh {
                session.diff.tag_zh
            } else {
                session.diff.tag_en
            }
        ),
        ix,
        py + 98. * k,
        14. * k,
        Bold,
        rgb(0xaac3d9),
    );

    // Dramatic glowing arcade Rank Crest!
    let rank = session.rank();
    let rank_col = match rank {
        "S" => rgb(0xffde59),
        "A" => rgb(0x52f2d2),
        "B" => rgb(0x70c8ff),
        _ => rgb(0xd4a4ff),
    };
    let badge_s = 74. * k;
    let bx_r = px + pw - 24. * k - badge_s;
    let by_r = py + 24. * k;
    skew_quad(
        bx_r - 5. * k,
        by_r - 5. * k,
        badge_s + 10. * k,
        badge_s + 10. * k,
        9. * k,
        faded(rank_col, 32),
    );
    skew_quad(bx_r, by_r, badge_s, badge_s, 9. * k, faded(rank_col, 48));
    skew_outline(bx_r, by_r, badge_s, badge_s, 9. * k, 2.6 * k, rank_col);
    ui.text_center(
        rank,
        bx_r + badge_s * 0.5 + 4.5 * k,
        by_r + badge_s * 0.5,
        46. * k,
        Display,
        rank_col,
    );

    // Score & New Record
    let sy = py + 148. * k;
    ui.text_mid(
        if zh { "总分" } else { "SCORE" },
        ix,
        sy,
        13.5 * k,
        Bold,
        rgb(0x9cb4c9),
    );
    ui.text_mid(
        &format!("{:07}", session.score),
        ix,
        sy + 32. * k,
        36. * k,
        Display,
        PAPER,
    );
    if new_record {
        let tag = if zh {
            "★ 新纪录!"
        } else {
            "★ NEW RECORD!"
        };
        let tw = ui.measure(tag, 13.5 * k, Bold) + 22. * k;
        skew_quad(
            px + pw - 22. * k - tw,
            sy + 18. * k,
            tw,
            26. * k,
            7. * k,
            rgb(0xffcb45),
        );
        ui.text_center(
            tag,
            px + pw - 22. * k - tw * 0.5 + 3.5 * k,
            sy + 31. * k,
            13. * k,
            Bold,
            INK,
        );
    }

    // Combo + Accuracy + Max P-Chain
    let my = sy + 76. * k;
    let stats = [
        (
            if zh { "最高连击" } else { "MAX COMBO" },
            format!("{}", session.max_combo),
        ),
        (
            if zh { "最长连P" } else { "MAX P-CHAIN" },
            format!("×{}", session.max_perfect_chain),
        ),
        (
            if zh { "准确率" } else { "ACCURACY" },
            format!("{:.1}%", session.accuracy()),
        ),
    ];
    let col_w = (pw - 54. * k) / 3.0;
    for (i, (label, val)) in stats.iter().enumerate() {
        let sx = ix + i as f32 * col_w;
        ui.text_mid(label, sx, my, 12.5 * k, Bold, rgb(0x95adc4));
        ui.text_mid(val, sx, my + 24. * k, 21. * k, Display, accent);
    }

    // Breakdown list
    let by = my + 64. * k;
    let rows = [
        ("PERFECT", session.counts[0], rgb(0xffde66)),
        ("GREAT", session.counts[1], rgb(0x52f2d2)),
        ("COOL", session.counts[2], rgb(0x70c8ff)),
        ("BAD", session.counts[3], rgb(0xb89eff)),
        ("MISS", session.counts[4], rgb(0xff5e78)),
    ];
    for (i, (name, count, col)) in rows.iter().enumerate() {
        let ry = by + i as f32 * 28. * k;
        ui.text_mid(name, ix, ry, 15. * k, Bold, *col);
        ui.text_right(
            &format!("{count}"),
            px + pw - 24. * k,
            ry,
            16. * k,
            Display,
            PAPER,
        );
    }

    // Bottom arcade key hints
    let bar_y = h - 24. * k;
    let mut bx = pad;
    let (k_again, k_skin, k_back) = if keyboard_mode {
        ("Space", "I", "J")
    } else {
        ("A", "X", "B")
    };
    bx += draw_key_chip(
        ui,
        bx,
        bar_y,
        k_again,
        if zh { "再跳一局" } else { "Play Again" },
        k,
        accent,
    ) + 20. * k;
    bx += draw_key_chip(
        ui,
        bx,
        bar_y,
        k_skin,
        if zh { "换肤观赏" } else { "Switch Skin" },
        k,
        accent,
    ) + 20. * k;
    draw_key_chip(
        ui,
        bx,
        bar_y,
        k_back,
        if zh { "返回选曲" } else { "Lobby" },
        k,
        accent,
    );
}
