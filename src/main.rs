//! Dance Motion · 舞动节拍
//! Authentic 劲舞团 (Audition-style) rhythm-dance Gizlet powered by gizlet/motion
//! (all 9 iconic skins + 14 biomechanically grounded 4-beat dance routines),
//! rayui typography, gizlet-device-input, and a sample-accurate 48 kHz synth engine.
mod art;
mod audio;
mod chart;
mod landscape;
mod models;
mod skin;
mod ui;

use art::{draw_stage_atmosphere, draw_stylized_figure, Effects, StageRipple};
use audio::{load_track_catalog, Audio, Sfx, TrackId, TrackMeta};
use chart::{Event, Grade, SaveData, Session, DIFFICULTIES};
use gizlet_device_input::{Button, Frame, Input, BUTTONS};
use landscape::Landscape;
use models::Models;
use motion::{ffi as rl, Library, Pack, Player};
use rayui::{paint::Painter, platform::fonts::Fonts, theme::Theme};
use skin::{faded, rgb, Skin, StageLens, PAPER};
use std::{env, error::Error, ffi::CString, path::PathBuf};
use ui::LobbyAction;

const DANCE_PACK_JSON: &[u8] = include_bytes!("../assets/dance.json");

fn load_library() -> Result<Library, Box<dyn Error>> {
    let mut lib = Library::builtin()?;
    let dance = Pack::from_slice(DANCE_PACK_JSON)?;
    lib.add_pack("dance", dance)?;
    Ok(lib)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Lobby,
    Play,
    Results,
}

struct Controls {
    input: Input,
    held: [bool; BUTTONS],
    pressed: [bool; BUTTONS],
    repeat_dir: [f64; 4],
    keyboard_mode: bool,
    mouse_click: Option<(f32, f32)>,
}

impl Controls {
    fn new() -> Self {
        Self {
            input: Input::default(),
            held: [false; BUTTONS],
            pressed: [false; BUTTONS],
            repeat_dir: [0.0; 4],
            keyboard_mode: !cfg!(feature = "gizlet-os"),
            mouse_click: None,
        }
    }

    fn poll(&mut self, time: f64, dt: f64) -> Frame {
        let frame = self.input.read(time);
        self.keyboard_mode = frame.keyboard_is_gamepad;
        self.mouse_click = unsafe {
            if rl::IsMouseButtonPressed(0) {
                let p = rl::GetMousePosition();
                Some((p.x, p.y))
            } else {
                None
            }
        };
        let (sx, sy) = frame.mapped.sticks[0];
        for b in Button::ALL {
            let idx = b as usize;
            let down = frame.active(b)
                || match b {
                    Button::Left => sx < -0.6,
                    Button::Right => sx > 0.6,
                    Button::Up => sy < -0.6,
                    Button::Down => sy > 0.6,
                    _ => false,
                };
            let first = down && !self.held[idx];
            self.held[idx] = down;
            self.pressed[idx] = first;
            if idx < 4 {
                if first {
                    self.repeat_dir[idx] = 0.36;
                } else if down {
                    self.repeat_dir[idx] -= dt;
                    if self.repeat_dir[idx] <= 0.0 {
                        self.pressed[idx] = true;
                        self.repeat_dir[idx] += 0.14;
                    }
                }
            }
        }
        frame
    }

    fn hit(&self, b: Button) -> bool {
        self.pressed[b as usize]
    }

    fn down(&self, b: Button) -> bool {
        self.held[b as usize]
    }
}

struct App<'a> {
    lib: &'a Library,
    tracks: Vec<TrackMeta>,
    screen: Screen,
    save: SaveData,
    selected_track: usize,
    selected_diff: usize,
    auto_demo: bool,
    skin: Skin,
    picker: Option<usize>,
    paused: Option<usize>,
    new_record: bool,
    session: Option<Session>,
    player: Player<'a>,
    active_clip: &'static str,
    last_beat: f64,
    lobby_time: f64,
    lobby_move_idx: usize,
    camera_yaw: f32,
    user_yaw_offset: f32,
    beat_pulse: f32,
    live_energy: f32,
    skin_toast: Option<(Skin, f32)>,
    effects: Effects,
}

const LOBBY_SHOWCASE: [&str; 10] = [
    "dance/streetlight_whip",
    "dance/mengren_kick",
    "dance/running_man_pro",
    "dance/disco_fever",
    "dance/scissor_bounce",
    "dance/popping_lock",
    "dance/charleston_hop",
    "dance/vogue_flash",
    "dance/idol_energy",
    "dance/windmill_sweep",
];

impl<'a> App<'a> {
    fn new(lib: &'a Library, tracks: Vec<TrackMeta>) -> Self {
        let save = SaveData::load();
        let skin = save.skin;
        let has_local = tracks.first().is_some_and(|t| t.is_local);
        let selected_track = if has_local {
            0
        } else {
            save.track.min(tracks.len().saturating_sub(1))
        };
        let selected_diff = save.difficulty.min(DIFFICULTIES.len() - 1);
        let clip = lib.clip("dance/streetlight_whip").unwrap();
        Self {
            lib,
            tracks,
            screen: Screen::Lobby,
            save,
            selected_track,
            selected_diff,
            auto_demo: false,
            skin,
            picker: None,
            paused: None,
            new_record: false,
            session: None,
            player: Player::new(clip),
            active_clip: "dance/streetlight_whip",
            last_beat: 0.0,
            lobby_time: 0.0,
            lobby_move_idx: 0,
            camera_yaw: -18.0,
            user_yaw_offset: 0.0,
            beat_pulse: 0.0,
            live_energy: 0.35,
            skin_toast: None,
            effects: Effects::new(),
        }
    }

