//! GPU-skinned 3D character renderer for Motion's five baked meshes
//! (Night Falcon Mech, Unitree G1, Tesla Optimus, Male & Female anatomical studies).
//! One indexed GPU draw call per frame with PBR rim-lit shading and zero per-frame upload.
use crate::skin::{Skin, StageLens};
use glam::{Affine3A, Mat3, Quat, Vec3};
use motion::{ffi as rl, Pose};
use std::ffi::CString;

const MAX_BONES: usize = 40;
const MODEL_VERTEX: &str = r#"
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
attribute vec3 surface;
uniform vec4 bones[120];
uniform vec4 camera;
uniform vec4 scale;
varying vec3 normal;
varying vec3 albedo;
varying vec3 finish;
void main(){
 int j=int(surface.z+0.5)*3;
 vec4 a=bones[j], b=bones[j+1], c=bones[j+2];
 vec4 local=vec4(vertexPosition/30000.0,1.0);
 vec3 world=vec3(dot(a,local),dot(b,local),dot(c,local));
 vec3 n=vec3(dot(a.xyz,vertexNormal),dot(b.xyz,vertexNormal),dot(c.xyz,vertexNormal));
 mat3 orbit=mat3(camera.x,0.,camera.y, 0.,1.,0., -camera.y,0.,camera.x);
 vec3 view=orbit*world;
 gl_Position=vec4(view.xy*scale.xy+camera.zw,-view.z*0.37,1.);
 normal=orbit*n;
 albedo=vertexColor.rgb;
 finish=vec3(vertexColor.a,surface.xy/255.);
}
"#;
const MODEL_FRAGMENT: &str = r#"
varying vec3 normal;
varying vec3 albedo;
varying vec3 finish;
uniform vec4 stage;
void main(){
 vec3 n=normalize(normal);
 float metal=finish.x, gloss=1.-finish.y;
 vec3 key=normalize(vec3(-.52,.80,.64));
 vec3 edge=normalize(vec3(.86,.37,-.51));
 float light=dot(n,key)*.5+.5;
 float side=max(0.,dot(n,edge));
 float rim=pow(1.-abs(n.z),3.);
 vec3 shade=mix(vec3(.30,.38,.50),vec3(1.24,1.18,1.08),smoothstep(.08,.98,light));
 vec3 rgb=albedo*shade+vec3(.045,.057,.079)*(1.-light);
 rgb+=side*(albedo*.34+vec3(.08,.12,.17));
 float highlight=pow(max(0.,dot(n,normalize(key+vec3(0.,0.,1.)))),7.+gloss*54.);
 rgb+=vec3(1.,.97,.92)*highlight*(.065+metal*.58+gloss*.12);
 vec3 sky=mix(vec3(.22,.49,.83),vec3(1.,.69,.41),step(.0,-n.x));
 rgb+=sky*(.12+metal*.47)*rim;
 rgb+=stage.rgb*stage.a*(.18+.42*rim);
 rgb+=vec3(.31,.56,.92)*pow(max(0.,dot(n,normalize(vec3(.72,.28,.55)))),6.)*metal;
 rgb+=vec3(.055,.10,.18)*gloss*metal*smoothstep(.21,.38,abs(n.y));
 rgb=mix(rgb,albedo*(1.27+stage.a*.28)+vec3(.02,.09,.1),finish.z);
 FRAG=vec4(rgb,1.);
}
"#;

fn embedded(skin: Skin) -> Option<&'static [u8]> {
    Some(match skin {
        Skin::G1 => include_bytes!("../assets/meshes/g1.bin"),
        Skin::Tesla => include_bytes!("../assets/meshes/tesla.bin"),
        Skin::Mech => include_bytes!("../assets/meshes/mech.bin"),
        Skin::Male => include_bytes!("../assets/meshes/male.bin"),
        Skin::Female => include_bytes!("../assets/meshes/female.bin"),
        _ => return None,
    })
}

pub struct Asset {
    pub raw: &'static [u8],
    pub count: usize,
    pub faces: usize,
    pub follows: &'static [u8],
}

