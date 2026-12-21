"""Build and verify Dance Motion Gizlet packages. Requires Python 3.11+."""

import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import tomllib
import zipfile

ROOT = Path(__file__).resolve().parent.parent
DIST = ROOT / "dist"
SPEC = tomllib.loads((ROOT / "gizlet.toml").read_text(encoding="utf-8"))
PACKAGES = {item["target"]: item for item in SPEC["packages"]}
HANDHELD = "aarch64-unknown-linux-gnu"
WINDOWS = "x86_64-pc-windows-msvc"


def require(ok, message):
    if not ok:
        sys.exit(message)


def manifest_for(target):
    fields = ("id", "name", "names", "version", "description", "descriptions", "runtime", "color")
    return {"schema": 1, **{k: SPEC[k] for k in fields}, **PACKAGES[target], "icon": "icon.png"}


def package_path(manifest):
    return DIST / "{id}-{version}-{target}-{tier}.gzl".format(**manifest)


def check_entry(target, data):
    if target == HANDHELD:
        ok = data[:6] == b"\x7fELF\x02\x01" and data[18:20] == b"\xb7\x00"
    elif target == WINDOWS:
        offset = int.from_bytes(data[60:64], "little")
        ok = data[:2] == b"MZ" and data[offset:offset + 6] == b"PE\0\0d\x86"
    else:
        cpu = 0x0100000C if target.startswith("aarch64-") else 0x01000007
        ok = data[:8] == struct.pack("<II", 0xFEEDFACF, cpu)
    require(ok, f"Unexpected entry format or architecture for {target}")


def validate_host(target):
    require(target in PACKAGES, f"Target {target} is not listed in gizlet.toml")
    if target == HANDHELD:
        lib = Path(os.environ.get("GIZLET_RAYLIB_LIB", "")) / "libraylib.so"
        require(
            "GIZLET_RAYLIB_LIB" in os.environ and lib.is_file(),
            "Set GIZLET_RAYLIB_LIB to the Runtime 1 directory containing libraylib.so",
        )
        check_entry(target, lib.read_bytes()[:64])
        require(shutil.which("zig"), "Install Zig for the Gizlet OS linker")
    elif target == WINDOWS:
        require(sys.platform == "win32", "Build the Windows package on Windows")
    elif target.endswith("apple-darwin"):
        require(sys.platform == "darwin", "Build the macOS package on macOS")


def build_native(target, entry):
    env = os.environ.copy()
    cmd = ["cargo", "build", "--release", "--locked", "--target", target]
    if target == HANDHELD:
        env["GIZLET_RAYLIB_LIB"] = str(Path(env["GIZLET_RAYLIB_LIB"]).resolve())
        zig = subprocess.check_output(["zig", "env"], text=True)
        lib = re.search(r'\blib_dir"?\s*[:=]\s*"([^"]+)"', zig)
        require(lib, "Missing lib_dir in zig env")
        headers = Path(lib[1]) / "libc/include"
        require((headers / "generic-glibc").is_dir(), f"Missing Zig C headers under {headers}")
        linker = str(ROOT / "scripts/zig-cc")
        env["CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER"] = linker
        env["CC_aarch64_unknown_linux_gnu"] = linker
        env["BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu"] = " ".join(
            f'-isystem "{headers / folder}"'
            for folder in ("aarch64-linux-gnu", "generic-glibc", "any-linux-any")
        )
        cmd.extend(["--features", "gizlet-os"])
    subprocess.run(cmd, env=env, cwd=ROOT, check=True)
    return ROOT / "target" / target / "release" / Path(entry).name


def pack(target):
    validate_host(target)
    manifest = manifest_for(target)
    binary = build_native(target, manifest["entry"])
    DIST.mkdir(parents=True, exist_ok=True)
    output = package_path(manifest)
    with tempfile.TemporaryDirectory() as tmp:
        stage = Path(tmp)
        entry_dst = stage / manifest["entry"]
        entry_dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(binary, entry_dst)
        shutil.copyfile(ROOT / SPEC["icon"], stage / manifest["icon"])
        notices = stage / "licenses"
        notices.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(ROOT / "LICENSE", notices / "dance-motion-MIT.txt")
        (stage / "manifest.json").write_text(
            json.dumps(manifest, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
            newline="\n",
        )
        files = sorted(p for p in stage.rglob("*") if p.is_file())
        checksums = []
        for p in files:
            digest = hashlib.file_digest(p.open("rb"), "sha256").hexdigest()
            checksums.append(f"{digest}  {p.relative_to(stage).as_posix()}\n")
        checksum_file = stage / "CHECKSUMS"
        checksum_file.write_text("".join(checksums), encoding="utf-8", newline="\n")
        with zipfile.ZipFile(output, "w", zipfile.ZIP_DEFLATED, allowZip64=False) as archive:
            for p in [*files, checksum_file]:
                archive.write(p, p.relative_to(stage).as_posix())
    print(output)


def main():
    args = sys.argv[1:]
    mode = args[0] if args else "package"
    targets = args[1:] or [HANDHELD]
    if mode == "package":
        for target in targets:
            pack(target)
    elif mode == "check":
        for target in targets:
            manifest = manifest_for(target)
            path = package_path(manifest)
            require(path.is_file(), f"Missing {path}")
            with zipfile.ZipFile(path) as z:
                check_entry(target, z.read(manifest["entry"]))
                require(json.loads(z.read("manifest.json")) == manifest, "Manifest mismatch")
            print(f"OK {path}")
    else:
        sys.exit(f"Unknown mode: {mode}")


if __name__ == "__main__":
    main()