    fn apply_skin(&mut self, new_skin: Skin, audio: &Audio, w: f32, h: f32, toast: bool) {
        self.skin = new_skin;
        self.save.skin = new_skin;
        self.save.save();
        audio.play_sfx(Sfx::SkinSwitch);
        let (cx, fy) = match self.screen {
            Screen::Play => (w * 0.50, h * 0.662),
            Screen::Results => (w * 0.74, h * 0.675),
            Screen::Lobby => (w * 0.725, h * 0.655),
        };
        self.effects.shockwave(cx, fy, h * 0.24, new_skin.accent());
        self.effects
            .burst(cx, fy - h * 0.20, new_skin.accent(), 18, 220.0, true);
        if toast {
            self.skin_toast = Some((new_skin, 0.0));
        }
    }

    fn switch_clip(&mut self, key: &'static str, fade: f64) {
        if let Ok(clip) = self.lib.clip(key) {
            self.player.play(clip, fade);
            self.active_clip = key;
        }
    }

    fn current_track(&self) -> &TrackMeta {
        &self.tracks[self.selected_track.min(self.tracks.len() - 1)]
    }

    fn start_play(&mut self, audio: &mut Audio) {
        let track = self.current_track().clone();
        let diff = DIFFICULTIES[self.selected_diff];
        self.save.track = self.selected_track;
        self.save.difficulty = self.selected_diff;
        self.save.skin = self.skin;
        self.save.save();

        let session = Session::new(track.clone(), diff, self.auto_demo);
        self.session = Some(session);
        self.screen = Screen::Play;
        self.paused = None;
        self.picker = None;
        self.new_record = false;
        self.last_beat = 0.0;
        self.user_yaw_offset = 0.0;
        self.switch_clip("dance/groove", 0.08);
        audio.start_song(&track);
    }

    fn update(&mut self, controls: &Controls, audio: &mut Audio, dt: f64, w: f32, h: f32) -> bool {
        self.effects.tick(dt as f32);
        self.live_energy = audio.live_energy();
        self.beat_pulse = (self.beat_pulse - dt as f32 * 3.4).max(self.live_energy * 0.35);
        if let Some((_, age)) = &mut self.skin_toast {
            *age += dt as f32;
            if *age > 1.45 {
                self.skin_toast = None;
            }
        }

        // Modal 9-Skin Picker works over Lobby or Results (supports keyboard, gamepad, AND click!)
        if let Some(sel) = self.picker {
            if let Some((mx, my)) = controls.mouse_click {
                if let Some(hit) = ui::hit_test_skin_picker(w, h, mx, my) {
                    if let Some(idx) = hit {
                        self.apply_skin(Skin::ALL[idx], audio, w, h, false);
                    } else {
                        audio.play_sfx(Sfx::UiMove);
                    }
                    self.picker = None;
                    return true;
                }
            }
            if controls.hit(Button::Up) {
                self.picker = Some((sel + 6) % 9);
                audio.play_sfx(Sfx::UiMove);
            } else if controls.hit(Button::Down) {
                self.picker = Some((sel + 3) % 9);
                audio.play_sfx(Sfx::UiMove);
            } else if controls.hit(Button::Left) {
                self.picker = Some((sel + 8) % 9);
                audio.play_sfx(Sfx::UiMove);
            } else if controls.hit(Button::Right) || controls.hit(Button::X) {
                self.picker = Some((sel + 1) % 9);
                audio.play_sfx(Sfx::UiMove);
            } else if controls.hit(Button::A) {
                self.apply_skin(Skin::ALL[sel], audio, w, h, false);
                self.picker = None;
            } else if controls.hit(Button::B) || controls.hit(Button::Select) {
                self.picker = None;
                audio.play_sfx(Sfx::UiMove);
            }
            return true;
        }

        match self.screen {
            Screen::Lobby => self.update_lobby(controls, audio, dt, w, h),
            Screen::Play => self.update_play(controls, audio, dt, w, h),
            Screen::Results => self.update_results(controls, audio, dt, w, h),
        }
    }

    fn update_lobby(
        &mut self,
        controls: &Controls,
        audio: &mut Audio,
        dt: f64,
        w: f32,
        h: f32,
    ) -> bool {
        let track = self.current_track().clone();
        audio.preview(&track);
        let t = audio.step(dt);
        self.lobby_time += dt;
        let beat = ((t - track.offset_sec) * (track.bpm / 60.0)).max(0.0);
        let delta_beat = (beat - self.last_beat).rem_euclid(32.0);
        if delta_beat > 0.0 && delta_beat < 2.0 {
            if beat.floor() != self.last_beat.floor() {
                self.beat_pulse = 0.82;
            }
            self.player.advance(delta_beat * 0.5);
        }
        self.last_beat = beat;

        // Rotate showcase 8-beat dance combos every 8 beats with crisp beat-snapped transitions!
        let next_slot = ((beat / 8.0).floor() as usize) % LOBBY_SHOWCASE.len();
        if next_slot != self.lobby_move_idx {
            self.lobby_move_idx = next_slot;
            self.switch_clip(LOBBY_SHOWCASE[next_slot], 0.08);
        }

        if controls.down(Button::L1) {
            self.user_yaw_offset -= dt as f32 * 95.0;
        }
        if controls.down(Button::R1) {
            self.user_yaw_offset += dt as f32 * 95.0;
        }
        self.camera_yaw =
            -16.0 + (self.lobby_time as f32 * 0.45).sin() * 14.0 + self.user_yaw_offset;

        // Desktop direct click support on tracks, difficulties, Play CTA, and 9-Skin Carousel!
        if let Some((mx, my)) = controls.mouse_click {
            if let Some(act) =
                ui::hit_test_lobby(w, h, self.tracks.len(), self.selected_track, mx, my)
            {
                match act {
                    LobbyAction::SelectTrack(idx) => {
                        self.selected_track = idx;
                        audio.play_sfx(Sfx::UiMove);
                    }
                    LobbyAction::SelectDiff(idx) => {
                        self.selected_diff = idx;
                        audio.play_sfx(Sfx::UiMove);
                    }
                    LobbyAction::StartDance => {
                        audio.play_sfx(Sfx::UiOk);
                        self.start_play(audio);
                    }
                    LobbyAction::PrevSkin => {
                        self.apply_skin(self.skin.prev(), audio, w, h, false);
                    }
                    LobbyAction::NextSkin => {
                        self.apply_skin(self.skin.next(), audio, w, h, false);
                    }
                    LobbyAction::SelectSkin(idx) => {
                        self.apply_skin(Skin::ALL[idx], audio, w, h, false);
                    }
                    LobbyAction::OpenPicker => {
                        self.picker = Some(self.skin.index());
                        audio.play_sfx(Sfx::UiMove);
                    }
                    LobbyAction::ToggleAuto => {
                        self.auto_demo = !self.auto_demo;
                        audio.play_sfx(Sfx::UiOk);
                    }
                }
                return true;
            }
        }

        if controls.hit(Button::Up) {
            self.selected_track = (self.selected_track + self.tracks.len() - 1) % self.tracks.len();
            audio.play_sfx(Sfx::UiMove);
        } else if controls.hit(Button::Down) {
            self.selected_track = (self.selected_track + 1) % self.tracks.len();
            audio.play_sfx(Sfx::UiMove);
        } else if controls.hit(Button::Left) {
            self.selected_diff = self.selected_diff.saturating_sub(1);
            audio.play_sfx(Sfx::UiMove);
        } else if controls.hit(Button::Right) {
            self.selected_diff = (self.selected_diff + 1).min(DIFFICULTIES.len() - 1);
            audio.play_sfx(Sfx::UiMove);
        } else if controls.hit(Button::X) {
            self.apply_skin(self.skin.next(), audio, w, h, false);
        } else if controls.hit(Button::Select) {
            self.picker = Some(self.skin.index());
            audio.play_sfx(Sfx::UiMove);
        } else if controls.hit(Button::Y) {
            self.auto_demo = !self.auto_demo;
            audio.play_sfx(Sfx::UiOk);
        } else if controls.hit(Button::A) || controls.hit(Button::Start) {
            audio.play_sfx(Sfx::UiOk);
            self.start_play(audio);
        } else if controls.hit(Button::B) {
            return false;
        }
        true
    }

