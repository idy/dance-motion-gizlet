//! Authentic 劲舞团 (Audition-style) 8-beat phrase rhythm-dance chart generator,
//! five progressive difficulty tiers (relaxed 4-key -> 6-key -> Red Reverse -> 8-key),
//! forgiving timing judge, dance choreography selector, and save persistence.
use crate::audio::TrackMeta;
use crate::skin::Skin;
use gizlet_device_input::Button;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, env, fs, path::PathBuf};

/// Beats per playable Audition phrase: 2 full bars (8 beats = ~3.7-4.2 seconds!).
/// Beats 1..7 (`0.0..7.0`) give comfortable, fun time to enter arrows;
/// Beat 8 (`7.0`, right on the big bar-2 snare/clap!) is the golden Strike!
pub const PHRASE_BEATS: f64 = 8.0;
pub const STRIKE_OFFSET: f64 = 7.0;

/// An arrow / dance-cue input in an Audition phrase.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Left,
    Down,
    Up,
    Right,
    L1,
    R1,
    X,
    Y,
}

impl Cue {
    pub fn button(self) -> Button {
        match self {
            Self::Left => Button::Left,
            Self::Down => Button::Down,
            Self::Up => Button::Up,
            Self::Right => Button::Right,
            Self::L1 => Button::L1,
            Self::R1 => Button::R1,
            Self::X => Button::X,
            Self::Y => Button::Y,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::L1 => Self::R1,
            Self::R1 => Self::L1,
            Self::X => Self::Y,
            Self::Y => Self::X,
        }
    }

