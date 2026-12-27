use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use web_sys::{
    WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer,
    WebGlShader, WebGlTexture, WebGlUniformLocation, WebGlVertexArrayObject,
};

const SHADOW_SIZE: i32 = 512;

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
            Self::Potato => 75.0,
            Self::Balanced => 130.0,
            Self::CrispRetro => 200.0,
            Self::Overdrive => 280.0,
        }
    }

    pub fn uses_blob_shadows(&self) -> bool {
        matches!(self, Self::Balanced)
    }

    pub fn uses_shadow_map(&self) -> bool {
        matches!(self, Self::CrispRetro | Self::Overdrive)
    }

    pub fn uses_volumetric_sky(&self) -> bool {
        matches!(self, Self::Overdrive)
    }

    pub fn dense_foliage(&self) -> bool {
        matches!(self, Self::Overdrive)
    }

    pub fn max_particles(&self) -> usize {
        match self {
            Self::Potato => 24,
            Self::Balanced => 80,
            Self::CrispRetro => 140,
            Self::Overdrive => 220,
        }
    }
}

pub struct Renderer {
    gl: GL,
    scene_prog: WebGlProgram,
    shadow_prog: WebGlProgram,
    sky_prog: WebGlProgram,
    quad_prog: WebGlProgram,
    fbo: WebGlFramebuffer,
    color_tex: WebGlTexture,
    depth_rb: WebGlRenderbuffer,
    shadow_fbo: WebGlFramebuffer,
    shadow_tex: WebGlTexture,
    atlas_tex: WebGlTexture,
    scene_vao: WebGlVertexArrayObject,
    scene_vbo: WebGlBuffer,
    quad_vao: WebGlVertexArrayObject,
    // scene uniforms
    u_mvp: Option<WebGlUniformLocation>,
    u_light_vp: Option<WebGlUniformLocation>,
    u_atlas: Option<WebGlUniformLocation>,
    u_shadow_map: Option<WebGlUniformLocation>,
    u_use_shadow: Option<WebGlUniformLocation>,
    u_fog_color: Option<WebGlUniformLocation>,
    u_fog_far: Option<WebGlUniformLocation>,
    u_jitter: Option<WebGlUniformLocation>,
    u_sun_dir: Option<WebGlUniformLocation>,
    u_time: Option<WebGlUniformLocation>,
    u_water_mode: Option<WebGlUniformLocation>,
    u_unlit: Option<WebGlUniformLocation>,
    // shadow uniforms
    u_sh_mvp: Option<WebGlUniformLocation>,
    // sky uniforms
    u_sky_top: Option<WebGlUniformLocation>,
    u_sky_hor: Option<WebGlUniformLocation>,
    u_sky_sun: Option<WebGlUniformLocation>,
    u_sky_time: Option<WebGlUniformLocation>,
    u_sky_day: Option<WebGlUniformLocation>,
    u_sky_flash: Option<WebGlUniformLocation>,
    // quad uniforms
    u_quad_tex: Option<WebGlUniformLocation>,
    pub fbo_w: i32,
    pub fbo_h: i32,
    pub jitter_enabled: bool,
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

        let scene_vs = r#"#version 300 es
        layout(location=0) in vec3 a_pos;
        layout(location=1) in vec3 a_col;
        layout(location=2) in vec2 a_uv;
        layout(location=3) in vec3 a_norm;
        uniform mat4 u_mvp;
        uniform mat4 u_light_vp;
        uniform float u_jitter;
        uniform vec3 u_sun_dir;
        uniform float u_unlit;
        out vec3 v_col;
        out vec2 v_uv;
        out float v_depth;
        out vec4 v_shadow_coord;
        out vec3 v_world_pos;
        void main() {
            vec4 clip = u_mvp * vec4(a_pos, 1.0);
            if (u_jitter > 0.5) {
                float grid = 180.0;
                float w = max(clip.w, 0.001);
                clip.xy = floor((clip.xy / w) * grid + 0.5) / grid * w;
            }
            gl_Position = clip;
            float ndotl = u_unlit > 0.5 ? 1.0 : mix(0.32, 1.0, max(dot(normalize(a_norm), normalize(u_sun_dir)), 0.0));
            v_col = a_col * ndotl;
            v_uv = a_uv;
            v_depth = clip.w;
            v_shadow_coord = u_light_vp * vec4(a_pos, 1.0);
            v_world_pos = a_pos;
        }"#;