    fn update_play(
        &mut self,
        controls: &Controls,
        audio: &mut Audio,
        dt: f64,
        w: f32,
        h: f32,
    ) -> bool {
        if let Some(sel) = self.paused {
            if controls.hit(Button::Start) || controls.hit(Button::B) {
                self.paused = None;
                audio.set_paused(false);
                audio.play_sfx(Sfx::UiOk);
                return true;
            }
            if controls.hit(Button::Up) {
                self.paused = Some((sel + 3) % 4);
                audio.play_sfx(Sfx::UiMove);
            } else if controls.hit(Button::Down) {
                self.paused = Some((sel + 1) % 4);
                audio.play_sfx(Sfx::UiMove);
            } else if sel == 2 && controls.hit(Button::Left) {
                self.save.offset_ms = (self.save.offset_ms - 10).clamp(-80, 80);
                self.save.save();
                audio.play_sfx(Sfx::UiMove);
            } else if sel == 2 && controls.hit(Button::Right) {
                self.save.offset_ms = (self.save.offset_ms + 10).clamp(-80, 80);
                self.save.save();
                audio.play_sfx(Sfx::UiMove);
            } else if controls.hit(Button::A) {
                match sel {
                    0 => {
                        self.paused = None;
                        audio.set_paused(false);
                        audio.play_sfx(Sfx::UiOk);
                    }
                    1 => {
                        audio.play_sfx(Sfx::UiOk);
                        self.start_play(audio);
                    }
                    2 => {}
                    _ => {
                        self.paused = None;
                        self.session = None;
                        self.screen = Screen::Lobby;
                        audio.stop();
                        audio.play_sfx(Sfx::UiMove);
                    }
                }
            }
            return true;
        }

        if controls.hit(Button::Start) || controls.hit(Button::B) {
            self.paused = Some(0);
            audio.set_paused(true);
            audio.play_sfx(Sfx::UiMove);
            return true;
        }
        if controls.hit(Button::Select) {
            self.apply_skin(self.skin.next(), audio, w, h, true);
        }
        if controls.down(Button::L2) {
            self.user_yaw_offset -= dt as f32 * 95.0;
        }
        if controls.down(Button::R2) {
            self.user_yaw_offset += dt as f32 * 95.0;
        }

        let song_time = audio.step(dt) + (self.save.offset_ms as f64 / 1000.0);

        let mut pressed_cues = Vec::with_capacity(4);
        let diff_pool = self.session.as_ref().map(|s| s.diff.pool()).unwrap_or(&[]);
        for &cue in diff_pool {
            if controls.hit(cue.button()) {
                pressed_cues.push(cue);
            }
        }
        let strike = controls.hit(Button::A);

        let events = if let Some(session) = self.session.as_mut() {
            session.update(song_time, dt as f32, &pressed_cues, strike)
        } else {
            return true;
        };

        let (beat, fever, finish_active, finished) = {
            let s = self.session.as_ref().unwrap();
            let fin = s.current_phrase().is_some_and(|p| p.finish_move);
            (s.beat, s.fever, fin, s.finished)
        };

        // Advance Motion dancer synchronously with exact musical beat clock!
        let dbeat = (beat - self.last_beat).max(0.0);
        if beat.floor() > self.last_beat.floor() {
            self.beat_pulse = 0.72 + fever * 0.28;
        }
        // Kick right into an explosive street combo the instant Count-In finishes (Beat 4.0)!
        if beat >= 4.0 && self.active_clip == "dance/groove" {
            self.switch_clip("dance/streetlight_whip", 0.06);
        }
        self.last_beat = beat;
        // Every dance clip is authored at 0.5 s per beat (4.0 s = 8 beats)!
        self.player.advance(dbeat * 0.5);

        // Smooth musical camera sway — punchier sweep during Chorus & Finish Move!
        let sway_amp = 10.0 + fever * 13.0 + if finish_active { 11.0 } else { 0.0 };
        self.camera_yaw = -12.0 + (beat as f32 * 0.42).sin() * sway_amp + self.user_yaw_offset;

        // Handle gameplay feedback events (SFX + Razor-Sharp Choreography Switch + Particle Bursts!)
        let dancer_x = w * 0.5;
        let dancer_floor_y = h * 0.662;
        for ev in events {
            match ev {
                Event::ArrowHit(step) => {
                    audio.play_sfx(Sfx::Arrow(step as u8));
                    self.beat_pulse = (self.beat_pulse + 0.20).min(1.0);
                    // Snappy spark pop right beside the dancer on every single arrow hit!
                    let side = if step % 2 == 0 { -1.0 } else { 1.0 };
                    self.effects.burst(
                        dancer_x + side * w * 0.06,
                        dancer_floor_y - h * 0.19,
                        self.skin.accent(),
                        5,
                        155.0,
                        false,
                    );
                }
                Event::ArrowWrong => {
                    audio.play_sfx(Sfx::Wrong);
                }
                Event::Judged(v, clip_id) => {
                    // Ultra-crisp 0.06s beat-snapped choreography transition!
                    self.switch_clip(clip_id, 0.06);
                    match v.grade {
                        Grade::Perfect => {
                            if v.finish_bonus {
                                audio.play_sfx(Sfx::Finish);
                                self.effects.burst(
                                    dancer_x,
                                    dancer_floor_y - h * 0.22,
                                    rgb(0xffde66),
                                    34,
                                    290.0,
                                    true,
                                );
                                self.effects.shockwave(
                                    dancer_x,
                                    dancer_floor_y,
                                    h * 0.34,
                                    rgb(0xffde66),
                                );
                            } else {
                                audio.play_sfx(Sfx::Perfect(v.perfect_chain.min(20) as u8));
                                self.effects.burst(
                                    dancer_x,
                                    dancer_floor_y - h * 0.18,
                                    rgb(0xffde66),
                                    22,
                                    230.0,
                                    true,
                                );
                                self.effects.shockwave(
                                    dancer_x,
                                    dancer_floor_y,
                                    h * 0.26,
                                    self.skin.accent(),
                                );
                            }
                            self.beat_pulse = 1.0;
                        }
                        Grade::Great => {
                            audio.play_sfx(Sfx::Great);
                            self.effects.burst(
                                dancer_x,
                                dancer_floor_y - h * 0.16,
                                self.skin.accent(),
                                14,
                                180.0,
                                false,
                            );
                            self.effects.shockwave(
                                dancer_x,
                                dancer_floor_y,
                                h * 0.20,
                                self.skin.accent(),
                            );
                        }
                        Grade::Cool | Grade::Bad => {
                            audio.play_sfx(Sfx::Cool);
                            self.effects.shockwave(
                                dancer_x,
                                dancer_floor_y,
                                h * 0.16,
                                self.skin.secondary(),
                            );
                        }
                        Grade::Miss => {
                            audio.play_sfx(Sfx::Miss);
                        }
                    }
                }
            }
        }

        if finished {
            if let Some(session) = self.session.as_ref() {
                self.new_record = self.save.record_run(session);
            }
            self.switch_clip("dance/victory", 0.28);
            self.screen = Screen::Results;
            audio.play_sfx(Sfx::Finish);
        }
        true
    }