    /// Display label on keycaps — shows actual keyboard keys (Q/E/I/U) on desktop
    /// and controller labels (L1/R1/X/Y) on handheld / gamepad!
    pub fn display_label(self, keyboard_mode: bool) -> &'static str {
        if keyboard_mode {
            match self {
                Self::Left => "←",
                Self::Down => "↓",
                Self::Up => "↑",
                Self::Right => "→",
                Self::L1 => "Q",
                Self::R1 => "E",
                Self::X => "I",
                Self::Y => "U",
            }
        } else {
            match self {
                Self::Left => "L",
                Self::Down => "D",
                Self::Up => "U",
                Self::Right => "R",
                Self::L1 => "L1",
                Self::R1 => "R1",
                Self::X => "X",
                Self::Y => "Y",
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepArrow {
    /// What the player sees on the badge.
    pub shown: Cue,
    /// When true (classic Audition Red Reverse Arrow), the player must press `shown.opposite()`.
    pub reverse: bool,
}

impl StepArrow {
    pub fn expected(self) -> Cue {
        if self.reverse {
            self.shown.opposite()
        } else {
            self.shown
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrongPolicy {
    /// Friendly (Lv.1-2): shake & warn without erasing already-entered arrows!
    KeepProgress,
    /// Step back one arrow (Lv.3): rhythmic recovery without panic.
    StepBackOne,
    /// Classic Audition thrill (Lv.4-5): wrong key resets current bar.
    ResetPhrase,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difficulty {
    pub index: usize,
    pub zh: &'static str,
    pub en: &'static str,
    pub tag_zh: &'static str,
    pub tag_en: &'static str,
    pub keys: usize,
    pub has_reverse: bool,
    pub min_len: usize,
    pub max_len: usize,
    pub max_reverse: usize,
    pub window_bonus: f64,
    pub wrong_policy: WrongPolicy,
    pub stars: u8,
}

pub const DIFFICULTIES: [Difficulty; 5] = [
    Difficulty {
        index: 0,
        zh: "轻松热身",
        en: "Chill",
        tag_zh: "4键 · 2-4步 · 容错高",
        tag_en: "4K · 2-4 steps",
        keys: 4,
        has_reverse: false,
        min_len: 2,
        max_len: 4,
        max_reverse: 0,
        window_bonus: 0.030,
        wrong_policy: WrongPolicy::KeepProgress,
        stars: 1,
    },
    Difficulty {
        index: 1,
        zh: "青春律动",
        en: "Groove",
        tag_zh: "4键 · 3-5步 · 畅快连P",
        tag_en: "4K · 3-5 steps",
        keys: 4,
        has_reverse: false,
        min_len: 3,
        max_len: 5,
        max_reverse: 0,
        window_bonus: 0.018,
        wrong_policy: WrongPolicy::KeepProgress,
        stars: 2,
    },
    Difficulty {
        index: 2,
        zh: "劲舞风暴",
        en: "Storm",
        tag_zh: "6键 · 4-6步",
        tag_en: "6K · 4-6 steps",
        keys: 6,
        has_reverse: false,
        min_len: 4,
        max_len: 6,
        max_reverse: 0,
        window_bonus: 0.006,
        wrong_policy: WrongPolicy::StepBackOne,
        stars: 3,
    },
    Difficulty {
        index: 3,
        zh: "反转挑战",
        en: "Reverse",
        tag_zh: "6键 + 红反键",
        tag_en: "6K + Reverse",
        keys: 6,
        has_reverse: true,
        min_len: 5,
        max_len: 7,
        max_reverse: 1,
        window_bonus: 0.0,
        wrong_policy: WrongPolicy::ResetPhrase,
        stars: 4,
    },
    Difficulty {
        index: 4,
        zh: "巅峰舞台",
        en: "Master",
        tag_zh: "8键 + 双反键",
        tag_en: "8K + Double Rev",
        keys: 8,
        has_reverse: true,
        min_len: 6,
        max_len: 9,
        max_reverse: 2,
        window_bonus: -0.008,
        wrong_policy: WrongPolicy::ResetPhrase,
        stars: 5,
    },
];

impl Difficulty {
    pub fn pool(self) -> &'static [Cue] {
        const FOUR: [Cue; 4] = [Cue::Left, Cue::Down, Cue::Up, Cue::Right];
        const SIX: [Cue; 6] = [Cue::Left, Cue::Down, Cue::Up, Cue::Right, Cue::L1, Cue::R1];
        const EIGHT: [Cue; 8] = [
            Cue::Left,
            Cue::Down,
            Cue::Up,
            Cue::Right,
            Cue::L1,
            Cue::R1,
            Cue::X,
            Cue::Y,
        ];
        match self.keys {
            4 => &FOUR,
            6 => &SIX,
            _ => &EIGHT,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Phrase {
    /// Start beat in the song (bar 0 = beats 0..4 count-in; phrases start at 4, 12, 20, ...).
    pub start_beat: f64,
    pub arrows: Vec<StepArrow>,
    pub finish_move: bool,
    pub clip_id: &'static str,
    pub move_zh: &'static str,
    pub move_en: &'static str,
}

fn next_rand(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1664525).wrapping_add(1013904223);
    *state
}

const VERSE_MOVES: [(&str, &str, &str); 9] = [
    ("dance/streetlight_whip", "路灯甩腿连招", "Streetlight Whip"),
    ("dance/disco_fever", "复古迪斯科指天", "Disco Fever"),
    ("dance/scissor_bounce", "剪刀脚青春跳", "Scissor Bounce"),
    ("dance/heel_toe_funk", "脚跟脚尖放克", "Heel-Toe Funk"),
    ("dance/idol_energy", "青春偶像元气舞", "Idol Energy"),
    ("dance/skater_party", "溜冰侧滑派对", "Skater Party"),
    ("dance/vogue_flash", "定格爵士连拍", "Vogue Flash"),
    ("dance/cwalk_groove", "魔鬼步伐踩点", "C-Walk Groove"),
    ("dance/wave_drop", "电流波浪炸点", "Wave Drop"),
];

const CHORUS_MOVES: [(&str, &str, &str); 9] = [
    ("dance/mengren_kick", "猛人舞暴风踢", "Fierce Kick Combo"),
    ("dance/running_man_pro", "鬼步滑步连招", "Running Man Pro"),
    ("dance/charleston_hop", "查尔斯顿扭腿跳", "Charleston Hop"),
    ("dance/popping_lock", "机械震感卡点", "Popping & Lock"),
    ("dance/hiphop_stomp", "街舞重拍跺步", "Hip-Hop Stomp"),
    ("dance/shuffle_glide", "电音曳步穿梭", "Shuffle Glide"),
    ("dance/cross_whip", "交叉滑步甩臂", "Cross Whip"),
    ("dance/moonwalk_turn", "太空滑步回旋", "Moonwalk 360"),
    ("dance/windmill_sweep", "旋风扫腿连击", "Windmill Sweep"),
];

pub fn build_chart(track: &TrackMeta, diff: Difficulty) -> Vec<Phrase> {
    let total_beats = track.bars as f64 * 4.0;
    // Bar 0 (4 beats) = Count-in; Last bar (4 beats) = Victory outro; each phrase = 8 beats (2 bars)!
    let playable_beats = (total_beats - 8.0).max(PHRASE_BEATS);
    let count = (playable_beats / PHRASE_BEATS).floor() as usize;

    let mut seed = 0xDACE_0001u32
        ^ (track.seed_index as u32 + 1).wrapping_mul(0x9E37_79B9)
        ^ (diff.index as u32 + 1).wrapping_mul(0x85EB_CA6B);
    let pool = diff.pool();
    let mut phrases = Vec::with_capacity(count);

    for k in 0..count {
        let start_beat = 4.0 + k as f64 * PHRASE_BEATS;
        let progress = k as f32 / count.saturating_sub(1).max(1) as f32;
        let finish_move = k == count / 2 || k + 1 == count;
        let chorus = k >= 2 && (k % 4 == 2 || k % 4 == 3 || finish_move);

        // Smooth progressive staircase: starts super approachable and builds toward Finish Move!
        let mut len =
            diff.min_len + ((diff.max_len - diff.min_len) as f32 * progress).round() as usize;
        if finish_move {
            len = diff.max_len;
        }
        len = len.clamp(diff.min_len, diff.max_len);

        let mut arrows = Vec::with_capacity(len);
        let mut rev_budget = if diff.has_reverse {
            if finish_move {
                diff.max_reverse
            } else if chorus {
                diff.max_reverse.min(1)
            } else {
                usize::from(k % 2 == 1)
            }
        } else {
            0
        };

        let mut prev_cue: Option<Cue> = None;
        for step in 0..len {
            // Bias slightly toward intuitive directional flows (fewer awkward triple repeats)
            let mut chosen = pool[(next_rand(&mut seed) as usize) % pool.len()];
            if prev_cue == Some(chosen) && (next_rand(&mut seed) % 3) != 0 {
                chosen = pool[(next_rand(&mut seed) as usize) % pool.len()];
            }
            // Guarantee higher-tier extra keys actually appear nicely on Lv.3-5
            if diff.keys >= 6 && step == len - 1 && (k + step) % 2 == 0 {
                let extra = &pool[4..];
                chosen = extra[(next_rand(&mut seed) as usize) % extra.len()];
            }
            let reverse =
                rev_budget > 0 && step > 0 && (step == len - 1 || (next_rand(&mut seed) % 4) == 0);
            if reverse {
                rev_budget -= 1;
            }
            prev_cue = Some(chosen);
            arrows.push(StepArrow {
                shown: chosen,
                reverse,
            });
        }

        let (clip_id, move_zh, move_en) = if finish_move {
            if k + 1 == count {
                (
                    "dance/finish_storm",
                    "终极炫舞 · 飓风连转",
                    "FINISH · Storm 360",
                )
            } else {
                (
                    "dance/finish_flare",
                    "终极炫舞 · 凌空一字",
                    "FINISH · Sky Flare",
                )
            }
        } else if chorus {
            CHORUS_MOVES[(k + track.seed_index) % CHORUS_MOVES.len()]
        } else {
            VERSE_MOVES[(k + track.seed_index) % VERSE_MOVES.len()]
        };

        phrases.push(Phrase {
            start_beat,
            arrows,
            finish_move,
            clip_id,
            move_zh,
            move_en,
        });
    }
    phrases
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Perfect,
    Great,
    Cool,
    Bad,
    Miss,
}

impl Grade {
    pub fn label(self) -> &'static str {
        match self {
            Self::Perfect => "PERFECT",
            Self::Great => "GREAT",
            Self::Cool => "COOL",
            Self::Bad => "BAD",
            Self::Miss => "MISS",
        }
    }

    pub fn base_points(self) -> u32 {
        match self {
            Self::Perfect => 1200,
            Self::Great => 800,
            Self::Cool => 480,
            Self::Bad => 220,
            Self::Miss => 0,
        }
    }

    pub fn weight(self) -> f32 {
        match self {
            Self::Perfect => 1.0,
            Self::Great => 0.85,
            Self::Cool => 0.60,
            Self::Bad => 0.30,
            Self::Miss => 0.0,
        }
    }
}

/// Generous, crisp timing windows around Beat 8 (in seconds).
pub fn judge_delta(delta_sec: f64, diff: Difficulty) -> Grade {
    let a = delta_sec.abs();
    let b = diff.window_bonus;
    if a <= (0.088 + b).max(0.068) {
        Grade::Perfect
    } else if a <= (0.168 + b * 1.1).max(0.130) {
        Grade::Great
    } else if a <= (0.255 + b * 1.2).max(0.200) {
        Grade::Cool
    } else if a <= (0.340 + b * 1.2).max(0.270) {
        Grade::Bad
    } else {
        Grade::Miss
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Verdict {
    pub grade: Grade,
    pub perfect_chain: u32,
    pub points_gained: u32,
    pub finish_bonus: bool,
    pub age: f32,
}

#[derive(Clone, Debug)]
pub enum Event {
    ArrowHit(usize),
    ArrowWrong,
    Judged(Verdict, &'static str),
}

pub struct Session {
    pub track: TrackMeta,
    pub diff: Difficulty,
    pub phrases: Vec<Phrase>,
    pub auto: bool,
    pub song_time: f64,
    pub beat: f64,
    pub current_idx: usize,
    pub entered: usize,
    pub bar_resolved: bool,
    pub shake_timer: f32,
    pub flash_timer: f32,
    pub orb_hit_flash: f32,
    pub last_arrow_pop: (usize, f32),
    pub score: u32,
    pub display_score: f32,
    pub combo: u32,
    pub max_combo: u32,
    pub perfect_chain: u32,
    pub max_perfect_chain: u32,
    pub counts: [u32; 5], // Perfect, Great, Cool, Bad, Miss
    pub verdict: Option<Verdict>,
    pub active_move_zh: &'static str,
    pub active_move_en: &'static str,
    pub fever: f32,
    pub finished: bool,
    auto_next_step_beat: f64,
}

impl Session {
    pub fn new(track: TrackMeta, diff: Difficulty, auto: bool) -> Self {
        let phrases = build_chart(&track, diff);
        Self {
            track,
            diff,
            phrases,
            auto,
            song_time: 0.0,
            beat: 0.0,
            current_idx: 0,
            entered: 0,
            bar_resolved: false,
            shake_timer: 0.0,
            flash_timer: 0.0,
            orb_hit_flash: 0.0,
            last_arrow_pop: (usize::MAX, 0.0),
            score: 0,
            display_score: 0.0,
            combo: 0,
            max_combo: 0,
            perfect_chain: 0,
            max_perfect_chain: 0,
            counts: [0; 5],
            verdict: None,
            active_move_zh: "律动待机",
            active_move_en: "Groove Ready",
            fever: 0.0,
            finished: false,
            auto_next_step_beat: 4.75,
        }
    }

    pub fn spb(&self) -> f64 {
        60.0 / self.track.bpm
    }

    pub fn current_phrase(&self) -> Option<&Phrase> {
        self.phrases.get(self.current_idx)
    }

    /// Phrase-local beat in `0.0..8.0` for the active 2-bar Audition phrase.
    pub fn phrase_beat(&self) -> f64 {
        if let Some(p) = self.current_phrase() {
            (self.beat - p.start_beat).clamp(0.0, PHRASE_BEATS)
        } else {
            (self.beat % PHRASE_BEATS).clamp(0.0, PHRASE_BEATS)
        }
    }

    /// Exact target song beat for hitting A / Space on the current phrase: Beat 8 (`start + 7.0`).
    pub fn target_beat(&self) -> Option<f64> {
        self.current_phrase().map(|p| p.start_beat + STRIKE_OFFSET)
    }

    pub fn in_count_in(&self) -> bool {
        self.beat < 4.0
    }

    pub fn arrows_complete(&self) -> bool {
        self.current_phrase()
            .is_some_and(|p| self.entered >= p.arrows.len())
    }

    pub fn accuracy(&self) -> f32 {
        let total: u32 = self.counts.iter().sum();
        if total == 0 {
            return 100.0;
        }
        let weighted = self.counts[0] as f32 * Grade::Perfect.weight()
            + self.counts[1] as f32 * Grade::Great.weight()
            + self.counts[2] as f32 * Grade::Cool.weight()
            + self.counts[3] as f32 * Grade::Bad.weight();
        (weighted / total as f32) * 100.0
    }

    pub fn rank(&self) -> &'static str {
        let acc = self.accuracy();
        if acc >= 92.0 && self.counts[4] == 0 {
            "S"
        } else if acc >= 82.0 {
            "A"
        } else if acc >= 68.0 {
            "B"
        } else if acc >= 52.0 {
            "C"
        } else {
            "D"
        }
    }

    fn resolve_bar(&mut self, grade: Grade) -> Event {
        self.bar_resolved = true;
        self.orb_hit_flash = 1.0;
        let idx = match grade {
            Grade::Perfect => 0,
            Grade::Great => 1,
            Grade::Cool => 2,
            Grade::Bad => 3,
            Grade::Miss => 4,
        };
        self.counts[idx] += 1;

        let (finish, clip_id, mzh, men, arrow_count) = self
            .current_phrase()
            .map(|p| {
                (
                    p.finish_move,
                    if grade == Grade::Miss {
                        "dance/stumble"
                    } else {
                        p.clip_id
                    },
                    if grade == Grade::Miss {
                        "节奏滑步"
                    } else {
                        p.move_zh
                    },
                    if grade == Grade::Miss {
                        "Stumble"
                    } else {
                        p.move_en
                    },
                    p.arrows.len() as u32,
                )
            })
            .unwrap_or((false, "dance/groove", "律动待机", "Groove", 4));

        let pts = match grade {
            Grade::Perfect => {
                self.perfect_chain += 1;
                self.max_perfect_chain = self.max_perfect_chain.max(self.perfect_chain);
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                let chain_bonus = (self.perfect_chain.saturating_sub(1)) * 450;
                let base = grade.base_points() + arrow_count * 120 + chain_bonus;
                if finish {
                    base * 2
                } else {
                    base
                }
            }
            Grade::Great | Grade::Cool | Grade::Bad => {
                self.perfect_chain = 0;
                self.combo += 1;
                self.max_combo = self.max_combo.max(self.combo);
                let base = grade.base_points() + arrow_count * 70;
                if finish {
                    base + base / 2
                } else {
                    base
                }
            }
            Grade::Miss => {
                self.perfect_chain = 0;
                self.combo = 0;
                0
            }
        };

        self.score += pts;
        self.active_move_zh = mzh;
        self.active_move_en = men;

        let verdict = Verdict {
            grade,
            perfect_chain: self.perfect_chain,
            points_gained: pts,
            finish_bonus: finish && grade != Grade::Miss,
            age: 0.0,
        };
        self.verdict = Some(verdict);
        if grade == Grade::Miss {
            self.shake_timer = 0.24;
        } else {
            self.flash_timer = 1.0;
        }
        Event::Judged(verdict, clip_id)
    }

    /// Advance the session to `song_time` (adjusted by user offset) and process pressed cues + beat strike.
    pub fn update(
        &mut self,
        song_time: f64,
        dt: f32,
        pressed_cues: &[Cue],
        strike_pressed: bool,
    ) -> Vec<Event> {
        let mut events = Vec::new();
        self.song_time = song_time.max(0.0);
        let spb = self.spb();
        self.beat = ((self.song_time - self.track.offset_sec) / spb).max(0.0);
        self.shake_timer = (self.shake_timer - dt).max(0.0);
        self.flash_timer = (self.flash_timer - dt * 2.6).max(0.0);
        self.orb_hit_flash = (self.orb_hit_flash - dt * 3.0).max(0.0);
        self.last_arrow_pop.1 = (self.last_arrow_pop.1 - dt * 5.2).max(0.0);
        if let Some(v) = &mut self.verdict {
            v.age += dt;
        }
        self.display_score += (self.score as f32 - self.display_score) * (1.0 - (-dt * 12.0).exp());

        let target_fever = (self.combo as f32 / 6.0).clamp(0.0, 1.0);
        self.fever += (target_fever - self.fever) * (1.0 - (-dt * 3.5).exp());

        if self.song_time >= self.track.duration_sec() - 0.15 {
            self.finished = true;
            return events;
        }

        // Advance to next 8-beat phrase once the current phrase finishes beat 8.0
        while let Some(phrase) = self.phrases.get(self.current_idx) {
            let end_beat = phrase.start_beat + PHRASE_BEATS;
            if self.beat >= end_beat {
                if !self.bar_resolved {
                    events.push(self.resolve_bar(Grade::Miss));
                }
                self.current_idx += 1;
                self.entered = 0;
                self.bar_resolved = false;
                if let Some(next) = self.phrases.get(self.current_idx) {
                    self.auto_next_step_beat = next.start_beat + 0.70;
                }
            } else {
                break;
            }
        }

        if self.in_count_in() || self.bar_resolved {
            return events;
        }

        let Some(phrase) = self.phrases.get(self.current_idx).cloned() else {
            return events;
        };
        let target_beat = self
            .target_beat()
            .unwrap_or(phrase.start_beat + STRIKE_OFFSET);
        let target_sec = self.track.offset_sec + target_beat * spb;
        let late_limit = (0.340 + self.diff.window_bonus * 1.2).max(0.270);

        if self.auto {
            // Auto-dance enters arrows smoothly across beats 0.7..5.6, then nails PERFECT on beat 7.0!
            let spacing = 4.6 / phrase.arrows.len().max(1) as f64;
            while self.entered < phrase.arrows.len() && self.beat >= self.auto_next_step_beat {
                let step = self.entered;
                self.entered += 1;
                self.last_arrow_pop = (step, 1.0);
                self.auto_next_step_beat += spacing;
                events.push(Event::ArrowHit(step));
            }
            if self.entered >= phrase.arrows.len() && self.beat >= target_beat {
                events.push(self.resolve_bar(Grade::Perfect));
            }
            return events;
        }

        // Check expired hit window first
        if self.song_time > target_sec + late_limit {
            events.push(self.resolve_bar(Grade::Miss));
            return events;
        }

        // Handle arrow cue presses during beats 0..7.x
        if !self.arrows_complete() {
            for &cue in pressed_cues {
                if self.entered < phrase.arrows.len() {
                    if cue == phrase.arrows[self.entered].expected() {
                        let step = self.entered;
                        self.entered += 1;
                        self.last_arrow_pop = (step, 1.0);
                        events.push(Event::ArrowHit(step));
                    } else {
                        match self.diff.wrong_policy {
                            WrongPolicy::KeepProgress => {}
                            WrongPolicy::StepBackOne => {
                                self.entered = self.entered.saturating_sub(1);
                            }
                            WrongPolicy::ResetPhrase => {
                                self.entered = 0;
                            }
                        }
                        self.shake_timer = 0.22;
                        events.push(Event::ArrowWrong);
                        break;
                    }
                }
            }
        }

        // Handle Beat Strike (A / Space) once all arrows in the phrase are completed!
        if strike_pressed && self.arrows_complete() {
            let delta = self.song_time - target_sec;
            // Ignore accidental super-early taps before beat 5.5
            if delta >= -0.65 {
                let grade = judge_delta(delta, self.diff);
                events.push(self.resolve_bar(grade));
            }
        }

        events
    }
}

/// Persistent preferences & best scores stored in `$GIZLET_SAVE_DIR/save.json`.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Record {
    pub score: u32,
    pub rank: String,
    pub max_combo: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveData {
    pub skin: Skin,
    pub track: usize,
    pub difficulty: usize,
    pub offset_ms: i32,
    pub records: BTreeMap<String, Record>,
}

impl Default for SaveData {
    fn default() -> Self {
        Self {
            skin: Skin::Ink,
            track: 0,
            difficulty: 0, // Always start newcomers on inviting Lv.1 Chill!
            offset_ms: 0,
            records: BTreeMap::new(),
        }
    }
}

impl SaveData {
    fn path() -> Option<PathBuf> {
        if let Ok(dir) = env::var("GIZLET_SAVE_DIR") {
            if !dir.is_empty() {
                return Some(PathBuf::from(dir).join("save.json"));
            }
        }
        env::var("HOME")
            .ok()
            .map(|h| PathBuf::from(h).join(".dance-motion-gizlet-save.json"))
    }

    pub fn load() -> Self {
        Self::path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn key(track: &TrackMeta, diff_idx: usize) -> String {
        format!("{}-lv{}", track.id_key, diff_idx + 1)
    }

    pub fn record_run(&mut self, session: &Session) -> bool {
        if session.auto {
            return false;
        }
        let k = Self::key(&session.track, session.diff.index);
        let prev = self.records.get(&k).map(|r| r.score).unwrap_or(0);
        if session.score > prev {
            self.records.insert(
                k,
                Record {
                    score: session.score,
                    rank: session.rank().to_string(),
                    max_combo: session.max_combo,
                },
            );
            self.save();
            true
        } else {
            false
        }
    }
}