impl Asset {
    pub fn load(skin: Skin) -> Option<Self> {
        let raw = embedded(skin)?;
        let word =
            |offset| u32::from_le_bytes(raw[offset..offset + 4].try_into().unwrap()) as usize;
        let (count, faces, extra) = (word(0), word(4), word(8));
        assert!(extra + 21 <= MAX_BONES && count <= u16::MAX as usize && faces % 3 == 0);
        let offset = 12 + extra * 4;
        assert_eq!(raw.len(), offset + 16 * count + 2 * faces);
        Some(Self {
            raw: &raw[offset..],
            count,
            faces,
            follows: &raw[12..offset],
        })
    }
}

fn unit(v: Vec3, backup: Vec3) -> Vec3 {
    v.try_normalize().unwrap_or(backup)
}
fn basis(y: Vec3, z: Vec3) -> Mat3 {
    let other = if y.x.abs() < 0.9 { Vec3::X } else { Vec3::Z };
    let x = unit(y.cross(z), y.cross(other).normalize_or_zero());
    Mat3::from_cols(x, y, x.cross(y).normalize_or_zero())
}
fn carried(y: Vec3, down: Vec3, front: Vec3, bend: f32) -> Vec3 {
    let base = unit(down + front * bend, down);
    let lead = unit(front - down * bend, front);
    Quat::from_rotation_arc(base, y) * lead
}

pub fn palette(pose: Pose, skin: Skin, extra: &[u8]) -> [[[f32; 4]; 3]; MAX_BONES] {
    let mut p = pose.map(|v| Vec3::from_array(v.map(|x| x as f32)));
    if skin == Skin::Female {
        for i in [5, 9] {
            let d = (p[i] - p[2]) * (165. / 184. - 1.);
            for q in &mut p[i..i + 4] {
                *q += d;
            }
        }
    }
    let delta = |a: usize, b: usize| unit(p[b] - p[a], Vec3::Y);
    let lat = delta(9, 5);
    let hips = delta(17, 13);
    let axis = delta(0, 1);
    let chest = delta(1, 2);
    let neck = delta(3, 4);
    let lower = unit(hips.cross(axis), Vec3::Z);
    let front = unit(lat.cross(chest), Vec3::Z);
    let anatomy = matches!(skin, Skin::Male | Skin::Female);
    let mut out = [[[0.; 4]; 3]; MAX_BONES];
    let mut set = |i: usize, origin: Vec3, axes: Mat3| {
        let rows = Affine3A::from_mat3_translation(axes, origin).to_cols_array();
        for j in 0..3 {
            out[i][j] = [rows[j], rows[j + 3], rows[j + 6], rows[j + 9]];
        }
    };
    set(
        0,
        p[0],
        basis(
            if anatomy {
                unit(lower.cross(hips), axis)
            } else {
                axis
            },
            lower,
        ),
    );
    set(1, p[0], basis(axis, front));
    set(
        2,
        p[2],
        basis(
            if anatomy {
                unit(front.cross(lat), chest)
            } else {
                chest
            },
            front,
        ),
    );
    set(3, p[3], basis(neck, front));
    set(4, p[4] - neck * 0.006, basis(neck, front.lerp(lower, 0.38)));
    for i in [5, 9, 13, 17] {
        let leg = i >= 13;
        let down = if leg { -axis } else { -chest };
        let dir = if leg { lower } else { front };
        for (j, &joint) in p.iter().enumerate().skip(i).take(2) {
            let y = delta(j, j + 1);
            let bend = if leg {
                if j == i {
                    0.45
                } else {
                    -0.28
                }
            } else if j == i {
                0.22
            } else {
                0.72
            };
            set(j, joint, basis(y, carried(y, down, dir, bend)));
        }
        let end = delta(i + 2, i + 3);
        let m = if leg {
            let t = ((end.y.abs() - 0.45) / 0.45).clamp(0., 1.);
            let vertical = Vec3::Y.lerp(delta(i + 2, i + 1), t * t * (3. - 2. * t));
            let x = unit(
                vertical.cross(end),
                unit(hips - end * hips.dot(end), Vec3::X),
            );
            let z = Quat::from_axis_angle(x, -0.277) * end;
            basis(unit(z.cross(x), Vec3::Y), z)
        } else {
            basis(end, carried(end, down, dir, 0.72))
        };
        set(i + 2, p[i + 2], m);
    }
    let origin = [0., 0., 0.44, 0.535, 0.681];
    for (k, pair) in extra.chunks_exact(4).enumerate() {
        let (a, b, t) = (pair[0] as usize, pair[1] as usize, pair[2] as f32 / 255.);
        for row in 0..3 {
            let mut rel = out[b][row];
            rel[3] += rel[1] * (origin[a] - origin[b]);
            for (j, x) in rel.iter().enumerate() {
                out[21 + k][row][j] = out[a][row][j] * (1. - t) + *x * t;
            }
        }
    }
    out
}

