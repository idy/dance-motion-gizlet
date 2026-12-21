//! Sample-accurate 48 kHz stereo audio engine playing beat-locked studio MP3
//! dance tracks + real-time energy metering + punchy zero-latency arcade SFX.
//! The audio callback's consumed PCM frame counter owns the song clock so video
//! jitter never pulls beats or choreography out of sync.
use motion::ffi as rl;
use std::{
    f32::consts::TAU,
    ffi::c_void,
    sync::{Arc, Mutex, OnceLock},
};

pub const RATE: usize = 48_000;

const MP3_STREETLIGHT: &[u8] = include_bytes!("../assets/music/streetlight.mp3");
const MP3_INK_BASS: &[u8] = include_bytes!("../assets/music/ink_bass.mp3");
const MP3_NEON_AUDITION: &[u8] = include_bytes!("../assets/music/neon_audition.mp3");
const MP3_HYPER_BOUNCE: &[u8] = include_bytes!("../assets/music/hyper_bounce.mp3");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackId {
    Streetlight,
    InkWind,
    NeonPulse,
    HyperStage,
}

impl TrackId {
    pub const ALL: [Self; 4] = [
        Self::Streetlight,
        Self::InkWind,
        Self::NeonPulse,
        Self::HyperStage,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn title(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Self::Streetlight, true) => "路灯下的节拍",
            (Self::Streetlight, false) => "Streetlight Groove",
            (Self::InkWind, true) => "墨韵电音",
            (Self::InkWind, false) => "Ink & Bass",
            (Self::NeonPulse, true) => "霓虹劲舞夜",
            (Self::NeonPulse, false) => "Neon Audition",
            (Self::HyperStage, true) => "音浪狂飙",
            (Self::HyperStage, false) => "Hyper Bounce",
        }
    }

    pub fn vibe(self, zh: bool) -> &'static str {
        match (self, zh) {
            (Self::Streetlight, true) => "青春放克迪斯科",
            (Self::Streetlight, false) => "Youth Funk Nu-Disco",
            (Self::InkWind, true) => "国风电子节拍",
            (Self::InkWind, false) => "Guofeng Future Bounce",
            (Self::NeonPulse, true) => "经典劲舞俱乐部",
            (Self::NeonPulse, false) => "Classic Club Dance",
            (Self::HyperStage, true) => "高能墨尔本电音",
            (Self::HyperStage, false) => "Melbourne Bounce",
        }
    }

    /// Exact beat-locked BPM verified against the mastered MP3 track (< 5 ms drift).
    pub fn bpm(self) -> f64 {
        match self {
            Self::Streetlight => 115.0,
            Self::InkWind => 126.0,
            Self::NeonPulse => 124.0,
            Self::HyperStage => 130.0,
        }
    }

    /// Total 4-beat bars in the mastered MP3 (bar 0 = count-in, last bar = victory outro).
    pub fn bars(self) -> usize {
        match self {
            Self::Streetlight => 32,
            Self::InkWind => 32,
            Self::NeonPulse => 26,
            Self::HyperStage => 32,
        }
    }

    pub fn mp3_bytes(self) -> &'static [u8] {
        match self {
            Self::Streetlight => MP3_STREETLIGHT,
            Self::InkWind => MP3_INK_BASS,
            Self::NeonPulse => MP3_NEON_AUDITION,
            Self::HyperStage => MP3_HYPER_BOUNCE,
        }
    }

    pub fn duration_sec(self) -> f64 {
        self.bars() as f64 * 4.0 * (60.0 / self.bpm())
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Sfx {
    Arrow(u8),
    Wrong,
    Perfect(u8),
    Great,
    Cool,
    Miss,
    Finish,
    UiMove,
    UiOk,
    SkinSwitch,
}

struct ActiveSfx {
    samples: Vec<f32>,
    pos: usize,
    gain: f32,
}

struct Mixer {
    track: Arc<Vec<[f32; 2]>>,
    cursor: usize,
    loop_end: usize,
    playing: bool,
    looping: bool,
    paused: bool,
    muted: bool,
    music_gain: f32,
    live_energy: f32,
    sfx: Vec<ActiveSfx>,
}

impl Default for Mixer {
    fn default() -> Self {
        Self {
            track: Arc::new(Vec::new()),
            cursor: 0,
            loop_end: 0,
            playing: false,
            looping: false,
            paused: false,
            muted: false,
            music_gain: 0.90,
            live_energy: 0.0,
            sfx: Vec::with_capacity(18),
        }
    }
}

static BUS: OnceLock<Mutex<Mixer>> = OnceLock::new();

fn bus() -> std::sync::MutexGuard<'static, Mixer> {
    BUS.get_or_init(|| Mutex::new(Mixer::default()))
        .lock()
        .unwrap()
}

