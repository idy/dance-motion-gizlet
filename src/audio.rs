//! Sample-accurate 48 kHz stereo audio engine playing beat-locked studio MP3
//! dance tracks + optional local custom audio files (auto-BPM & phase aligned!)
//! + real-time energy metering + punchy zero-latency arcade SFX.
use motion::ffi as rl;
use std::{
    env,
    f32::consts::TAU,
    ffi::{c_void, CString},
    fs,
    path::{Path, PathBuf},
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

    pub fn bpm(self) -> f64 {
        match self {
            Self::Streetlight => 115.0,
            Self::InkWind => 126.0,
            Self::NeonPulse => 124.0,
            Self::HyperStage => 130.0,
        }
    }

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
}

#[derive(Clone, Debug)]
pub enum TrackSource {
    Builtin(TrackId),
    LocalFile(PathBuf),
}

#[derive(Clone, Debug)]
pub struct TrackMeta {
    pub id_key: String,
    pub seed_index: usize,
    pub title_zh: String,
    pub title_en: String,
    pub vibe_zh: String,
    pub vibe_en: String,
    pub bpm: f64,
    pub offset_sec: f64,
    pub bars: usize,
    pub is_local: bool,
    pub source: TrackSource,
}

impl TrackMeta {
    pub fn from_builtin(id: TrackId) -> Self {
        Self {
            id_key: format!("builtin-{}", id.index()),
            seed_index: id.index(),
            title_zh: id.title(true).to_string(),
            title_en: id.title(false).to_string(),
            vibe_zh: id.vibe(true).to_string(),
            vibe_en: id.vibe(false).to_string(),
            bpm: id.bpm(),
            offset_sec: 0.0,
            bars: id.bars(),
            is_local: false,
            source: TrackSource::Builtin(id),
        }
    }

    pub fn title(&self, zh: bool) -> &str {
        if zh {
            &self.title_zh
        } else {
            &self.title_en
        }
    }

    pub fn vibe(&self, zh: bool) -> &str {
        if zh {
            &self.vibe_zh
        } else {
            &self.vibe_en
        }
    }

    pub fn duration_sec(&self) -> f64 {
        self.offset_sec + self.bars as f64 * 4.0 * (60.0 / self.bpm)
    }
}

/// Directory scanned automatically for user-supplied local `.mp3`/`.wav`/`.ogg`/`.flac` tracks.
pub fn local_music_dir() -> Option<PathBuf> {
    if let Ok(dir) = env::var("DANCE_LOCAL_MUSIC_DIR") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    if let Ok(dir) = env::var("GIZLET_SAVE_DIR") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir).join("music"));
        }
    }
    env::var("HOME")
        .ok()
        .map(|h| PathBuf::from(h).join(".dance-motion-gizlet").join("music"))
}

/// Discover built-in tracks plus any local custom audio files (via CLI `--music` or local folder).
pub fn load_track_catalog(
    cli_music: Option<(PathBuf, Option<f64>, Option<String>)>,
) -> Vec<TrackMeta> {
    let mut tracks = Vec::new();
    let mut next_seed = 10usize;

    if let Some((path, bpm_opt, title_opt)) = cli_music {
        if let Some(meta) = inspect_local_track(&path, bpm_opt, title_opt, next_seed) {
            tracks.push(meta);
            next_seed += 1;
        }
    }

    if let Some(dir) = local_music_dir() {
        if let Ok(entries) = fs::read_dir(&dir) {
            let mut paths: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                            matches!(
                                ext.to_ascii_lowercase().as_str(),
                                "mp3" | "wav" | "ogg" | "flac"
                            )
                        })
                })
                .collect();
            paths.sort();
            for path in paths.into_iter().take(8) {
                let dup = tracks.iter().any(|t| match &t.source {
                    TrackSource::LocalFile(p) => p == &path,
                    _ => false,
                });
                if !dup {
                    if let Some(meta) = inspect_local_track(&path, None, None, next_seed) {
                        tracks.push(meta);
                        next_seed += 1;
                    }
                }
            }
        }
    }

    for id in TrackId::ALL {
        tracks.push(TrackMeta::from_builtin(id));
    }
    tracks
}

