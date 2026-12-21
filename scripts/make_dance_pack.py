#!/usr/bin/env python3
"""Author 23 high-energy, beat-snapped 8-beat street/disco/k-pop dance combos for Figure Motion 1.

Unlike soft sinusoidal loops, every routine uses a musical keyframe sequencer with
snappy "hold-and-whip" beat-quantized easing (crisp lock on each beat, fast kinetic
transition with subtle overshoot into the next beat), 8th-note double-time hits,
analytical 2-bone leg & arm IK, grounded ankle pins (y = 0.069 m), hip/chest
contrapposto, iconic leg whips, Running Man glides, Charleston twists, and 360° turns!
"""
from __future__ import annotations

import json
import math
from pathlib import Path

NAMES = [
    "pelvis", "spine", "chest", "neck", "head",
    "shoulderL", "elbowL", "wristL", "handL",
    "shoulderR", "elbowR", "wristR", "handR",
    "hipL", "kneeL", "ankleL", "toeL",
    "hipR", "kneeR", "ankleR", "toeR",
]
PARENTS = [-1, 0, 1, 2, 3, 2, 5, 6, 7, 2, 9, 10, 11, 0, 13, 14, 15, 0, 17, 18, 19]
LENGTHS = [
    0.0, 0.20, 0.24, 0.095, 0.152,
    0.184, 0.295, 0.258, 0.115,
    0.184, 0.295, 0.258, 0.115,
    0.095, 0.442, 0.424, 0.162,
    0.095, 0.442, 0.424, 0.162,
]

FLOOR_Y = 0.069
TAU = math.tau


def v_add(a, b):
    return [a[0] + b[0], a[1] + b[1], a[2] + b[2]]


def v_sub(a, b):
    return [a[0] - b[0], a[1] - b[1], a[2] - b[2]]


def v_mul(a, s):
    return [a[0] * s, a[1] * s, a[2] * s]


def v_dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def v_len(a):
    return math.sqrt(v_dot(a, a))


def v_norm(a, fallback=(0.0, 1.0, 0.0)):
    n = v_len(a)
    if n < 1e-8:
        return list(fallback)
    return [a[0] / n, a[1] / n, a[2] / n]


def rot_y(v, a):
    c, s = math.cos(a), math.sin(a)
    return [c * v[0] + s * v[2], v[1], -s * v[0] + c * v[2]]


def rot_x(v, a):
    c, s = math.cos(a), math.sin(a)
    return [v[0], c * v[1] - s * v[2], s * v[1] + c * v[2]]


def rot_z(v, a):
    c, s = math.cos(a), math.sin(a)
    return [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]


def euler_vec(v, pitch=0.0, yaw=0.0, roll=0.0):
    return rot_y(rot_z(rot_x(v, pitch), roll), yaw)


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def lerp(a, b, t):
    return a + (b - a) * t


def v_lerp(a, b, t):
    return [lerp(a[i], b[i], t) for i in range(3)]


def solve_two_bone(base, target, l1, l2, pole):
    delta = v_sub(target, base)
    dist = v_len(delta)
    axis = v_norm(delta, (0.0, -1.0, 0.0))
    span = clamp(dist, abs(l1 - l2) + 1e-4, l1 + l2 - 1e-4)
    proj = v_sub(pole, v_mul(axis, v_dot(pole, axis)))
    if v_len(proj) < 1e-5:
        fallback = [1.0, 0.0, 0.0] if abs(axis[2]) > 0.95 else [0.0, 0.0, 1.0]
        proj = v_sub(fallback, v_mul(axis, v_dot(fallback, axis)))
    bend_dir = v_norm(proj, (0.0, 0.0, 1.0))
    along = (span * span + l1 * l1 - l2 * l2) / (2.0 * span)
    perp = math.sqrt(max(0.0, l1 * l1 - along * along))
    mid = v_add(v_add(base, v_mul(axis, along)), v_mul(bend_dir, perp))
    end = v_add(base, v_mul(axis, span))
    return mid, end


def solve_arm_ik(shoulder, hand_target, elbow_pole, hand_dir=None):
    elbow, wrist = solve_two_bone(shoulder, hand_target, LENGTHS[6], LENGTHS[7], elbow_pole)
    if hand_dir is None:
        hand_dir = v_norm(v_sub(wrist, elbow), (0.0, -1.0, 0.0))
    else:
        hand_dir = v_norm(hand_dir)
    hand = v_add(wrist, v_mul(hand_dir, LENGTHS[8]))
    return elbow, wrist, hand


# =====================================================================
# MODULAR POSE SPEC & SNAPPY BEAT-LOCKED INTERPOLATOR (卡点引擎!)
# =====================================================================

DEFAULT_POSE = {
    "root": [0.0, 0.875, 0.0],
    "body_yaw": 0.0,
    "pelvis_yaw": 0.0,
    "pelvis_roll": 0.0,
    "pelvis_pitch": 0.0,
    "chest_yaw": 0.0,
    "chest_roll": 0.0,
    "chest_pitch": 0.05,
    "head_yaw": 0.0,
    "head_roll": 0.0,
    "head_pitch": -0.04,
    "shrug_l": 0.0,
    "shrug_r": 0.0,
    "foot_l": [0.155, FLOOR_Y, 0.035],
    "foot_r": [-0.155, FLOOR_Y, -0.035],
    "knee_pole_l": [0.24, 0.0, 1.0],
    "knee_pole_r": [-0.24, 0.0, 1.0],
    "toe_pitch_l": -0.34,
    "toe_pitch_r": -0.34,
    "foot_yaw_l": 0.14,
    "foot_yaw_r": -0.14,
    "wrist_l": [0.30, -0.14, 0.22],
    "wrist_r": [-0.30, -0.14, 0.22],
    "elbow_pole_l": [0.80, -0.45, -0.40],
    "elbow_pole_r": [-0.80, -0.45, -0.40],
    "hand_flare_l": [0.15, -0.10, 0.25],
    "hand_flare_r": [-0.15, -0.10, 0.25],
}


def pose(**overrides):
    p = {k: (list(v) if isinstance(v, list) else v) for k, v in DEFAULT_POSE.items()}
    for k, v in overrides.items():
        p[k] = list(v) if isinstance(v, (list, tuple)) else v
    return p


def merge_pose(base, *layers, **overrides):
    p = {k: (list(v) if isinstance(v, list) else v) for k, v in base.items()}
    for layer in layers:
        for k, v in layer.items():
            p[k] = list(v) if isinstance(v, (list, tuple)) else v
    for k, v in overrides.items():
        p[k] = list(v) if isinstance(v, (list, tuple)) else v
    return p


def mirror_pose(src):
    """Exact anatomical left-right mirror of any pose dict for instant symmetric choreography!"""
    p = {k: (list(v) if isinstance(v, list) else v) for k, v in src.items()}
    p["root"] = [-src["root"][0], src["root"][1], src["root"][2]]
    for k in ("body_yaw", "pelvis_yaw", "pelvis_roll", "chest_yaw", "chest_roll", "head_yaw", "head_roll"):
        p[k] = -src[k]
    p["shrug_l"], p["shrug_r"] = src["shrug_r"], src["shrug_l"]
    p["foot_l"] = [-src["foot_r"][0], src["foot_r"][1], src["foot_r"][2]]
    p["foot_r"] = [-src["foot_l"][0], src["foot_l"][1], src["foot_l"][2]]
    p["knee_pole_l"] = [-src["knee_pole_r"][0], src["knee_pole_r"][1], src["knee_pole_r"][2]]
    p["knee_pole_r"] = [-src["knee_pole_l"][0], src["knee_pole_l"][1], src["knee_pole_l"][2]]
    p["toe_pitch_l"], p["toe_pitch_r"] = src["toe_pitch_r"], src["toe_pitch_l"]
    p["foot_yaw_l"], p["foot_yaw_r"] = -src["foot_yaw_r"], -src["foot_yaw_l"]
    p["wrist_l"] = [-src["wrist_r"][0], src["wrist_r"][1], src["wrist_r"][2]]
    p["wrist_r"] = [-src["wrist_l"][0], src["wrist_l"][1], src["wrist_l"][2]]
    p["elbow_pole_l"] = [-src["elbow_pole_r"][0], src["elbow_pole_r"][1], src["elbow_pole_r"][2]]
    p["elbow_pole_r"] = [-src["elbow_pole_l"][0], src["elbow_pole_l"][1], src["elbow_pole_l"][2]]
    p["hand_flare_l"] = [-src["hand_flare_r"][0], src["hand_flare_r"][1], src["hand_flare_r"][2]]
    p["hand_flare_r"] = [-src["hand_flare_l"][0], src["hand_flare_l"][1], src["hand_flare_l"][2]]
    return p