    fn update_results(
        &mut self,
        controls: &Controls,
        audio: &mut Audio,
        dt: f64,
        w: f32,
        h: f32,
    ) -> bool {
        self.player.advance(dt);
        self.lobby_time += dt;
        self.camera_yaw = -15.0 + (self.lobby_time as f32 * 0.55).sin() * 14.0;
        if controls.hit(Button::A) {
            audio.play_sfx(Sfx::UiOk);
            self.start_play(audio);
        } else if controls.hit(Button::X) {
            self.apply_skin(self.skin.next(), audio, w, h, false);
        } else if controls.hit(Button::Select) {
            self.picker = Some(self.skin.index());
            audio.play_sfx(Sfx::UiMove);
        } else if controls.hit(Button::B) {
            self.screen = Screen::Lobby;
            self.session = None;
            self.switch_clip("dance/streetlight_whip", 0.12);
            audio.stop();
            audio.play_sfx(Sfx::UiMove);
        }
        true
    }

    fn draw(
        &self,
        ui: &mut Painter,
        bg: &mut Landscape,
        meshes: &mut Models,
        ripple: &StageRipple,
        w: f32,
        h: f32,
        zh: bool,
        keyboard_mode: bool,
    ) {
        let (beat, fever, finish_active) = match (&self.screen, &self.session) {
            (Screen::Play, Some(s)) => (
                s.beat as f32,
                s.fever,
                s.current_phrase().is_some_and(|p| p.finish_move),
            ),
            (Screen::Results, _) => (self.lobby_time as f32 * 2.0, 0.55, false),
            _ => (self.last_beat as f32, 0.25, false),
        };

        // 1. Full-bleed atmospheric world painting matched to active Motion skin!
        let sway = (self.camera_yaw / 45.0).clamp(-1.0, 1.0);
        bg.paint(w, h, self.skin, sway);

        // 2. Reactive concert atmosphere (subtle horizon equalizer + Fever/Finish spotlights)
        draw_stage_atmosphere(w, h, self.skin, beat, self.beat_pulse, fever, finish_active);

        // 3. Dancer stage placement (Right showcase in Lobby/Results, commanding Center stage in Play!)
        let (x_frac, base_frac, scale_frac) = match self.screen {
            Screen::Lobby => (0.725, 0.655, 0.48),
            Screen::Results => (0.74, 0.675, 0.50),
            Screen::Play => (
                0.50,
                0.662,
                0.415 + self.beat_pulse * 0.012 + if finish_active { 0.015 } else { 0.0 },
            ),
        };
        let cx = w * x_frac;
        let floor_y = h * base_frac;

        // 4. Glowing stage ring & beat ripples beneath the dancer's feet
        let ring_col = if finish_active {
            rgb(0xffd65c)
        } else {
            self.skin.accent()
        };
        let ring_r = (h * (0.14 + 0.02 * self.beat_pulse)).min(w * 0.22);
        ripple.draw(cx, floor_y, ring_r, ring_col, 0.62 + 0.34 * self.beat_pulse);
        self.effects.draw_floor_rings(ripple);

        // 5. Render the hero Motion dancer (all 9 skins: 5 GPU-skinned 3D meshes + 4 illustrated stickmen!)
        let pose = self.player.sample();
        let lens = StageLens {
            x_frac,
            base_frac,
            scale_frac,
            angle: self.camera_yaw,
            phase: (self.player.time() / self.player.clip().duration().max(0.001)) as f32,
            pulse: self.beat_pulse,
        };
        if !meshes.draw(self.skin, pose, lens, w, h, ring_col) {
            draw_stylized_figure(pose, lens, self.skin, w, h, true);
        }

        // 6. Floating sparkle / star particles
        self.effects.draw_particles();

        // 7. Crisp arcade rayui overlays
        match self.screen {
            Screen::Lobby => ui::draw_lobby(
                ui,
                w,
                h,
                self.skin,
                &self.tracks,
                self.selected_track,
                self.selected_diff,
                self.auto_demo,
                &self.save,
                zh,
                keyboard_mode,
                beat,
                self.beat_pulse,
            ),
            Screen::Play => {
                if let Some(session) = self.session.as_ref() {
                    ui::draw_play_hud(
                        ui,
                        w,
                        h,
                        self.skin,
                        session,
                        self.skin_toast,
                        zh,
                        keyboard_mode,
                    );
                }
            }
            Screen::Results => {
                if let Some(session) = self.session.as_ref() {
                    ui::draw_results(
                        ui,
                        w,
                        h,
                        self.skin,
                        session,
                        self.new_record,
                        zh,
                        keyboard_mode,
                    );
                }
            }
        }

        if let Some(sel) = self.picker {
            ui::draw_skin_picker(ui, w, h, sel, zh, keyboard_mode);
        } else if let Some(sel) = self.paused {
            ui::draw_pause(ui, w, h, sel, self.save.offset_ms, self.skin, zh);
        }
    }
}

