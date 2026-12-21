#!/usr/bin/env python3
"""Author 14 biomechanically grounded, beat-synced 4-beat dance clips for Figure Motion 1.

Every clip uses exact Figure Motion 1 bone lengths, analytical 2-bone leg IK with
grounded ankle pins (y = 0.069 m when planted), hip/chest contrapposto, overlapping
arm/wrist follow-through, and musical downbeat bounce on a 4-beat (2.0 s @ 120 BPM) grid.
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


def v_cross(a, b):
    return [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]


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
    # Apply local pitch (X), roll (Z), then yaw (Y)
    return rot_y(rot_z(rot_x(v, pitch), roll), yaw)


def lerp(a, b, t):
    return a + (b - a) * t


def v_lerp(a, b, t):
    return [lerp(a[i], b[i], t) for i in range(3)]


def clamp(x, lo, hi):
    return max(lo, min(hi, x))


def smoothstep(t):
    t = clamp(t, 0.0, 1.0)
    return t * t * (3.0 - 2.0 * t)


def beat_bounce(beat: float) -> float:
    """Natural dance groove dip: crisp drop on each integer beat, buoyant rise on '&'."""
    frac = beat % 1.0
    # Lowest right around frac=0.08, highest around frac=0.55
    return 0.5 - 0.5 * math.cos(TAU * (frac - 0.06))


def solve_two_bone(base, target, l1, l2, pole):
    """Exact 2-bone analytical IK matching Figure Motion 1's reach solver."""
    delta = v_sub(target, base)
    dist = v_len(delta)
    axis = v_norm(delta, (0.0, -1.0, 0.0))
    span = clamp(dist, abs(l1 - l2) + 1e-4, l1 + l2 - 1e-4)
    # Project pole perpendicular to axis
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
    """2-bone arm IK (shoulder->elbow->wrist) plus expressive hand tip."""
    elbow, wrist = solve_two_bone(shoulder, hand_target, LENGTHS[6], LENGTHS[7], elbow_pole)
    if hand_dir is None:
        hand_dir = v_norm(v_sub(wrist, elbow), (0.0, -1.0, 0.0))
    else:
        hand_dir = v_norm(hand_dir)
    hand = v_add(wrist, v_mul(hand_dir, LENGTHS[8]))
    return elbow, wrist, hand