def snap_ease(t: float, hold: float = 0.28, overshoot: float = 0.09) -> float:
    """Street-dance 卡点 easing: briefly locks/hits beat pose, then whips briskly with crisp snap!"""
    if t <= hold:
        # Subtle elastic settle/rebound on the beat so the dancer feels alive, not dead-frozen
        return -0.035 * math.sin((t / max(hold, 1e-4)) * math.pi)
    u = clamp((t - hold) / max(1.0 - hold, 1e-4), 0.0, 1.0)
    # Fast whip S-curve with subtle athletic pop overshoot near arrival
    c1 = 1.70158 * (overshoot / 0.10)
    c3 = c1 + 1.0
    if u < 0.5:
        return 0.5 * (2.0 * u) ** 3
    q = u - 1.0
    return 1.0 + c3 * (q ** 3) + c1 * (q ** 2)


def interp_pose(a, b, t, hold=0.28, overshoot=0.09, linear_yaw=False):
    w = snap_ease(t, hold=hold, overshoot=overshoot)
    out = {}
    for k in DEFAULT_POSE:
        va, vb = a[k], b[k]
        if k == "body_yaw" and linear_yaw:
            # Smooth continuous spin without overshoot recoil
            u = clamp(t, 0.0, 1.0)
            u = u * u * (3.0 - 2.0 * u)
            out[k] = lerp(va, vb, u)
        elif isinstance(va, list):
            vec = [lerp(va[i], vb[i], w) for i in range(3)]
            # Never allow feet to dip below floor during overshoot!
            if k in ("foot_l", "foot_r"):
                vec[1] = max(FLOOR_Y, vec[1])
                # Natural mid-air arc lift when a foot travels horizontally between planted spots
                horiz = math.hypot(vb[0] - va[0], vb[2] - va[2])
                if horiz > 0.16 and va[1] < FLOOR_Y + 0.03 and vb[1] < FLOOR_Y + 0.03:
                    arc = math.sin(clamp((t - hold) / max(1.0 - hold, 1e-4), 0.0, 1.0) * math.pi)
                    vec[1] += min(0.11, horiz * 0.28) * arc
            out[k] = vec
        else:
            out[k] = lerp(va, vb, w)
    return out


def emit_frame(p):
    """Solve 21 exact Figure Motion 1 joint positions + pins from a Pose dict."""
    j = [[0.0, 0.0, 0.0] for _ in range(21)]
    body_yaw = p["body_yaw"]
    r = rot_y(p["root"], body_yaw)
    j[0] = r

    total_pelvis_yaw = body_yaw + p["pelvis_yaw"]
    total_chest_yaw = body_yaw + p["pelvis_yaw"] + p["chest_yaw"]

    spine_dir = v_norm(euler_vec(
        [0.0, 1.0, 0.0],
        p["pelvis_pitch"] * 0.5 + p["chest_pitch"] * 0.4,
        total_pelvis_yaw,
        p["pelvis_roll"] * 0.5 + p["chest_roll"] * 0.4,
    ))
    j[1] = v_add(j[0], v_mul(spine_dir, LENGTHS[1]))

    chest_dir = v_norm(euler_vec([0.0, 1.0, 0.0], p["chest_pitch"], total_chest_yaw, p["chest_roll"]))
    j[2] = v_add(j[1], v_mul(chest_dir, LENGTHS[2]))

    neck_dir = v_norm(euler_vec(
        [0.0, 1.0, 0.0],
        p["chest_pitch"] * 0.4 + p["head_pitch"] * 0.4,
        total_chest_yaw + p["head_yaw"] * 0.4,
        p["chest_roll"] * 0.3 + p["head_roll"] * 0.4,
    ))
    j[3] = v_add(j[2], v_mul(neck_dir, LENGTHS[3]))

    head_dir = v_norm(euler_vec([0.0, 1.0, 0.0], p["head_pitch"], total_chest_yaw + p["head_yaw"], p["head_roll"]))
    j[4] = v_add(j[3], v_mul(head_dir, LENGTHS[4]))

    sh_l_dir = v_norm(euler_vec([1.0, p["shrug_l"], 0.0], p["chest_pitch"] * 0.2, total_chest_yaw, p["chest_roll"]))
    sh_r_dir = v_norm(euler_vec([-1.0, p["shrug_r"], 0.0], p["chest_pitch"] * 0.2, total_chest_yaw, p["chest_roll"]))
    j[5] = v_add(j[2], v_mul(sh_l_dir, LENGTHS[5]))
    j[9] = v_add(j[2], v_mul(sh_r_dir, LENGTHS[9]))

    wl_world = v_add(j[2], euler_vec(p["wrist_l"], p["chest_pitch"] * 0.35, total_chest_yaw, p["chest_roll"] * 0.35))
    wr_world = v_add(j[2], euler_vec(p["wrist_r"], p["chest_pitch"] * 0.35, total_chest_yaw, p["chest_roll"] * 0.35))
    epl_world = rot_y(p["elbow_pole_l"], total_chest_yaw)
    epr_world = rot_y(p["elbow_pole_r"], total_chest_yaw)
    hfl_world = rot_y(p["hand_flare_l"], total_chest_yaw)
    hfr_world = rot_y(p["hand_flare_r"], total_chest_yaw)

    el_l, wr_l, ha_l = solve_arm_ik(j[5], wl_world, epl_world, v_add(v_sub(wl_world, j[5]), hfl_world))
    el_r, wr_r, ha_r = solve_arm_ik(j[9], wr_world, epr_world, v_add(v_sub(wr_world, j[9]), hfr_world))
    j[6], j[7], j[8] = el_l, wr_l, ha_l
    j[10], j[11], j[12] = el_r, wr_r, ha_r

    hip_l_dir = v_norm(euler_vec([1.0, -0.04, 0.0], p["pelvis_pitch"] * 0.2, total_pelvis_yaw, p["pelvis_roll"]))
    hip_r_dir = v_norm(euler_vec([-1.0, -0.04, 0.0], p["pelvis_pitch"] * 0.2, total_pelvis_yaw, p["pelvis_roll"]))
    j[13] = v_add(j[0], v_mul(hip_l_dir, LENGTHS[13]))
    j[17] = v_add(j[0], v_mul(hip_r_dir, LENGTHS[17]))

    fl_world = rot_y(p["foot_l"], body_yaw)
    fr_world = rot_y(p["foot_r"], body_yaw)
    kpl_world = rot_y(p["knee_pole_l"], total_pelvis_yaw)
    kpr_world = rot_y(p["knee_pole_r"], total_pelvis_yaw)

    kn_l, an_l = solve_two_bone(j[13], fl_world, LENGTHS[14], LENGTHS[15], kpl_world)
    kn_r, an_r = solve_two_bone(j[17], fr_world, LENGTHS[18], LENGTHS[19], kpr_world)
    j[14], j[15] = kn_l, an_l
    j[18], j[19] = kn_r, an_r

    toe_l_dir = v_norm(rot_y(rot_x([0.0, 0.0, 1.0], -p["toe_pitch_l"]), body_yaw + p["foot_yaw_l"]))
    toe_r_dir = v_norm(rot_y(rot_x([0.0, 0.0, 1.0], -p["toe_pitch_r"]), body_yaw + p["foot_yaw_r"]))
    j[16] = v_add(j[15], v_mul(toe_l_dir, LENGTHS[16]))
    j[20] = v_add(j[19], v_mul(toe_r_dir, LENGTHS[20]))

    dirs = [v_norm(v_sub(j[i], j[PARENTS[i]])) for i in range(1, 21)]
    pins = {}
    if fl_world[1] <= FLOOR_Y + 0.025:
        pins["L"] = [round(v, 5) for v in an_l]
    if fr_world[1] <= FLOOR_Y + 0.025:
        pins["R"] = [round(v, 5) for v in an_r]
    return j[0], dirs, pins


def build_combo_clip(
    cid: str,
    name: str,
    keys: list[tuple[float, dict]],
    total_beats: float = 8.0,
    steps_per_beat: int = 8,
    hold: float = 0.28,
    overshoot: float = 0.09,
    loop: bool = True,
    add_micro_bounce: bool = True,
):
    """Compile a beat-timed sequence of street-dance poses into a razor-sharp Figure Motion 1 clip."""
    # Ensure keys start at 0.0 and close cleanly at total_beats
    seq = sorted(keys, key=lambda kv: kv[0])
    if seq[0][0] > 0.0:
        seq.insert(0, (0.0, seq[0][1]))
    if seq[-1][0] < total_beats:
        seq.append((total_beats, seq[0][1] if loop else seq[-1][1]))

    duration = total_beats * 0.5  # 2.0 s per 4 beats -> 4.0 s per 8 beats @ 120 BPM
    total_steps = int(round(total_beats * steps_per_beat))
    frames = []

    for s in range(total_steps + 1):
        beat = (s / total_steps) * total_beats
        t_sec = round((s / total_steps) * duration, 5)
        # Find active segment
        idx = 0
        for i in range(len(seq) - 1):
            if beat >= seq[i][0]:
                idx = i
        b0, p0 = seq[idx]
        b1, p1 = seq[min(idx + 1, len(seq) - 1)]
        seg_t = 0.0 if b1 <= b0 else clamp((beat - b0) / (b1 - b0), 0.0, 1.0)
        yaw_diff = abs(p1["body_yaw"] - p0["body_yaw"])
        cur = interp_pose(p0, p1, seg_t, hold=hold, overshoot=overshoot, linear_yaw=(yaw_diff > 1.4))

        # Subtle beat-locked head-nod + hip bounce on every integer beat when grounded!
        if add_micro_bounce:
            bf = beat % 1.0
            # Sharp drop right on beat 0.05, lively spring up at 0.50
            pulse = math.exp(-((bf - 0.06) / 0.14) ** 2)
            grounded = cur["foot_l"][1] < FLOOR_Y + 0.04 or cur["foot_r"][1] < FLOOR_Y + 0.04
            if grounded:
                cur["root"][1] = max(0.55, cur["root"][1] - 0.028 * pulse)
                cur["head_pitch"] += 0.085 * pulse

        root, dirs, pins = emit_frame(cur)
        fr = {
            "time": 0.0 if s == 0 else (duration if s == total_steps else t_sec),
            "root": [round(v, 5) for v in root],
            "dirs": [[round(v, 5) for v in d] for d in dirs],
        }
        if pins:
            fr["pins"] = pins
        frames.append(fr)

    return {
        "id": cid,
        "name": name,
        "duration": duration,
        "loop": loop,
        "speed": 0.0,
        "frames": frames,
    }