fn inspect_local_track(
    path: &Path,
    bpm_override: Option<f64>,
    title_override: Option<String>,
    seed_index: usize,
) -> Option<TrackMeta> {
    let pcm = decode_file_pcm(path)?;
    if pcm.len() < RATE * 4 {
        return None;
    }
    let dur = pcm.len() as f64 / RATE as f64;
    let (detected_bpm, phase_sec) = detect_bpm_and_offset(&pcm);
    let bpm = bpm_override.unwrap_or(detected_bpm).clamp(80.0, 180.0);
    let bar_sec = 4.0 * (60.0 / bpm);
    let bars = (((dur - phase_sec) / bar_sec).floor() as usize).clamp(8, 96);
    let stem = title_override.unwrap_or_else(|| {
        path.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Local Track")
            .to_string()
    });
    Some(TrackMeta {
        id_key: format!("local-{stem}"),
        seed_index,
        title_zh: stem.clone(),
        title_en: stem,
        vibe_zh: "本地自定义舞曲".to_string(),
        vibe_en: "Local Custom Audio".to_string(),
        bpm: (bpm * 10.0).round() / 10.0,
        offset_sec: phase_sec,
        bars,
        is_local: true,
        source: TrackSource::LocalFile(path.to_path_buf()),
    })
}

