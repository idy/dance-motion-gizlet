# Dance Motion Gizlet

Dance Motion is a short rhythm-dance prototype for Gizlet handhelds and desktop play. It uses the [Gizlet Motion](https://github.com/gizlet/motion) 21-joint animation runtime for a stylized dancer and a beat-driven input loop inspired by classic dance games.

The first slice is deliberately small. It has one original placeholder routine, a single performer, five difficulty levels, timing feedback, and a result screen. Higher levels add note density, chords, and additional input lanes. The prototype does not use Douyin video, a real dancer's likeness, or copyrighted music.

## Controls

The app reads keyboard and controllers through [gizlet/device-input](https://github.com/gizlet/device-input), so the player's mapping is respected.

| Gizlet control | Default desktop keys | Prototype action |
| --- | --- | --- |
| D-pad | Arrow keys or `W A S D` | Select a lane or menu item |
| A | Space, Enter or `K` | Confirm and hit the beat |
| B | Backspace or `J` | Back or retry |
| X | `I` | Change difficulty |
| Start | `P` | Pause or resume |

## Development

Requirements are Rust 1.88+, a C compiler, CMake and libclang. The desktop raylib build uses the `motion` dependency with its `raylib` feature.

```bash
./scripts/dev.sh test
./scripts/dev.sh build
./scripts/dev.sh run
```

Gizlet OS packaging uses the same entry point after the runtime raylib and AArch64 toolchain are available.

```bash
./scripts/dev.sh package
```

The project layout and package metadata follow [gizlet/skill](https://github.com/gizlet/skill). See [AGENTS.md](AGENTS.md) for the coding and device rules.

## Key files

- `src/main.rs` owns the desktop loop and first playable screen.
- `gizlet.toml` describes the Gizlet package, controls and targets.
- `scripts/dev.sh` is the shared build, test, run and package entry point.
- `ASSETS.md` records the project's original and third-party assets.
