# Dance Motion · 舞动节拍

An Audition-style (**劲舞团**) arcade rhythm-dance Gizlet powered by **[gizlet/motion](https://github.com/gizlet/motion)**, **[gizlet/rayui](https://github.com/gizlet/rayui)**, and **[gizlet/device-input](https://github.com/gizlet/device-input)**.

## Highlights
- **9 Iconic Motion Skins & Worlds**: Switch anytime between **Ink (水墨)**, **Neon (霓虹)**, **Chalk (极简)**, **Rig (骨架)**, **Mech (机甲)**, **Unitree G1**, **Tesla Optimus**, **Male Rig (男骨)**, and **Female Rig (女骨)** — 5 GPU-skinned 3D meshes + 4 stylized stickmen, each with its own procedural landscape and live water reflection.
- **4 Beat-Locked Studio Dance Tracks**: High-energy club/funk/guofeng/bounce instrumentals (`115 / 124 / 126 / 130 BPM`) aligned to the sample-accurate 48 kHz audio mixer clock with `< 5 ms` drift.
- **23 Beat-Snapped 8-Beat Dance Combos**: Authored in Figure Motion 1 format (`assets/dance.json`) with analytical 2-bone IK, grounded ankle pins, hold-and-whip street-dance easing, half-beat kicks, leg whips, Running Man glides, Charleston twists, and 360° spins.
- **Local Custom Music Support (Auto-BPM)**: Drop any `.mp3` / `.wav` / `.ogg` / `.flac` into `~/.dance-motion-gizlet/music/` (or run `./scripts/dev.sh run -- --music path/to/song.mp3 [--bpm 128]`) to test with your own local music automatically beat-synced!
- **Accessible & Progressive 5-Tier Difficulty Ladder**: Relaxed 8-beat (2-bar) Audition phrasing — enter arrows on beats 1–7, then strike **Space / A** on the big Beat 8 snare!
  - **Lv.1 轻松热身 (Chill)**: 4 keys, 2–4 arrows, wrong key keeps progress, generous timing window
  - **Lv.2 青春律动 (Groove)**: 4 keys, 3–5 arrows, wrong key keeps progress
  - **Lv.3 劲舞风暴 (Storm)**: 6 keys (`+ L1/R1` / `Q/E`), 4–6 arrows, wrong key steps back 1
  - **Lv.4 反转挑战 (Reverse)**: 6 keys + classic **Red Reverse Arrows** (`反` — press opposite!)
  - **Lv.5 巅峰舞台 (Master)**: Full 8 keys (`+ X/Y` / `I/U`) + Double Reverse Arrows + `FINISH MOVE` climax

## Controls (`gizlet/device-input` defaults)

| Gizlet Button | Desktop Keyboard | Action |
| --- | --- | --- |
| D-pad | Arrows / `W A S D` | Enter dance arrows, browse tracks & difficulties |
| `A` | `Space`, `Enter`, `K` | Strike Beat 8 sweet spot / Start / Confirm |
| `B` | `Backspace`, `J` | Pause / Back / Quit |
| `X` | `I` | Cycle 9 Motion skins (Lobby / Results); 8-key dance cue (Lv.5) |
| `Y` | `U` | Toggle Auto-Dance Demo (Lobby); 8-key dance cue (Lv.5) |
| `L1` / `R1` | `Q` / `E` | Orbit camera (Lobby); 6/8-key dance cues (Lv.3–5) |
| `L2` / `R2` | `Z` / `C` | Orbit camera during live dance |
| `Select` | `O` | Open 9-skin Gallery Wall (Lobby) or cycle skin mid-dance |
| `Start` | `P` | Pause / Restart / Audio Offset calibration |
| Mouse (Desktop) | Left Click | Directly select songs, difficulties, 9-skin carousel & gallery |

## Build & Run

```sh
./scripts/dev.sh test     # Run unit tests (Motion pack, 5 tiers, MP3 decoding)
./scripts/dev.sh build    # Build native release binary
./scripts/dev.sh run      # Launch locally
```

> **Platform note**: Targets native Gizlet OS (`aarch64-unknown-linux-gnu`) and macOS (`aarch64-apple-darwin`) for low-latency 48 kHz AudioStream callback synchronization and GPU-skinned 3D rendering; a WebAssembly browser build is not currently packaged.