        let scene_fs = r#"#version 300 es
        precision mediump float;
        in vec3 v_col;
        in vec2 v_uv;
        in float v_depth;
        in vec4 v_shadow_coord;
        in vec3 v_world_pos;
        uniform sampler2D u_atlas;
        uniform sampler2D u_shadow_map;
        uniform float u_use_shadow;
        uniform vec3 u_fog_color;
        uniform float u_fog_far;
        uniform float u_time;
        uniform float u_water_mode;
        uniform float u_unlit;
        out vec4 out_col;
        void main() {
            vec4 tex = texture(u_atlas, v_uv);
            vec3 col = v_col * tex.rgb;
            if (u_water_mode > 0.5) {
                float w1 = sin(v_world_pos.x * 0.65 + u_time * 2.4) * cos(v_world_pos.z * 0.62 + u_time * 1.9);
                float w2 = sin((v_world_pos.x - v_world_pos.z) * 1.25 - u_time * 3.1);
                float caustic = max(0.0, w1 * 0.6 + w2 * 0.4);
                col += vec3(0.08, 0.17, 0.22) * caustic;
                float r = length(v_world_pos.xz);
                float foam = smoothstep(50.0, 58.0, r) * (1.0 - smoothstep(58.0, 66.0, r));
                float foamLine = step(0.38, foam + 0.25 * sin(r * 1.5 - u_time * 3.2));
                col = mix(col, vec3(0.86, 0.94, 0.98), foamLine * 0.52);
                if (u_water_mode > 1.5) {
                    float fresnel = clamp(v_depth / 110.0, 0.0, 0.72);
                    col = mix(col, u_fog_color * 1.05 + vec3(0.05, 0.08, 0.12), fresnel * 0.65);
                }
            }
            if (u_use_shadow > 0.5 && u_unlit < 0.5 && u_water_mode < 0.5) {
                vec3 sc = v_shadow_coord.xyz / max(v_shadow_coord.w, 0.0001);
                sc = sc * 0.5 + 0.5;
                if (sc.x >= 0.0 && sc.x <= 1.0 && sc.y >= 0.0 && sc.y <= 1.0 && sc.z <= 1.0) {
                    float sd = texture(u_shadow_map, sc.xy).r;
                    if (sc.z - 0.006 > sd) {
                        col *= 0.62;
                    }
                }
            }
            float fogStart = u_fog_far * 0.22;
            float fog = clamp((v_depth - fogStart) / max(u_fog_far - fogStart, 1.0), 0.0, 1.0);
            out_col = vec4(mix(col, u_fog_color, fog * fog), u_unlit > 1.5 ? 0.55 : 1.0);
        }"#;

        let shadow_vs = r#"#version 300 es
        layout(location=0) in vec3 a_pos;
        uniform mat4 u_mvp;
        void main() {
            gl_Position = u_mvp * vec4(a_pos, 1.0);
        }"#;

        let shadow_fs = r#"#version 300 es
        precision mediump float;
        void main() {}"#;

        let sky_vs = r#"#version 300 es
        layout(location=0) in vec2 a_pos;
        out vec2 v_uv;
        void main() {
            v_uv = a_pos * 0.5 + 0.5;
            gl_Position = vec4(a_pos, 0.999, 1.0);
        }"#;

