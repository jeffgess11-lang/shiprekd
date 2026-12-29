use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

const SHADOW_SIZE: i32 = 1024;
const VERTS_STRIDE_FLOATS: usize = 14; // pos(3) col(3) uv(2) norm(3) mat(3: mat_id, ao, emissive)

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum GraphicsPreset {
    Potato,
    Balanced,
    CrispRetro,
    Overdrive,
}

impl GraphicsPreset {
    pub fn from_str(s: &str) -> Self {
        match s {
            "potato" => Self::Potato,
            "crisp" => Self::CrispRetro,
            "overdrive" => Self::Overdrive,
            _ => Self::Balanced,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Potato => "potato",
            Self::Balanced => "balanced",
            Self::CrispRetro => "crisp",
            Self::Overdrive => "overdrive",
        }
    }

    pub fn internal_height(&self, native_h: u32) -> u32 {
        match self {
            Self::Potato => 360,
            Self::Balanced => 540,
            Self::CrispRetro => 720,
            Self::Overdrive => native_h.clamp(720, 1080),
        }
    }

    pub fn fps_cap(&self) -> f64 {
        match self {
            Self::Potato => 30.0,
            _ => 60.0,
        }
    }

    pub fn fog_far(&self) -> f32 {
        match self {
            Self::Potato => 85.0,
            Self::Balanced => 145.0,
            Self::CrispRetro => 210.0,
            Self::Overdrive => 290.0,
        }
    }

    pub fn uses_blob_shadows(&self) -> bool {
        matches!(self, Self::Balanced)
    }

    pub fn uses_shadow_map(&self) -> bool {
        matches!(self, Self::CrispRetro | Self::Overdrive)
    }

    pub fn uses_volumetric_sky(&self) -> bool {
        !matches!(self, Self::Potato)
    }

    pub fn uses_bloom(&self) -> bool {
        !matches!(self, Self::Potato)
    }

    pub fn dense_foliage(&self) -> bool {
        matches!(self, Self::CrispRetro | Self::Overdrive)
    }

    pub fn terrain_step(&self) -> usize {
        match self {
            Self::Potato => 4,
            Self::Balanced => 3,
            Self::CrispRetro | Self::Overdrive => 2,
        }
    }

    pub fn max_particles(&self) -> usize {
        match self {
            Self::Potato => 28,
            Self::Balanced => 90,
            Self::CrispRetro => 160,
            Self::Overdrive => 240,
        }
    }
}

pub struct Renderer {
    gl: GL,
    scene_prog: WebGlProgram,
    shadow_prog: WebGlProgram,
    sky_prog: WebGlProgram,
    bloom_prog: WebGlProgram,
    quad_prog: WebGlProgram,
    fbo: WebGlFramebuffer,
    color_tex: WebGlTexture,
    depth_rb: WebGlRenderbuffer,
    bloom_fbo_a: WebGlFramebuffer,
    bloom_tex_a: WebGlTexture,
    bloom_fbo_b: WebGlFramebuffer,
    bloom_tex_b: WebGlTexture,
    shadow_fbo: WebGlFramebuffer,
    shadow_tex: WebGlTexture,
    atlas_tex: WebGlTexture,
    orm_tex: WebGlTexture,
    scene_vao: WebGlVertexArrayObject,
    scene_vbo: WebGlBuffer,
    quad_vao: WebGlVertexArrayObject,
    // scene uniforms
    u_mvp: Option<WebGlUniformLocation>,
    u_light_vp: Option<WebGlUniformLocation>,
    u_atlas: Option<WebGlUniformLocation>,
    u_orm_atlas: Option<WebGlUniformLocation>,
    u_shadow_map: Option<WebGlUniformLocation>,
    u_use_shadow: Option<WebGlUniformLocation>,
    u_cam_pos: Option<WebGlUniformLocation>,
    u_sky_top: Option<WebGlUniformLocation>,
    u_sky_hor: Option<WebGlUniformLocation>,
    u_fog_far: Option<WebGlUniformLocation>,
    u_fog_enabled: Option<WebGlUniformLocation>,
    u_jitter: Option<WebGlUniformLocation>,
    u_sun_dir: Option<WebGlUniformLocation>,
    u_time: Option<WebGlUniformLocation>,
    u_water_mode: Option<WebGlUniformLocation>,
    u_unlit: Option<WebGlUniformLocation>,
    u_day_phase: Option<WebGlUniformLocation>,
    // shadow uniforms
    u_sh_mvp: Option<WebGlUniformLocation>,
    // sky uniforms
    u_sky_p_top: Option<WebGlUniformLocation>,
    u_sky_p_hor: Option<WebGlUniformLocation>,
    u_sky_p_sun: Option<WebGlUniformLocation>,
    u_sky_p_time: Option<WebGlUniformLocation>,
    u_sky_p_day: Option<WebGlUniformLocation>,
    u_sky_p_flash: Option<WebGlUniformLocation>,
    // bloom uniforms
    u_bl_tex: Option<WebGlUniformLocation>,
    u_bl_dir: Option<WebGlUniformLocation>,
    u_bl_extract: Option<WebGlUniformLocation>,
    // quad post uniforms
    u_quad_tex: Option<WebGlUniformLocation>,
    u_quad_bloom: Option<WebGlUniformLocation>,
    u_quad_bloom_str: Option<WebGlUniformLocation>,
    u_quad_underwater: Option<WebGlUniformLocation>,
    u_quad_damage: Option<WebGlUniformLocation>,
    u_quad_time: Option<WebGlUniformLocation>,
    pub fbo_w: i32,
    pub fbo_h: i32,
    bloom_w: i32,
    bloom_h: i32,
    pub jitter_enabled: bool,
    pub bloom_enabled: bool,
    pub shadows_enabled: bool,
    pub fog_enabled: bool,
    pub preset: GraphicsPreset,
    batch_buf: Vec<f32>,
    shadow_buf: Vec<f32>,
    cam_pos: [f32; 3],
    pub shadow_ready: bool,
}