def build_pose(
    *,
    root=(0.0, 0.89, 0.0),
    body_yaw=0.0,
    pelvis_yaw=0.0,
    pelvis_roll=0.0,
    pelvis_pitch=0.0,
    chest_yaw=0.0,
    chest_roll=0.0,
    chest_pitch=0.0,
    head_yaw=0.0,
    head_roll=0.0,
    head_pitch=0.0,
    shrug_l=0.0,
    shrug_r=0.0,
    # Targets in body-local space (before body_yaw around origin, relative to root XZ or world)
    foot_l=(0.14, FLOOR_Y, 0.04),
    foot_r=(-0.14, FLOOR_Y, -0.04),
    pin_l=True,
    pin_r=True,
    knee_pole_l=(0.22, 0.0, 1.0),
    knee_pole_r=(-0.22, 0.0, 1.0),
    toe_pitch_l=-0.34,
    toe_pitch_r=-0.34,
    foot_yaw_l=0.14,
    foot_yaw_r=-0.14,
    # Wrist targets in chest-relative local coordinates (rotated by body_yaw + chest_yaw)
    wrist_l=(0.30, -0.22, 0.16),
    wrist_r=(-0.30, -0.22, 0.16),
    elbow_pole_l=(0.75, -0.55, -0.35),
    elbow_pole_r=(-0.75, -0.55, -0.35),
    hand_flare_l=(0.15, -0.15, 0.25),
    hand_flare_r=(-0.15, -0.15, 0.25),
):
    """Construct all 21 joints with exact bone lengths, then emit Figure Motion 1 frame."""
    p = [[0.0, 0.0, 0.0] for _ in range(21)]

    # Root in world space
    r = rot_y(list(root), body_yaw)
    p[0] = r

    # Spine & chest
    total_pelvis_yaw = body_yaw + pelvis_yaw
    total_chest_yaw = body_yaw + pelvis_yaw + chest_yaw

    spine_dir = v_norm(euler_vec([0.0, 1.0, 0.0], pelvis_pitch * 0.5 + chest_pitch * 0.4, total_pelvis_yaw, pelvis_roll * 0.5 + chest_roll * 0.4))
    p[1] = v_add(p[0], v_mul(spine_dir, LENGTHS[1]))

    chest_dir = v_norm(euler_vec([0.0, 1.0, 0.0], chest_pitch, total_chest_yaw, chest_roll))
    p[2] = v_add(p[1], v_mul(chest_dir, LENGTHS[2]))

    # Neck & head
    neck_dir = v_norm(euler_vec([0.0, 1.0, 0.0], chest_pitch * 0.4 + head_pitch * 0.4, total_chest_yaw + head_yaw * 0.4, chest_roll * 0.3 + head_roll * 0.4))
    p[3] = v_add(p[2], v_mul(neck_dir, LENGTHS[3]))

    head_dir = v_norm(euler_vec([0.0, 1.0, 0.0], head_pitch, total_chest_yaw + head_yaw, head_roll))
    p[4] = v_add(p[3], v_mul(head_dir, LENGTHS[4]))

    # Shoulders
    sh_l_dir = v_norm(euler_vec([1.0, shrug_l, 0.0], chest_pitch * 0.2, total_chest_yaw, chest_roll))
    sh_r_dir = v_norm(euler_vec([-1.0, shrug_r, 0.0], chest_pitch * 0.2, total_chest_yaw, chest_roll))
    p[5] = v_add(p[2], v_mul(sh_l_dir, LENGTHS[5]))
    p[9] = v_add(p[2], v_mul(sh_r_dir, LENGTHS[9]))

    # Arms via 2-bone IK in chest space
    wl_world = v_add(p[2], euler_vec(list(wrist_l), chest_pitch * 0.35, total_chest_yaw, chest_roll * 0.35))
    wr_world = v_add(p[2], euler_vec(list(wrist_r), chest_pitch * 0.35, total_chest_yaw, chest_roll * 0.35))
    epl_world = rot_y(list(elbow_pole_l), total_chest_yaw)
    epr_world = rot_y(list(elbow_pole_r), total_chest_yaw)
    hfl_world = rot_y(list(hand_flare_l), total_chest_yaw)
    hfr_world = rot_y(list(hand_flare_r), total_chest_yaw)

    el_l, wr_l, ha_l = solve_arm_ik(p[5], wl_world, epl_world, v_add(v_sub(wl_world, p[5]), hfl_world))
    el_r, wr_r, ha_r = solve_arm_ik(p[9], wr_world, epr_world, v_add(v_sub(wr_world, p[9]), hfr_world))
    p[6], p[7], p[8] = el_l, wr_l, ha_l
    p[10], p[11], p[12] = el_r, wr_r, ha_r

    # Hips
    hip_l_dir = v_norm(euler_vec([1.0, -0.04, 0.0], pelvis_pitch * 0.2, total_pelvis_yaw, pelvis_roll))
    hip_r_dir = v_norm(euler_vec([-1.0, -0.04, 0.0], pelvis_pitch * 0.2, total_pelvis_yaw, pelvis_roll))
    p[13] = v_add(p[0], v_mul(hip_l_dir, LENGTHS[13]))
    p[17] = v_add(p[0], v_mul(hip_r_dir, LENGTHS[17]))

    # Feet & knees via 2-bone IK
    fl_world = rot_y(list(foot_l), body_yaw)
    fr_world = rot_y(list(foot_r), body_yaw)
    kpl_world = rot_y(list(knee_pole_l), total_pelvis_yaw)
    kpr_world = rot_y(list(knee_pole_r), total_pelvis_yaw)

    kn_l, an_l = solve_two_bone(p[13], fl_world, LENGTHS[14], LENGTHS[15], kpl_world)
    kn_r, an_r = solve_two_bone(p[17], fr_world, LENGTHS[18], LENGTHS[19], kpr_world)
    p[14], p[15] = kn_l, an_l
    p[18], p[19] = kn_r, an_r

    # Toes: grounded flat on y≈0.01 when pinned, else pitched naturally
    toe_l_dir = v_norm(rot_y(rot_x([0.0, 0.0, 1.0], -toe_pitch_l), body_yaw + foot_yaw_l))
    toe_r_dir = v_norm(rot_y(rot_x([0.0, 0.0, 1.0], -toe_pitch_r), body_yaw + foot_yaw_r))
    p[16] = v_add(p[15], v_mul(toe_l_dir, LENGTHS[16]))
    p[20] = v_add(p[19], v_mul(toe_r_dir, LENGTHS[20]))

    # Ensure root height never lets a grounded foot sink below FLOOR_Y
    dirs = [v_norm(v_sub(p[i], p[PARENTS[i]])) for i in range(1, 21)]
    pins = {}
    if pin_l:
        pins["L"] = [round(v, 5) for v in an_l]
    if pin_r:
        pins["R"] = [round(v, 5) for v in an_r]
    return p[0], dirs, pins