        let sky_fs = r#"#version 300 es
        precision mediump float;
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
        void main() {
            float t = clamp(v_uv.y, 0.0, 1.0);
            vec3 col = mix(u_hor, u_top, pow(t, 0.68));
            // Sunset/atmospheric band near horizon
            float band = exp(-abs(t - 0.18) * 7.5);
            col += vec3(0.28, 0.12, 0.04) * band * clamp(1.0 - abs(u_day - 0.2), 0.0, 1.0);
            // Soft pixel clouds
            vec2 cuv = floor(vec2(v_uv.x * 48.0 + u_time * 0.45, v_uv.y * 22.0));
            float cl = smoothstep(0.66, 0.84, sin(cuv.x * 0.42) * cos(cuv.y * 0.65) + 0.4 * sin(cuv.x * 0.17 + cuv.y * 0.25));
            col = mix(col, mix(u_hor, vec3(1.0, 0.98, 0.95), 0.65), cl * smoothstep(0.22, 0.72, t) * 0.35);
            // Sun or moon disc
            float d = length((v_uv - u_sun) * vec2(1.6, 1.0));
            float disc = smoothstep(0.085, 0.055, d);
            float halo = exp(-d * 6.0) * 0.45;
            vec3 discCol = u_day > 0.0 ? vec3(1.0, 0.94, 0.68) : vec3(0.84, 0.88, 1.0);
            col += discCol * (disc + halo);
            // Night stars
            if (u_day < 0.15 && t > 0.22) {
                vec2 sg = floor(v_uv * vec2(120.0, 68.0));
                float st = step(0.992, hash(sg));
                float tw = 0.65 + 0.35 * sin(u_time * 4.0 + sg.x * 3.1);
                col += vec3(0.9, 0.95, 1.0) * st * tw * clamp((0.15 - u_day) * 4.0, 0.0, 1.0);
            }
            col += vec3(0.8, 0.9, 1.0) * u_flash;
            out_col = vec4(col, 1.0);
        }"#;

        let quad_vs = r#"#version 300 es
        layout(location=0) in vec2 a_pos;
        out vec2 v_uv;
        void main() {
            v_uv = a_pos * 0.5 + 0.5;
            gl_Position = vec4(a_pos, 0.0, 1.0);
        }"#;

        let quad_fs = r#"#version 300 es
        precision mediump float;
        in vec2 v_uv;
        uniform sampler2D u_tex;
        out vec4 out_col;
        void main() {
            out_col = texture(u_tex, v_uv);
        }"#;

        let scene_prog = link_program(&gl, scene_vs, scene_fs)?;
        let shadow_prog = link_program(&gl, shadow_vs, shadow_fs)?;
        let sky_prog = link_program(&gl, sky_vs, sky_fs)?;
        let quad_prog = link_program(&gl, quad_vs, quad_fs)?;

        let scene_vao = gl.create_vertex_array().ok_or("vao")?;
        let scene_vbo = gl.create_buffer().ok_or("vbo")?;
        gl.bind_vertex_array(Some(&scene_vao));
        gl.bind_buffer(GL::ARRAY_BUFFER, Some(&scene_vbo));
        let stride = 11 * 4;
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_with_i32(0, 3, GL::FLOAT, false, stride, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 3, GL::FLOAT, false, stride, 3 * 4);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_with_i32(2, 2, GL::FLOAT, false, stride, 6 * 4);
        gl.enable_vertex_attrib_array(3);
        gl.vertex_attrib_pointer_with_i32(3, 3, GL::FLOAT, false, stride, 8 * 4);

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

        let fbo = gl.create_framebuffer().ok_or("fbo")?;
        let color_tex = gl.create_texture().ok_or("ctex")?;
        let depth_rb = gl.create_renderbuffer().ok_or("drb")?;

        // Shadow map FBO (512x512 depth texture)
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
        let u_shadow_map = gl.get_uniform_location(&scene_prog, "u_shadow_map");
        let u_use_shadow = gl.get_uniform_location(&scene_prog, "u_use_shadow");
        let u_fog_color = gl.get_uniform_location(&scene_prog, "u_fog_color");
        let u_fog_far = gl.get_uniform_location(&scene_prog, "u_fog_far");
        let u_jitter = gl.get_uniform_location(&scene_prog, "u_jitter");
        let u_sun_dir = gl.get_uniform_location(&scene_prog, "u_sun_dir");
        let u_time = gl.get_uniform_location(&scene_prog, "u_time");
        let u_water_mode = gl.get_uniform_location(&scene_prog, "u_water_mode");
        let u_unlit = gl.get_uniform_location(&scene_prog, "u_unlit");