struct Model {
    skin: Skin,
    asset: Asset,
    program: u32,
    vao: u32,
    vbo: u32,
    ebo: u32,
    bones: i32,
    camera: i32,
    scale: i32,
    stage: i32,
    extra: u32,
}

impl Model {
    fn upload(skin: Skin, asset: Asset) -> Option<Self> {
        unsafe {
            let version = rl::rlGetVersion();
            let (vp, fp) = if version == rl::rlGlVersion::RL_OPENGL_ES_30 as i32 {
                (
                    "#version 300 es\n#define attribute in\n#define varying out\n",
                    "#version 300 es\nprecision highp float;\n#define varying in\nout vec4 pixel;\n#define FRAG pixel\n",
                )
            } else if version == rl::rlGlVersion::RL_OPENGL_ES_20 as i32 {
                (
                    "#version 100\n",
                    "#version 100\nprecision mediump float;\n#define FRAG gl_FragColor\n",
                )
            } else {
                (
                    "#version 330\n#define attribute in\n#define varying out\n",
                    "#version 330\n#define varying in\nout vec4 pixel;\n#define FRAG pixel\n",
                )
            };
            let vs = CString::new(format!("{vp}{MODEL_VERTEX}")).unwrap();
            let fs = CString::new(format!("{fp}{MODEL_FRAGMENT}")).unwrap();
            let program = rl::rlLoadShaderProgram(vs.as_ptr(), fs.as_ptr());
            if program == 0 || program == rl::rlGetShaderIdDefault() {
                return None;
            }
            let extra = rl::rlGetLocationAttrib(program, c"surface".as_ptr()) as u32;
            let mut bones = rl::rlGetLocationUniform(program, c"bones[0]".as_ptr());
            if bones < 0 {
                bones = rl::rlGetLocationUniform(program, c"bones".as_ptr());
            }
            let camera = rl::rlGetLocationUniform(program, c"camera".as_ptr());
            let scale = rl::rlGetLocationUniform(program, c"scale".as_ptr());
            let stage = rl::rlGetLocationUniform(program, c"stage".as_ptr());
            if extra == u32::MAX || bones < 0 || camera < 0 || scale < 0 {
                rl::rlUnloadShaderProgram(program);
                return None;
            }
            let vao = rl::rlLoadVertexArray();
            rl::rlEnableVertexArray(vao);
            let bytes = asset.count * 16;
            let vbo = rl::rlLoadVertexBuffer(asset.raw.as_ptr().cast(), bytes as i32, false);
            let ebo = rl::rlLoadVertexBufferElement(
                asset.raw[bytes..].as_ptr().cast(),
                (asset.faces * 2) as i32,
                false,
            );
            let model = Self {
                skin,
                asset,
                program,
                vao,
                vbo,
                ebo,
                bones,
                camera,
                scale,
                stage,
                extra,
            };
            model.attributes();
            rl::rlDisableVertexArray();
            rl::rlDisableVertexBuffer();
            rl::rlDisableVertexBufferElement();
            Some(model)
        }
    }