# =====================================================================
# EXPRESSIVE STREET-DANCE POSE LIBRARY (40+ ATOMIC POSES & ARM STYLES!)
# =====================================================================

# --- Upper-Body Arm / Attitude Overlays ---
ARM_OPEN = {
    "wrist_l": [0.46, 0.04, 0.20], "wrist_r": [-0.46, 0.04, 0.20],
    "elbow_pole_l": [0.75, -0.35, -0.35], "elbow_pole_r": [-0.75, -0.35, -0.35],
}
ARM_CLAP_CHEST = {
    "wrist_l": [0.05, -0.02, 0.36], "wrist_r": [-0.05, -0.02, 0.36],
    "elbow_pole_l": [0.95, -0.30, -0.15], "elbow_pole_r": [-0.95, -0.30, -0.15],
    "shrug_l": 0.14, "shrug_r": 0.14,
}
ARM_CLAP_HIGH = {
    "wrist_l": [0.06, 0.56, 0.14], "wrist_r": [-0.06, 0.56, 0.14],
    "elbow_pole_l": [0.85, 0.20, 0.20], "elbow_pole_r": [-0.85, 0.20, 0.20],
    "shrug_l": 0.18, "shrug_r": 0.18,
}
ARM_X_LOCK = {
    "wrist_l": [-0.14, 0.06, 0.34], "wrist_r": [0.14, -0.04, 0.36],
    "elbow_pole_l": [0.85, -0.40, 0.15], "elbow_pole_r": [-0.85, -0.40, 0.15],
    "chest_pitch": 0.14, "shrug_l": 0.18, "shrug_r": 0.18,
}
ARM_DISCO_L = {
    # Classic 路灯下的小姑娘 Saturday-Night diagonal sky-point left + hip right!
    "wrist_l": [0.40, 0.58, 0.16], "wrist_r": [-0.24, -0.26, 0.12],
    "elbow_pole_l": [0.55, 0.25, -0.25], "elbow_pole_r": [-0.95, -0.10, -0.25],
    "chest_roll": -0.16, "chest_yaw": -0.20, "head_yaw": 0.16, "head_roll": 0.12,
}
ARM_DISCO_R = {
    "wrist_l": [0.24, -0.26, 0.12], "wrist_r": [-0.40, 0.58, 0.16],
    "elbow_pole_l": [0.95, -0.10, -0.25], "elbow_pole_r": [-0.55, 0.25, -0.25],
    "chest_roll": 0.16, "chest_yaw": 0.20, "head_yaw": -0.16, "head_roll": -0.12,
}
ARM_PUMP_L = {
    # Fierce 猛人舞 alternating power elbow pump!
    "wrist_l": [0.26, 0.24, 0.34], "wrist_r": [-0.30, -0.18, -0.12],
    "elbow_pole_l": [0.70, -0.50, -0.45], "elbow_pole_r": [-0.70, -0.45, -0.65],
    "chest_yaw": -0.26, "shrug_l": 0.15, "shrug_r": -0.06,
}
ARM_PUMP_R = {
    "wrist_l": [0.30, -0.18, -0.12], "wrist_r": [-0.26, 0.24, 0.34],
    "elbow_pole_l": [0.70, -0.45, -0.65], "elbow_pole_r": [-0.70, -0.50, -0.45],
    "chest_yaw": 0.26, "shrug_l": -0.06, "shrug_r": 0.15,
}
ARM_VOGUE_L = {
    # Crisp 90-degree runway frame pose!
    "wrist_l": [-0.08, 0.36, 0.22], "wrist_r": [-0.48, 0.08, 0.24],
    "elbow_pole_l": [0.95, 0.35, 0.05], "elbow_pole_r": [-0.65, -0.50, 0.05],
    "head_roll": 0.22, "head_yaw": -0.22,
}
ARM_VOGUE_R = {
    "wrist_l": [0.48, 0.08, 0.24], "wrist_r": [0.08, 0.36, 0.22],
    "elbow_pole_l": [0.65, -0.50, 0.05], "elbow_pole_r": [-0.95, 0.35, 0.05],
    "head_roll": -0.22, "head_yaw": 0.22,
}
ARM_SWING_L = {
    "wrist_l": [0.54, 0.14, 0.12], "wrist_r": [0.16, -0.10, 0.34],
    "elbow_pole_l": [0.65, -0.35, -0.40], "elbow_pole_r": [-0.70, -0.45, 0.20],
    "chest_yaw": 0.32, "chest_roll": -0.12,
}
ARM_SWING_R = {
    "wrist_l": [-0.16, -0.10, 0.34], "wrist_r": [-0.54, 0.14, 0.12],
    "elbow_pole_l": [0.70, -0.45, 0.20], "elbow_pole_r": [-0.65, -0.35, -0.40],
    "chest_yaw": -0.32, "chest_roll": 0.12,
}
ARM_HIGH_V = {
    "wrist_l": [0.44, 0.54, 0.14], "wrist_r": [-0.44, 0.54, 0.14],
    "elbow_pole_l": [0.70, -0.10, -0.30], "elbow_pole_r": [-0.70, -0.10, -0.30],
    "chest_pitch": -0.10, "head_pitch": -0.12,
}
ARM_ROBOT_A = {
    "wrist_l": [0.44, 0.28, 0.10], "wrist_r": [-0.44, -0.24, 0.18],
    "elbow_pole_l": [0.95, -0.25, -0.10], "elbow_pole_r": [-0.95, 0.25, -0.10],
    "shrug_l": 0.24, "shrug_r": -0.10, "head_roll": -0.20,
}
ARM_ROBOT_B = {
    "wrist_l": [0.44, -0.24, 0.18], "wrist_r": [-0.44, 0.28, 0.10],
    "elbow_pole_l": [0.95, 0.25, -0.10], "elbow_pole_r": [-0.95, -0.25, -0.10],
    "shrug_l": -0.10, "shrug_r": 0.24, "head_roll": 0.20,
}
ARM_SASS_L = {
    "wrist_l": [0.22, -0.24, 0.10], "wrist_r": [-0.14, 0.16, 0.44],
    "elbow_pole_l": [0.95, -0.15, -0.25], "elbow_pole_r": [-0.55, -0.35, 0.10],
    "head_roll": 0.18, "chest_yaw": 0.22,
}
ARM_SASS_R = {
    "wrist_l": [0.14, 0.16, 0.44], "wrist_r": [-0.22, -0.24, 0.10],
    "elbow_pole_l": [0.55, -0.35, 0.10], "elbow_pole_r": [-0.95, -0.15, -0.25],
    "head_roll": -0.18, "chest_yaw": -0.22,
}
ARM_LOW_DROP = {
    "wrist_l": [0.46, -0.32, 0.26], "wrist_r": [-0.46, -0.32, 0.26],
    "elbow_pole_l": [0.85, -0.20, -0.45], "elbow_pole_r": [-0.85, -0.20, -0.45],
    "chest_pitch": 0.26, "head_pitch": -0.14,
}
ARM_HEART_FRAME = {
    "wrist_l": [0.12, 0.42, 0.24], "wrist_r": [-0.12, 0.42, 0.24],
    "elbow_pole_l": [0.95, 0.20, -0.10], "elbow_pole_r": [-0.95, 0.20, -0.10],
    "head_roll": 0.16, "head_pitch": -0.06,
}

# --- Full-Body Footwork & Athletic Poses ---
P_BASE = pose()
P_BOUNCE_L = pose(
    root=[0.09, 0.81, 0.02], pelvis_yaw=0.20, pelvis_roll=-0.10, chest_yaw=-0.16, chest_roll=0.10,
    foot_l=[0.22, FLOOR_Y, 0.06], foot_r=[-0.16, FLOOR_Y, -0.04],
)
P_BOUNCE_R = mirror_pose(P_BOUNCE_L)

P_SQUAT = pose(
    root=[0.0, 0.67, -0.04], chest_pitch=0.22, head_pitch=-0.14,
    foot_l=[0.28, FLOOR_Y, 0.06], foot_r=[-0.28, FLOOR_Y, 0.06],
    knee_pole_l=[0.55, 0.10, 0.85], knee_pole_r=[-0.55, 0.10, 0.85],
    foot_yaw_l=0.32, foot_yaw_r=-0.32,
)