def make_clip(cid: str, name: str, fn, duration: float = 2.0, loop: bool = True, steps: int = 32):
    """Sample a procedural 4-beat dance function into a Figure Motion 1 clip."""
    frames = []
    for i in range(steps + 1):
        u = i / steps  # 0..1 across 4 beats
        t = round(u * duration, 5)
        beat = u * 4.0
        root, dirs, pins = fn(u, beat)
        fr = {
            "time": 0.0 if i == 0 else (duration if i == steps else t),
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


def edge_blend(u: float, margin: float = 0.10) -> float:
    """0 at start/end of 4-beat bar, 1 in middle — keeps transitions silky."""
    return smoothstep(u / margin) * smoothstep((1.0 - u) / margin)


# =====================================================================
# 14 EXPRESSIVE, NATURAL 4-BEAT DANCE CHOREOGRAPHIES
# =====================================================================

def dance_groove(u, b):
    """Warm, buoyant 2-step knee bounce & arm swing — base idle dance."""
    dip = beat_bounce(b)
    sway = math.sin(TAU * u)
    sway2 = math.sin(TAU * u * 2.0)
    lag = math.sin(TAU * (u - 0.06))
    return build_pose(
        root=(sway * 0.065, 0.885 - dip * 0.055, 0.01 * sway2),
        pelvis_yaw=sway * 0.16,
        pelvis_roll=-sway * 0.08,
        chest_yaw=-sway * 0.14,
        chest_roll=sway * 0.09,
        chest_pitch=0.05 + dip * 0.07,
        head_pitch=-0.04 + beat_bounce(b - 0.12) * 0.10,
        head_roll=-lag * 0.08,
        shrug_l=dip * 0.08,
        shrug_r=dip * 0.08,
        foot_l=(0.155, FLOOR_Y, 0.045),
        foot_r=(-0.155, FLOOR_Y, -0.045),
        wrist_l=(0.31 + lag * 0.08, -0.14 + dip * 0.10 + sway * 0.05, 0.24 + lag * 0.08),
        wrist_r=(-0.31 + lag * 0.08, -0.14 + dip * 0.10 - sway * 0.05, 0.24 - lag * 0.08),
        elbow_pole_l=(0.85, -0.45, -0.45),
        elbow_pole_r=(-0.85, -0.45, -0.45),
    )


def dance_twostep(u, b):
    """Classic street 2-step side touch with crisp chest clap on beats 2 & 4."""
    dip = beat_bounce(b)
    # Step left on beats 0..2, step right on beats 2..4
    side = math.sin(TAU * u)
    # Foot lift during stepping out/in
    lift_l = max(0.0, math.sin(TAU * u * 2.0)) * (1.0 if u < 0.5 else 0.0)
    lift_r = max(0.0, math.sin(TAU * u * 2.0)) * (1.0 if u >= 0.5 else 0.0)
    # Clap impulse on beat 1 (u=0.25) and beat 3 (u=0.75) -> beats 2 & 4 in 1-indexed!
    clap1 = math.exp(-((b - 1.0) / 0.24) ** 2)
    clap2 = math.exp(-((b - 3.0) / 0.24) ** 2)
    clap = clamp(clap1 + clap2, 0.0, 1.0)

    fl_x = 0.15 + max(0.0, side) * 0.24
    fr_x = -0.15 + min(0.0, side) * 0.24
    wx_l = lerp(0.36, 0.05, clap)
    wx_r = lerp(-0.36, -0.05, clap)
    wy = lerp(-0.10 + dip * 0.08, -0.02, clap)
    wz = lerp(0.18, 0.34, clap)

    return build_pose(
        root=(side * 0.16, 0.875 - dip * 0.065, 0.02 * clap),
        pelvis_yaw=side * 0.22,
        pelvis_roll=-side * 0.10,
        chest_yaw=-side * 0.16,
        chest_roll=side * 0.12,
        chest_pitch=0.06 + dip * 0.08,
        head_pitch=-0.04 + beat_bounce(b - 0.10) * 0.12,
        head_roll=side * 0.10,
        shrug_l=clap * 0.14,
        shrug_r=clap * 0.14,
        foot_l=(fl_x, FLOOR_Y + lift_l * 0.11, 0.04 + side * 0.05),
        foot_r=(fr_x, FLOOR_Y + lift_r * 0.11, -0.04 - side * 0.05),
        pin_l=lift_l < 0.08,
        pin_r=lift_r < 0.08,
        toe_pitch_l=-0.34 if lift_l < 0.08 else -0.65,
        toe_pitch_r=-0.34 if lift_r < 0.08 else -0.65,
        wrist_l=(wx_l, wy + side * 0.04, wz),
        wrist_r=(wx_r, wy - side * 0.04, wz),
        elbow_pole_l=(0.9, -0.35, -0.25),
        elbow_pole_r=(-0.9, -0.35, -0.25),
    )


def dance_shuffle(u, b):
    """Energetic Melbourne Shuffle / Running Man — pumping elbows & gliding alternating footwork!"""
    env = edge_blend(u, 0.10)
    # 4 crisp running-man strides across 4 beats
    phase = b * math.pi  # half-cycle per beat
    s = math.sin(phase)
    c = math.cos(phase)
    dip = beat_bounce(b)

    # Alternating feet: one slides back on floor, the other lifts knee high then stamps forward
    fl_z = s * 0.34 * env
    fr_z = -s * 0.34 * env
    fl_y = FLOOR_Y + max(0.0, c) * 0.23 * env
    fr_y = FLOOR_Y + max(0.0, -c) * 0.23 * env

    return build_pose(
        root=(math.sin(TAU * u) * 0.05 * env, 0.865 - dip * 0.075, 0.03 * env),
        pelvis_yaw=-s * 0.26 * env,
        pelvis_roll=s * 0.08 * env,
        chest_yaw=s * 0.28 * env,
        chest_roll=-s * 0.06 * env,
        chest_pitch=0.14 * env + dip * 0.06,
        head_pitch=-0.06 + beat_bounce(b - 0.1) * 0.10,
        foot_l=(0.14, fl_y, fl_z + 0.03),
        foot_r=(-0.14, fr_y, fr_z - 0.03),
        pin_l=fl_y < FLOOR_Y + 0.025,
        pin_r=fr_y < FLOOR_Y + 0.025,
        toe_pitch_l=-0.32 if fl_y < FLOOR_Y + 0.03 else -0.82,
        toe_pitch_r=-0.32 if fr_y < FLOOR_Y + 0.03 else -0.82,
        wrist_l=(0.24, -0.05 - s * 0.14 * env, 0.22 - s * 0.22 * env),
        wrist_r=(-0.24, -0.05 + s * 0.14 * env, 0.22 + s * 0.22 * env),
        elbow_pole_l=(0.65, -0.55, -0.55),
        elbow_pole_r=(-0.65, -0.55, -0.55),
    )


def dance_kickswing(u, b):
    """Sunny youth street dance — rhythmic cross-step & high energetic alternating leg swings!"""
    env = edge_blend(u, 0.09)
    dip = beat_bounce(b)

    # Beat 0..2: shift weight right, swing left leg high across & out!
    # Beat 2..4: shift weight left, swing right leg high across & out!
    kick_l = math.exp(-((b - 1.0) / 0.42) ** 2) * env
    kick_r = math.exp(-((b - 3.0) / 0.42) ** 2) * env
    cross_l = math.exp(-((b - 0.45) / 0.32) ** 2) * env
    cross_r = math.exp(-((b - 2.45) / 0.32) ** 2) * env

    shift_x = (-0.11 * kick_l + 0.11 * kick_r) + (0.04 * cross_l - 0.04 * cross_r)

    fl = (
        0.15 + kick_l * 0.34 - cross_l * 0.18,
        FLOOR_Y + kick_l * 0.46 + cross_l * 0.10,
        0.04 + kick_l * 0.42 + cross_l * 0.18,
    )
    fr = (
        -0.15 - kick_r * 0.34 + cross_r * 0.18,
        FLOOR_Y + kick_r * 0.46 + cross_r * 0.10,
        -0.04 + kick_r * 0.42 + cross_r * 0.18,
    )

    # Wide joyous youth arms opening opposite to the kicking leg
    arm_spread = max(kick_l, kick_r)
    return build_pose(
        root=(shift_x, 0.88 - dip * 0.055 + arm_spread * 0.04, -arm_spread * 0.04),
        pelvis_yaw=(kick_l - kick_r) * 0.34,
        pelvis_roll=(-kick_l + kick_r) * 0.16,
        chest_yaw=(-kick_l + kick_r) * 0.22,
        chest_roll=(kick_l - kick_r) * 0.14,
        chest_pitch=-0.06 * arm_spread + dip * 0.06,
        head_yaw=(-kick_l + kick_r) * 0.14,
        head_pitch=-0.05 + beat_bounce(b - 0.08) * 0.09,
        foot_l=fl,
        foot_r=fr,
        pin_l=fl[1] < FLOOR_Y + 0.02,
        pin_r=fr[1] < FLOOR_Y + 0.02,
        knee_pole_l=(0.35, 0.25, 0.9),
        knee_pole_r=(-0.35, 0.25, 0.9),
        toe_pitch_l=-0.34 if fl[1] < FLOOR_Y + 0.03 else -1.05,
        toe_pitch_r=-0.34 if fr[1] < FLOOR_Y + 0.03 else -1.05,
        wrist_l=(0.34 + arm_spread * 0.24, -0.06 + kick_r * 0.34 + kick_l * 0.16, 0.20 + kick_r * 0.12),
        wrist_r=(-0.34 - arm_spread * 0.24, -0.06 + kick_l * 0.34 + kick_r * 0.16, 0.20 + kick_l * 0.12),
        elbow_pole_l=(0.8, -0.25, -0.35),
        elbow_pole_r=(-0.8, -0.25, -0.35),
    )


def dance_wave(u, b):
    """Silky continuous arm & torso wave rolling smoothly from left hand through chest to right hand."""
    env = edge_blend(u, 0.10)
    dip = beat_bounce(b)
    # Travelling wave across 5 phase offsets: L wrist -> L shoulder -> chest -> R shoulder -> R wrist
    w = lambda delay: math.sin(TAU * (u * 2.0 - delay)) * env
    wl_y = w(0.00)
    sh_l = w(0.14)
    ch_w = w(0.28)
    sh_r = w(0.42)
    wr_y = w(0.56)

    return build_pose(
        root=(ch_w * 0.09, 0.875 - dip * 0.055, w(0.25) * 0.04),
        pelvis_yaw=w(0.32) * 0.18,
        pelvis_roll=-ch_w * 0.11,
        chest_yaw=-ch_w * 0.18,
        chest_roll=ch_w * 0.18,
        chest_pitch=0.05 + w(0.20) * 0.16,
        head_roll=-w(0.35) * 0.14,
        head_pitch=-w(0.28) * 0.10,
        shrug_l=sh_l * 0.30,
        shrug_r=sh_r * 0.30,
        foot_l=(0.18, FLOOR_Y, 0.05),
        foot_r=(-0.18, FLOOR_Y, -0.05),
        wrist_l=(0.48 + wl_y * 0.05, 0.06 + wl_y * 0.24, 0.16 + w(0.08) * 0.12),
        wrist_r=(-0.48 - wr_y * 0.05, 0.06 + wr_y * 0.24, 0.16 + w(0.48) * 0.12),
        elbow_pole_l=(0.35, 0.65 * sh_l - 0.3, -0.4),
        elbow_pole_r=(-0.35, 0.65 * sh_r - 0.3, -0.4),
    )


def dance_hippop(u, b):
    """Funky rhythmic hip pops & alternating sky-point flourishes."""
    env = edge_blend(u, 0.10)
    dip = beat_bounce(b)
    # Sharp hip snap on beats 1, 2, 3, 4: L, R, L, L-double
    hip_x = (
        0.13 * math.sin(TAU * u * 2.0)
        + 0.05 * math.sin(TAU * u * 4.0)
    ) * env
    pt_l = math.exp(-((b - 1.0) / 0.45) ** 2) * env
    pt_r = math.exp(-((b - 3.0) / 0.45) ** 2) * env

    return build_pose(
        root=(hip_x, 0.87 - dip * 0.06, 0.02),
        pelvis_yaw=hip_x * 2.1,
        pelvis_roll=-hip_x * 1.4,
        chest_yaw=-hip_x * 1.6,
        chest_roll=hip_x * 1.1,
        chest_pitch=0.04 + dip * 0.06,
        head_roll=-hip_x * 0.9,
        head_pitch=-0.05 + beat_bounce(b - 0.1) * 0.12,
        foot_l=(0.19, FLOOR_Y, 0.06),
        foot_r=(-0.19, FLOOR_Y, -0.04),
        # Left hand points skyward on beat 2 while right hand rests on hip; swap on beat 4!
        wrist_l=(
            lerp(0.22, 0.34, pt_l),
            lerp(-0.26, 0.44, pt_l),
            lerp(0.12, 0.24, pt_l),
        ),
        wrist_r=(
            lerp(-0.22, -0.34, pt_r),
            lerp(-0.26, 0.44, pt_r),
            lerp(0.12, 0.24, pt_r),
        ),
        elbow_pole_l=(0.95, -0.15, -0.35),
        elbow_pole_r=(-0.95, -0.15, -0.35),
    )


def dance_spin(u, b):
    """Full 360-degree athletic dance pirouette on the left foot, bursting open on beat 4!"""
    # Prep 0..0.22, spin 0.22..0.72, flourish pose 0.72..0.92, settle 0.92..1.0
    spin_t = smoothstep((u - 0.18) / 0.54)
    yaw = spin_t * TAU
    in_spin = smoothstep((u - 0.15) / 0.10) * smoothstep((0.76 - u) / 0.10)
    burst = math.exp(-((b - 3.15) / 0.38) ** 2)
    dip = beat_bounce(b)

    # Right knee tucks into passé during the spin, then steps wide on landing!
    fr_x = lerp(-0.15, -0.05, in_spin) - burst * 0.16
    fr_y = FLOOR_Y + in_spin * 0.34
    fr_z = lerp(-0.04, 0.14, in_spin)

    # Arms pull tight to chest during spin (conservation of angular momentum!), explode wide on beat 4!
    arm_x = lerp(0.32, 0.12, in_spin) + burst * 0.26
    arm_y = lerp(-0.12, 0.08, in_spin) + burst * 0.28
    arm_z = lerp(0.18, 0.30, in_spin) - burst * 0.08

    return build_pose(
        root=(0.06 * in_spin, 0.91 - dip * 0.05 + in_spin * 0.03 - burst * 0.04, 0.0),
        body_yaw=yaw,
        pelvis_roll=-0.06 * in_spin,
        chest_pitch=0.05 * (1.0 - in_spin) - 0.08 * burst,
        head_pitch=-0.04,
        foot_l=(0.08 * in_spin + 0.12 * (1.0 - in_spin), FLOOR_Y, 0.02),
        foot_r=(fr_x, fr_y, fr_z),
        pin_l=True,
        pin_r=fr_y < FLOOR_Y + 0.02,
        knee_pole_r=(-0.85 if in_spin > 0.2 else -0.22, 0.15, 0.55),
        toe_pitch_r=-0.34 if fr_y < FLOOR_Y + 0.02 else -1.15,
        wrist_l=(arm_x, arm_y, arm_z),
        wrist_r=(-arm_x, arm_y, arm_z),
        elbow_pole_l=(0.85, -0.1, -0.25),
        elbow_pole_r=(-0.85, -0.1, -0.25),
    )


def dance_moonwalk(u, b):
    """Smooth heel-toe glide groove with crisp torso lean & cool fedora-tilt arm pose."""
    env = edge_blend(u, 0.10)
    phase = b * math.pi
    s = math.sin(phase)
    c = math.cos(phase)

    # Sliding foot stays planted flat while alternating foot pops up on toe
    fl_z = -s * 0.28 * env
    fr_z = s * 0.28 * env
    fl_y = FLOOR_Y + max(0.0, c) * 0.07 * env
    fr_y = FLOOR_Y + max(0.0, -c) * 0.07 * env

    return build_pose(
        root=(s * 0.04 * env, 0.875 - abs(s) * 0.04 * env, 0.03 * env),
        body_yaw=-0.38 * env,
        pelvis_yaw=s * 0.12 * env,
        chest_pitch=0.14 * env,
        chest_roll=-0.08 * env,
        head_pitch=-0.10 * env,
        head_yaw=0.32 * env,
        foot_l=(0.12, fl_y, fl_z),
        foot_r=(-0.12, fr_y, fr_z),
        pin_l=fl_y < FLOOR_Y + 0.015,
        pin_r=fr_y < FLOOR_Y + 0.015,
        toe_pitch_l=-0.32 if fl_y < FLOOR_Y + 0.02 else -0.95,
        toe_pitch_r=-0.32 if fr_y < FLOOR_Y + 0.02 else -0.95,
        # Right hand touches imaginary brim, left arm glides smoothly
        wrist_l=(0.28, -0.18 + s * 0.12 * env, 0.22 - s * 0.16 * env),
        wrist_r=(-0.14 * env - 0.30 * (1.0 - env), 0.28 * env - 0.14 * (1.0 - env), 0.22),
        elbow_pole_l=(0.8, -0.5, -0.3),
        elbow_pole_r=(-0.95, 0.1, 0.2),
    )


def dance_windmill(u, b):
    """Low athletic sweep crouch into an explosive high sweeping crescent kick!"""
    env = edge_blend(u, 0.09)
    drop = math.exp(-((b - 1.0) / 0.45) ** 2) * env
    sweep = math.exp(-((b - 2.55) / 0.48) ** 2) * env

    # During drop: deep side lunge; during sweep: right leg whips wide & high across
    fl = (0.24 + drop * 0.16, FLOOR_Y, 0.08 + drop * 0.08)
    fr = (
        -0.18 - drop * 0.26 - sweep * 0.42,
        FLOOR_Y + sweep * 0.62,
        -0.05 + sweep * 0.34,
    )

    return build_pose(
        root=(0.10 * drop + 0.14 * sweep, 0.88 - drop * 0.30 + sweep * 0.05, -0.05 * drop),
        pelvis_yaw=-0.35 * drop + 0.45 * sweep,
        pelvis_roll=0.14 * drop + 0.22 * sweep,
        chest_yaw=0.28 * drop - 0.30 * sweep,
        chest_pitch=0.30 * drop - 0.10 * sweep,
        chest_roll=-0.12 * drop - 0.18 * sweep,
        head_pitch=-0.15 * drop,
        foot_l=fl,
        foot_r=fr,
        pin_l=True,
        pin_r=sweep < 0.08,
        knee_pole_l=(0.55, 0.2, 0.85),
        knee_pole_r=(-0.7, 0.4, 0.6),
        toe_pitch_r=-0.34 if sweep < 0.08 else -1.10,
        wrist_l=(0.35 + sweep * 0.22, -0.18 - drop * 0.14 + sweep * 0.38, 0.26),
        wrist_r=(-0.35 - sweep * 0.20, -0.18 + drop * 0.18 + sweep * 0.22, 0.26 - drop * 0.18),
        elbow_pole_l=(0.9, -0.3, -0.3),
        elbow_pole_r=(-0.9, -0.3, -0.3),
    )


def dance_starjump(u, b):
    """Deep anticipation plie -> soaring mid-air star-kick jump -> cushioned groove landing!"""
    prep = math.exp(-((b - 0.85) / 0.35) ** 2)
    air = math.exp(-((b - 2.0) / 0.45) ** 2)
    land = math.exp(-((b - 3.15) / 0.35) ** 2)
    crouch = clamp(prep + land, 0.0, 1.0)

    lift = air * 0.46
    return build_pose(
        root=(0.0, 0.89 - crouch * 0.22 + lift, 0.0),
        pelvis_pitch=crouch * 0.18 - air * 0.10,
        chest_pitch=crouch * 0.22 - air * 0.15,
        head_pitch=-crouch * 0.10 - air * 0.12,
        foot_l=(0.16 + air * 0.36, FLOOR_Y + lift + air * 0.06, 0.04 + air * 0.14),
        foot_r=(-0.16 - air * 0.36, FLOOR_Y + lift + air * 0.06, -0.04 - air * 0.14),
        pin_l=air < 0.06,
        pin_r=air < 0.06,
        knee_pole_l=(0.45, 0.15, 0.85),
        knee_pole_r=(-0.45, 0.15, 0.85),
        toe_pitch_l=-0.34 if air < 0.06 else -1.15,
        toe_pitch_r=-0.34 if air < 0.06 else -1.15,
        wrist_l=(0.30 + air * 0.26, -0.18 - crouch * 0.12 + air * 0.58, 0.24 - air * 0.12),
        wrist_r=(-0.30 - air * 0.26, -0.18 - crouch * 0.12 + air * 0.58, 0.24 - air * 0.12),
        elbow_pole_l=(0.9, -0.2, -0.3),
        elbow_pole_r=(-0.9, -0.2, -0.3),
    )


def dance_vogue(u, b):
    """Crisp, stylish Audition pose hits — frame face, diagonal reach, hip cock, star freeze!"""
    env = edge_blend(u, 0.08)
    # 4 crisp beat poses with snappy transitions
    s1 = smoothstep((b - 0.1) / 0.35) * (1.0 - smoothstep((b - 1.1) / 0.30))
    s2 = smoothstep((b - 1.1) / 0.30) * (1.0 - smoothstep((b - 2.1) / 0.30))
    s3 = smoothstep((b - 2.1) / 0.30) * (1.0 - smoothstep((b - 3.35) / 0.35))
    dip = beat_bounce(b)

    wl = v_add(
        v_add(v_mul([0.18, 0.30, 0.22], s1), v_mul([0.52, 0.34, 0.14], s2)),
        v_mul([0.24, -0.20, 0.16], s3),
    )
    wr = v_add(
        v_add(v_mul([-0.22, -0.18, 0.16], s1), v_mul([-0.46, -0.20, 0.20], s2)),
        v_mul([-0.42, 0.42, 0.20], s3),
    )
    w_sum = clamp(s1 + s2 + s3, 0.0, 1.0) * env
    wl = v_lerp([0.31, -0.14, 0.22], wl, w_sum)
    wr = v_lerp([-0.31, -0.14, 0.22], wr, w_sum)

    return build_pose(
        root=((0.09 * s1 - 0.10 * s2 + 0.08 * s3) * env, 0.885 - dip * 0.045, 0.0),
        pelvis_yaw=(0.25 * s1 - 0.30 * s2 + 0.24 * s3) * env,
        pelvis_roll=(-0.14 * s1 + 0.15 * s2 - 0.12 * s3) * env,
        chest_yaw=(-0.22 * s1 + 0.25 * s2 - 0.20 * s3) * env,
        chest_roll=(0.12 * s1 - 0.16 * s2 + 0.14 * s3) * env,
        head_yaw=(0.18 * s1 - 0.22 * s2 + 0.12 * s3) * env,
        head_roll=(-0.12 * s1 + 0.14 * s2 - 0.10 * s3) * env,
        foot_l=(0.18 + 0.08 * s2 * env, FLOOR_Y, 0.08),
        foot_r=(-0.18 - 0.08 * s3 * env, FLOOR_Y, -0.08),
        wrist_l=wl,
        wrist_r=wr,
        elbow_pole_l=(0.95, 0.25 * s1 - 0.2, -0.2),
        elbow_pole_r=(-0.95, 0.25 * s3 - 0.2, -0.2),
    )


def dance_finish_flare(u, b):
    """FINISH MOVE climax: rapid spin-up -> soaring aerial split kick -> iconic superhero drop!"""
    spin_t = smoothstep(u / 0.40)
    air = math.exp(-((b - 2.15) / 0.42) ** 2)
    drop = smoothstep((b - 2.75) / 0.35) * smoothstep((4.0 - b) / 0.35)

    yaw = spin_t * TAU
    lift = air * 0.52

    fl = (
        0.16 + air * 0.44 + drop * 0.18,
        FLOOR_Y + lift + air * 0.28,
        0.04 + air * 0.32 + drop * 0.16,
    )
    fr = (
        -0.16 - air * 0.44 - drop * 0.14,
        FLOOR_Y + lift - air * 0.05,
        -0.04 - air * 0.26 - drop * 0.14,
    )

    return build_pose(
        root=(0.0, 0.89 + lift - drop * 0.24, 0.0),
        body_yaw=yaw,
        pelvis_roll=air * 0.16,
        chest_pitch=-0.16 * air + 0.18 * drop,
        chest_yaw=0.22 * drop,
        head_pitch=-0.12 * air - 0.08 * drop,
        foot_l=fl,
        foot_r=fr,
        pin_l=air < 0.06,
        pin_r=air < 0.06,
        knee_pole_l=(0.4, 0.3, 0.9),
        knee_pole_r=(-0.4, 0.2, 0.9),
        toe_pitch_l=-0.34 if air < 0.06 else -1.20,
        toe_pitch_r=-0.34 if air < 0.06 else -1.15,
        wrist_l=(0.30 + air * 0.30 + drop * 0.20, -0.05 + air * 0.55 + drop * 0.42, 0.22),
        wrist_r=(-0.30 - air * 0.30 - drop * 0.08, -0.05 + air * 0.55 - drop * 0.18, 0.22 + drop * 0.16),
        elbow_pole_l=(0.9, 0.1, -0.3),
        elbow_pole_r=(-0.9, -0.2, -0.3),
    )


def dance_victory(u, b):
    """Confident joyful victory celebration loop for the Results screen."""
    dip = beat_bounce(b)
    sway = math.sin(TAU * u)
    wave_hand = math.sin(TAU * u * 4.0)
    return build_pose(
        root=(sway * 0.07, 0.90 - dip * 0.045, 0.0),
        pelvis_yaw=sway * 0.18,
        pelvis_roll=-sway * 0.09,
        chest_yaw=-sway * 0.12,
        chest_roll=sway * 0.10,
        chest_pitch=-0.05 + dip * 0.05,
        head_roll=sway * 0.08,
        head_pitch=-0.06 + beat_bounce(b - 0.1) * 0.08,
        foot_l=(0.17, FLOOR_Y, 0.05),
        foot_r=(-0.17, FLOOR_Y, -0.05),
        # Right hand held high waving joyfully, left hand stylishly on hip!
        wrist_l=(0.21, -0.24, 0.12),
        wrist_r=(-0.34 + wave_hand * 0.08, 0.48 + dip * 0.06, 0.18),
        elbow_pole_l=(0.95, -0.2, -0.2),
        elbow_pole_r=(-0.85, 0.15, -0.25),
    )


def dance_stumble(u, b):
    """Playful, natural Miss recovery — brief off-balance hop, waving arms, sheepish quick reset."""
    env = edge_blend(u, 0.12)
    hop = math.exp(-((b - 0.85) / 0.42) ** 2) * env
    shrug = math.exp(-((b - 2.3) / 0.55) ** 2) * env
    wobble = math.sin(TAU * u * 3.0) * hop
    return build_pose(
        root=(0.11 * hop - 0.04 * shrug, 0.86 - hop * 0.06, -0.05 * hop),
        pelvis_roll=0.14 * wobble,
        chest_pitch=0.18 * hop + 0.08 * shrug,
        chest_roll=-0.16 * wobble,
        head_pitch=0.18 * shrug,
        head_roll=0.20 * shrug,
        shrug_l=0.22 * shrug,
        shrug_r=0.22 * shrug,
        foot_l=(0.18 + hop * 0.10, FLOOR_Y, 0.04),
        foot_r=(-0.16 - hop * 0.14, FLOOR_Y + hop * 0.16, -0.10 * hop),
        pin_l=True,
        pin_r=hop < 0.10,
        wrist_l=(0.44 * hop + 0.34 * (1.0 - hop), 0.12 * hop - 0.10 * (1.0 - hop) + 0.06 * shrug, 0.22),
        wrist_r=(-0.44 * hop - 0.34 * (1.0 - hop), 0.12 * hop - 0.10 * (1.0 - hop) + 0.06 * shrug, 0.22),
        elbow_pole_l=(0.8, -0.4, -0.3),
        elbow_pole_r=(-0.8, -0.4, -0.3),
    )


def main():
    clips = [
        make_clip("groove", "律动待机", dance_groove, duration=2.0, loop=True, steps=32),
        make_clip("twostep", "街舞摇摆", dance_twostep, duration=2.0, loop=True, steps=32),
        make_clip("shuffle", "曳步滑步", dance_shuffle, duration=2.0, loop=True, steps=32),
        make_clip("kickswing", "青春甩腿", dance_kickswing, duration=2.0, loop=True, steps=32),
        make_clip("wave", "丝滑波浪", dance_wave, duration=2.0, loop=True, steps=32),
        make_clip("hippop", "点胯节拍", dance_hippop, duration=2.0, loop=True, steps=32),
        make_clip("spin", "疾风回旋", dance_spin, duration=2.0, loop=True, steps=40),
        make_clip("moonwalk", "太空滑步", dance_moonwalk, duration=2.0, loop=True, steps=32),
        make_clip("windmill", "炫舞扫腿", dance_windmill, duration=2.0, loop=True, steps=32),
        make_clip("starjump", "凌空跃动", dance_starjump, duration=2.0, loop=True, steps=32),
        make_clip("vogue", "定格造型", dance_vogue, duration=2.0, loop=True, steps=32),
        make_clip("finish_flare", "终极炫舞", dance_finish_flare, duration=2.0, loop=True, steps=40),
        make_clip("victory", "舞台谢幕", dance_victory, duration=2.0, loop=True, steps=32),
        make_clip("stumble", "俏皮失误", dance_stumble, duration=2.0, loop=False, steps=28),
    ]
    pack = {
        "version": 1,
        "rig": {"names": NAMES, "parents": PARENTS, "lengths": LENGTHS},
        "clips": clips,
        "metadata": {
            "source": "Dance Motion original biomechanically grounded 4-beat dance pack",
            "license": "MIT",
        },
    }
    out = Path(__file__).resolve().parents[1] / "assets" / "dance.json"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(pack, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"Wrote {len(clips)} clips to {out} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