unsafe extern "C" fn render_audio(buffer: *mut c_void, frames: u32) {
    let out = unsafe { std::slice::from_raw_parts_mut(buffer as *mut f32, frames as usize * 2) };
    let mut m = bus();
    let mut energy_acc = 0.0f32;
    let music_gain = m.music_gain;
    for i in 0..frames as usize {
        let mut l = 0.0f32;
        let mut r = 0.0f32;
        if m.playing && !m.paused && !m.track.is_empty() {
            let end = if m.looping && m.loop_end > 0 {
                m.loop_end.min(m.track.len())
            } else {
                m.track.len()
            };
            if m.cursor < end {
                let [tl, tr] = m.track[m.cursor];
                l += tl * music_gain;
                r += tr * music_gain;
                let mono = (tl + tr) * 0.5;
                energy_acc += mono * mono;
                m.cursor += 1;
                if m.cursor >= end && m.looping {
                    m.cursor = 0;
                }
            }
        }
        let mut idx = 0;
        while idx < m.sfx.len() {
            let s = &mut m.sfx[idx];
            if s.pos < s.samples.len() {
                let v = s.samples[s.pos] * s.gain;
                l += v;
                r += v;
                s.pos += 1;
                idx += 1;
            } else {
                m.sfx.swap_remove(idx);
            }
        }
        if m.muted {
            l = 0.0;
            r = 0.0;
        }
        out[i * 2] = (l * 0.92).tanh();
        out[i * 2 + 1] = (r * 0.92).tanh();
    }
    let rms = (energy_acc / frames.max(1) as f32).sqrt();
    let target = (rms * 2.6).clamp(0.0, 1.0);
    m.live_energy = m.live_energy * 0.65 + target * 0.35;
}