/// Draw a clean full-bleed Store icon / cover directly from our Motion engine!
fn draw_store_art(
    app: &App<'_>,
    ui: &mut Painter,
    bg: &mut Landscape,
    meshes: &mut Models,
    ripple: &StageRipple,
    w: f32,
    h: f32,
    is_icon: bool,
) {
    bg.paint(w, h, app.skin, 0.0);
    if !is_icon {
        draw_stage_atmosphere(w, h, app.skin, 6.2, 0.85, 0.65, false);
    }
    let x_frac = if is_icon { 0.50 } else { 0.65 };
    let base_frac = if is_icon { 0.80 } else { 0.78 };
    let scale_frac = if is_icon { 0.66 } else { 0.63 };
    ripple.draw(w * x_frac, h * base_frac, w * 0.24, app.skin.accent(), 0.90);
    let pose = app.player.sample();
    let lens = StageLens {
        x_frac,
        base_frac,
        scale_frac,
        angle: app.camera_yaw,
        phase: 0.35,
        pulse: 0.8,
    };
    if !meshes.draw(app.skin, pose, lens, w, h, app.skin.accent()) {
        draw_stylized_figure(pose, lens, app.skin, w, h, true);
    }
    if !is_icon {
        let k = ui::scale_for(w, h);
        // Place bold cover typography in the pristine bright warm xuan-paper sky on the upper-left!
        let lx = 58. * k;
        ui.text_mid(
            "舞动节拍",
            lx,
            h * 0.20,
            60. * k,
            rayui::platform::fonts::Weight::Display,
            rgb(0x16181a),
        );
        ui.text_mid(
            "DANCE MOTION",
            lx + 3. * k,
            h * 0.305,
            24. * k,
            rayui::platform::fonts::Weight::Bold,
            app.skin.accent(),
        );
        let subtitle = "Motion 9 套形象 · 劲舞团五档节拍挑战";
        let sw = ui.measure(subtitle, 18. * k, rayui::platform::fonts::Weight::Bold) + 28. * k;
        let py = h * 0.36;
        unsafe {
            rl::DrawRectangleRounded(
                skin::rect(lx, py, sw, 36. * k),
                0.5,
                8,
                skin::rgba(0x13201e, 228),
            );
            rl::DrawRectangleRoundedLinesEx(
                skin::rect(lx, py, sw, 36. * k),
                0.5,
                8,
                1.6 * k,
                faded(app.skin.accent(), 200),
            );
        }
        ui.text_center(
            subtitle,
            lx + sw * 0.5,
            py + 18. * k,
            17.5 * k,
            rayui::platform::fonts::Weight::Bold,
            PAPER,
        );
    }
}