        let u_sh_mvp = gl.get_uniform_location(&shadow_prog, "u_mvp");

        let u_sky_top = gl.get_uniform_location(&sky_prog, "u_top");
        let u_sky_hor = gl.get_uniform_location(&sky_prog, "u_hor");
        let u_sky_sun = gl.get_uniform_location(&sky_prog, "u_sun");
        let u_sky_time = gl.get_uniform_location(&sky_prog, "u_time");
        let u_sky_day = gl.get_uniform_location(&sky_prog, "u_day");
        let u_sky_flash = gl.get_uniform_location(&sky_prog, "u_flash");

        let u_quad_tex = gl.get_uniform_location(&quad_prog, "u_tex");

        let mut r = Self {
            gl,
            scene_prog,
            shadow_prog,
            sky_prog,
            quad_prog,
            fbo,
            color_tex,
            depth_rb,
            shadow_fbo,
            shadow_tex,
            atlas_tex,
            scene_vao,
            scene_vbo,
            quad_vao,
            u_mvp,
            u_light_vp,
            u_atlas,
            u_shadow_map,
            u_use_shadow,
            u_fog_color,
            u_fog_far,
            u_jitter,
            u_sun_dir,
            u_time,
            u_water_mode,
            u_unlit,
            u_sh_mvp,
            u_sky_top,
            u_sky_hor,
            u_sky_sun,
            u_sky_time,
            u_sky_day,
            u_sky_flash,
            u_quad_tex,
            fbo_w: 960,
            fbo_h: 540,
            jitter_enabled: true,
            preset: GraphicsPreset::Balanced,
            batch_buf: Vec::with_capacity(65536),
            shadow_buf: Vec::with_capacity(32768),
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

        let gl = &self.gl;
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.color_tex));
        let _ = gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            GL::TEXTURE_2D,
            0,
            GL::RGBA as i32,
            self.fbo_w,
            self.fbo_h,
            0,
            GL::RGBA,
            GL::UNSIGNED_BYTE,
            None,
        );
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MAG_FILTER, GL::NEAREST as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE as i32);

        gl.bind_renderbuffer(GL::RENDERBUFFER, Some(&self.depth_rb));
        gl.renderbuffer_storage(GL::RENDERBUFFER, GL::DEPTH_COMPONENT16, self.fbo_w, self.fbo_h);

        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.fbo));
        gl.framebuffer_texture_2d(
            GL::FRAMEBUFFER,
            GL::COLOR_ATTACHMENT0,
            GL::TEXTURE_2D,
            Some(&self.color_tex),
            0,
        );
        gl.framebuffer_renderbuffer(
            GL::FRAMEBUFFER,
            GL::DEPTH_ATTACHMENT,
            GL::RENDERBUFFER,
            Some(&self.depth_rb),
        );
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
    }

    pub fn in_range(&self, pos: [f32; 3]) -> bool {
        let max_d = self.preset.fog_far() + 18.0;
        let dx = pos[0] - self.cam_pos[0];
        let dz = pos[2] - self.cam_pos[2];
        dx * dx + dz * dz <= max_d * max_d
    }

    pub fn begin_shadow_pass(&mut self, light_vp: &[f32; 16]) {
        self.shadow_buf.clear();
        if !self.preset.uses_shadow_map() {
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
                self.shadow_buf.extend_from_slice(&[0.0; 8]);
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
        let count = (self.shadow_buf.len() / 11) as i32;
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
            1.0,
        );
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);

        if self.preset.uses_volumetric_sky() {
            gl.disable(GL::DEPTH_TEST);
            gl.depth_mask(false);
            gl.use_program(Some(&self.sky_prog));
            gl.uniform3f(self.u_sky_top.as_ref(), sky_top[0], sky_top[1], sky_top[2]);
            gl.uniform3f(self.u_sky_hor.as_ref(), sky_hor[0], sky_hor[1], sky_hor[2]);
            gl.uniform2f(self.u_sky_sun.as_ref(), 0.5 + sun_dir[0] * 0.35, 0.25 + sun_dir[1].abs() * 0.5);
            gl.uniform1f(self.u_sky_time.as_ref(), time_sec);
            gl.uniform1f(self.u_sky_day.as_ref(), day_phase);
            gl.uniform1f(self.u_sky_flash.as_ref(), flash);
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
        gl.uniform1f(
            self.u_use_shadow.as_ref(),
            if self.shadow_ready && self.preset.uses_shadow_map() { 1.0 } else { 0.0 },
        );

        gl.uniform_matrix4fv_with_f32_array(self.u_mvp.as_ref(), false, mvp);
        gl.uniform_matrix4fv_with_f32_array(self.u_light_vp.as_ref(), false, light_vp);
        gl.uniform3f(
            self.u_fog_color.as_ref(),
            (sky_hor[0] + flash * 0.5).min(1.0),
            (sky_hor[1] + flash * 0.5).min(1.0),
            (sky_hor[2] + flash * 0.5).min(1.0),
        );
        gl.uniform1f(self.u_fog_far.as_ref(), self.preset.fog_far());
        gl.uniform1f(self.u_jitter.as_ref(), if self.jitter_enabled { 1.0 } else { 0.0 });
        gl.uniform3f(self.u_sun_dir.as_ref(), sun_dir[0], sun_dir[1], sun_dir[2]);
        gl.uniform1f(self.u_time.as_ref(), time_sec);
        gl.uniform1f(self.u_water_mode.as_ref(), 0.0);
        gl.uniform1f(self.u_unlit.as_ref(), 0.0);
        self.batch_buf.clear();
    }

    pub fn push_box(&mut self, center: [f32; 3], half: [f32; 3], col: [f32; 3], tile_idx: u8) {
        let u0 = (tile_idx % 4) as f32 * 0.25 + 0.008;
        let v0 = (tile_idx / 4) as f32 * 0.25 + 0.008;
        let u1 = u0 + 0.234;
        let v1 = v0 + 0.234;
        let [cx, cy, cz] = center;
        let [hx, hy, hz] = half;

        let faces: [([f32; 3], [[f32; 3]; 4]); 6] = [
            ([0.0, 1.0, 0.0], [[cx - hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx + hx, cy + hy, cz - hz], [cx - hx, cy + hy, cz - hz]]),
            ([0.0, -1.0, 0.0], [[cx - hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy - hy, cz + hz], [cx - hx, cy - hy, cz + hz]]),
            ([0.0, 0.0, 1.0], [[cx - hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz + hz], [cx + hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz + hz]]),
            ([0.0, 0.0, -1.0], [[cx + hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz - hz], [cx - hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz - hz]]),
            ([1.0, 0.0, 0.0], [[cx + hx, cy - hy, cz + hz], [cx + hx, cy - hy, cz - hz], [cx + hx, cy + hy, cz - hz], [cx + hx, cy + hy, cz + hz]]),
            ([-1.0, 0.0, 0.0], [[cx - hx, cy - hy, cz - hz], [cx - hx, cy - hy, cz + hz], [cx - hx, cy + hy, cz + hz], [cx - hx, cy + hy, cz - hz]]),
        ];
        let uvs = [[u0, v0], [u1, v0], [u1, v1], [u0, v1]];
        let idx = [0, 1, 2, 0, 2, 3];
        for (norm, pts) in faces {
            for &i in &idx {
                self.batch_buf.extend_from_slice(&pts[i]);
                self.batch_buf.extend_from_slice(&col);
                self.batch_buf.extend_from_slice(&uvs[i]);
                self.batch_buf.extend_from_slice(&norm);
            }
        }
    }

    pub fn push_oriented_box(
        &mut self,
        center: [f32; 3],
        half: [f32; 3],
        yaw: f32,
        pitch: f32,
        roll: f32,
        col: [f32; 3],
        tile_idx: u8,
    ) {
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (sr, cr) = roll.sin_cos();
        let rot = |v: [f32; 3]| -> [f32; 3] {
            // Roll (Z)
            let x1 = v[0] * cr - v[1] * sr;
            let y1 = v[0] * sr + v[1] * cr;
            let z1 = v[2];
            // Pitch (X)
            let x2 = x1;
            let y2 = y1 * cp - z1 * sp;
            let z2 = y1 * sp + z1 * cp;
            // Yaw (Y)
            [x2 * cy + z2 * sy, y2, -x2 * sy + z2 * cy]
        };

        let u0 = (tile_idx % 4) as f32 * 0.25 + 0.008;
        let v0 = (tile_idx / 4) as f32 * 0.25 + 0.008;
        let u1 = u0 + 0.234;
        let v1 = v0 + 0.234;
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
                self.batch_buf.extend_from_slice(&[center[0] + rp[0], center[1] + rp[1], center[2] + rp[2]]);
                self.batch_buf.extend_from_slice(&col);
                self.batch_buf.extend_from_slice(&uvs[i]);
                self.batch_buf.extend_from_slice(&rn);
            }
        }
    }

    pub fn push_blob_shadow(&mut self, x: f32, ground_y: f32, z: f32, r: f32) {
        if !self.preset.uses_blob_shadows() {
            return;
        }
        let u = 0.875;
        let v = 0.875;
        let y = ground_y + 0.06;
        let pts = [
            [x - r, y, z + r],
            [x + r, y, z + r],
            [x + r, y, z - r],
            [x - r, y, z - r],
        ];
        let idx = [0, 1, 2, 0, 2, 3];
        for &i in &idx {
            self.batch_buf.extend_from_slice(&pts[i]);
            self.batch_buf.extend_from_slice(&[0.08, 0.08, 0.1]);
            self.batch_buf.extend_from_slice(&[u, v]);
            self.batch_buf.extend_from_slice(&[0.0, 1.0, 0.0]);
        }
    }

    pub fn push_hologram_box(&mut self, center: [f32; 3], half: [f32; 3], yaw: f32, valid: bool) {
        let col = if valid { [0.15, 0.96, 0.38] } else { [0.96, 0.2, 0.2] };
        self.push_oriented_box(center, half, yaw, 0.0, 0.0, col, 12);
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
        let vert_count = (self.batch_buf.len() / 11) as i32;
        gl.draw_arrays(GL::TRIANGLES, 0, vert_count);
        if unlit_mode == 2 {
            gl.disable(GL::BLEND);
        }
        self.batch_buf.clear();
    }

    pub fn end_frame(&self, canvas_w: i32, canvas_h: i32) {
        let gl = &self.gl;
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);
        gl.viewport(0, 0, canvas_w.max(1), canvas_h.max(1));
        gl.disable(GL::DEPTH_TEST);
        gl.use_program(Some(&self.quad_prog));
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, Some(&self.color_tex));
        gl.uniform1i(self.u_quad_tex.as_ref(), 0);
        gl.bind_vertex_array(Some(&self.quad_vao));
        gl.draw_arrays(GL::TRIANGLES, 0, 6);
        gl.enable(GL::DEPTH_TEST);
    }
}

