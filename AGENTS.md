# Dance Motion · 舞动节拍

An Audition-style rhythm-dance Gizlet powered by `gizlet/motion`, `rayui`, and `gizlet-device-input`. Setup, controls, and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Build and run the desktop rhythm-dance game |
| `./scripts/dev.sh build` | Build the release executable |
| `./scripts/dev.sh test` | Run automated dance pack, mesh, chart, judge, and audio synth tests |
| `./scripts/dev.sh package` | Write the `.gzl` packages declared in `gizlet.toml` to `dist/` |

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices. Keep `id`, package targets, and `$GIZLET_SAVE_DIR/save.json` compatible with released versions.
- Keep `version` plain, without a `-` or `+` suffix.
- Design for the handheld's D-pad, A, B, X, Y, L1/R1, Select, and Start on every screen, with keyboard equivalents via `gizlet-device-input`. Lay out dynamically from the viewport size (`640×480`, `720×720`, `1024×768`, and resized desktop windows).
- Choose Chinese or English from `GIZLET_LANG` and keep saves under `GIZLET_SAVE_DIR`.
- Ship only original or properly licensed assets and record provenance in `ASSETS.md`.
- Regenerate `assets/dance.json` via `python3 scripts/make_dance_pack.py` after changing choreography.

Started with [gizlet/skill](https://github.com/gizlet/skill) at `a270aa1`.