fn configure_screenshot(
    app: &mut App<'_>,
    scene: &str,
    skin_arg: Option<&str>,
) -> Result<Option<bool>, Box<dyn Error>> {
    if let Some(s) = skin_arg {
        app.skin = serde_json::from_value(serde_json::Value::String(s.to_string()))?;
    }
    match scene {
        "icon" => {
            app.skin = Skin::Ink;
            app.switch_clip("dance/streetlight_whip", 0.0);
            app.player.seek(0.50);
            app.camera_yaw = -24.0;
            return Ok(Some(true));
        }
        "cover" => {
            app.skin = Skin::Ink;
            app.switch_clip("dance/streetlight_whip", 0.0);
            app.player.seek(0.50);
            app.camera_yaw = -28.0;
            return Ok(Some(false));
        }
        "lobby" => {
            app.screen = Screen::Lobby;
            app.selected_track = 0;
            app.selected_diff = 0;
            app.switch_clip("dance/streetlight_whip", 0.0);
            app.player.seek(0.50);
            app.camera_yaw = -24.0;
        }
        "play_ink" | "play_neon" | "play_g1" | "play_mech" => {
            let (track_id, diff_idx, default_skin, clip, seek_t, phrase_t) = match scene {
                "play_ink" => (
                    TrackId::InkWind,
                    1,
                    Skin::Ink,
                    "dance/streetlight_whip",
                    0.50,
                    5.65,
                ),
                "play_neon" => (
                    TrackId::NeonPulse,
                    3,
                    Skin::Neon,
                    "dance/mengren_kick",
                    1.00,
                    6.10,
                ),
                "play_g1" => (
                    TrackId::HyperStage,
                    4,
                    Skin::G1,
                    "dance/finish_flare",
                    0.26,
                    6.65,
                ),
                _ => (
                    TrackId::Streetlight,
                    2,
                    Skin::Mech,
                    "dance/scissor_bounce",
                    3.50,
                    5.40,
                ),
            };
            if skin_arg.is_none() {
                app.skin = default_skin;
            }
            let mut session = Session::new(
                TrackMeta::from_builtin(track_id),
                DIFFICULTIES[diff_idx],
                true,
            );
            // Simulate to mid-song Finish Move (phrase 7) or chorus phrase 4!
            let target_phrase = if scene == "play_g1" {
                session.phrases.len() / 2
            } else {
                4.min(session.phrases.len().saturating_sub(1))
            };
            let target_beat = session.phrases[target_phrase].start_beat + phrase_t;
            let spb = session.spb();
            let mut t = 0.0;
            while t < target_beat * spb {
                t += 1.0 / 60.0;
                session.update(t, 1.0 / 60.0, &[], false);
            }
            if let Some(p) = session.current_phrase() {
                session.entered = (p.arrows.len() * 2 / 3).max(2).min(p.arrows.len());
            }
            session.bar_resolved = false;
            session.verdict = Some(chart::Verdict {
                grade: Grade::Perfect,
                perfect_chain: 4,
                points_gained: 2140,
                finish_bonus: scene == "play_g1",
                age: 0.20,
            });
            session.combo = 12;
            session.fever = 0.9;
            app.session = Some(session);
            app.screen = Screen::Play;
            app.switch_clip(clip, 0.0);
            app.player.seek(seek_t);
            app.beat_pulse = 0.85;
            app.camera_yaw = -20.0;
        }
        "picker" => {
            app.screen = Screen::Lobby;
            app.skin = Skin::Neon;
            app.picker = Some(Skin::G1.index());
            app.switch_clip("dance/disco_fever", 0.0);
            app.player.seek(0.50);
        }
        "results" => {
            let mut session = Session::new(
                TrackMeta::from_builtin(TrackId::Streetlight),
                DIFFICULTIES[3],
                true,
            );
            let mut t = 0.0;
            while !session.finished && t < session.track.duration_sec() + 1.0 {
                t += 1.0 / 60.0;
                session.update(t, 1.0 / 60.0, &[], false);
            }
            app.session = Some(session);
            app.new_record = true;
            app.screen = Screen::Results;
            if skin_arg.is_none() {
                app.skin = Skin::Ink;
            }
            app.switch_clip("dance/victory", 0.0);
            app.player.seek(0.35);
            app.camera_yaw = -18.0;
        }
        other => return Err(format!("unknown screenshot scene: {other}").into()),
    }
    Ok(None)
}

fn font_seed_text() -> &'static str {
    "舞动节拍选择曲目难度轻松热身青春律动劲舞风暴反转挑战巅峰舞台递进\
     路灯下的节拍墨韵电音霓虹劲舞夜音浪狂飙放克迪斯科国风电子经典俱乐部高能墨尔本\
     本地自定义音轨水墨霓虹极简骨架机甲男女骨换肤形象墙演示模式开关开始热舞旋转视角退出暂停继续\
     重新开始音频偏移返回选曲舞步律动待机甩腿连招猛人暴风踢鬼步滑指天查尔斯顿扭跳机械震感卡点\
     剪刀脚重拍跺定格爵士拍穿梭太空回旋电流波浪炸溜冰侧派对跟尖旋扫偶像元气交叉臂魔鬼伐踩\
     终极炫舞凌空一字飓飓风谢幕庆功俏皮救场结算节奏失误准度总分最高连击最长准确率新纪录\
     再跳一局观赏按空格红框反键请相反方向准备第拍敲全开必杀档按键升级方向确认鼠标点击切换展开跟着进圈容错高畅快技\
     ◀▶★☆·×—/():+-!%°?[]0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"
}