fn create_procedural_atlas(gl: &GL) -> Result<WebGlTexture, JsValue> {
    let size = 128u32;
    let tile_sz = 32u32;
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
                    // Sand / grass pixel grain
                    let s = 232u8.saturating_sub(h as u8);
                    r = s; g = s; b = s.saturating_sub(8);
                }
                1 => {
                    // Ocean waves & foam speckles
                    let wave = if ((lx + ly * 2) % 10) < 2 { 250 } else { 205u8.saturating_sub((h / 2) as u8) };
                    r = wave.saturating_sub(14); g = wave; b = 255;
                }
                2 => {
                    // Palm bark rings
                    let ring = if (ly % 6) == 0 { 165 } else { 215u8.saturating_sub((h / 2) as u8) };
                    r = ring; g = ring.saturating_sub(10); b = ring.saturating_sub(18);
                }
                3 => {
                    // Palm leaf fronds
                    let vein = if lx == 16 || ((lx + ly) % 7 == 0) { 170 } else { 235u8.saturating_sub(h as u8) };
                    r = vein.saturating_sub(12); g = vein; b = vein.saturating_sub(12);
                }
                4 => {
                    // Cracked stone / ore
                    let crack = if (lx == ly && lx > 6 && lx < 26) || (lx + ly == 30) { 130 } else { 225u8.saturating_sub(h as u8) };
                    r = crack; g = crack; b = crack.saturating_add(4);
                }
                5 => {
                    // Berry bush speckles
                    if (h % 9 == 0) && lx > 4 && lx < 28 && ly > 4 && ly < 28 {
                        r = 255; g = 180; b = 180;
                    } else {
                        let s = 210u8.saturating_sub(h as u8);
                        r = s; g = s; b = s;
                    }
                }
                6 => {
                    // Glowing shrine runes
                    let rune = (lx == 15 || lx == 16) && ly > 5 && ly < 26
                        || (ly == 10 && lx > 8 && lx < 24)
                        || (ly == 20 && lx > 10 && lx < 22);
                    if rune { r = 255; g = 255; b = 255; } else { r = 170; g = 150; b = 195; }
                }
                7 => {
                    // Timber planks / thatch
                    let seam = if ly % 8 == 0 || (lx == 0 && (ly / 8) % 2 == 0) { 138 } else { 232u8.saturating_sub((h / 2) as u8) };
                    r = seam; g = seam.saturating_sub(8); b = seam.saturating_sub(16);
                }
                8 => {
                    // Riveted aircraft metal
                    let border = lx == 0 || ly == 0 || lx == 31 || ly == 31;
                    let rivet = (lx == 3 || lx == 28) && (ly == 3 || ly == 28);
                    let s = if border { 165 } else if rivet { 255 } else { 228u8.saturating_sub((h / 3) as u8) };
                    r = s; g = s; b = s;
                }
                9 => {
                    // Fur / scales / warpaint
                    let stripe = if (ly / 4) % 2 == 0 { 235 } else { 195 };
                    let s = stripe - (h / 2) as u8;
                    r = s; g = s; b = s;
                }
                10 => {
                    // Fire embers / plasma
                    let glow = if lx > 6 && lx < 26 && ly > 6 && ly < 26 { 255 } else { 200 };
                    r = glow; g = glow.saturating_sub(h as u8); b = 210;
                }
                11 => {
                    // Concrete bunker seams
                    let seam = if lx == 15 || ly == 15 || lx == 0 || ly == 0 { 148 } else { 218u8.saturating_sub((h / 2) as u8) };
                    r = seam; g = seam; b = seam;
                }
                12 => {
                    // Checkered hologram preview grid
                    let edge = lx < 3 || ly < 3 || lx > 28 || ly > 28 || (lx / 4 + ly / 4) % 2 == 0;
                    let s = if edge { 255 } else { 130 };
                    r = s; g = s; b = s;
                }
                13 => {
                    // Canoe wood ribs
                    let rib = if lx % 6 == 0 { 145 } else { 225u8.saturating_sub((h / 2) as u8) };
                    r = rib; g = rib.saturating_sub(12); b = rib.saturating_sub(20);
                }
                14 => {
                    // Storm / lightning tile
                    let bolt = ((lx as i32) - 16).abs() < 3 && (ly % 7 < 5);
                    if bolt { r = 255; g = 255; b = 255; } else { r = 175; g = 190; b = 215; }
                }
                _ => {
                    // Tile 15: solid white (particles / blob shadows)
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
        GL::TEXTURE_2D,
        0,
        GL::RGBA as i32,
        size as i32,
        size as i32,
        0,
        GL::RGBA,
        GL::UNSIGNED_BYTE,
        Some(&pixels),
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