/// Fast pure-Rust sub-bass onset comb-filter BPM & downbeat detector (~40 ms on 60s track!).
pub fn detect_bpm_and_offset(pcm: &[[f32; 2]]) -> (f64, f64) {
    // 1. One-pole lowpass (~150 Hz) + RMS envelope at 200 Hz (hop = 240 samples @ 48 kHz)
    let hop = 240usize;
    let fr = RATE as f64 / hop as f64; // 200.0 Hz
    let n_frames = pcm.len() / hop;
    if n_frames < 400 {
        return (124.0, 0.0);
    }
    let alpha = 0.0195f32; // ~150 Hz low-pass @ 48 kHz
    let mut lp = 0.0f32;
    let mut rms = Vec::with_capacity(n_frames);
    for f in 0..n_frames {
        let base = f * hop;
        let mut acc = 0.0f32;
        for i in 0..hop {
            let mono = (pcm[base + i][0] + pcm[base + i][1]) * 0.5;
            lp += alpha * (mono - lp);
            acc += lp * lp;
        }
        rms.push((acc / hop as f32).sqrt());
    }
    let mut onset = vec![0.0f32; n_frames];
    for i in 1..n_frames {
        onset[i] = (rms[i] - rms[i - 1]).max(0.0);
    }
    let start_f = (fr * 0.5) as usize;
    let end_f = n_frames.min((fr * 60.0) as usize).saturating_sub(2);
    if end_f <= start_f + 200 {
        return (124.0, 0.0);
    }

    // Coarse search 96..156 BPM (0.5 BPM step)
    let mut best_bpm = 124.0;
    let mut best_score = -1.0f32;
    let mut best_phase = 0usize;
    for k in 192..=312 {
        let bpm = k as f64 * 0.5;
        let spb_f = fr * 60.0 / bpm;
        let p_max = spb_f as usize;
        let p_step = (p_max / 20).max(1);
        for p in (0..p_max).step_by(p_step) {
            let mut s = 0.0f32;
            let mut cnt = 0usize;
            let mut pos = start_f as f64 + p as f64;
            while (pos as usize) < end_f {
                let idx = pos.round() as usize;
                s += onset[idx] + 0.5 * (onset[idx - 1] + onset[idx + 1]);
                cnt += 1;
                pos += spb_f;
            }
            let val = s / cnt.max(1) as f32;
            if val > best_score {
                best_score = val;
                best_bpm = bpm;
                best_phase = p;
            }
        }
    }

    // Fine search +/- 1.0 BPM in 0.1 BPM steps & exact 5ms phase
    let center_bpm = best_bpm;
    for d in -10..=10 {
        let bpm = center_bpm + d as f64 * 0.1;
        let spb_f = fr * 60.0 / bpm;
        let p_max = spb_f as usize;
        for p in 0..p_max {
            let mut s = 0.0f32;
            let mut cnt = 0usize;
            let mut pos = start_f as f64 + p as f64;
            while (pos as usize) < end_f {
                let idx = pos.round() as usize;
                s += onset[idx] + 0.35 * (onset[idx - 1] + onset[idx + 1]);
                cnt += 1;
                pos += spb_f;
            }
            let val = s / cnt.max(1) as f32;
            if val > best_score {
                best_score = val;
                best_bpm = bpm;
                best_phase = p;
            }
        }
    }
    let spb = 60.0 / best_bpm;
    let phase_sec = ((start_f + best_phase) as f64 / fr) % spb;
    (best_bpm, phase_sec)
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
    loop_start: usize,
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
            loop_start: 0,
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
                    m.cursor = m.loop_start.min(end.saturating_sub(1));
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

fn wave_to_pcm(mut wave: rl::Wave) -> Vec<[f32; 2]> {
    unsafe {
        if wave.frameCount == 0 || wave.data.is_null() {
            return Vec::new();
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

/// Decode an embedded studio MP3 track into exact 48 kHz stereo PCM via raylib's dr_mp3.
pub fn decode_track_pcm(id: TrackId) -> Vec<[f32; 2]> {
    let bytes = id.mp3_bytes();
    let wave =
        unsafe { rl::LoadWaveFromMemory(c".mp3".as_ptr(), bytes.as_ptr(), bytes.len() as i32) };
    let pcm = wave_to_pcm(wave);
    if pcm.is_empty() {
        vec![[0.0, 0.0]; RATE]
    } else {
        pcm
    }
}

/// Decode any local `.mp3` / `.wav` / `.ogg` / `.flac` file on disk into 48 kHz stereo PCM.
pub fn decode_file_pcm(path: &Path) -> Option<Vec<[f32; 2]>> {
    let cpath = CString::new(path.to_str()?).ok()?;
    let wave = unsafe { rl::LoadWave(cpath.as_ptr()) };
    let pcm = wave_to_pcm(wave);
    if pcm.is_empty() {
        None
    } else {
        Some(pcm)
    }
}

fn midi_hz(note: i32) -> f32 {
    440.0 * 2.0f32.powf((note - 69) as f32 / 12.0)
}

fn synth_sfx(kind: Sfx) -> (Vec<f32>, f32) {
    match kind {
        Sfx::Arrow(step) => {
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
    cache: std::collections::HashMap<String, Arc<Vec<[f32; 2]>>>,
    pub t: f64,
    prev_cursor: usize,
    pub silent: bool,
    preview_key: Option<String>,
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
            cache: std::collections::HashMap::new(),
            t: 0.0,
            prev_cursor: 0,
            preview_key: None,
        }
    }

    fn track_pcm(&mut self, meta: &TrackMeta) -> Arc<Vec<[f32; 2]>> {
        if let Some(buf) = self.cache.get(&meta.id_key) {
            return Arc::clone(buf);
        }
        let raw = match &meta.source {
            TrackSource::Builtin(id) => decode_track_pcm(*id),
            TrackSource::LocalFile(p) => {
                decode_file_pcm(p).unwrap_or_else(|| vec![[0.0, 0.0]; RATE])
            }
        };
        let buf = Arc::new(raw);
        self.cache.insert(meta.id_key.clone(), Arc::clone(&buf));
        buf
    }

    pub fn start_song(&mut self, meta: &TrackMeta) {
        let pcm = self.track_pcm(meta);
        let mut m = bus();
        m.track = pcm;
        m.cursor = 0;
        m.loop_start = 0;
        m.loop_end = 0;
        m.playing = true;
        m.looping = false;
        m.paused = false;
        m.music_gain = 0.94;
        self.t = 0.0;
        self.prev_cursor = 0;
        self.preview_key = None;
    }

    pub fn preview(&mut self, meta: &TrackMeta) {
        if self.silent || self.preview_key.as_deref() == Some(meta.id_key.as_str()) {
            return;
        }
        let pcm = self.track_pcm(meta);
        let start_f = (meta.offset_sec * RATE as f64).round() as usize;
        let loop_len = ((32.0 * (60.0 / meta.bpm)) * RATE as f64).round() as usize;
        let mut m = bus();
        m.track = pcm;
        m.loop_start = start_f.min(m.track.len().saturating_sub(1));
        m.cursor = m.loop_start;
        m.loop_end = (m.loop_start + loop_len).min(m.track.len());
        m.playing = true;
        m.looping = true;
        m.paused = false;
        m.music_gain = 0.72;
        self.t = meta.offset_sec;
        self.prev_cursor = m.cursor;
        self.preview_key = Some(meta.id_key.clone());
    }

    pub fn set_paused(&mut self, paused: bool) {
        bus().paused = paused;
    }

    pub fn stop(&mut self) {
        let mut m = bus();
        m.playing = false;
        m.cursor = 0;
        self.preview_key = None;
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