impl Renderer {
    pub fn new(gl: GL, canvas_w: u32, canvas_h: u32) -> Result<Self, JsValue> {
        gl.enable(GL::DEPTH_TEST);
        gl.enable(GL::CULL_FACE);
        gl.cull_face(GL::BACK);

        // ALL shaders strictly use `precision highp float;` so Safari/ANGLE never report uniform precision mismatches
        let scene_vs = r#"#version 300 es
        precision highp float;
        layout(location=0) in vec3 a_pos;
        layout(location=1) in vec3 a_col;
        layout(location=2) in vec2 a_uv;
        layout(location=3) in vec3 a_norm;
        layout(location=4) in vec3 a_mat;
        uniform mat4 u_mvp;
        uniform mat4 u_light_vp;
        uniform float u_jitter;
        uniform float u_time;
        uniform float u_water_mode;
        out vec3 v_col;
        out vec2 v_uv;
        out vec3 v_norm;
        out vec3 v_mat;
        out float v_depth;
        out vec4 v_shadow_coord;
        out vec3 v_world_pos;
        void main() {
            vec3 pos = a_pos;
            if (u_water_mode > 0.5) {
                pos.y += sin(pos.x * 0.14 + u_time * 2.1) * cos(pos.z * 0.12 + u_time * 1.6) * 0.22;
            }
            vec4 clip = u_mvp * vec4(pos, 1.0);
            if (u_jitter > 0.5) {
                float grid = 220.0;
                float w = max(clip.w, 0.001);
                clip.xy = floor((clip.xy / w) * grid + 0.5) / grid * w;
            }
            gl_Position = clip;
            v_col = a_col;
            v_uv = a_uv;
            v_norm = a_norm;
            v_mat = a_mat;
            v_depth = clip.w;
            v_shadow_coord = u_light_vp * vec4(pos, 1.0);
            v_world_pos = pos;
        }"#;

        let scene_fs = r#"#version 300 es
        precision highp float;
        in vec3 v_col;
        in vec2 v_uv;
        in vec3 v_norm;
        in vec3 v_mat;
        in float v_depth;
        in vec4 v_shadow_coord;
        in vec3 v_world_pos;
        uniform sampler2D u_atlas;
        uniform sampler2D u_orm_atlas;
        uniform sampler2D u_shadow_map;
        uniform float u_use_shadow;
        uniform vec3 u_cam_pos;
        uniform vec3 u_sky_top;
        uniform vec3 u_sky_hor;
        uniform float u_fog_far;
        uniform float u_fog_enabled;
        uniform vec3 u_sun_dir;
        uniform float u_time;
        uniform float u_water_mode;
        uniform float u_unlit;
        uniform float u_day_phase;
        out vec4 out_col;

        // Stage 1: Procedural Noise (hash + fBM) for surface micro-relief & roughness breakup
        float hash31(vec3 p) {
            p = fract(p * 0.1031);
            p += dot(p, p.yzx + 33.33);
            return fract((p.x + p.y) * p.z);
        }
        float vnoise(vec3 p) {
            vec3 i = floor(p);
            vec3 f = fract(p);
            f = f * f * (3.0 - 2.0 * f);
            float n000 = hash31(i);
            float n100 = hash31(i + vec3(1.0, 0.0, 0.0));
            float n010 = hash31(i + vec3(0.0, 1.0, 0.0));
            float n110 = hash31(i + vec3(1.0, 1.0, 0.0));
            float n001 = hash31(i + vec3(0.0, 0.0, 1.0));
            float n101 = hash31(i + vec3(1.0, 0.0, 1.0));
            float n011 = hash31(i + vec3(0.0, 1.0, 1.0));
            float n111 = hash31(i + vec3(1.0, 1.0, 1.0));
            return mix(
                mix(mix(n000, n100, f.x), mix(n010, n110, f.x), f.y),
                mix(mix(n001, n101, f.x), mix(n011, n111, f.x), f.y),
                f.z
            );
        }
        float fbm(vec3 p) {
            return vnoise(p) * 0.65 + vnoise(p * 2.13 + 7.1) * 0.35;
        }

        // Stage 2: 3x3 PCF Soft Shadows
        float sampleShadowPCF(vec4 sc, float ndotl) {
            vec3 p = sc.xyz / max(sc.w, 0.0001);
            p = p * 0.5 + 0.5;
            if (p.x < 0.0 || p.x > 1.0 || p.y < 0.0 || p.y > 1.0 || p.z > 1.0) return 1.0;
            float bias = max(0.0042 * (1.0 - ndotl), 0.0016);
            float texel = 1.0 / 1024.0;
            float lit = 0.0;
            for (int x = -1; x <= 1; x++) {
                for (int y = -1; y <= 1; y++) {
                    float d = texture(u_shadow_map, p.xy + vec2(float(x), float(y)) * texel * 1.4).r;
                    lit += (p.z - bias <= d) ? 1.0 : 0.0;
                }
            }
            return lit / 9.0;
        }

        // Stage 1: GGX PBR helpers
        float D_GGX(float ndoth, float rough) {
            float a = rough * rough;
            float a2 = a * a;
            float denom = ndoth * ndoth * (a2 - 1.0) + 1.0;
            return a2 / max(3.14159265 * denom * denom, 0.0001);
        }

        void main() {
            vec4 tex = texture(u_atlas, v_uv);
            float matId = v_mat.x;
            float ao = clamp(v_mat.y, 0.25, 1.0);
            float emissive = v_mat.z;

            // Hologram preview (Stage 1 / Build mode)
            if (u_unlit > 1.5 || matId > 7.5) {
                vec3 hcol = v_col * tex.rgb;
                out_col = vec4(hcol, 0.62);
                return;
            }
            // Unlit particles / sparks
            if (u_unlit > 0.5) {
                vec3 pcol = v_col * tex.rgb;
                float b = clamp(emissive * 0.45 + max(max(pcol.r, pcol.g), pcol.b) * 0.35, 0.0, 1.0);
                out_col = vec4(pcol, b);
                return;
            }

            vec3 V = normalize(u_cam_pos - v_world_pos);
            vec3 L = normalize(u_sun_dir);
            vec3 N = normalize(v_norm);

            // Decode PBR material properties
            float roughness = 0.85;
            float metallic = 0.0;
            float clearcoat = 0.0;
            float sss = 0.06;
            if (matId > 0.5 && matId < 1.5) { // Foliage
                roughness = 0.68; sss = 0.68; clearcoat = 0.08;
            } else if (matId >= 1.5 && matId < 2.5) { // Wood / Fur / Thatch
                roughness = 0.82; sss = 0.14;
            } else if (matId >= 2.5 && matId < 3.5) { // Organic / Skin / Crab Shell / Eyes
                roughness = 0.40; clearcoat = 0.42; sss = 0.36;
            } else if (matId >= 3.5 && matId < 4.5) { // Painted Metal / Jet Clearcoat
                roughness = 0.24; metallic = 0.78; clearcoat = 0.92; sss = 0.0;
            } else if (matId >= 4.5 && matId < 5.5) { // Ocean Water
                roughness = 0.07; metallic = 0.04; clearcoat = 0.96; sss = 0.60;
            } else if (matId >= 5.5 && matId < 6.5) { // Glass / Cockpit / Cabin Window
                roughness = 0.06; metallic = 0.12; clearcoat = 1.0; sss = 0.0;
            } else if (matId >= 6.5) { // Emissive
                roughness = 0.3;
            }

            // Stage 1: Crisp quantized pixel-art micro-noise breakup + ArmorPaint/ambientCG ORM channel-packed map
            vec3 orm = texture(u_orm_atlas, v_uv).rgb;
            float texAo = orm.r;
            float texRough = orm.g;
            float texMetal = orm.b;
            ao *= texAo;
            roughness = mix(roughness, texRough, 0.72);
            metallic = max(metallic, texMetal);

            float micro = fbm(floor(v_world_pos * 5.0) * 0.25);
            vec3 rawAlbedo = v_col * tex.rgb * mix(0.86, 1.14, micro);
            vec3 albedo = pow(max(rawAlbedo, vec3(0.001)), vec3(2.2));
            roughness = clamp(roughness + (micro - 0.5) * 0.14, 0.06, 0.98);

            if (u_water_mode > 0.5 || (matId >= 4.5 && matId < 5.5)) {
                // Multi-octave crisp pixel-rippled ocean waves (scaled for 10x island!)
                vec2 wp = floor(v_world_pos.xz * 2.5) * 0.4;
                float w1 = sin(wp.x * 0.52 + u_time * 2.1) * cos(wp.y * 0.48 + u_time * 1.6);
                float w2 = sin((wp.x * 0.95 - wp.y * 0.82) - u_time * 2.8);
                N = normalize(vec3((w1 + w2 * 0.6) * 0.16, 1.0, (w2 - w1 * 0.5) * 0.16));

                // Vibrant turquoise lagoon near coast -> deep ocean teal-blue offshore
                float distFromCenter = length(v_world_pos.xz);
                float shallow = 1.0 - smoothstep(185.0, 295.0, distFromCenter);
                vec3 deepCol = vec3(0.014, 0.11, 0.24);
                vec3 lagoonCol = vec3(0.03, 0.36, 0.46);
                albedo = mix(deepCol, lagoonCol, shallow);

                // Crisp pixel sun-sparkles & caustics
                float sparkle = step(0.86, sin(wp.x * 2.1 + u_time * 3.0) * cos(wp.y * 1.9 - u_time * 2.4));
                albedo += vec3(0.32, 0.48, 0.52) * sparkle * 0.45;

                // Crisp white breaking shoreline surf foam bands
                float foamWave = sin(distFromCenter * 0.75 - u_time * 2.6 + w1 * 1.5);
                float foam = step(0.45, shallow * 0.85 + foamWave * 0.32) * smoothstep(0.15, 0.55, shallow);
                albedo = mix(albedo, vec3(0.92, 0.97, 1.0), foam * 0.62);
                roughness = mix(0.08, 0.55, foam);
            } else {
                // Derivative normal perturbation for tactile micro-relief on terrain/rock/wood
                vec3 dpdx = dFdx(v_world_pos);
                vec3 dpdy = dFdy(v_world_pos);
                float dnx = dFdx(micro);
                float dny = dFdy(micro);
                float bumpStr = (matId < 2.5) ? 0.24 : 0.10;
                vec3 surfGrad = cross(dpdy, N) * dnx + cross(N, dpdx) * dny;
                float gLen = length(surfGrad);
                if (gLen > 0.0001 && gLen < 8.0) {
                    N = normalize(N - surfGrad * (bumpStr / max(length(cross(dpdx, dpdy)), 0.001)));
                }
            }

            // Stage 3: Sun Light + Shadow + Cook-Torrance PBR + Clearcoat
            vec3 H = normalize(L + V);
            float ndotl = max(dot(N, L), 0.0);
            float ndotv = max(dot(N, V), 0.001);
            float ndoth = max(dot(N, H), 0.0);
            float vdoth = max(dot(V, H), 0.0);

            float shadow = 1.0;
            if (u_use_shadow > 0.5 && u_water_mode < 0.5) {
                shadow = sampleShadowPCF(v_shadow_coord, ndotl);
            }

            // Warm tropical sun vs cool moonlight (linear HDR energy)
            vec3 sunCol = u_day_phase > 0.0
                ? mix(vec3(1.0, 0.52, 0.20), vec3(1.0, 0.95, 0.84), clamp(u_day_phase * 2.2, 0.0, 1.0)) * 2.8
                : vec3(0.22, 0.32, 0.65) * 0.65;

            vec3 F0 = mix(vec3(0.04), albedo, metallic);
            vec3 F = F0 + (1.0 - F0) * pow(1.0 - vdoth, 5.0);
            float D = D_GGX(ndoth, roughness);
            float G = 1.0 / max(4.0 * ndotv * ndotl + 0.08, 0.08);
            vec3 spec = D * F * G * 0.38;
            vec3 kD = (1.0 - F) * (1.0 - metallic);
            vec3 direct = (kD * albedo / 3.14159265 + spec) * sunCol * ndotl * shadow;

            // Clearcoat secondary highlight (Stage 1.4)
            if (clearcoat > 0.05) {
                float Dc = D_GGX(ndoth, 0.10);
                float Fc = 0.04 + 0.96 * pow(1.0 - vdoth, 5.0);
                direct += vec3(Dc * Fc * 0.16 * clearcoat) * sunCol * ndotl * shadow;
            }

            // Stage 3.13: Linear HDRI Hemisphere IBL + Specular Sky Reflection (roughness-gated!)
            vec3 linSkyTop = pow(max(u_sky_top, vec3(0.001)), vec3(2.2));
            vec3 linSkyHor = pow(max(u_sky_hor, vec3(0.001)), vec3(2.2));
            float up = N.y * 0.5 + 0.5;
            vec3 groundBounce = mix(vec3(0.14, 0.11, 0.06), vec3(0.04, 0.11, 0.05), clamp(v_world_pos.y * 0.25, 0.0, 1.0));
            vec3 skyEnv = mix(linSkyHor, linSkyTop, pow(up, 0.7));
            vec3 iblDiffuse = mix(groundBounce, skyEnv, up) * albedo * (1.0 - metallic * 0.75) * 0.55;

            vec3 R = reflect(-V, N);
            vec3 reflSky = mix(linSkyHor, linSkyTop, clamp(R.y * 0.65 + 0.35, 0.0, 1.0));
            float smoothFactor = (1.0 - roughness) * (1.0 - roughness);
            float sunGlint = pow(max(dot(R, L), 0.0), mix(96.0, 12.0, roughness)) * smoothFactor;
            float fresnel = pow(1.0 - ndotv, 5.0);
            vec3 iblSpec = (reflSky * (0.20 + 0.80 * fresnel) + sunCol * sunGlint * 0.28) * mix(F0, vec3(0.95), fresnel) * smoothFactor * 0.75;

            // Stage 1.7: Warm Interior Mapping shimmer on cabin/cockpit glass
            if (matId >= 5.5 && matId < 6.5) {
                vec3 interiorWarm = vec3(0.95, 0.48, 0.12) * (0.35 + 0.35 * sin(v_world_pos.y * 6.0));
                iblDiffuse = mix(interiorWarm, reflSky, clamp(fresnel * 1.2 + 0.2, 0.0, 1.0));
            }

            // Stage 3.14: Subsurface Scattering (SSS) backlit translucency
            float backLight = pow(clamp(dot(V, -L + N * 0.42), 0.0, 1.0), 3.0);
            vec3 sssCol = albedo * sunCol * backLight * sss * 0.65;

            // Stage 3.15: Subtle Fresnel Rim Light to pop silhouettes
            vec3 rim = linSkyHor * pow(1.0 - ndotv, 4.0) * (0.08 + 0.12 * max(dot(N, L), 0.0)) * (1.0 - roughness * 0.65);

            // Warm dynamic campfire point light at the southern oasis campfire (2.0, ~2.2, 172.0)
            vec3 firePos = vec3(2.0, 2.2, 172.0);
            vec3 toFire = firePos - v_world_pos;
            float fDist2 = dot(toFire, toFire);
            float fAtten = 1.0 / (1.0 + fDist2 * 0.09);
            float fFlicker = 0.88 + 0.12 * sin(u_time * 13.0);
            vec3 fireLight = vec3(1.4, 0.45, 0.08) * fAtten * fFlicker * max(dot(N, normalize(toFire)), 0.15) * albedo;

            // Stage 2.9: Apply AO to ambient/IBL + Stage 3.16 Emissive
            vec3 color = direct + (iblDiffuse + iblSpec) * ao + sssCol + rim + fireLight + albedo * emissive * 2.2;

            // Stage 4.18 & 4.19: Volumetric Height Fog + Sun Mie Crepuscular Glow (starts cleanly beyond 28u)
            if (u_fog_enabled > 0.5) {
                float fogStart = max(u_fog_far * 0.24, 28.0);
                float distFog = clamp((v_depth - fogStart) / max(u_fog_far - fogStart, 1.0), 0.0, 1.0);
                float heightMist = exp(-max(v_world_pos.y, -1.0) * 0.16) * clamp((v_depth - 20.0) / (u_fog_far * 0.9), 0.0, 0.35);
                float fogAmt = clamp(distFog * distFog * 0.85 + heightMist * 0.38, 0.0, 1.0);
                float sunAlign = pow(max(dot(-V, L), 0.0), 7.0);
                vec3 fogCol = linSkyHor + sunCol * 0.14 * sunAlign;
                color = mix(color, fogCol, fogAmt);
            }

            // Stage 5: Encode HDR bloom energy in Alpha (100% Safari RGBA8 compatible!)
            float lum = dot(color, vec3(0.2126, 0.7152, 0.0722));
            float bloomEnergy = clamp((lum - 1.15) * 0.75 + emissive * 0.52, 0.0, 1.0);
            vec3 encoded = color / (1.0 + color * 0.35);
            out_col = vec4(encoded, bloomEnergy);
        }"#;

        let shadow_vs = r#"#version 300 es
        precision highp float;
        layout(location=0) in vec3 a_pos;
        uniform mat4 u_mvp;
        void main() {
            gl_Position = u_mvp * vec4(a_pos, 1.0);
        }"#;

        let shadow_fs = r#"#version 300 es
        precision highp float;
        void main() {}"#;

        let sky_vs = r#"#version 300 es
        precision highp float;
        layout(location=0) in vec2 a_pos;
        out vec2 v_uv;
        void main() {
            v_uv = a_pos * 0.5 + 0.5;
            gl_Position = vec4(a_pos, 0.999, 1.0);
        }"#;

        let sky_fs = r#"#version 300 es
        precision highp float;
        in vec2 v_uv;
        uniform vec3 u_top;
        uniform vec3 u_hor;
        uniform vec2 u_sun;
        uniform float u_time;
        uniform float u_day;
        uniform float u_flash;
        out vec4 out_col;
        float hash(vec2 p) {
            return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453123);
        }
        float n2(vec2 p) {
            vec2 i = floor(p); vec2 f = fract(p);
            f = f * f * (3.0 - 2.0 * f);
            return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
                       mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
        }
        void main() {
            float t = clamp(v_uv.y, 0.0, 1.0);
            vec3 linTop = pow(max(u_top, vec3(0.001)), vec3(2.2));
            vec3 linHor = pow(max(u_hor, vec3(0.001)), vec3(2.2));
            vec3 col = mix(linHor, linTop, pow(t, 0.62));
            // Sunset/atmospheric Rayleigh band
            float band = exp(-abs(t - 0.14) * 6.5);
            col += vec3(0.26, 0.09, 0.02) * band * clamp(1.0 - abs(u_day - 0.25), 0.0, 1.0);
            // Crisp pixelated puffy white clouds (matching retro-3D concept art!)
            vec2 puv = floor(v_uv * vec2(192.0, 108.0)) / vec2(192.0, 108.0);
            vec2 cp = vec2(puv.x * 7.2 + u_time * 0.012, puv.y * 5.0);
            float cl = n2(cp) * 0.62 + n2(cp * 2.4 + 3.1) * 0.38;
            float cloudMask = step(0.60, cl) * smoothstep(0.18, 0.34, t) * (1.0 - smoothstep(0.76, 0.92, t));
            vec3 cloudCol = mix(linHor * 1.18, vec3(1.0, 0.98, 0.93), clamp(u_day * 0.8 + 0.42, 0.2, 0.98));
            col = mix(col, cloudCol, cloudMask * 0.78);
            // Glowing Sun / Moon + Mie Halo
            float d = length((v_uv - u_sun) * vec2(1.65, 1.0));
            float disc = smoothstep(0.056, 0.038, d);
            float halo = exp(-d * 5.8) * 0.42 + exp(-d * 14.0) * 0.38;
            vec3 discCol = u_day > 0.0 ? vec3(1.0, 0.86, 0.48) : vec3(0.75, 0.84, 1.0);
            col += discCol * (disc * 1.4 + halo * 0.55);
            // Night stars
            if (u_day < 0.12 && t > 0.20) {
                vec2 sg = floor(v_uv * vec2(140.0, 80.0));
                float st = step(0.993, hash(sg));
                float tw = 0.6 + 0.4 * sin(u_time * 4.5 + sg.x * 3.1);
                col += vec3(0.92, 0.96, 1.0) * st * tw * clamp((0.12 - u_day) * 4.5, 0.0, 1.0);
            }
            col += vec3(0.85, 0.92, 1.0) * u_flash;
            float bloom = clamp(disc * 0.85 + halo * 0.25 + u_flash * 0.6, 0.0, 1.0);
            out_col = vec4(col / (1.0 + col * 0.35), bloom);
        }"#;