    fn attributes(&self) {
        unsafe {
            rl::rlEnableVertexBuffer(self.vbo);
            for (loc, n, kind, norm, offset) in [
                (0, 3, 0x1402, false, 0),
                (2, 3, 0x1400, true, 6),
                (3, 4, 0x1401, true, 9),
                (self.extra, 3, 0x1401, false, 13),
            ] {
                rl::rlSetVertexAttribute(loc, n, kind, norm, 16, offset);
                rl::rlEnableVertexAttribute(loc);
            }
            rl::rlEnableVertexBufferElement(self.ebo);
        }
    }

    fn draw(&self, pose: Pose, lens: StageLens, w: f32, h: f32, rim_color: rl::Color) {
        let rows = palette(pose, self.skin, self.asset.follows);
        let (s, c) = lens.angle.to_radians().sin_cos();
        let u = (h * lens.scale_frac / 1.78).min(w * 0.28);
        let base = h * lens.base_frac;
        let camera = [c, s, lens.x_frac * 2. - 1., 1. - 2. * base / h];
        let scale = [2. * u / w, 2. * u / h, 0., 0.];
        let stage_vec = [
            rim_color.r as f32 / 255.,
            rim_color.g as f32 / 255.,
            rim_color.b as f32 / 255.,
            lens.pulse.clamp(0., 1.),
        ];
        unsafe {
            rl::rlDrawRenderBatchActive();
            rl::rlEnableDepthTest();
            rl::rlDisableBackfaceCulling();
            rl::rlEnableShader(self.program);
            let ty = rl::rlShaderUniformDataType::RL_SHADER_UNIFORM_VEC4 as i32;
            rl::rlSetUniform(
                self.bones,
                rows.as_ptr().cast(),
                ty,
                3 * (21 + self.asset.follows.len() / 4) as i32,
            );
            rl::rlSetUniform(self.camera, camera.as_ptr().cast(), ty, 1);
            rl::rlSetUniform(self.scale, scale.as_ptr().cast(), ty, 1);
            if self.stage >= 0 {
                rl::rlSetUniform(self.stage, stage_vec.as_ptr().cast(), ty, 1);
            }
            let vao = rl::rlEnableVertexArray(self.vao);
            if !vao {
                self.attributes();
            }
            rl::rlDrawVertexArrayElements(0, self.asset.faces as i32, std::ptr::null());
            if !vao {
                for i in [0, 2, 3, self.extra] {
                    rl::rlDisableVertexAttribute(i);
                }
            }
            rl::rlDisableVertexArray();
            rl::rlDisableVertexBuffer();
            rl::rlDisableVertexBufferElement();
            rl::rlDisableShader();
            rl::rlEnableBackfaceCulling();
            rl::rlDisableDepthTest();
        }
    }
}

impl Drop for Model {
    fn drop(&mut self) {
        unsafe {
            rl::rlUnloadVertexArray(self.vao);
            rl::rlUnloadVertexBuffer(self.vbo);
            rl::rlUnloadVertexBuffer(self.ebo);
            rl::rlUnloadShaderProgram(self.program);
        }
    }
}

#[derive(Default)]
pub struct Models {
    active: Option<Model>,
    shader_unavailable: bool,
}

impl Models {
    pub fn draw(
        &mut self,
        skin: Skin,
        pose: Pose,
        lens: StageLens,
        w: f32,
        h: f32,
        rim_color: rl::Color,
    ) -> bool {
        if self.shader_unavailable || !skin.is_mesh() {
            return false;
        }
        if self.active.as_ref().is_none_or(|m| m.skin != skin) {
            let Some(asset) = Asset::load(skin) else {
                return false;
            };
            let Some(model) = Model::upload(skin, asset) else {
                self.shader_unavailable = true;
                eprintln!("3D shader unavailable, falling back to stylized rendering");
                return false;
            };
            self.active = Some(model);
        }
        self.active
            .as_ref()
            .unwrap()
            .draw(pose, lens, w, h, rim_color);
        true
    }
}