# Iconic 路灯下的小姑娘 / 猛人舞 Leg Whip & High Kicks!
P_KNEE_SNAP_L = pose(
    root=[-0.10, 0.87, -0.02], pelvis_yaw=0.22, pelvis_roll=-0.14, chest_yaw=-0.18, chest_roll=0.14,
    foot_l=[0.14, FLOOR_Y + 0.44, 0.22], foot_r=[-0.12, FLOOR_Y, -0.02],
    knee_pole_l=[0.35, 0.35, 0.90], toe_pitch_l=-1.05,
)
P_KNEE_SNAP_R = mirror_pose(P_KNEE_SNAP_L)

P_WHIP_OUT_L = pose(
    # Dramatic outward leg-whip / 转腿 sweep!
    root=[-0.14, 0.88, -0.04], pelvis_yaw=0.38, pelvis_roll=-0.22, chest_yaw=-0.28, chest_roll=0.22,
    chest_pitch=-0.08,
    foot_l=[0.58, FLOOR_Y + 0.48, 0.28], foot_r=[-0.13, FLOOR_Y, -0.02],
    knee_pole_l=[0.65, 0.45, 0.55], toe_pitch_l=-1.15, foot_yaw_l=0.65,
)
P_WHIP_OUT_R = mirror_pose(P_WHIP_OUT_L)

P_WHIP_CROSS_L = pose(
    # Snappy cross-body kick before whipping outward!
    root=[-0.08, 0.86, 0.0], pelvis_yaw=-0.30, pelvis_roll=-0.10, chest_yaw=0.26, chest_roll=0.12,
    foot_l=[-0.22, FLOOR_Y + 0.28, 0.34], foot_r=[-0.12, FLOOR_Y, -0.04],
    knee_pole_l=[-0.10, 0.30, 0.95], toe_pitch_l=-0.95, foot_yaw_l=-0.45,
)
P_WHIP_CROSS_R = mirror_pose(P_WHIP_CROSS_L)

P_KICK_HIGH_L = pose(
    root=[-0.11, 0.88, -0.08], pelvis_yaw=0.28, pelvis_roll=-0.18, chest_pitch=-0.16, chest_yaw=-0.24,
    foot_l=[0.18, FLOOR_Y + 0.66, 0.58], foot_r=[-0.12, FLOOR_Y, -0.04],
    knee_pole_l=[0.22, 0.60, 0.80], toe_pitch_l=-1.10,
)
P_KICK_HIGH_R = mirror_pose(P_KICK_HIGH_L)

P_KICK_SIDE_L = pose(
    root=[-0.16, 0.87, 0.0], pelvis_yaw=0.18, pelvis_roll=-0.24, chest_roll=0.28, chest_yaw=-0.12,
    foot_l=[0.68, FLOOR_Y + 0.54, 0.08], foot_r=[-0.14, FLOOR_Y, 0.0],
    knee_pole_l=[0.30, 0.85, 0.45], toe_pitch_l=-1.10, foot_yaw_l=0.80,
)
P_KICK_SIDE_R = mirror_pose(P_KICK_SIDE_L)

# Running Man / Melbourne Shuffle Poses!
P_RUNMAN_MID_L = pose(
    root=[0.02, 0.88, 0.02], pelvis_yaw=-0.22, chest_yaw=0.26, chest_pitch=0.14,
    foot_l=[0.14, FLOOR_Y + 0.34, 0.16], foot_r=[-0.14, FLOOR_Y, -0.04],
    toe_pitch_l=-0.95,
)
P_RUNMAN_SPLIT_L = pose(
    root=[0.03, 0.80, 0.04], pelvis_yaw=-0.30, chest_yaw=0.32, chest_pitch=0.16,
    foot_l=[0.15, FLOOR_Y, 0.36], foot_r=[-0.15, FLOOR_Y, -0.34],
    toe_pitch_r=-0.75,
)
P_RUNMAN_MID_R = mirror_pose(P_RUNMAN_MID_L)
P_RUNMAN_SPLIT_R = mirror_pose(P_RUNMAN_SPLIT_L)

# Footwork: Cross-Step, Heel-Dig, Toe-Tap, Charleston, Side Lunge!
P_CROSS_L = pose(
    root=[0.08, 0.84, 0.04], pelvis_yaw=-0.34, chest_yaw=0.30, pelvis_roll=-0.10, chest_roll=0.12,
    foot_l=[-0.12, FLOOR_Y, 0.22], foot_r=[-0.18, FLOOR_Y, -0.14],
    foot_yaw_l=-0.42, foot_yaw_r=0.18,
)
P_CROSS_R = mirror_pose(P_CROSS_L)

P_HEEL_L = pose(
    root=[-0.07, 0.84, -0.02], pelvis_yaw=0.24, chest_yaw=-0.18, chest_pitch=-0.06,
    foot_l=[0.24, FLOOR_Y + 0.04, 0.34], foot_r=[-0.16, FLOOR_Y, -0.06],
    toe_pitch_l=0.42, foot_yaw_l=0.36,  # Heel planted, toe flexed up!
)
P_HEEL_R = mirror_pose(P_HEEL_L)

P_TOE_TAP_L = pose(
    root=[-0.10, 0.86, 0.0], pelvis_yaw=0.20, pelvis_roll=-0.14, chest_roll=0.16,
    foot_l=[0.46, FLOOR_Y + 0.08, 0.08], foot_r=[-0.14, FLOOR_Y, -0.02],
    toe_pitch_l=-0.95, foot_yaw_l=0.45,
)
P_TOE_TAP_R = mirror_pose(P_TOE_TAP_L)

P_LUNGE_L = pose(
    root=[0.24, 0.72, 0.04], pelvis_yaw=0.26, pelvis_roll=-0.16, chest_yaw=-0.22, chest_roll=0.18,
    chest_pitch=0.16,
    foot_l=[0.44, FLOOR_Y, 0.14], foot_r=[-0.34, FLOOR_Y, -0.08],
    knee_pole_l=[0.55, 0.05, 0.85], foot_yaw_l=0.40, foot_yaw_r=-0.15,
)
P_LUNGE_R = mirror_pose(P_LUNGE_L)

P_CHARLESTON_IN = pose(
    root=[0.0, 0.82, 0.02], chest_pitch=0.12,
    foot_l=[0.18, FLOOR_Y, 0.05], foot_r=[-0.18, FLOOR_Y, 0.05],
    knee_pole_l=[-0.48, 0.0, 0.88], knee_pole_r=[0.48, 0.0, 0.88],
    foot_yaw_l=-0.46, foot_yaw_r=0.46,
)
P_CHARLESTON_OUT = pose(
    root=[0.0, 0.88, -0.02], chest_pitch=-0.04,
    foot_l=[0.26, FLOOR_Y, -0.02], foot_r=[-0.26, FLOOR_Y, -0.02],
    knee_pole_l=[0.62, 0.0, 0.78], knee_pole_r=[-0.62, 0.0, 0.78],
    foot_yaw_l=0.52, foot_yaw_r=-0.52,
)

# Explosive Airborne Jumps!
P_JUMP_STAR = pose(
    root=[0.0, 1.32, 0.0], chest_pitch=-0.14, head_pitch=-0.16,
    foot_l=[0.48, 0.44, 0.08], foot_r=[-0.48, 0.44, 0.08],
    knee_pole_l=[0.55, 0.15, 0.82], knee_pole_r=[-0.55, 0.15, 0.82],
    toe_pitch_l=-1.15, toe_pitch_r=-1.15,
    wrist_l=[0.56, 0.56, 0.12], wrist_r=[-0.56, 0.56, 0.12],
    elbow_pole_l=[0.65, 0.10, -0.35], elbow_pole_r=[-0.65, 0.10, -0.35],
)
P_JUMP_TUCK = pose(
    root=[0.0, 1.24, 0.04], chest_pitch=0.14,
    foot_l=[0.20, 0.52, -0.18], foot_r=[-0.20, 0.52, -0.18],
    knee_pole_l=[0.35, 0.45, 0.85], knee_pole_r=[-0.35, 0.45, 0.85],
    toe_pitch_l=-1.20, toe_pitch_r=-1.20,
)
P_JUMP_SPLIT_L = pose(
    root=[0.0, 1.28, 0.0], pelvis_yaw=0.35, chest_yaw=-0.28, chest_pitch=-0.12,
    foot_l=[0.42, 0.54, 0.44], foot_r=[-0.36, 0.36, -0.42],
    toe_pitch_l=-1.15, toe_pitch_r=-1.15,
    wrist_l=[0.54, 0.52, 0.18], wrist_r=[-0.54, 0.36, -0.14],
)
P_JUMP_SPLIT_R = mirror_pose(P_JUMP_SPLIT_L)


def with_yaw(p, yaw):
    return merge_pose(p, body_yaw=yaw)


# =====================================================================
# 23 RICH, ENERGETIC, BEAT-SNAPPED 8-BEAT CHOREOGRAPHY ROUTINES!
# =====================================================================