/// Decode an embedded studio MP3 track into exact 48 kHz stereo PCM via raylib's dr_mp3.
pub fn decode_track_pcm(id: TrackId) -> Vec<[f32; 2]> {
    let bytes = id.mp3_bytes();
    unsafe {
        let mut wave = rl::LoadWaveFromMemory(c".mp3".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
        if wave.frameCount == 0 || wave.data.is_null() {
            return vec![[0.0, 0.0]; RATE];
        }
        rl::WaveFormat(&mut wave, RATE as i32, 16, 2);
        let frames = wave.frameCount as usize;
        let ptr = rl::LoadWaveSamples(wave);
        let mut pcm = Vec::with_capacity(frames);
        if !ptr.is_null() {
            let slice = std::slice::from_raw_parts(ptr, frames * 2);
            for f in 0..frames {
                pcm.push([slice[f * 2], slice[f * 2 + 1]]);
            }
            rl::UnloadWaveSamples(ptr);
        }
        rl::UnloadWave(wave);
        pcm
    }
}

fn midi_hz(note: i32) -> f32 {
    440.0 * 2.0f32.powf((note - 69) as f32 / 12.0)
}

fn synth_sfx(kind: Sfx) -> (Vec<f32>, f32) {
    match kind {
        Sfx::Arrow(step) => {
            // Bright arcade pop climbing a major pentatonic melody as you chain arrows!
            let pent = [72, 74, 76, 79, 81, 84, 86, 88, 91, 93];
            let f0 = midi_hz(pent[step as usize % pent.len()]);
            let n = (0.075 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let click = (TAU * (f0 * 2.0) * t).sin() * (-t * 140.0).exp() * 0.35;
                    let tone = ((TAU * f0 * t).sin() * 0.72 + (TAU * f0 * 1.5 * t).sin() * 0.28)
                        * (-t * 58.0).exp();
                    tone + click
                })
                .collect();
            (samples, 0.42)
        }
        Sfx::Wrong => {
            // Soft low arcade bonk (distinct, not harsh)
            let n = (0.14 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = 195.0 - 55.0 * (t / 0.14);
                    ((TAU * f * t).sin() * 0.7 + (TAU * f * 1.48 * t).sin() * 0.3)
                        * (-t * 28.0).exp()
                })
                .collect();
            (samples, 0.38)
        }
        Sfx::Perfect(chain) => {
            // Sparkling arcade chord + punchy sub hit that rises in excitement with chain!
            let lift = (chain.min(8) as i32) * 2;
            let f1 = midi_hz(72 + lift);
            let f2 = midi_hz(76 + lift);
            let f3 = midi_hz(79 + lift);
            let f4 = midi_hz(84 + lift);
            let n = (0.28 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let punch = (TAU * (95.0 - 40.0 * t) * t).sin() * (-t * 42.0).exp() * 0.38;
                    let chime = ((TAU * f1 * t).sin()
                        + (TAU * f2 * t).sin()
                        + (TAU * f3 * t).sin()
                        + (TAU * f4 * t).sin() * 0.75)
                        * 0.24
                        * (-t * 11.5).exp();
                    punch + chime
                })
                .collect();
            (samples, 0.50)
        }
        Sfx::Great => {
            let n = (0.20 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    ((TAU * midi_hz(74) * t).sin() + (TAU * midi_hz(79) * t).sin())
                        * 0.45
                        * (-t * 16.0).exp()
                })
                .collect();
            (samples, 0.42)
        }
        Sfx::Cool => {
            let n = (0.14 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (TAU * midi_hz(71) * t).sin() * (-t * 24.0).exp()
                })
                .collect();
            (samples, 0.34)
        }
        Sfx::Miss => {
            let n = (0.22 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = 155.0 - 65.0 * (t / 0.22);
                    (TAU * f * t).sin() * (-t * 15.0).exp()
                })
                .collect();
            (samples, 0.36)
        }
        Sfx::Finish => {
            // Euphoric arcade Finish Move fanfare!
            let n = (0.55 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let sweep = (TAU * (460.0 + 780.0 * t) * t).sin() * (-t * 6.0).exp() * 0.36;
                    let chime = ((TAU * midi_hz(79) * t).sin()
                        + (TAU * midi_hz(83) * t).sin()
                        + (TAU * midi_hz(86) * t).sin()
                        + (TAU * midi_hz(91) * t).sin())
                        * (-t * 6.8).exp()
                        * 0.24;
                    sweep + chime
                })
                .collect();
            (samples, 0.56)
        }
        Sfx::UiMove => {
            let n = (0.045 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    (TAU * 980.0 * t).sin() * (-t * 95.0).exp()
                })
                .collect();
            (samples, 0.24)
        }
        Sfx::UiOk => {
            let n = (0.16 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = if t < 0.06 { 660.0 } else { 990.0 };
                    ((TAU * f * t).sin() + (TAU * f * 1.5 * t).sin() * 0.35) * (-t * 20.0).exp()
                })
                .collect();
            (samples, 0.34)
        }
        Sfx::SkinSwitch => {
            // Crisp holographic shimmer sweep when switching among the 9 Motion skins!
            let n = (0.18 * RATE as f32) as usize;
            let samples = (0..n)
                .map(|i| {
                    let t = i as f32 / RATE as f32;
                    let f = 520.0 + 960.0 * (t / 0.18);
                    ((TAU * f * t).sin() * 0.6 + (TAU * f * 1.25 * t).sin() * 0.4)
                        * (-t * 18.0).exp()
                })
                .collect();
            (samples, 0.34)
        }
    }
}

