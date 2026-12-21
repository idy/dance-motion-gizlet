//! Nine Motion character skins and shared color helpers.
use motion::ffi::{Color, Rectangle, Vector2};
use serde::{Deserialize, Serialize};

pub const fn rgb(c: u32) -> Color {
    Color {
        r: (c >> 16) as u8,
        g: (c >> 8) as u8,
        b: c as u8,
        a: 255,
    }
}

pub const fn rgba(c: u32, a: u8) -> Color {
    Color {
        r: (c >> 16) as u8,
        g: (c >> 8) as u8,
        b: c as u8,
        a,
    }
}

pub fn faded(mut c: Color, a: u8) -> Color {
    c.a = a;
    c
}

pub fn blend(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color {
        r: ch(a.r, b.r),
        g: ch(a.g, b.g),
        b: ch(a.b, b.b),
        a: ch(a.a, b.a),
    }
}

pub const fn point(x: f32, y: f32) -> Vector2 {
    Vector2 { x, y }
}

pub const fn rect(x: f32, y: f32, width: f32, height: f32) -> Rectangle {
    Rectangle {
        x,
        y,
        width,
        height,
    }
}

pub const INK: Color = rgb(0x19231f);
pub const RED: Color = rgb(0xcf4027);
pub const PAPER: Color = rgb(0xf8f6ee);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Skin {
    #[default]
    Ink,
    Neon,
    Chalk,
    Rig,
    Mech,
    G1,
    Tesla,
    Male,
    Female,
}

impl Skin {
    pub const ALL: [Self; 9] = [
        Self::Ink,
        Self::Neon,
        Self::Chalk,
        Self::Rig,
        Self::Mech,
        Self::G1,
        Self::Tesla,
        Self::Male,
        Self::Female,
    ];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|&s| s == self).unwrap()
    }

    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        Self::ALL[(self.index() + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn label(self, zh: bool) -> &'static str {
        let names = if zh {
            [
                "水墨", "霓虹", "极简", "骨架", "机甲", "G1", "Tesla", "男骨", "女骨",
            ]
        } else {
            [
                "Ink", "Neon", "Chalk", "Rig", "Mech", "G1", "Tesla", "Male", "Female",
            ]
        };
        names[self.index()]
    }

    pub fn is_light(self) -> bool {
        self == Self::Ink
    }

    pub fn is_mesh(self) -> bool {
        matches!(
            self,
            Self::Mech | Self::G1 | Self::Tesla | Self::Male | Self::Female
        )
    }

    pub fn has_water(self) -> bool {
        !matches!(self, Self::Male | Self::Female)
    }

    pub fn accent(self) -> Color {
        match self {
            Self::Ink => rgb(0xe04a2d),
            Self::Neon => rgb(0x5ef8ff),
            Self::Chalk => rgb(0xffd878),
            Self::Rig => rgb(0x56f0cf),
            Self::Mech => rgb(0x63e8ff),
            Self::G1 => rgb(0x7ef7db),
            Self::Tesla => rgb(0xff9b71),
            Self::Male => rgb(0x88d8ff),
            Self::Female => rgb(0xffb5a2),
        }
    }

    pub fn secondary(self) -> Color {
        match self {
            Self::Ink => rgb(0xff9d69),
            Self::Neon => rgb(0xff4db8),
            Self::Chalk => rgb(0x9ca9ff),
            Self::Rig => rgb(0xff925e),
            Self::Mech => rgb(0xff8e4f),
            Self::G1 => rgb(0x45a9ff),
            Self::Tesla => rgb(0xff4654),
            Self::Male => rgb(0x5ed6cb),
            Self::Female => rgb(0xd088ff),
        }
    }

    pub fn fg(self) -> Color {
        if self.is_light() {
            INK
        } else {
            PAPER
        }
    }
}

/// Camera & placement framing for the hero dancer on the stage.
#[derive(Clone, Copy, Debug)]
pub struct StageLens {
    /// Horizontal placement in viewport fraction (0..1, 0.5 = center).
    pub x_frac: f32,
    /// Foot baseline vertical placement in viewport fraction (0..1).
    pub base_frac: f32,
    /// Character height fraction of viewport height.
    pub scale_frac: f32,
    /// Orbit yaw angle in degrees.
    pub angle: f32,
    /// Animation phase 0..1 for flowing headband / beat trails.
    pub phase: f32,
    /// Beat impact bounce 0..1.
    pub pulse: f32,
}