fn main() -> Result<(), Box<dyn Error>> {
    let lib = load_library()?;

    let mut args = env::args().skip(1).peekable();
    let mut size = if cfg!(feature = "gizlet-os") {
        (0, 0)
    } else {
        (1024, 768)
    };
    let mut screenshot_out: Option<CString> = None;
    let mut screenshot_scene: Option<(String, Option<String>)> = None;
    let mut store_art_mode: Option<bool> = None;
    let mut cli_music: Option<(PathBuf, Option<f64>, Option<String>)> = None;
    let mut flags = if cfg!(feature = "gizlet-os") {
        0
    } else {
        rl::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32
            | rl::ConfigFlags::FLAG_WINDOW_HIGHDPI as u32
            | rl::ConfigFlags::FLAG_MSAA_4X_HINT as u32
    };

    while let Some(flag) = args.next() {
        match flag.as_str() {
            "--screenshot" => {
                screenshot_out = Some(CString::new(args.next().ok_or("missing screenshot path")?)?);
                let scene = args.next().unwrap_or_else(|| "lobby".to_string());
                let skin_arg = args.next();
                let dim_arg = args.next();
                screenshot_scene = Some((scene, skin_arg));
                if let Some(dim) = dim_arg {
                    let (w, h) = dim.split_once('x').ok_or("expected WxH")?;
                    size = (
                        w.parse::<i32>()?.clamp(256, 3840),
                        h.parse::<i32>()?.clamp(256, 2160),
                    );
                }
                flags = rl::ConfigFlags::FLAG_WINDOW_HIDDEN as u32
                    | rl::ConfigFlags::FLAG_MSAA_4X_HINT as u32;
                break;
            }
            "--music" => {
                let path = PathBuf::from(args.next().ok_or("missing path after --music")?);
                let mut bpm = None;
                let mut title = None;
                while let Some(next_flag) = args.peek().map(String::as_str) {
                    if next_flag == "--bpm" {
                        args.next();
                        bpm = Some(
                            args.next()
                                .ok_or("missing value after --bpm")?
                                .parse::<f64>()?,
                        );
                    } else if next_flag == "--title" {
                        args.next();
                        title = Some(args.next().ok_or("missing value after --title")?);
                    } else {
                        break;
                    }
                }
                cli_music = Some((path, bpm, title));
            }
            _ => {
                return Err(
                    "Usage: dance-motion-gizlet [--music FILE [--bpm N] [--title NAME]] [--screenshot OUT SCENE [skin] [WxH]]".into(),
                );
            }
        }
    }

    let tracks = if screenshot_out.is_some() {
        TrackId::ALL
            .into_iter()
            .map(TrackMeta::from_builtin)
            .collect()
    } else {
        load_track_catalog(cli_music)
    };
    let mut app = App::new(&lib, tracks);
    if let Some((scene, skin_arg)) = screenshot_scene {
        store_art_mode = configure_screenshot(&mut app, &scene, skin_arg.as_deref())?;
        if size == (1024, 768) {
            if store_art_mode == Some(true) {
                size = (512, 512);
            } else if store_art_mode == Some(false) {
                size = (1280, 720);
            }
        }
    }

    let zh = !env::var("GIZLET_LANG")
        .unwrap_or_default()
        .starts_with("en");
    let offscreen = screenshot_out.is_some();
    let window = if offscreen { (640, 480) } else { size };

    unsafe {
        rl::SetTraceLogLevel(4);
        rl::SetConfigFlags(flags);
        rl::InitWindow(window.0, window.1, c"Dance Motion · 舞动节拍".as_ptr());
        if !rl::IsWindowReady() || rl::rlGetShaderIdDefault() == 0 {
            return Err("raylib window unavailable".into());
        }
        rl::SetExitKey(0);
        if !cfg!(feature = "gizlet-os") && !offscreen {
            rl::SetWindowMinSize(640, 480);
        }
        rl::SetTargetFPS(if offscreen { 0 } else { 60 });
    }

    let target = offscreen.then(|| unsafe { rl::LoadRenderTexture(size.0, size.1) });
    let run_result = run_loop(
        &mut app,
        screenshot_out.as_ref(),
        target,
        store_art_mode,
        zh,
    );

    if let Some(t) = target {
        unsafe { rl::UnloadRenderTexture(t) }
    }
    unsafe { rl::CloseWindow() }
    run_result
}