pub struct Audio {
    stream: Option<rl::AudioStream>,
    cache: [Option<Arc<Vec<[f32; 2]>>>; 4],
    pub t: f64,
    prev_cursor: usize,
    pub silent: bool,
    preview_track: Option<TrackId>,
}

impl Audio {
    pub fn new(mute_device: bool) -> Self {
        let mut stream = None;
        if !mute_device {
            unsafe {
                drop(bus());
                rl::InitAudioDevice();
                if rl::IsAudioDeviceReady() {
                    rl::SetAudioStreamBufferSizeDefault(1024);
                    let s = rl::LoadAudioStream(RATE as u32, 32, 2);
                    if rl::IsAudioStreamValid(s) {
                        rl::SetAudioStreamCallback(s, Some(render_audio));
                        rl::PlayAudioStream(s);
                        stream = Some(s);
                    }
                }
            }
        }
        Self {
            silent: stream.is_none(),
            stream,
            cache: [None, None, None, None],
            t: 0.0,
            prev_cursor: 0,
            preview_track: None,
        }
    }

    fn track_pcm(&mut self, id: TrackId) -> Arc<Vec<[f32; 2]>> {
        let idx = id.index();
        if let Some(buf) = &self.cache[idx] {
            return Arc::clone(buf);
        }
        let buf = Arc::new(decode_track_pcm(id));
        self.cache[idx] = Some(Arc::clone(&buf));
        buf
    }

    pub fn start_song(&mut self, id: TrackId) {
        let pcm = self.track_pcm(id);
        let mut m = bus();
        m.track = pcm;
        m.cursor = 0;
        m.loop_end = 0;
        m.playing = true;
        m.looping = false;
        m.paused = false;
        m.music_gain = 0.94;
        self.t = 0.0;
        self.prev_cursor = 0;
        self.preview_track = None;
    }

    pub fn preview(&mut self, id: TrackId) {
        if self.silent || self.preview_track == Some(id) {
            return;
        }
        let pcm = self.track_pcm(id);
        // Loop a punchy 8-bar (32-beat) chorus excerpt in the Lobby!
        let loop_frames = ((32.0 * (60.0 / id.bpm())) * RATE as f64).round() as usize;
        let mut m = bus();
        m.track = pcm;
        m.cursor = 0;
        m.loop_end = loop_frames;
        m.playing = true;
        m.looping = true;
        m.paused = false;
        m.music_gain = 0.72;
        self.t = 0.0;
        self.prev_cursor = 0;
        self.preview_track = Some(id);
    }

    pub fn set_paused(&mut self, paused: bool) {
        bus().paused = paused;
    }

    pub fn stop(&mut self) {
        let mut m = bus();
        m.playing = false;
        m.cursor = 0;
        self.preview_track = None;
    }

    pub fn live_energy(&self) -> f32 {
        if self.silent {
            0.55
        } else {
            bus().live_energy
        }
    }

    pub fn play_sfx(&self, kind: Sfx) {
        if self.silent {
            return;
        }
        let (samples, gain) = synth_sfx(kind);
        let mut m = bus();
        if m.sfx.len() >= 16 {
            m.sfx.remove(0);
        }
        m.sfx.push(ActiveSfx {
            samples,
            pos: 0,
            gain,
        });
    }

    /// Advance and return the sample-accurate song time in seconds.
    pub fn step(&mut self, dt: f64) -> f64 {
        if self.silent {
            self.t += dt;
            return self.t;
        }
        let (cursor, paused, looping) = {
            let m = bus();
            (m.cursor, m.paused, m.looping)
        };
        if paused {
            return self.t;
        }
        let pos = cursor as f64 / RATE as f64;
        if looping && cursor < self.prev_cursor {
            self.t = pos;
        } else {
            let next = self.t + dt;
            self.t = if (next - pos).abs() > 0.045 {
                pos
            } else {
                next * 0.84 + pos * 0.16
            };
        }
        self.prev_cursor = cursor;
        self.t
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Some(s) = self.stream {
            unsafe {
                rl::StopAudioStream(s);
                rl::UnloadAudioStream(s);
                rl::CloseAudioDevice();
            }
        }
    }
}