        let bloom_vs = r#"#version 300 es
        precision highp float;
        layout(location=0) in vec2 a_pos;
        out vec2 v_uv;
        void main() {
            v_uv = a_pos * 0.5 + 0.5;
            gl_Position = vec4(a_pos, 0.0, 1.0);
        }"#;

        let bloom_fs = r#"#version 300 es
        precision highp float;
        in vec2 v_uv;
        uniform sampler2D u_tex;
        uniform vec2 u_dir;
        uniform float u_extract;
        out vec4 out_col;
        void main() {
            float w[5] = float[5](0.227027, 0.1945946, 0.1216216, 0.054054, 0.016216);
            vec4 c0 = texture(u_tex, v_uv);
            vec3 acc = (u_extract > 0.5 ? c0.rgb * c0.a : c0.rgb) * w[0];
            for (int i = 1; i < 5; i++) {
                vec2 off = u_dir * float(i) * 1.65;
                vec4 cp = texture(u_tex, v_uv + off);
                vec4 cm = texture(u_tex, v_uv - off);
                vec3 vp = u_extract > 0.5 ? cp.rgb * cp.a : cp.rgb;
                vec3 vm = u_extract > 0.5 ? cm.rgb * cm.a : cm.rgb;
                acc += (vp + vm) * w[i];
            }
            out_col = vec4(acc, 1.0);
        }"#;

        let quad_vs = r#"#version 300 es
        precision highp float;
        layout(location=0) in vec2 a_pos;
        out vec2 v_uv;
        void main() {
            v_uv = a_pos * 0.5 + 0.5;
            gl_Position = vec4(a_pos, 0.0, 1.0);
        }"#;

        // Stage 5: HDR Bloom Composite + Crisp Retro Pixel-Ink Edge Outline + Underwater & Damage FX + ACES Filmic
        let quad_fs = r#"#version 300 es
        precision highp float;
        in vec2 v_uv;
        uniform sampler2D u_tex;
        uniform sampler2D u_bloom;
        uniform float u_bloom_str;
        uniform float u_underwater;
        uniform float u_damage;
        uniform float u_time;
        out vec4 out_col;

        vec3 acesFilm(vec3 x) {
            return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
        }

        void main() {
            vec2 uv = v_uv;
            if (u_underwater > 0.05) {
                uv.x += sin(uv.y * 22.0 + u_time * 3.8) * 0.0045 * u_underwater;
                uv.y += cos(uv.x * 18.0 + u_time * 3.1) * 0.0035 * u_underwater;
                uv = clamp(uv, vec2(0.001), vec2(0.999));
            }
            vec2 px = 1.0 / vec2(textureSize(u_tex, 0));
            vec3 enc = texture(u_tex, uv).rgb;
            vec3 col = enc / max(1.0 - enc * 0.35, 0.08);

            // Subtle crisp retro pixel-art ink outline on sharp silhouette/albedo edges
            vec3 cL = texture(u_tex, uv - vec2(px.x, 0.0)).rgb;
            vec3 cR = texture(u_tex, uv + vec2(px.x, 0.0)).rgb;
            vec3 cU = texture(u_tex, uv + vec2(0.0, px.y)).rgb;
            vec3 cD = texture(u_tex, uv - vec2(0.0, px.y)).rgb;
            float edge = length(cR - cL) + length(cU - cD);
            float ink = smoothstep(0.26, 0.58, edge) * 0.44;
            col = mix(col, vec3(0.04, 0.03, 0.025), ink);

            if (u_bloom_str > 0.01) {
                vec3 bl = texture(u_bloom, uv).rgb;
                col += bl * u_bloom_str;
            }
            // Underwater turquoise caustics tint
            if (u_underwater > 0.05) {
                col = mix(col, col * vec3(0.42, 0.92, 1.02) + vec3(0.02, 0.14, 0.18), 0.52 * u_underwater);
            }
            // ACES Filmic Tone Mapping + warm vibrant tropical punch
            col = acesFilm(col * 1.12);
            float dist2 = dot(v_uv - 0.5, v_uv - 0.5);
            float vig = 1.0 - dist2 * 0.24;
            col *= vig;
            // Damage crimson edge vignette flash
            if (u_damage > 0.01) {
                float edgeMask = smoothstep(0.10, 0.46, dist2);
                col = mix(col, vec3(0.95, 0.08, 0.06), edgeMask * clamp(u_damage, 0.0, 0.85));
            }
            out_col = vec4(pow(max(col, vec3(0.0)), vec3(1.0 / 2.15)), 1.0);
        }"#;