def build_all_clips():
    clips = []

    # 1. 路灯甩腿连招 (Streetlight Whip — inspired by 《路灯下的小姑娘》 leg-whip + disco points!)
    clips.append(build_combo_clip("streetlight_whip", "路灯甩腿连招", [
        (0.0, merge_pose(P_KNEE_SNAP_L, ARM_DISCO_R)),
        (0.5, merge_pose(P_WHIP_CROSS_L, ARM_X_LOCK)),
        (1.0, merge_pose(P_WHIP_OUT_L, ARM_DISCO_L)),
        (1.5, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
        (2.0, merge_pose(P_KNEE_SNAP_R, ARM_DISCO_L)),
        (2.5, merge_pose(P_WHIP_CROSS_R, ARM_X_LOCK)),
        (3.0, merge_pose(P_WHIP_OUT_R, ARM_DISCO_R)),
        (3.5, merge_pose(P_BOUNCE_L, ARM_CLAP_HIGH)),
        (4.0, merge_pose(P_LUNGE_L, ARM_SWING_L)),
        (4.5, merge_pose(P_CROSS_R, ARM_CLAP_CHEST)),
        (5.0, merge_pose(P_KICK_HIGH_L, ARM_HIGH_V)),
        (5.5, with_yaw(merge_pose(P_SQUAT, ARM_X_LOCK), math.pi * 0.5)),
        (6.0, with_yaw(merge_pose(P_BOUNCE_R, ARM_DISCO_R), math.pi * 1.35)),
        (6.5, with_yaw(merge_pose(P_HEEL_R, ARM_DISCO_L), TAU)),
        (7.0, with_yaw(merge_pose(P_KICK_SIDE_R, ARM_HIGH_V), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST), TAU)),
    ], hold=0.24, overshoot=0.10))

    # 2. 猛人舞暴风踢 (Fierce Kick — rapid half-beat high-knee kicks + fierce bent-arm pumps!)
    clips.append(build_combo_clip("mengren_kick", "猛人舞暴风踢", [
        (0.0, merge_pose(P_KNEE_SNAP_L, ARM_PUMP_L)),
        (0.5, merge_pose(P_KICK_HIGH_L, ARM_PUMP_R)),
        (1.0, merge_pose(P_BOUNCE_L, ARM_X_LOCK)),
        (1.5, merge_pose(P_KNEE_SNAP_R, ARM_PUMP_R)),
        (2.0, merge_pose(P_KICK_HIGH_R, ARM_PUMP_L)),
        (2.5, merge_pose(P_SQUAT, ARM_LOW_DROP)),
        (3.0, merge_pose(P_JUMP_TUCK, ARM_CLAP_HIGH)),
        (3.5, merge_pose(P_LUNGE_L, ARM_SWING_L)),
        (4.0, merge_pose(P_WHIP_OUT_R, ARM_PUMP_L)),
        (4.5, merge_pose(P_CROSS_L, ARM_PUMP_R)),
        (5.0, merge_pose(P_WHIP_OUT_L, ARM_PUMP_R)),
        (5.5, merge_pose(P_CROSS_R, ARM_PUMP_L)),
        (6.0, merge_pose(P_KICK_SIDE_L, ARM_OPEN)),
        (6.5, merge_pose(P_BOUNCE_R, ARM_X_LOCK)),
        (7.0, merge_pose(P_KICK_SIDE_R, ARM_HIGH_V)),
        (7.5, merge_pose(P_SQUAT, ARM_CLAP_CHEST)),
    ], hold=0.18, overshoot=0.11))

    # 3. 鬼步滑步连招 (Melbourne Shuffle Running Man + T-Step + 360 Spin!)
    clips.append(build_combo_clip("running_man_pro", "鬼步滑步连招", [
        (0.0, merge_pose(P_RUNMAN_MID_L, ARM_PUMP_L)),
        (0.5, merge_pose(P_RUNMAN_SPLIT_L, ARM_PUMP_R)),
        (1.0, merge_pose(P_RUNMAN_MID_R, ARM_PUMP_R)),
        (1.5, merge_pose(P_RUNMAN_SPLIT_R, ARM_PUMP_L)),
        (2.0, merge_pose(P_RUNMAN_MID_L, ARM_SWING_L)),
        (2.5, merge_pose(P_RUNMAN_SPLIT_L, ARM_OPEN)),
        (3.0, merge_pose(P_RUNMAN_MID_R, ARM_SWING_R)),
        (3.5, merge_pose(P_RUNMAN_SPLIT_R, ARM_X_LOCK)),
        (4.0, merge_pose(P_TOE_TAP_L, ARM_SWING_R)),
        (4.5, merge_pose(P_CROSS_L, ARM_CLAP_CHEST)),
        (5.0, merge_pose(P_TOE_TAP_R, ARM_SWING_L)),
        (5.5, merge_pose(P_CROSS_R, ARM_CLAP_HIGH)),
        (6.0, with_yaw(merge_pose(P_KNEE_SNAP_L, ARM_X_LOCK), math.pi * 0.6)),
        (6.5, with_yaw(merge_pose(P_BOUNCE_R, ARM_OPEN), math.pi * 1.45)),
        (7.0, with_yaw(merge_pose(P_KICK_HIGH_R, ARM_HIGH_V), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST), TAU)),
    ], hold=0.20, overshoot=0.09))

    # 4. 复古迪斯科指天 (Disco Fever — classic Saturday-Night groove!)
    clips.append(build_combo_clip("disco_fever", "复古迪斯科指天", [
        (0.0, merge_pose(P_BOUNCE_L, ARM_DISCO_L)),
        (1.0, merge_pose(P_TOE_TAP_R, ARM_DISCO_R)),
        (1.5, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
        (2.0, merge_pose(P_BOUNCE_R, ARM_DISCO_R)),
        (3.0, merge_pose(P_TOE_TAP_L, ARM_DISCO_L)),
        (3.5, merge_pose(P_BOUNCE_L, ARM_CLAP_HIGH)),
        (4.0, merge_pose(P_LUNGE_L, ARM_DISCO_L)),
        (4.5, merge_pose(P_HEEL_R, ARM_SWING_R)),
        (5.0, merge_pose(P_LUNGE_R, ARM_DISCO_R)),
        (5.5, merge_pose(P_HEEL_L, ARM_SWING_L)),
        (6.0, merge_pose(P_WHIP_OUT_L, ARM_DISCO_L)),
        (6.5, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (7.0, merge_pose(P_JUMP_TUCK, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_SASS_L)),
    ], hold=0.30, overshoot=0.10))

    # 5. 查尔斯顿扭腿跳 (Charleston Swing — rapid heel-in/heel-out scissor footwork!)
    clips.append(build_combo_clip("charleston_hop", "查尔斯顿扭腿跳", [
        (0.0, merge_pose(P_CHARLESTON_IN, ARM_X_LOCK)),
        (0.5, merge_pose(P_CHARLESTON_OUT, ARM_OPEN)),
        (1.0, merge_pose(P_CHARLESTON_IN, ARM_SWING_L)),
        (1.5, merge_pose(P_KICK_HIGH_L, ARM_SWING_R)),
        (2.0, merge_pose(P_CHARLESTON_IN, ARM_X_LOCK)),
        (2.5, merge_pose(P_CHARLESTON_OUT, ARM_OPEN)),
        (3.0, merge_pose(P_CHARLESTON_IN, ARM_SWING_R)),
        (3.5, merge_pose(P_KICK_HIGH_R, ARM_SWING_L)),
        (4.0, merge_pose(P_CROSS_L, ARM_CLAP_CHEST)),
        (4.5, merge_pose(P_TOE_TAP_R, ARM_DISCO_R)),
        (5.0, merge_pose(P_CROSS_R, ARM_CLAP_CHEST)),
        (5.5, merge_pose(P_TOE_TAP_L, ARM_DISCO_L)),
        (6.0, merge_pose(P_CHARLESTON_IN, ARM_ROBOT_A)),
        (6.5, merge_pose(P_CHARLESTON_OUT, ARM_ROBOT_B)),
        (7.0, merge_pose(P_JUMP_STAR, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
    ], hold=0.22, overshoot=0.10))

    # 6. 机械震感卡点 (Popping & Locking — razor-sharp 8th-note isolations!)
    clips.append(build_combo_clip("popping_lock", "机械震感卡点", [
        (0.0, merge_pose(P_BOUNCE_L, ARM_ROBOT_A)),
        (0.5, merge_pose(P_BOUNCE_L, ARM_ROBOT_B)),
        (1.0, merge_pose(P_BOUNCE_R, ARM_X_LOCK)),
        (1.5, merge_pose(P_BOUNCE_R, ARM_OPEN)),
        (2.0, merge_pose(P_HEEL_L, ARM_VOGUE_L)),
        (2.5, merge_pose(P_HEEL_L, ARM_ROBOT_A)),
        (3.0, merge_pose(P_HEEL_R, ARM_VOGUE_R)),
        (3.5, merge_pose(P_SQUAT, ARM_LOW_DROP)),
        (4.0, merge_pose(P_BOUNCE_L, ARM_PUMP_L)),
        (4.5, merge_pose(P_BOUNCE_R, ARM_PUMP_R)),
        (5.0, merge_pose(P_KNEE_SNAP_L, ARM_ROBOT_A)),
        (5.5, merge_pose(P_KNEE_SNAP_R, ARM_ROBOT_B)),
        (6.0, merge_pose(P_LUNGE_L, ARM_VOGUE_L)),
        (6.5, merge_pose(P_LUNGE_R, ARM_VOGUE_R)),
        (7.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_SASS_R)),
    ], hold=0.42, overshoot=0.06))

    # 7. 剪刀脚青春跳 (Scissor Bounce — super energetic youthful after-school street dance!)
    clips.append(build_combo_clip("scissor_bounce", "剪刀脚青春跳", [
        (0.0, merge_pose(P_CROSS_L, ARM_X_LOCK)),
        (0.5, merge_pose(P_CHARLESTON_OUT, ARM_OPEN)),
        (1.0, merge_pose(P_CROSS_R, ARM_CLAP_CHEST)),
        (1.5, merge_pose(P_CHARLESTON_OUT, ARM_HIGH_V)),
        (2.0, merge_pose(P_HEEL_L, ARM_PUMP_L)),
        (2.5, merge_pose(P_HEEL_R, ARM_PUMP_R)),
        (3.0, merge_pose(P_KICK_HIGH_L, ARM_SWING_R)),
        (3.5, merge_pose(P_BOUNCE_R, ARM_CLAP_HIGH)),
        (4.0, merge_pose(P_CROSS_R, ARM_X_LOCK)),
        (4.5, merge_pose(P_CHARLESTON_OUT, ARM_OPEN)),
        (5.0, merge_pose(P_CROSS_L, ARM_CLAP_CHEST)),
        (5.5, merge_pose(P_KICK_HIGH_R, ARM_SWING_L)),
        (6.0, merge_pose(P_TOE_TAP_L, ARM_SASS_L)),
        (6.5, merge_pose(P_TOE_TAP_R, ARM_SASS_R)),
        (7.0, merge_pose(P_JUMP_SPLIT_L, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_HEART_FRAME)),
    ], hold=0.22, overshoot=0.11))

    # 8. 街舞重拍跺步 (Hip-Hop Stomp — heavy bass bounce + wide throws + spin!)
    clips.append(build_combo_clip("hiphop_stomp", "街舞重拍跺步", [
        (0.0, merge_pose(P_SQUAT, ARM_LOW_DROP)),
        (0.5, merge_pose(P_BOUNCE_L, ARM_OPEN)),
        (1.0, merge_pose(P_LUNGE_L, ARM_SWING_L)),
        (1.5, merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST)),
        (2.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (2.5, merge_pose(P_BOUNCE_R, ARM_OPEN)),
        (3.0, merge_pose(P_LUNGE_R, ARM_SWING_R)),
        (3.5, merge_pose(P_BOUNCE_R, ARM_CLAP_HIGH)),
        (4.0, merge_pose(P_KNEE_SNAP_L, ARM_PUMP_L)),
        (4.5, merge_pose(P_SQUAT, ARM_LOW_DROP)),
        (5.0, merge_pose(P_KNEE_SNAP_R, ARM_PUMP_R)),
        (5.5, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (6.0, with_yaw(merge_pose(P_BOUNCE_L, ARM_OPEN), math.pi * 0.7)),
        (6.5, with_yaw(merge_pose(P_BOUNCE_R, ARM_SWING_R), math.pi * 1.45)),
        (7.0, with_yaw(merge_pose(P_LUNGE_L, ARM_HIGH_V), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST), TAU)),
    ], hold=0.26, overshoot=0.10))

    # 9. 定格爵士连拍 (Vogue Runway Snap — rapid camera-flash pose freezes!)
    clips.append(build_combo_clip("vogue_flash", "定格爵士连拍", [
        (0.0, merge_pose(P_BOUNCE_L, ARM_VOGUE_L)),
        (1.0, merge_pose(P_CROSS_L, ARM_VOGUE_R)),
        (2.0, merge_pose(P_TOE_TAP_R, ARM_SASS_R)),
        (2.5, merge_pose(P_TOE_TAP_R, ARM_HEART_FRAME)),
        (3.0, merge_pose(P_WHIP_OUT_R, ARM_VOGUE_L)),
        (4.0, merge_pose(P_BOUNCE_R, ARM_VOGUE_R)),
        (5.0, merge_pose(P_CROSS_R, ARM_VOGUE_L)),
        (5.5, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (6.0, with_yaw(merge_pose(P_LUNGE_L, ARM_DISCO_L), math.pi * 0.65)),
        (6.5, with_yaw(merge_pose(P_BOUNCE_R, ARM_VOGUE_R), math.pi * 1.4)),
        (7.0, with_yaw(merge_pose(P_KICK_SIDE_L, ARM_VOGUE_L), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_L, ARM_SASS_L), TAU)),
    ], hold=0.38, overshoot=0.07))

    # 10. 电音曳步穿梭 (Shuffle Glide — brisk lateral T-steps + kicks!)
    clips.append(build_combo_clip("shuffle_glide", "电音曳步穿梭", [
        (0.0, merge_pose(P_TOE_TAP_L, ARM_SWING_L)),
        (0.5, merge_pose(P_KNEE_SNAP_L, ARM_PUMP_L)),
        (1.0, merge_pose(P_LUNGE_L, ARM_OPEN)),
        (1.5, merge_pose(P_CROSS_R, ARM_X_LOCK)),
        (2.0, merge_pose(P_TOE_TAP_R, ARM_SWING_R)),
        (2.5, merge_pose(P_KNEE_SNAP_R, ARM_PUMP_R)),
        (3.0, merge_pose(P_LUNGE_R, ARM_OPEN)),
        (3.5, merge_pose(P_CROSS_L, ARM_CLAP_CHEST)),
        (4.0, merge_pose(P_RUNMAN_SPLIT_L, ARM_PUMP_L)),
        (4.5, merge_pose(P_RUNMAN_MID_R, ARM_PUMP_R)),
        (5.0, merge_pose(P_RUNMAN_SPLIT_R, ARM_SWING_R)),
        (5.5, merge_pose(P_KICK_HIGH_L, ARM_HIGH_V)),
        (6.0, merge_pose(P_WHIP_OUT_R, ARM_SWING_L)),
        (6.5, merge_pose(P_HEEL_L, ARM_CLAP_HIGH)),
        (7.0, merge_pose(P_JUMP_SPLIT_R, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
    ], hold=0.20, overshoot=0.10))

    # 11. 太空滑步回旋 (Moonwalk Spin — iconic backward glides + crisp 360 heel-turn!)
    clips.append(build_combo_clip("moonwalk_turn", "太空滑步回旋", [
        (0.0, merge_pose(P_RUNMAN_SPLIT_L, ARM_SASS_L)),
        (1.0, merge_pose(P_RUNMAN_SPLIT_R, ARM_SASS_R)),
        (2.0, merge_pose(P_RUNMAN_SPLIT_L, ARM_SWING_L)),
        (3.0, merge_pose(P_RUNMAN_SPLIT_R, ARM_SWING_R)),
        (3.5, merge_pose(P_HEEL_L, ARM_VOGUE_L)),
        (4.0, with_yaw(merge_pose(P_BOUNCE_L, ARM_X_LOCK), math.pi * 0.55)),
        (4.5, with_yaw(merge_pose(P_BOUNCE_R, ARM_OPEN), math.pi * 1.25)),
        (5.0, with_yaw(merge_pose(P_TOE_TAP_R, ARM_DISCO_R), TAU)),
        (5.5, with_yaw(merge_pose(P_SQUAT, ARM_LOW_DROP), TAU)),
        (6.0, with_yaw(merge_pose(P_KICK_HIGH_L, ARM_HIGH_V), TAU)),
        (6.5, with_yaw(merge_pose(P_CROSS_L, ARM_CLAP_CHEST), TAU)),
        (7.0, with_yaw(merge_pose(P_LUNGE_R, ARM_DISCO_L), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_L, ARM_SASS_L), TAU)),
    ], hold=0.24, overshoot=0.08))

    # 12. 电流波浪炸点 (Wave Drop — crisp travelling body wave snapped by squat-drop & leap!)
    clips.append(build_combo_clip("wave_drop", "电流波浪炸点", [
        (0.0, merge_pose(P_BOUNCE_L, {"wrist_l": [0.56, 0.24, 0.14], "wrist_r": [-0.46, -0.18, 0.14], "shrug_l": 0.26, "shrug_r": -0.06, "chest_roll": -0.14})),
        (0.5, merge_pose(P_BASE, {"wrist_l": [0.46, -0.10, 0.20], "wrist_r": [-0.46, -0.10, 0.20], "shrug_l": 0.16, "shrug_r": 0.16, "chest_pitch": 0.20})),
        (1.0, merge_pose(P_BOUNCE_R, {"wrist_l": [0.46, -0.18, 0.14], "wrist_r": [-0.56, 0.24, 0.14], "shrug_l": -0.06, "shrug_r": 0.26, "chest_roll": 0.14})),
        (1.5, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (2.0, merge_pose(P_BOUNCE_R, {"wrist_r": [-0.56, 0.28, 0.14], "wrist_l": [0.46, -0.16, 0.14], "shrug_r": 0.26, "chest_roll": 0.16})),
        (2.5, merge_pose(P_BASE, {"wrist_l": [0.36, 0.10, 0.24], "wrist_r": [-0.36, 0.10, 0.24], "chest_pitch": -0.12})),
        (3.0, merge_pose(P_BOUNCE_L, {"wrist_l": [0.56, 0.28, 0.14], "wrist_r": [-0.46, -0.16, 0.14], "shrug_l": 0.26, "chest_roll": -0.16})),
        (3.5, merge_pose(P_BOUNCE_L, ARM_CLAP_HIGH)),
        (4.0, merge_pose(P_LUNGE_L, ARM_SWING_L)),
        (4.5, merge_pose(P_KICK_HIGH_R, ARM_PUMP_R)),
        (5.0, merge_pose(P_LUNGE_R, ARM_SWING_R)),
        (5.5, merge_pose(P_KICK_HIGH_L, ARM_PUMP_L)),
        (6.0, merge_pose(P_SQUAT, ARM_LOW_DROP)),
        (7.0, merge_pose(P_JUMP_STAR, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST)),
    ], hold=0.22, overshoot=0.09))

    # 13. 溜冰侧滑派对 (Skater Party — athletic wide side pushes + overhead claps!)
    clips.append(build_combo_clip("skater_party", "溜冰侧滑派对", [
        (0.0, merge_pose(P_LUNGE_L, ARM_SWING_L)),
        (1.0, merge_pose(P_TOE_TAP_R, ARM_CLAP_HIGH)),
        (1.5, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
        (2.0, merge_pose(P_LUNGE_R, ARM_SWING_R)),
        (3.0, merge_pose(P_TOE_TAP_L, ARM_CLAP_HIGH)),
        (3.5, merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST)),
        (4.0, merge_pose(P_WHIP_OUT_L, ARM_OPEN)),
        (4.5, merge_pose(P_CROSS_L, ARM_X_LOCK)),
        (5.0, merge_pose(P_WHIP_OUT_R, ARM_OPEN)),
        (5.5, merge_pose(P_CROSS_R, ARM_CLAP_HIGH)),
        (6.0, merge_pose(P_HEEL_L, ARM_DISCO_L)),
        (6.5, merge_pose(P_HEEL_R, ARM_DISCO_R)),
        (7.0, merge_pose(P_JUMP_TUCK, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_SASS_L)),
    ], hold=0.24, overshoot=0.10))

    # 14. 脚跟脚尖放克 (Heel-Toe Funk — snappy alternating heel-digs & toe-taps on every '&'!)
    clips.append(build_combo_clip("heel_toe_funk", "脚跟脚尖放克", [
        (0.0, merge_pose(P_HEEL_L, ARM_PUMP_L)),
        (0.5, merge_pose(P_TOE_TAP_L, ARM_SASS_L)),
        (1.0, merge_pose(P_HEEL_R, ARM_PUMP_R)),
        (1.5, merge_pose(P_TOE_TAP_R, ARM_SASS_R)),
        (2.0, merge_pose(P_HEEL_L, ARM_DISCO_L)),
        (2.5, merge_pose(P_CROSS_L, ARM_CLAP_CHEST)),
        (3.0, merge_pose(P_HEEL_R, ARM_DISCO_R)),
        (3.5, merge_pose(P_CROSS_R, ARM_CLAP_HIGH)),
        (4.0, merge_pose(P_CHARLESTON_IN, ARM_ROBOT_A)),
        (4.5, merge_pose(P_CHARLESTON_OUT, ARM_ROBOT_B)),
        (5.0, merge_pose(P_KNEE_SNAP_L, ARM_PUMP_L)),
        (5.5, merge_pose(P_KNEE_SNAP_R, ARM_PUMP_R)),
        (6.0, merge_pose(P_KICK_SIDE_L, ARM_OPEN)),
        (6.5, merge_pose(P_BOUNCE_R, ARM_X_LOCK)),
        (7.0, merge_pose(P_KICK_SIDE_R, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST)),
    ], hold=0.20, overshoot=0.10))

    # 15. 旋风扫腿连击 (Windmill Sweep — dramatic circular leg arcs + lunge + jump!)
    clips.append(build_combo_clip("windmill_sweep", "旋风扫腿连击", [
        (0.0, merge_pose(P_WHIP_CROSS_L, ARM_SWING_R)),
        (0.5, merge_pose(P_KICK_HIGH_L, ARM_OPEN)),
        (1.0, merge_pose(P_KICK_SIDE_L, ARM_DISCO_R)),
        (1.5, merge_pose(P_LUNGE_L, ARM_LOW_DROP)),
        (2.0, merge_pose(P_WHIP_CROSS_R, ARM_SWING_L)),
        (2.5, merge_pose(P_KICK_HIGH_R, ARM_OPEN)),
        (3.0, merge_pose(P_KICK_SIDE_R, ARM_DISCO_L)),
        (3.5, merge_pose(P_LUNGE_R, ARM_LOW_DROP)),
        (4.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (4.5, with_yaw(merge_pose(P_KNEE_SNAP_L, ARM_OPEN), math.pi * 0.65)),
        (5.0, with_yaw(merge_pose(P_KICK_SIDE_R, ARM_HIGH_V), math.pi * 1.45)),
        (5.5, with_yaw(merge_pose(P_SQUAT, ARM_LOW_DROP), TAU)),
        (6.0, with_yaw(merge_pose(P_JUMP_SPLIT_L, ARM_HIGH_V), TAU)),
        (6.5, with_yaw(merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST), TAU)),
        (7.0, with_yaw(merge_pose(P_WHIP_OUT_L, ARM_DISCO_L), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_L, ARM_CLAP_HIGH), TAU)),
    ], hold=0.22, overshoot=0.10))

    # 16. 青春偶像元气舞 (Idol Energy — bright joyful hops, heart frame, kicks!)
    clips.append(build_combo_clip("idol_energy", "青春偶像元气舞", [
        (0.0, merge_pose(P_BOUNCE_L, ARM_HEART_FRAME)),
        (0.5, merge_pose(P_TOE_TAP_R, ARM_HIGH_V)),
        (1.0, merge_pose(P_BOUNCE_R, ARM_HEART_FRAME)),
        (1.5, merge_pose(P_TOE_TAP_L, ARM_HIGH_V)),
        (2.0, merge_pose(P_CROSS_L, ARM_CLAP_CHEST)),
        (2.5, merge_pose(P_KICK_HIGH_L, ARM_DISCO_R)),
        (3.0, merge_pose(P_CROSS_R, ARM_CLAP_CHEST)),
        (3.5, merge_pose(P_KICK_HIGH_R, ARM_DISCO_L)),
        (4.0, merge_pose(P_JUMP_TUCK, ARM_CLAP_HIGH)),
        (4.5, merge_pose(P_CHARLESTON_OUT, ARM_OPEN)),
        (5.0, merge_pose(P_WHIP_OUT_L, ARM_SASS_L)),
        (5.5, merge_pose(P_WHIP_OUT_R, ARM_SASS_R)),
        (6.0, merge_pose(P_LUNGE_L, ARM_VOGUE_L)),
        (6.5, merge_pose(P_LUNGE_R, ARM_VOGUE_R)),
        (7.0, merge_pose(P_JUMP_STAR, ARM_HIGH_V)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_HEART_FRAME)),
    ], hold=0.24, overshoot=0.11))

    # 17. 交叉滑步甩臂 (Cross Whip — brisk grapevine cross-steps + double-time forearm whips!)
    clips.append(build_combo_clip("cross_whip", "交叉滑步甩臂", [
        (0.0, merge_pose(P_CROSS_L, ARM_SWING_L)),
        (0.5, merge_pose(P_LUNGE_R, ARM_SWING_R)),
        (1.0, merge_pose(P_CROSS_R, ARM_SWING_R)),
        (1.5, merge_pose(P_LUNGE_L, ARM_SWING_L)),
        (2.0, merge_pose(P_KNEE_SNAP_L, ARM_X_LOCK)),
        (2.5, merge_pose(P_WHIP_OUT_L, ARM_OPEN)),
        (3.0, merge_pose(P_KNEE_SNAP_R, ARM_X_LOCK)),
        (3.5, merge_pose(P_WHIP_OUT_R, ARM_CLAP_HIGH)),
        (4.0, with_yaw(merge_pose(P_CROSS_L, ARM_PUMP_L), math.pi * 0.5)),
        (4.5, with_yaw(merge_pose(P_SQUAT, ARM_LOW_DROP), math.pi)),
        (5.0, with_yaw(merge_pose(P_KICK_HIGH_L, ARM_HIGH_V), math.pi)),
        (5.5, with_yaw(merge_pose(P_CROSS_R, ARM_X_LOCK), math.pi * 1.5)),
        (6.0, with_yaw(merge_pose(P_LUNGE_L, ARM_DISCO_L), TAU)),
        (6.5, with_yaw(merge_pose(P_HEEL_R, ARM_CLAP_CHEST), TAU)),
        (7.0, with_yaw(merge_pose(P_KICK_SIDE_R, ARM_HIGH_V), TAU)),
        (7.5, with_yaw(merge_pose(P_BOUNCE_L, ARM_SASS_R), TAU)),
    ], hold=0.22, overshoot=0.10))

    # 18. 魔鬼步伐踩点 (C-Walk Groove — snappy heel-toe V-steps + cool swagger!)
    clips.append(build_combo_clip("cwalk_groove", "魔鬼步伐踩点", [
        (0.0, merge_pose(P_HEEL_L, ARM_SWING_L)),
        (0.5, merge_pose(P_CHARLESTON_IN, ARM_X_LOCK)),
        (1.0, merge_pose(P_HEEL_R, ARM_SWING_R)),
        (1.5, merge_pose(P_CHARLESTON_OUT, ARM_OPEN)),
        (2.0, merge_pose(P_CROSS_L, ARM_PUMP_L)),
        (2.5, merge_pose(P_HEEL_R, ARM_PUMP_R)),
        (3.0, merge_pose(P_CROSS_R, ARM_PUMP_R)),
        (3.5, merge_pose(P_HEEL_L, ARM_PUMP_L)),
        (4.0, merge_pose(P_RUNMAN_SPLIT_L, ARM_SWING_R)),
        (4.5, merge_pose(P_TOE_TAP_R, ARM_SASS_R)),
        (5.0, merge_pose(P_RUNMAN_SPLIT_R, ARM_SWING_L)),
        (5.5, merge_pose(P_TOE_TAP_L, ARM_SASS_L)),
        (6.0, merge_pose(P_SQUAT, ARM_ROBOT_A)),
        (6.5, merge_pose(P_BOUNCE_R, ARM_ROBOT_B)),
        (7.0, merge_pose(P_KICK_HIGH_L, ARM_DISCO_L)),
        (7.5, merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST)),
    ], hold=0.24, overshoot=0.09))

    # 19. 终极炫舞·凌空一字 (Finish Sky Flare — explosive aerial star-split + spin + stomp!)
    clips.append(build_combo_clip("finish_flare", "终极炫舞·凌空一字", [
        (0.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (0.5, merge_pose(P_JUMP_STAR, ARM_HIGH_V)),
        (1.25, merge_pose(P_SQUAT, ARM_LOW_DROP)),
        (1.75, merge_pose(P_KICK_HIGH_L, ARM_DISCO_R)),
        (2.25, merge_pose(P_KICK_HIGH_R, ARM_DISCO_L)),
        (3.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (3.5, with_yaw(merge_pose(P_JUMP_SPLIT_L, ARM_HIGH_V), math.pi)),
        (4.25, with_yaw(merge_pose(P_SQUAT, ARM_CLAP_CHEST), TAU)),
        (4.75, with_yaw(merge_pose(P_WHIP_OUT_L, ARM_VOGUE_L), TAU)),
        (5.25, with_yaw(merge_pose(P_WHIP_OUT_R, ARM_VOGUE_R), TAU)),
        (6.0, with_yaw(merge_pose(P_SQUAT, ARM_LOW_DROP), TAU)),
        (6.6, with_yaw(merge_pose(P_JUMP_STAR, ARM_HIGH_V), TAU)),
        (7.25, with_yaw(merge_pose(P_LUNGE_L, ARM_DISCO_L), TAU)),
        (7.75, with_yaw(merge_pose(P_BOUNCE_R, ARM_HIGH_V), TAU)),
    ], hold=0.18, overshoot=0.12))

    # 20. 终极炫舞·飓风连转 (Finish Storm 360 — 4-hit pose flash + turbo 720 spin + drop freeze!)
    clips.append(build_combo_clip("finish_storm", "终极炫舞·飓风连转", [
        (0.0, merge_pose(P_LUNGE_L, ARM_VOGUE_L)),
        (0.5, merge_pose(P_LUNGE_R, ARM_VOGUE_R)),
        (1.0, merge_pose(P_KICK_SIDE_L, ARM_DISCO_L)),
        (1.5, merge_pose(P_KICK_SIDE_R, ARM_DISCO_R)),
        (2.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (2.5, with_yaw(merge_pose(P_JUMP_TUCK, ARM_CLAP_HIGH), math.pi)),
        (3.25, with_yaw(merge_pose(P_BOUNCE_L, ARM_OPEN), TAU)),
        (4.0, with_yaw(merge_pose(P_KNEE_SNAP_L, ARM_X_LOCK), TAU + math.pi * 0.9)),
        (4.75, with_yaw(merge_pose(P_JUMP_SPLIT_R, ARM_HIGH_V), TAU * 2.0)),
        (5.5, with_yaw(merge_pose(P_SQUAT, ARM_LOW_DROP), TAU * 2.0)),
        (6.0, with_yaw(merge_pose(P_WHIP_OUT_L, ARM_PUMP_L), TAU * 2.0)),
        (6.5, with_yaw(merge_pose(P_WHIP_OUT_R, ARM_PUMP_R), TAU * 2.0)),
        (7.0, with_yaw(merge_pose(P_JUMP_STAR, ARM_HIGH_V), TAU * 2.0)),
        (7.5, with_yaw(merge_pose(P_LUNGE_R, ARM_SASS_R), TAU * 2.0)),
    ], hold=0.18, overshoot=0.11))

    # 21. 动感律动待机 (Groove — lively bouncy intro groove with crisp heel-taps & claps!)
    clips.append(build_combo_clip("groove", "动感律动待机", [
        (0.0, merge_pose(P_BOUNCE_L, ARM_PUMP_L)),
        (1.0, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
        (2.0, merge_pose(P_TOE_TAP_L, ARM_SWING_L)),
        (3.0, merge_pose(P_BOUNCE_L, ARM_CLAP_CHEST)),
        (4.0, merge_pose(P_BOUNCE_R, ARM_PUMP_R)),
        (5.0, merge_pose(P_BOUNCE_L, ARM_CLAP_HIGH)),
        (6.0, merge_pose(P_TOE_TAP_R, ARM_SWING_R)),
        (7.0, merge_pose(P_BOUNCE_R, ARM_CLAP_CHEST)),
    ], hold=0.26, overshoot=0.09))

    # 22. 舞台谢幕庆功舞 (Victory — celebratory jumps, 360 spin, claps & proud V-pose!)
    clips.append(build_combo_clip("victory", "舞台谢幕庆功舞", [
        (0.0, merge_pose(P_BOUNCE_L, ARM_HIGH_V)),
        (0.75, merge_pose(P_JUMP_TUCK, ARM_CLAP_HIGH)),
        (1.5, merge_pose(P_LUNGE_R, ARM_DISCO_R)),
        (2.25, with_yaw(merge_pose(P_BOUNCE_L, ARM_OPEN), math.pi)),
        (3.0, with_yaw(merge_pose(P_TOE_TAP_L, ARM_HEART_FRAME), TAU)),
        (4.0, with_yaw(merge_pose(P_KICK_HIGH_L, ARM_HIGH_V), TAU)),
        (5.0, with_yaw(merge_pose(P_BOUNCE_R, ARM_CLAP_HIGH), TAU)),
        (6.0, with_yaw(merge_pose(P_JUMP_STAR, ARM_HIGH_V), TAU)),
        (7.0, with_yaw(merge_pose(P_LUNGE_L, ARM_DISCO_L), TAU)),
    ], hold=0.26, overshoot=0.10))

    # 23. 俏皮滑步救场 (Stumble — quick comedic slip & cool recovery!)
    clips.append(build_combo_clip("stumble", "俏皮滑步救场", [
        (0.0, merge_pose(P_CROSS_L, {"chest_pitch": 0.28, "chest_roll": -0.24, "wrist_l": [0.50, 0.22, 0.16], "wrist_r": [-0.46, 0.30, -0.08]})),
        (1.0, merge_pose(P_LUNGE_R, {"chest_pitch": -0.16, "chest_roll": 0.22, "wrist_l": [0.46, 0.34, 0.10], "wrist_r": [-0.52, 0.14, 0.20]})),
        (2.0, merge_pose(P_SQUAT, ARM_X_LOCK)),
        (3.0, merge_pose(P_BOUNCE_L, ARM_SASS_L)),
    ], total_beats=4.0, hold=0.22, overshoot=0.08))

    return clips


def main():
    out_path = Path(__file__).resolve().parent.parent / "assets" / "dance.json"
    out_path.parent.mkdir(parents=True, exist_ok=True)
    clips = build_all_clips()
    pack = {
        "version": 1,
        "rig": {
            "names": NAMES,
            "parents": PARENTS,
            "lengths": LENGTHS,
        },
        "clips": clips,
    }
    out_path.write_text(json.dumps(pack, ensure_ascii=False, separators=(",", ":")), encoding="utf-8")
    print(f"Wrote {len(clips)} snappy dance combo clips to {out_path} ({out_path.stat().st_size / 1024:.1f} KB)")


if __name__ == "__main__":
    main()
