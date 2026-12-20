# Dance Motion Gizlet

Setup, controls, and key files are in [README.md](README.md).

## Commands

Run these from the repository root. `./scripts/dev.sh test` must pass before each commit. Also run `./scripts/dev.sh package` after changing the build, packaging, assets, or `gizlet.toml`.

| Command | Does |
| --- | --- |
| `./scripts/dev.sh run` | Build and run the desktop rhythm-dance prototype |
| `./scripts/dev.sh build` | Build the release executable |
| `./scripts/dev.sh test` | Run the automated tests |
| `./scripts/dev.sh package` | Write the Gizlet OS package declared in `gizlet.toml` to `dist/` |

## Gizlet rules

- `gizlet.toml` describes the app for the Store and devices. Keep its `id`, package targets, and save layout compatible with released versions.
- Keep `version` plain, without a `-` or `+` suffix. Confirm the intended release and channel before publishing.
- Design for the handheld's D-pad, A, and B on every screen, with keyboard equivalents on desktop. Lay out from the actual window size and check multiple aspect ratios.
- Read keyboard and controllers through `gizlet-device-input`, which applies the player's mapping everywhere. Do not add a private key table.
- Keep personal state under `GIZLET_SAVE_DIR`. Use `GIZLET_LANG` for localized text when the game adds more languages.
- Ship only code and assets the project may redistribute. Record third-party assets in `ASSETS.md`.
- Keep `README.md` and this file current when commands, controls, structure, or rules change.

Started with [gizlet/skill](https://github.com/gizlet/skill) at `a270aa1`.