        let scene_prog = link_program(&gl, scene_vs, scene_fs)?;
        let shadow_prog = link_program(&gl, shadow_vs, shadow_fs)?;
        let sky_prog = link_program(&gl, sky_vs, sky_fs)?;
        let bloom_prog = link_program(&gl, bloom_vs, bloom_fs)?;
        let quad_prog = link_program(&gl, quad_vs, quad_fs)?;

        let scene_vao = gl.create_vertex_array().ok_or("vao")?;
        let scene_vbo = gl.create_buffer().ok_or("vbo")?;
        gl.bind_vertex_array(Some(&scene_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&scene_vbo));
        let stride = (VERTS_STRIDE_FLOATS * 4) as i32;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, GL::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 3, GL::FLOAT, false, stride, 3 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_with_i32(2, 2, GL::FLOAT, false, stride, 6 * 4);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_with_i32(3, 3, GL::FLOAT, false, stride, 8 * 4);
        gl.enable_vertex_attrib_array(4);
        gl.vertex_attrib_pointer_with_i32(4, 3, GL::FLOAT, false, stride, 11 * 4);

        let quad_vao = gl.create_vertex_array().ok_or("qvao")?;
        let quad_vbo = gl.create_buffer().ok_or("qvbo")?;
        gl.bind_vertex_array(Some(&quad_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&quad_vbo));
        let qverts: [f32; 12] = [-1.0, -1.0, 1.0, -1.0, -1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0];
        unsafe {
            let view = js_sys::Float32Array::view(&qverts);
            gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &view, GL::STATIC_DRAW);
        }
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 2, GL::FLOAT, false, 8, 0);

        let atlas_tex = create_procedural_atlas(&gl)?;
        let orm_tex = create_orm_atlas(&gl)?;

        let fbo = gl.create_framebuffer().ok_or("fbo")?;
        let color_tex = gl.create_texture().ok_or("ctex")?;
        let depth_rb = gl.create_renderbuffer().ok_or("drb")?;
        let bloom_fbo_a = gl.create_framebuffer().ok_or("bfa")?;
        let bloom_tex_a = gl.create_texture().ok_or("bta")?;
        let bloom_fbo_b = gl.create_framebuffer().ok_or("bfb")?;
        let bloom_tex_b = gl.create_texture().ok_or("btb")?;

        // 1024x1024 Soft PCF Shadow Map FBO
        let shadow_fbo = gl.create_framebuffer().ok_or("sfbo")?;
        let shadow_tex = gl.create_texture().ok_or("stex")?;
        gl.bind_texture(GL::TEXTURE_2D, Some(&shadow_tex));
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            GL::TEXTURE_2D,
            0,
            GL::DEPTH_COMPONENT24 as i32,
            SHADOW_SIZE,
            SHADOW_SIZE,
            0,
            GL::DEPTH_COMPONENT,
            GL::UNSIGNED_INT,
            None,
        )?;
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&shadow_fbo));
        gl.framebuffer_texture_2d(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::TEXTURE_2D,
            Some(&shadow_tex),
            0,
        );
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);

        let u_mvp = gl.get_uniform_location(&scene_prog, "u_mvp");
        let u_light_vp = gl.get_uniform_location(&scene_prog, "u_light_vp");
        let u_atlas = gl.get_uniform_location(&scene_prog, "u_atlas");
        let u_orm_atlas = gl.get_uniform_location(&scene_prog, "u_orm_atlas");
        let u_shadow_map = gl.get_uniform_location(&scene_prog, "u_shadow_map");
        let u_use_shadow = gl.get_uniform_location(&scene_prog, "u_use_shadow");
        let u_cam_pos = gl.get_uniform_location(&scene_prog, "u_cam_pos");
        let u_sky_top = gl.get_uniform_location(&scene_prog, "u_sky_top");
        let u_sky_hor = gl.get_uniform_location(&scene_prog, "u_sky_hor");
        let u_fog_far = gl.get_uniform_location(&scene_prog, "u_fog_far");
        let u_fog_enabled = gl.get_uniform_location(&scene_prog, "u_fog_enabled");
        let u_jitter = gl.get_uniform_location(&scene_prog, "u_jitter");
        let u_sun_dir = gl.get_uniform_location(&scene_prog, "u_sun_dir");
        let u_time = gl.get_uniform_location(&scene_prog, "u_time");
        let u_water_mode = gl.get_uniform_location(&scene_prog, "u_water_mode");
        let u_unlit = gl.get_uniform_location(&scene_prog, "u_unlit");
        let u_day_phase = gl.get_uniform_location(&scene_prog, "u_day_phase");

        let u_sh_mvp = gl.get_uniform_location(&shadow_prog, "u_mvp");

        let u_sky_p_top = gl.get_uniform_location(&sky_prog, "u_top");
        let u_sky_p_hor = gl.get_uniform_location(&sky_prog, "u_hor");
        let u_sky_p_sun = gl.get_uniform_location(&sky_prog, "u_sun");
        let u_sky_p_time = gl.get_uniform_location(&sky_prog, "u_time");
        let u_sky_p_day = gl.get_uniform_location(&sky_prog, "u_day");
        let u_sky_p_flash = gl.get_uniform_location(&sky_prog, "u_flash");

        let u_bl_tex = gl.get_uniform_location(&bloom_prog, "u_tex");
        let u_bl_dir = gl.get_uniform_location(&bloom_prog, "u_dir");
        let u_bl_extract = gl.get_uniform_location(&bloom_prog, "u_extract");

        let u_quad_tex = gl.get_uniform_location(&quad_prog, "u_tex");
        let u_quad_bloom = gl.get_uniform_location(&quad_prog, "u_bloom");
        let u_quad_bloom_str = gl.get_uniform_location(&quad_prog, "u_bloom_str");
        let u_quad_underwater = gl.get_uniform_location(&quad_prog, "u_underwater");
        let u_quad_damage = gl.get_uniform_location(&quad_prog, "u_damage");
        let u_quad_time = gl.get_uniform_location(&quad_prog, "u_time");

        let mut r = Self {
            gl,
            scene_prog,
            shadow_prog,
            sky_prog,
            bloom_prog,
            quad_prog,
            fbo,
            color_tex,
            depth_rb,
            bloom_fbo_a,
            bloom_tex_a,
            bloom_fbo_b,
            bloom_tex_b,
            shadow_fbo,
            shadow_tex,
            atlas_tex,
            orm_tex,
            scene_vao,
            scene_vbo,
            quad_vao,
            u_mvp,
            u_light_vp,
            u_atlas,
            u_orm_atlas,
            u_shadow_map,
            u_use_shadow,
            u_cam_pos,
            u_sky_top,
            u_sky_hor,
            u_fog_far,
            u_fog_enabled,
            u_jitter,
            u_sun_dir,
            u_time,
            u_water_mode,
            u_unlit,
            u_day_phase,
            u_sh_mvp,
            u_sky_p_top,
            u_sky_p_hor,
            u_sky_p_sun,
            u_sky_p_time,
            u_sky_p_day,
            u_sky_p_flash,
            u_bl_tex,
            u_bl_dir,
            u_bl_extract,
            u_quad_tex,
            u_quad_bloom,
            u_quad_bloom_str,
            u_quad_underwater,
            u_quad_damage,
            u_quad_time,
            fbo_w: 960,
            fbo_h: 540,
            bloom_w: 480,
            bloom_h: 270,
            jitter_enabled: false,
            bloom_enabled: true,
            shadows_enabled: true,
            fog_enabled: true,
            preset: GraphicsPreset::Balanced,
            batch_buf: Vec::with_capacity(262144),
            shadow_buf: Vec::with_capacity(65536),
            cam_pos: [0.0; 3],
            shadow_ready: false,
        };
        r.resize(canvas_w, canvas_h);
        Ok(r)
    }

    pub fn resize(&mut self, canvas_w: u32, canvas_h: u32) {
        let ch = canvas_h.max(180);
        let cw = canvas_w.max(320);
        let h = self.preset.internal_height(ch);
        let aspect = (cw as f32 / ch as f32).clamp(0.6, 3.0);
        let w = ((h as f32 * aspect) as u32).max(320);
        self.fbo_w = w as i32;
        self.fbo_h = h as i32;
        self.bloom_w = (self.fbo_w / 2).max(160);
        self.bloom_h = (self.fbo_h / 2).max(90);

        let gl = &self.gl;
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.color_tex));
        let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            GL::TEXTURE_2D, 0, GL::RGBA as i32, self.fbo_w, self.fbo_h, 0, GL::RGBA, GL::UNSIGNED_BYTE, None,
        );
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);

        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&self.depth_rb));
        gl.renderbuffer_storage(GL::RENDERBUFFER, GL::DEPTH_COMPONENT16, self.fbo_w, self.fbo_h);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.fbo));
        gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT0, GL::TEXTURE_2D, Some(&self.color_tex), 0);
        gl.framebuffer_renderbuffer(GL::FRAMEBUFFER, GL::DEPTH_ATTACHMENT, GL::RENDERBUFFER, Some(&self.depth_rb));

        // Half-res Bloom ping-pong FBOs (LINEAR filtering for smooth glow!)
        for (bfbo, btex) in [(&self.bloom_fbo_a, &self.bloom_tex_a), (&self.bloom_fbo_b, &self.bloom_tex_b)] {
            gl.bind_texture(GL::TEXTURE_2D, Some(btex));
            let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
                GL::TEXTURE_2D, 0, GL::RGBA as i32, self.bloom_w, self.bloom_h, 0, GL::RGBA, GL::UNSIGNED_BYTE, None,
            );
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::LINEAR as i32);
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::LINEAR as i32);
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
            gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(bfbo));
            gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::COLOR_ATTACHMENT0, GL::TEXTURE_2D, Some(btex), 0);
        }
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
    }

    pub fn in_range(&self, pos: [f32; 3]) -> bool {
        let max_d = self.preset.fog_far() + 20.0;
        let dx = pos[0] - self.cam_pos[0];
        let dz = pos[2] - self.cam_pos[2];
        dx * dx + dz * dz <= max_d * max_d
    }

    pub fn begin_shadow_pass(&mut self, light_vp: &[f32; 16]) {
        self.shadow_buf.clear();
        if !self.shadows_enabled || !self.preset.uses_shadow_map() {
            self.shadow_ready = false;
            return;
        }
        let gl = &self.gl;
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.shadow_fbo));
        gl.viewport(0, 0, SHADOW_SIZE, SHADOW_SIZE);
        gl.clear(GL::DEPTH_BUFFER_BIT);
        gl.use_program(Some(&self.shadow_prog));
        gl.uniform_matrix4fv_with_f32_array(self.u_sh_mvp.as_ref(), false, light_vp);
        self.shadow_ready = true;
    }

    pub fn push_shadow_box(&mut self, center: [f32; 3], half: [f32; 3]) {
        if !self.shadow_ready {
            return;
        }
        let [cx, cy, cz] = center;
        let [hx, hy, hz] = half;
        let faces: [[[f32; 3]; 4]; 6] = [
            [[cx - hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz - hz], [cx - hx, cy + hy, cz - hz]],
            [[cx - hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz + hz], [cx - hx, cy - hy, cz + hz]],
            [[cx - hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz + hz]],
            [[cx + hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz - hz], [cx - hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz - hz]],
            [[cx + hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz + hz]],
            [[cx - hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz + hz], [cx - hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz - hz]],
        ];
        let idx = [0, 1, 2, 0, 2, 3];
        for pts in faces {
            for &i in &idx {
                self.shadow_buf.extend_from_slice(&pts[i]);
                self.shadow_buf.extend_from_slice(&[0.0; 11]);
            }
        }
    }

    pub fn flush_shadow_batch(&mut self) {
        if !self.shadow_ready || self.shadow_buf.is_empty() {
            self.shadow_buf.clear();
            return;
        }
        let gl = &self.gl;
        gl.bind_vertex_array(Some(&self.scene_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.scene_vbo));
        unsafe {
            let view = js_sys::Float32Array::view(&self.shadow_buf);
            gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &view, GL::DYNAMIC_DRAW);
        }
        let count = (self.shadow_buf.len() / VERTS_STRIDE_FLOATS) as i32;
        gl.draw_arrays(GL::TRIANGLES, 0, count);
        self.shadow_buf.clear();
    }

    pub fn begin_frame(
        &mut self,
        cam_pos: [f32; 3],
        sky_top: [f32; 3],
        sky_hor: [f32; 3],
        mvp: &[f32; 16],
        light_vp: &[f32; 16],
        time_sec: f32,
        sun_dir: [f32; 3],
        day_phase: f32,
        flash: f32,
    ) {
        self.cam_pos = cam_pos;
        let gl = &self.gl;
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.fbo));
        gl.viewport(0, 0, self.fbo_w, self.fbo_h);
        gl.clear_color(
            (sky_hor[0] + flash).min(1.0),
            (sky_hor[1] + flash).min(1.0),
            (sky_hor[2] + flash).min(1.0),
            0.0,
        );
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);

        if self.preset.uses_volumetric_sky() {
            gl.disable(GL::DEPTH_TEST);
            gl.depth_mask(false);
            gl.use_program(Some(&self.sky_prog));
            gl.uniform3f(self.u_sky_p_top.as_ref(), sky_top[0], sky_top[1], sky_top[2]);
            gl.uniform3f(self.u_sky_p_hor.as_ref(), sky_hor[0], sky_hor[1], sky_hor[2]);
            gl.uniform2f(self.u_sky_p_sun.as_ref(), 0.5 + sun_dir[0] * 0.35, 0.28 + sun_dir[1].abs() * 0.45);
            gl.uniform1f(self.u_sky_p_time.as_ref(), time_sec);
            gl.uniform1f(self.u_sky_p_day.as_ref(), day_phase);
            gl.uniform1f(self.u_sky_p_flash.as_ref(), flash);
            gl.bind_vertex_array(Some(&self.quad_vao));
            gl.draw_arrays(GL::TRIANGLES, 0, 6);
            gl.depth_mask(true);
            gl.enable(GL::DEPTH_TEST);
        }

        gl.use_program(Some(&self.scene_prog));
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.atlas_tex));
        gl.uniform1i(self.u_atlas.as_ref(), 0);
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.shadow_tex));
        gl.uniform1i(self.u_shadow_map.as_ref(), 1);
        gl.active_texture(GL::TEXTURE2);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.orm_tex));
        gl.uniform1i(self.u_orm_atlas.as_ref(), 2);
        gl.uniform1f(
            self.u_use_shadow.as_ref(),
            if self.shadow_ready && self.shadows_enabled && self.preset.uses_shadow_map() { 1.0 } else { 0.0 },
        );

        gl.uniform_matrix4fv_with_f32_array(self.u_mvp.as_ref(), false, mvp);
        gl.uniform_matrix4fv_with_f32_array(self.u_light_vp.as_ref(), false, light_vp);
        gl.uniform3f(self.u_cam_pos.as_ref(), cam_pos[0], cam_pos[1], cam_pos[2]);
        gl.uniform3f(self.u_sky_top.as_ref(), sky_top[0], sky_top[1], sky_top[2]);
        gl.uniform3f(
            self.u_sky_hor.as_ref(),
            (sky_hor[0] + flash * 0.5).min(1.0),
            (sky_hor[1] + flash * 0.5).min(1.0),
            (sky_hor[2] + flash * 0.5).min(1.0),
        );
        gl.uniform1f(self.u_fog_far.as_ref(), self.preset.fog_far());
        gl.uniform1f(self.u_fog_enabled.as_ref(), if self.fog_enabled { 1.0 } else { 0.0 });
        gl.uniform1f(self.u_jitter.as_ref(), if self.jitter_enabled { 1.0 } else { 0.0 });
        gl.uniform3f(self.u_sun_dir.as_ref(), sun_dir[0], sun_dir[1], sun_dir[2]);
        gl.uniform1f(self.u_time.as_ref(), time_sec);
        gl.uniform1f(self.u_water_mode.as_ref(), 0.0);
        gl.uniform1f(self.u_unlit.as_ref(), 0.0);
        gl.uniform1f(self.u_day_phase.as_ref(), day_phase);
        self.batch_buf.clear();
    }

    #[inline]
    pub fn tile_uv(tile_idx: u8) -> (f32, f32, f32, f32) {
        let u0 = (tile_idx % 4) as f32 * 0.25 + 0.008;
        let v0 = (tile_idx / 4) as f32 * 0.25 + 0.008;
        (u0, v0, u0 + 0.234, v0 + 0.234)
    }

    #[inline]
    fn push_vert(&mut self, p: [f32; 3], col: [f32; 3], uv: [f32; 2], norm: [f32; 3], mat_id: f32, ao: f32, emissive: f32) {
        self.batch_buf.extend_from_slice(&[
            p[0], p[1], p[2],
            col[0], col[1], col[2],
            uv[0], uv[1],
            norm[0], norm[1], norm[2],
            mat_id, ao, emissive,
        ]);
    }

    pub fn push_tri_smooth(
        &mut self,
        p0: [f32; 3], p1: [f32; 3], p2: [f32; 3],
        n0: [f32; 3], n1: [f32; 3], n2: [f32; 3],
        c0: [f32; 3], c1: [f32; 3], c2: [f32; 3],
        uv0: [f32; 2], uv1: [f32; 2], uv2: [f32; 2],
        mat_id: f32, ao0: f32, ao1: f32, ao2: f32, emissive: f32,
    ) {
        self.push_vert(p0, c0, uv0, n0, mat_id, ao0, emissive);
        self.push_vert(p1, c1, uv1, n1, mat_id, ao1, emissive);
        self.push_vert(p2, c2, uv2, n2, mat_id, ao2, emissive);
    }

    pub fn push_tri_flat(&mut self, p0: [f32; 3], p1: [f32; 3], p2: [f32; 3], col: [f32; 3], tile: u8, mat_id: f32, ao: f32, emissive: f32) {
        let e1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let e2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let n = norm3([
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ]);
        let (u0, v0, u1, v1) = Self::tile_uv(tile);
        self.push_vert(p0, col, [u0, v0], n, mat_id, ao, emissive);
        self.push_vert(p1, col, [u1, v0], n, mat_id, ao, emissive);
        self.push_vert(p2, col, [u1, v1], n, mat_id, ao, emissive);
    }

    pub fn push_box_mat(&mut self, center: [f32; 3], half: [f32; 3], col: [f32; 3], tile_idx: u8, mat_id: f32, ao: f32, emissive: f32) {
        let (u0, v0, u1, v1) = Self::tile_uv(tile_idx);
        let [cx, cy, cz] = center;
        let [hx, hy, hz] = half;
        let faces: [([f32; 3], [[f32; 3]; 4], f32); 6] = [
            ([0.0, 1.0, 0.0], [[cx - hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz - hz], [cx - hx, cy + hy, cz - hz]], ao),
            ([0.0, -1.0, 0.0], [[cx - hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz + hz], [cx - hx, cy - hy, cz + hz]], ao * 0.65),
            ([0.0, 0.0, 1.0], [[cx - hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz + hz]], ao * 0.92),
            ([0.0, 0.0, -1.0], [[cx + hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz - hz], [cx - hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz - hz]], ao * 0.92),
            ([1.0, 0.0, 0.0], [[cx + hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz + hz]], ao * 0.88),
            ([-1.0, 0.0, 0.0], [[cx - hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz + hz], [cx - hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz - hz]], ao * 0.88),
        ];
        let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        let idx = [0, 1, 2, 0, 2, 3];
        for (norm, pts, fao) in faces {
            for &i in &idx {
                self.push_vert(pts[i], col, uvs[i], norm, mat_id, fao, emissive);
            }
        }
    }

    pub fn push_oriented_box_mat(
        &mut self,
        center: [f32; 3], half: [f32; 3],
        yaw: f32, pitch: f32, roll: f32,
        col: [f32; 3], tile_idx: u8,
        mat_id: f32, ao: f32, emissive: f32,
    ) {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();
        let rot = |v: [f32; 3]| -> [f32; 3] {
            let x1 = v[0] * cr - v[1] * sr;
            let y1 = v[0] * sr + v[1] * cr;
            let z1 = v[2];
            let y2 = y1 * cp - z1 * sp;
            let z2 = y1 * sp + z1 * cp;
            [x1 * cy + z2 * sy, y2, -x1 * sy + z2 * cy]
        };

        let (u0, v0, u1, v1) = Self::tile_uv(tile_idx);
        let [hx, hy, hz] = half;
        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            ([0.0, 1.0, 0.0], [[-hx, hy, hz], [hx, hy, hz], [hx, hy, -hz], [-hx, hy, -hz]]),
            ([0.0, -1.0, 0.0], [[-hx, -hy, -hz], [hx, -hy, -hz], [hx, -hy, hz], [-hx, -hy, hz]]),
            ([0.0, 0.0, 1.0], [[-hx, -hy, hz], [hx, -hy, hz], [hx, hy, hz], [-hx, hy, hz]]),
            ([0.0, 0.0, -1.0], [[hx, -hy, -hz], [-hx, -hy, -hz], [-hx, hy, -hz], [hx, hy, -hz]]),
            ([1.0, 0.0, 0.0], [[hx, -hy, hz], [hx, -hy, -hz], [hx, hy, -hz], [hx, hy, hz]]),
            ([-1.0, 0.0, 0.0], [[-hx, -hy, -hz], [-hx, -hy, hz], [-hx, hy, hz], [-hx, hy, -hz]]),
        ];
        let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        let idx = [0, 1, 2, 0, 2, 3];
        for (norm, pts) in faces {
            let rn = rot(norm);
            for &i in &idx {
                let rp = rot(pts[i]);
                self.push_vert(
                    [center[0] + rp[0], center[1] + rp[1], center[2] + rp[2]],
                    col, uvs[i], rn, mat_id, ao, emissive,
                );
            }
        }
    }

    // Stage 1: Smooth organic Ellipsoid (creature torsos, heads, snouts, coconuts, domes)
    pub fn push_ellipsoid(
        &mut self,
        center: [f32; 3], radii: [f32; 3],
        yaw: f32, pitch: f32, roll: f32,
        segs_u: usize, segs_v: usize,
        col: [f32; 3], tile: u8, mat_id: f32, ao: f32, emissive: f32,
    ) {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();
        let rot = |v: [f32; 3]| -> [f32; 3] {
            let x1 = v[0] * cr - v[1] * sr;
            let y1 = v[0] * sr + v[1] * cr;
            let z1 = v[2];
            let y2 = y1 * cp - z1 * sp;
            let z2 = y1 * sp + z1 * cp;
            [x1 * cy + z2 * sy, y2, -x1 * sy + z2 * cy]
        };
        let (u0, v0, u1, v1) = Self::tile_uv(tile);
        let pi = std::f32::consts::PI;
        let tau = std::f32::consts::TAU;

        for iv in 0..segs_v {
            let t0 = (iv as f32) / (segs_v as f32);
            let t1 = ((iv + 1) as f32) / (segs_v as f32);
            let phi0 = t0 * pi;
            let phi1 = t1 * pi;
            let (sp0, cp0) = phi0.sin_cos();
            let (sp1, cp1) = phi1.sin_cos();
            for iu in 0..segs_u {
                let s0 = (iu as f32) / (segs_u as f32);
                let s1 = ((iu + 1) as f32) / (segs_u as f32);
                let th0 = s0 * tau;
                let th1 = s1 * tau;
                let (st0, ct0) = th0.sin_cos();
                let (st1, ct1) = th1.sin_cos();

                let mk = |sp_v: f32, cp_v: f32, st_v: f32, ct_v: f32| -> ([f32; 3], [f32; 3], f32) {
                    let dir = [sp_v * ct_v, cp_v, sp_v * st_v];
                    let lp = [dir[0] * radii[0], dir[1] * radii[1], dir[2] * radii[2]];
                    let wp = rot(lp);
                    let wn = norm3(rot([dir[0] / radii[0].max(0.01), dir[1] / radii[1].max(0.01), dir[2] / radii[2].max(0.01)]));
                    let vao = ao * (0.72 + 0.28 * (cp_v * 0.5 + 0.5));
                    ([center[0] + wp[0], center[1] + wp[1], center[2] + wp[2]], wn, vao)
                };

                let (p00, n00, a00) = mk(sp0, cp0, st0, ct0);
                let (p10, n10, a10) = mk(sp0, cp0, st1, ct1);
                let (p01, n01, a01) = mk(sp1, cp1, st0, ct0);
                let (p11, n11, a11) = mk(sp1, cp1, st1, ct1);
                let uv00 = [u0 + (u1 - u0) * s0, v0 + (v1 - v0) * t0];
                let uv10 = [u0 + (u1 - u0) * s1, v0 + (v1 - v0) * t0];
                let uv01 = [u0 + (u1 - u0) * s0, v0 + (v1 - v0) * t1];
                let uv11 = [u0 + (u1 - u0) * s1, v0 + (v1 - v0) * t1];

                if iv > 0 {
                    self.push_tri_smooth(p00, p01, p10, n00, n01, n10, col, col, col, uv00, uv01, uv10, mat_id, a00, a01, a10, emissive);
                }
                if iv + 1 < segs_v {
                    self.push_tri_smooth(p10, p01, p11, n10, n01, n11, col, col, col, uv10, uv01, uv11, mat_id, a10, a01, a11, emissive);
                }
            }
        }
    }

    // Stage 1: Tapered organic cylinder/cone limb (legs, palm trunks, tusks, antlers, fins, spears, barrels)
    pub fn push_tapered_limb(
        &mut self,
        p0: [f32; 3], p1: [f32; 3],
        r0: f32, r1: f32, sides: usize,
        col: [f32; 3], tile: u8, mat_id: f32, ao: f32, emissive: f32,
    ) {
        let axis = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let len = (axis[0] * axis[0] + axis[1] * axis[1] + axis[2] * axis[2]).sqrt();
        if len < 0.0005 { return; }
        let fwd = [axis[0] / len, axis[1] / len, axis[2] / len];
        let up_ref = if fwd[1].abs() > 0.92 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let right = norm3(cross3(fwd, up_ref));
        let up = cross3(right, fwd);
        let (u0, v0, u1, v1) = Self::tile_uv(tile);
        let tau = std::f32::consts::TAU;

        for i in 0..sides {
            let f0 = (i as f32) / (sides as f32);
            let f1 = ((i + 1) as f32) / (sides as f32);
            let (s0, c0) = (f0 * tau).sin_cos();
            let (s1, c1) = (f1 * tau).sin_cos();
            let d0 = [right[0] * c0 + up[0] * s0, right[1] * c0 + up[1] * s0, right[2] * c0 + up[2] * s0];
            let d1 = [right[0] * c1 + up[0] * s1, right[1] * c1 + up[1] * s1, right[2] * c1 + up[2] * s1];

            let b0 = [p0[0] + d0[0] * r0, p0[1] + d0[1] * r0, p0[2] + d0[2] * r0];
            let b1 = [p0[0] + d1[0] * r0, p0[1] + d1[1] * r0, p0[2] + d1[2] * r0];
            let t0 = [p1[0] + d0[0] * r1, p1[1] + d0[1] * r1, p1[2] + d0[2] * r1];
            let t1 = [p1[0] + d1[0] * r1, p1[1] + d1[1] * r1, p1[2] + d1[2] * r1];
            let uv_b0 = [u0 + (u1 - u0) * f0, v0];
            let uv_b1 = [u0 + (u1 - u0) * f1, v0];
            let uv_t0 = [u0 + (u1 - u0) * f0, v1];
            let uv_t1 = [u0 + (u1 - u0) * f1, v1];

            self.push_tri_smooth(b0, b1, t0, d0, d1, d0, col, col, col, uv_b0, uv_b1, uv_t0, mat_id, ao * 0.85, ao * 0.85, ao, emissive);
            if r1 > 0.005 {
                self.push_tri_smooth(b1, t1, t0, d1, d1, d0, col, col, col, uv_b1, uv_t1, uv_t0, mat_id, ao * 0.85, ao, ao, emissive);
            }
        }
    }

    // Stage 1: Organic chiseled boulder / ore rock
    pub fn push_faceted_rock(&mut self, center: [f32; 3], scale: [f32; 3], seed: u32, col: [f32; 3], tile: u8, mat_id: f32) {
        let base_dirs: [[f32; 3]; 14] = [
            [0.0, 1.0, 0.0], [0.0, -0.7, 0.0],
            [1.0, 0.25, 0.0], [0.5, 0.35, 0.86], [-0.5, 0.3, 0.86], [-1.0, 0.2, 0.0], [-0.5, 0.3, -0.86], [0.5, 0.28, -0.86],
            [0.85, -0.4, 0.48], [0.0, -0.45, 0.96], [-0.85, -0.4, 0.48], [-0.85, -0.4, -0.48], [0.0, -0.42, -0.96], [0.85, -0.4, -0.48],
        ];
        let mut pts = [[0.0f32; 3]; 14];
        for (i, d) in base_dirs.iter().enumerate() {
            let h = (((seed.wrapping_mul(2654435761)) ^ ((i as u32).wrapping_mul(2246822519))) & 255) as f32 / 255.0;
            let disp = 0.78 + h * 0.42;
            pts[i] = [
                center[0] + d[0] * scale[0] * disp,
                center[1] + d[1] * scale[1] * disp,
                center[2] + d[2] * scale[2] * disp,
            ];
        }
        // Top cap (0 -> ring 2..7)
        for i in 0..6 {
            let a = 2 + i;
            let b = 2 + (i + 1) % 6;
            self.push_tri_flat(pts[0], pts[b], pts[a], col, tile, mat_id, 1.0, 0.0);
        }
        // Mid band (ring 2..7 <-> ring 8..13)
        for i in 0..6 {
            let a0 = 2 + i;
            let a1 = 2 + (i + 1) % 6;
            let b0 = 8 + i;
            let b1 = 8 + (i + 1) % 6;
            self.push_tri_flat(pts[a0], pts[a1], pts[b0], col, tile, mat_id, 0.86, 0.0);
            self.push_tri_flat(pts[a1], pts[b1], pts[b0], col, tile, mat_id, 0.78, 0.0);
        }
    }

    // Stage 1: Arching wind-swaying multi-segment tropical palm frond (double-sided foliage!)
    pub fn push_curved_frond(
        &mut self,
        origin: [f32; 3], yaw: f32, droop: f32, len: f32, width: f32, sway: f32,
        col: [f32; 3], tile: u8,
    ) {
        let (sy, cy) = (yaw + sway * 0.08).sin_cos();
        let fwd = [sy, 0.0, -cy];
        let side = [cy, 0.0, sy];
        let (u0, v0, u1, v1) = Self::tile_uv(tile);
        let segs = 4;
        let mut prev_l = origin;
        let mut prev_r = origin;

        for s in 1..=segs {
            let t = (s as f32) / (segs as f32);
            let dist = t * len;
            let arch = (t * 2.1).sin() * 0.45 - t * t * droop + sway * t * 0.14;
            let w = width * (1.0 - (t - 0.35).abs() * 1.35).max(0.06);
            let cx = origin[0] + fwd[0] * dist;
            let cy_p = origin[1] + arch;
            let cz = origin[2] + fwd[2] * dist;
            let cur_l = [cx - side[0] * w, cy_p - w * 0.25, cz - side[2] * w];
            let cur_r = [cx + side[0] * w, cy_p - w * 0.25, cz + side[2] * w];
            let n_up = norm3([fwd[0] * 0.2, 1.0, fwd[2] * 0.2]);
            let n_dn = [-n_up[0], -n_up[1], -n_up[2]];
            let c_tip = [col[0] * (0.85 + 0.25 * t), col[1] * (0.88 + 0.22 * t), col[2] * (0.85 + 0.15 * t)];
            let ao = 0.72 + 0.28 * t;
            let ua = [u0, v0 + (v1 - v0) * t];
            let ub = [u1, v0 + (v1 - v0) * t];
            let upa = [u0, v0 + (v1 - v0) * ((s - 1) as f32 / segs as f32)];
            let upb = [u1, v0 + (v1 - v0) * ((s - 1) as f32 / segs as f32)];

            // Top face
            self.push_tri_smooth(prev_l, prev_r, cur_l, n_up, n_up, n_up, col, col, c_tip, upa, upb, ua, 1.0, ao, ao, ao, 0.0);
            self.push_tri_smooth(prev_r, cur_r, cur_l, n_up, n_up, n_up, col, c_tip, c_tip, upb, ub, ua, 1.0, ao, ao, ao, 0.0);
            // Underside (backlit SSS!)
            self.push_tri_smooth(prev_r, prev_l, cur_l, n_dn, n_dn, n_dn, col, col, c_tip, upb, upa, ua, 1.0, ao * 0.85, ao * 0.85, ao * 0.85, 0.0);
            self.push_tri_smooth(cur_r, prev_r, cur_l, n_dn, n_dn, n_dn, c_tip, col, c_tip, ub, upb, ua, 1.0, ao * 0.85, ao * 0.85, ao * 0.85, 0.0);

            prev_l = cur_l;
            prev_r = cur_r;
        }
    }

    pub fn push_blob_shadow(&mut self, x: f32, ground_y: f32, z: f32, r: f32) {
        if !self.shadows_enabled || !self.preset.uses_blob_shadows() {
            return;
        }
        let u = 0.875;
        let v = 0.875;
        let y = ground_y + 0.07;
        let pts = [
            [x - r, y, z + r],
            [x + r, y, z + r],
            [x + r, y, z - r],
            [x - r, y, z - r],
        ];
        let idx = [0, 1, 2, 0, 2, 3];
        for &i in &idx {
            self.push_vert(pts[i], [0.05, 0.06, 0.08], [u, v], [0.0, 1.0, 0.0], 0.0, 0.35, 0.0);
        }
    }

    pub fn push_hologram_box(&mut self, center: [f32; 3], half: [f32; 3], yaw: f32, valid: bool) {
        let col = if valid { [0.15, 0.98, 0.42] } else { [0.98, 0.22, 0.22] };
        self.push_oriented_box_mat(center, half, yaw, 0.0, 0.0, col, 12, 8.0, 1.0, 0.5);
    }

    pub fn flush_batch(&mut self, water_mode: u8, unlit_mode: u8) {
        if self.batch_buf.is_empty() {
            return;
        }
        let gl = &self.gl;
        let wm = match water_mode {
            1 => if matches!(self.preset, GraphicsPreset::Overdrive) { 2.0 } else { 1.0 },
            _ => 0.0,
        };
        gl.uniform1f(self.u_water_mode.as_ref(), wm);
        gl.uniform1f(self.u_unlit.as_ref(), unlit_mode as f32);
        if unlit_mode == 2 {
            gl.enable(GL::BLEND);
            gl.blend_func(GL::SRC_ALPHA, GL::ONE_MINUS_SRC_ALPHA);
        }
        gl.bind_vertex_array(Some(&self.scene_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&self.scene_vbo));
        unsafe {
            let view = js_sys::Float32Array::view(&self.batch_buf);
            gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &view, GL::DYNAMIC_DRAW);
        }
        let vert_count = (self.batch_buf.len() / VERTS_STRIDE_FLOATS) as i32;
        gl.draw_arrays(GL::TRIANGLES, 0, vert_count);
        if unlit_mode == 2 {
            gl.disable(GL::BLEND);
        }
        self.batch_buf.clear();
    }

    pub fn end_frame(&self, canvas_w: i32, canvas_h: i32, underwater: f32, damage_flash: f32, time_sec: f32) {
        let gl = &self.gl;
        gl.disable(GL::DEPTH_TEST);
        gl.bind_vertex_array(Some(&self.quad_vao));

        let use_bloom = self.bloom_enabled && self.preset.uses_bloom();
        if use_bloom {
            // Pass 1: Extract & horizontal blur -> bloom_fbo_a
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.bloom_fbo_a));
            gl.viewport(0, 0, self.bloom_w, self.bloom_h);
            gl.use_program(Some(&self.bloom_prog));
            gl.active_texture(GL::TEXTURE0);
            gl.bind_texture(GL::TEXTURE_2D, Some(&self.color_tex));
            gl.uniform1i(self.u_bl_tex.as_ref(), 0);
            gl.uniform2f(self.u_bl_dir.as_ref(), 1.0 / (self.bloom_w as f32), 0.0);
            gl.uniform1f(self.u_bl_extract.as_ref(), 1.0);
            gl.draw_arrays(GL::TRIANGLES, 0, 6);

            // Pass 2: Vertical blur -> bloom_fbo_b
            gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.bloom_fbo_b));
            gl.viewport(0, 0, self.bloom_w, self.bloom_h);
            gl.active_texture(GL::TEXTURE0);
            gl.bind_texture(GL::TEXTURE_2D, Some(&self.bloom_tex_a));
            gl.uniform2f(self.u_bl_dir.as_ref(), 0.0, 1.0 / (self.bloom_h as f32));
            gl.uniform1f(self.u_bl_extract.as_ref(), 0.0);
            gl.draw_arrays(GL::TRIANGLES, 0, 6);
        }

        // Final Composite: NEAREST retro upscale + LINEAR HDR Bloom + Underwater/Damage FX + ACES Filmic
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.viewport(0, 0, canvas_w.max(1), canvas_h.max(1));
        gl.use_program(Some(&self.quad_prog));
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.color_tex));
        gl.uniform1i(self.u_quad_tex.as_ref(), 0);
        gl.active_texture(GL::TEXTURE1);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.bloom_tex_b));
        gl.uniform1i(self.u_quad_bloom.as_ref(), 1);
        gl.uniform1f(
            self.u_quad_bloom_str.as_ref(),
            if use_bloom {
                match self.preset {
                    GraphicsPreset::Overdrive => 0.72,
                    GraphicsPreset::CrispRetro => 0.58,
                    _ => 0.42,
                }
            } else {
                0.0
            },
        );
        gl.uniform1f(self.u_quad_underwater.as_ref(), underwater);
        gl.uniform1f(self.u_quad_damage.as_ref(), damage_flash);
        gl.uniform1f(self.u_quad_time.as_ref(), time_sec);
        gl.draw_arrays(GL::TRIANGLES, 0, 6);
        gl.enable(GL::DEPTH_TEST);
    }
}

fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn norm3(v: [f32; 3]) -> [f32; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(0.0001);
    [v[0] / l, v[1] / l, v[2] / l]
}

fn create_procedural_atlas(gl: &GL) -> Result<WebGlTexture, JsValue> {
    let size = 256u32;
    let tile_sz = 64u32;
    let mut pixels = vec![255u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let tx = x / tile_sz;
            let ty = y / tile_sz;
            let lx = x % tile_sz;
            let ly = y % tile_sz;
            let tile = ty * 4 + tx;
            let h = ((lx.wrapping_mul(73856093)) ^ (ly.wrapping_mul(19349663)) ^ tile.wrapping_mul(83492791)) & 31;
            let (r, g, b);
            match tile {
                0 => {
                    let s = 238u8.saturating_sub((h / 2) as u8);
                    r = s; g = s; b = s.saturating_sub(6);
                }
                1 => {
                    let wave = if ((lx + ly * 2) % 14) < 2 { 252 } else { 216u8.saturating_sub((h / 2) as u8) };
                    r = wave.saturating_sub(10); g = wave; b = 255;
                }
                2 => {
                    let ring = if (ly % 10) < 2 { 156 } else { 224u8.saturating_sub((h / 2) as u8) };
                    r = ring; g = ring.saturating_sub(10); b = ring.saturating_sub(18);
                }
                3 => {
                    let mid = (lx as i32 - 32).abs();
                    let vein = if mid < 2 || ((lx + ly) % 10 == 0) { 175 } else { 240u8.saturating_sub((h / 2) as u8) };
                    r = vein.saturating_sub(10); g = vein; b = vein.saturating_sub(12);
                }
                4 => {
                    let crack = if (lx == ly && lx > 10 && lx < 54) || (lx + ly == 60) { 132 } else { 228u8.saturating_sub(h as u8) };
                    r = crack; g = crack; b = crack.saturating_add(4);
                }
                5 => {
                    let s = 216u8.saturating_sub(h as u8);
                    r = s; g = s.saturating_add(12); b = s;
                }
                6 => {
                    let rune = ((lx as i32 - 32).abs() < 3 && ly > 10 && ly < 54)
                        || (ly == 18 && lx > 14 && lx < 50)
                        || (ly == 44 && lx > 18 && lx < 46);
                    if rune { r = 255; g = 255; b = 255; } else { r = 178; g = 160; b = 200; }
                }
                7 => {
                    let seam = if ly % 16 == 0 || (lx == 0 && (ly / 16) % 2 == 0) { 142 } else { 236u8.saturating_sub((h / 2) as u8) };
                    r = seam; g = seam.saturating_sub(8); b = seam.saturating_sub(14);
                }
                8 => {
                    let border = lx < 2 || ly < 2 || lx > 61 || ly > 61;
                    let rivet = (lx == 6 || lx == 57) && (ly == 6 || ly == 57);
                    let s = if border { 172 } else if rivet { 255 } else { 234u8.saturating_sub((h / 4) as u8) };
                    r = s; g = s; b = s;
                }
                9 => {
                    let grain = if (ly % 6) == 0 { 228 } else { 244u8.saturating_sub((h / 2) as u8) };
                    r = grain; g = grain; b = grain;
                }
                10 => {
                    let glow = if lx > 12 && lx < 52 && ly > 12 && ly < 52 { 255 } else { 215 };
                    r = glow; g = glow.saturating_sub((h / 2) as u8); b = 215;
                }
                11 => {
                    let seam = if lx == 31 || ly == 31 || lx == 0 || ly == 0 { 155 } else { 224u8.saturating_sub((h / 2) as u8) };
                    r = seam; g = seam; b = seam;
                }
                12 => {
                    let edge = lx < 4 || ly < 4 || lx > 59 || ly > 59 || (lx / 8 + ly / 8) % 2 == 0;
                    let s = if edge { 255 } else { 135 };
                    r = s; g = s; b = s;
                }
                13 => {
                    let rib = if lx % 12 == 0 { 148 } else { 230u8.saturating_sub((h / 2) as u8) };
                    r = rib; g = rib.saturating_sub(12); b = rib.saturating_sub(18);
                }
                14 => {
                    let bolt = ((lx as i32) - 32).abs() < 5 && (ly % 12 < 9);
                    if bolt { r = 255; g = 255; b = 255; } else { r = 185; g = 200; b = 225; }
                }
                _ => {
                    r = 255; g = 255; b = 255;
                }
            }
            let i = ((y * size + x) * 4) as usize;
            pixels[i] = r;
            pixels[i + 1] = g;
            pixels[i + 2] = b;
            pixels[i + 3] = 255;
        }
    }
    let tex = gl.create_texture().ok_or("atlas")?;
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        GL::TEXTURE_2D, 0, GL::RGBA as i32, size as i32, size as i32, 0, GL::RGBA, GL::UNSIGNED_BYTE, Some(&pixels),
    )?;
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
    Ok(tex)
}