fn run_loop(
    app: &mut App<'_>,
    screenshot: Option<&CString>,
    target: Option<rl::RenderTexture2D>,
    store_art_mode: Option<bool>,
    zh: bool,
) -> Result<(), Box<dyn Error>> {
    if target.is_some_and(|t| t.id == 0 || t.texture.id == 0) {
        return Err("could not allocate render texture".into());
    }
    let mut ui = Painter::new(Fonts::new([font_seed_text()]), Theme::default());
    let mut controls = Controls::new();
    let mut audio = Audio::new(screenshot.is_some());
    let mut bg = Landscape::new();
    let mut meshes = Models::default();
    let ripple = StageRipple::new();

    let mut frames = 0usize;
    loop {
        unsafe {
            if screenshot.is_none() && rl::WindowShouldClose() {
                break;
            }
            let (w, h) = match target {
                Some(t) => (t.texture.width as f32, t.texture.height as f32),
                None => (rl::GetScreenWidth() as f32, rl::GetScreenHeight() as f32),
            };
            if screenshot.is_none() {
                let dt = (rl::GetFrameTime() as f64).clamp(0.0, 0.08);
                controls.poll(rl::GetTime(), dt);
                if !app.update(&controls, &mut audio, dt, w, h) {
                    break;
                }
            } else if frames == 0 && app.screen == Screen::Play && store_art_mode.is_none() {
                // Spawn resolution-aware star burst & expand it mid-flight so particles radiate gracefully!
                app.effects
                    .burst(w * 0.5, h * 0.46, rgb(0xffde66), 22, h * 0.36, true);
                app.effects
                    .shockwave(w * 0.5, h * 0.662, h * 0.25, app.skin.accent());
                for _ in 0..14 {
                    app.effects.tick(1.0 / 60.0);
                }
            }
            ui.scale = 1.0;
            ui.dpi = if target.is_some() {
                1.0
            } else {
                rl::GetWindowScaleDPI().x.max(1.0)
            };
            ui.begin_frame();
            rl::BeginDrawing();
            if let Some(t) = target {
                rl::BeginTextureMode(t);
            }
            rl::ClearBackground(PAPER);
            if let Some(is_icon) = store_art_mode {
                draw_store_art(app, &mut ui, &mut bg, &mut meshes, &ripple, w, h, is_icon);
            } else {
                app.draw(
                    &mut ui,
                    &mut bg,
                    &mut meshes,
                    &ripple,
                    w,
                    h,
                    zh,
                    controls.keyboard_mode,
                );
            }
            if target.is_some() {
                rl::EndTextureMode();
            }
            rl::EndDrawing();

            frames += 1;
            if let Some(out) = screenshot.filter(|_| frames >= 3) {
                let image = if let Some(t) = target {
                    let mut pixels = rl::LoadImageFromTexture(t.texture);
                    if pixels.data.is_null() {
                        return Err("could not read screenshot texture".into());
                    }
                    rl::ImageFlipVertical(&mut pixels);
                    pixels
                } else {
                    rl::LoadImageFromScreen()
                };
                let ok = rl::ExportImage(image, out.as_ptr());
                rl::UnloadImage(image);
                if !ok {
                    return Err("could not write screenshot image".into());
                }
                break;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dance_pack_validates_with_motion_and_all_five_3d_meshes() {
        let lib = load_library().unwrap();
        let pack = lib.pack("dance").unwrap();
        assert_eq!(pack.clips().len(), 23);
        for skin in [Skin::Mech, Skin::G1, Skin::Tesla, Skin::Male, Skin::Female] {
            let asset = models::Asset::load(skin).unwrap();
            assert!(asset.count > 0 && asset.faces > 0);
            for clip in pack.clips() {
                for step in 0..=8 {
                    let pose = clip.sample(clip.duration() * step as f64 / 8.0);
                    assert!(pose.iter().flatten().all(|v| v.is_finite()));
                    let rows = models::palette(pose, skin, asset.follows);
                    assert!(rows[0].iter().flatten().all(|v| v.is_finite()));
                }
            }
        }
    }

    #[test]
    fn five_difficulty_levels_progress_in_keys_length_and_reverse_arrows() {
        assert_eq!(DIFFICULTIES.len(), 5);
        assert_eq!(DIFFICULTIES[0].keys, 4);
        assert_eq!(DIFFICULTIES[2].keys, 6);
        assert_eq!(DIFFICULTIES[4].keys, 8);
        assert!(!DIFFICULTIES[2].has_reverse);
        assert!(DIFFICULTIES[3].has_reverse && DIFFICULTIES[4].has_reverse);

        for track_id in TrackId::ALL {
            let track = TrackMeta::from_builtin(track_id);
            let mut prev_avg = 0.0f32;
            for diff in DIFFICULTIES {
                let chart = chart::build_chart(&track, diff);
                assert!(chart.len() >= 12);
                assert!(chart.iter().any(|p| p.finish_move));
                let avg =
                    chart.iter().map(|p| p.arrows.len()).sum::<usize>() as f32 / chart.len() as f32;
                assert!(avg >= prev_avg);
                prev_avg = avg;
                if diff.has_reverse {
                    assert!(chart.iter().any(|p| p.arrows.iter().any(|a| a.reverse)));
                } else {
                    assert!(chart.iter().all(|p| p.arrows.iter().all(|a| !a.reverse)));
                }
            }
        }
    }

    #[test]
    fn auto_dance_clears_every_song_and_difficulty_with_s_rank() {
        for track_id in TrackId::ALL {
            let track = TrackMeta::from_builtin(track_id);
            for diff in DIFFICULTIES {
                let mut session = Session::new(track.clone(), diff, true);
                let mut t = 0.0;
                while !session.finished && t < track.duration_sec() + 2.0 {
                    t += 1.0 / 60.0;
                    session.update(t, 1.0 / 60.0, &[], false);
                }
                assert!(session.finished);
                assert_eq!(session.counts[4], 0, "no misses on auto");
                assert_eq!(session.counts[0] as usize, session.phrases.len());
                assert_eq!(session.rank(), "S");
            }
        }
    }

    #[test]
    fn reverse_arrow_requires_opposite_key_and_wrong_key_policies_match_tier() {
        // Lv.1 keeps progress on wrong key so newcomers stay in the groove!
        let mut easy = Session::new(
            TrackMeta::from_builtin(TrackId::Streetlight),
            DIFFICULTIES[0],
            false,
        );
        let espb = easy.spb();
        easy.update(4.2 * espb, 0.016, &[], false);
        let ep = easy.current_phrase().unwrap().clone();
        easy.update(4.5 * espb, 0.016, &[ep.arrows[0].expected()], false);
        assert_eq!(easy.entered, 1);
        let ewrong = ep.arrows[1].expected().opposite();
        easy.update(4.7 * espb, 0.016, &[ewrong], false);
        assert_eq!(easy.entered, 1, "Lv.1 must keep entered progress on slip");

        // Lv.4 has Red Reverse arrows & resets bar on wrong key!
        let mut session = Session::new(
            TrackMeta::from_builtin(TrackId::NeonPulse),
            DIFFICULTIES[3],
            false,
        );
        let spb = session.spb();
        session.update(4.2 * spb, 0.016, &[], false);
        let phrase = session.current_phrase().unwrap().clone();
        let wrong = phrase.arrows[0].expected().opposite();
        let evs = session.update(4.3 * spb, 0.016, &[wrong], false);
        assert!(evs.iter().any(|e| matches!(e, Event::ArrowWrong)));
        assert_eq!(session.entered, 0);
        for (i, arrow) in phrase.arrows.iter().enumerate() {
            let evs = session.update(
                (4.6 + i as f64 * 0.45) * spb,
                0.016,
                &[arrow.expected()],
                false,
            );
            assert!(evs
                .iter()
                .any(|e| matches!(e, Event::ArrowHit(idx) if *idx == i)));
        }
        assert!(session.arrows_complete());
        // Strike exactly on Beat 8 (start_beat 4.0 + 7.0 = beat 11.0) -> PERFECT!
        let evs = session.update(11.0 * spb, 0.016, &[], true);
        assert!(evs
            .iter()
            .any(|e| matches!(e, Event::Judged(v, _) if v.grade == Grade::Perfect)));
    }

    #[test]
    fn embedded_studio_mp3_tracks_decode_to_audible_stereo_48khz() {
        for track in TrackId::ALL {
            let pcm = audio::decode_track_pcm(track);
            assert!(
                pcm.len() > audio::RATE * 40,
                "track {:?} decoded too short: {}",
                track,
                pcm.len()
            );
            let energy: f64 = pcm
                .iter()
                .step_by(8)
                .map(|&[l, r]| {
                    assert!(l.is_finite() && r.is_finite());
                    (l * l + r * r) as f64
                })
                .sum();
            assert!(energy > (pcm.len() as f64 / 8.0) * 1e-3);
        }
    }
}