fn create_orm_atlas(gl: &GL) -> Result<WebGlTexture, JsValue> {
    // ArmorPaint / ambientCG / Poly Haven channel-packed ORM atlas (256x256, 4x4 of 64x64 tiles):
    //   R = Cavity Ambient Occlusion (crevices, plank seams, cracks, bark rings)
    //   G = Per-pixel Roughness (matte sand/wood/bark vs glossy metal/rivets/water/berries)
    //   B = Metallic (aircraft alloy, concrete rebar, ore veins, rivets)
    let size = 256u32;
    let tile_sz = 64u32;
    let mut pixels = vec![255u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let tx = x / tile_sz;
            let ty = y / tile_sz;
            let lx = x % tile_sz;
            let ly = y % tile_sz;
            let tile = ty * 4 + tx;
            let h = ((lx.wrapping_mul(73856093)) ^ (ly.wrapping_mul(19349663)) ^ tile.wrapping_mul(83492791)) & 31;
            let (ao, rough, metal): (u8, u8, u8) = match tile {
                0 => (235u8.saturating_sub((h / 2) as u8), 228u8.saturating_sub((h / 3) as u8), 0), // Sand / grass
                1 => (255, 22, 10),                                                                  // Ocean ripples
                2 => { // Palm bark rings
                    let seam = (ly % 10) < 2;
                    (if seam { 145 } else { 235 }, if seam { 248 } else { 218 }, 0)
                }
                3 => { // Palm frond veins
                    let vein = (lx as i32 - 32).abs() < 2 || ((lx + ly) % 10 == 0);
                    (if vein { 188 } else { 245 }, if vein { 155 } else { 182 }, 0)
                }
                4 => { // Cracked rock / ore
                    let crack = (lx == ly && lx > 10 && lx < 54) || (lx + ly == 60);
                    (if crack { 112 } else { 238u8.saturating_sub((h / 2) as u8) }, if crack { 250 } else { 215 }, if crack { 40 } else { 0 })
                }
                5 => (220u8.saturating_sub((h / 2) as u8), 165, 0),                                  // Berry bush
                6 => { // Tiki shrine runes
                    let rune = ((lx as i32 - 32).abs() < 3 && ly > 10 && ly < 54)
                        || (ly == 18 && lx > 14 && lx < 50)
                        || (ly == 44 && lx > 18 && lx < 46);
                    (if rune { 130 } else { 235 }, if rune { 95 } else { 212 }, if rune { 120 } else { 0 })
                }
                7 => { // Timber planks / thatch weave
                    let seam = ly % 16 == 0 || (lx == 0 && (ly / 16) % 2 == 0);
                    (if seam { 122 } else { 240u8.saturating_sub((h / 2) as u8) }, if seam { 246 } else { 208 }, 0)
                }
                8 => { // Riveted aircraft alloy metal
                    let border = lx < 2 || ly < 2 || lx > 61 || ly > 61;
                    let rivet = (lx == 6 || lx == 57) && (ly == 6 || ly == 57);
                    (if border { 145 } else { 248 }, if rivet { 38 } else if border { 120 } else { 64 }, 212)
                }
                9 => (232, 224u8.saturating_sub((h / 2) as u8), 0),                                  // Fur / cloth
                10 => (255, 80, 0),                                                                  // Fire / embers
                11 => { // Concrete bunker blocks
                    let seam = lx == 31 || ly == 31 || lx == 0 || ly == 0;
                    (if seam { 132 } else { 238u8.saturating_sub((h / 2) as u8) }, if seam { 250 } else { 228 }, 0)
                }
                12 => (255, 110, 0),                                                                 // Hologram
                13 => { // Canoe wood ribs
                    let rib = lx % 12 == 0;
                    (if rib { 136 } else { 236 }, if rib { 235 } else { 196 }, 0)
                }
                _ => (255, 180, 0),
            };
            let i = ((y * size + x) * 4) as usize;
            pixels[i] = ao;
            pixels[i + 1] = rough;
            pixels[i + 2] = metal;
            pixels[i + 3] = 255;
        }
    }
    let tex = gl.create_texture().ok_or("orm_atlas")?;
    gl.bind_texture(GL::TEXTURE_2D, Some(&tex));
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
        GL::TEXTURE_2D, 0, GL::RGBA as i32, size as i32, size as i32, 0, GL::RGBA, GL::UNSIGNED_BYTE, Some(&pixels),
    )?;
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);
    Ok(tex)
}

fn compile_shader(gl: &GL, kind: u32, src: &str) -> Result<WebGlShader, JsValue> {
    let s = gl.create_shader(kind).ok_or("shader")?;
    gl.shader_source(&s, src);
    gl.compile_shader(&s);
    if !gl.get_shader_parameter(&s, GL::COMPILE_STATUS).as_bool().unwrap_or(false) {
        let log = gl.get_shader_info_log(&s).unwrap_or_default();
        return Err(JsValue::from_str(&log));
    }
    Ok(s)
}

fn link_program(gl: &GL, vs: &str, fs: &str) -> Result<WebGlProgram, JsValue> {
    let v = compile_shader(gl, GL::VERTEX_SHADER, vs)?;
    let f = compile_shader(gl, GL::FRAGMENT_SHADER, fs)?;
    let p = gl.create_program().ok_or("prog")?;
    gl.attach_shader(&p, &v);
    gl.attach_shader(&p, &f);
    gl.link_program(&p);
    if !gl.get_program_parameter(&p, GL::LINK_STATUS).as_bool().unwrap_or(false) {
        let log = gl.get_program_info_log(&p).unwrap_or_default();
        return Err(JsValue::from_str(&log));
    }
    Ok(p)
}
