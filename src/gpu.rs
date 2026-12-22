//! A small WebGL2 renderer: shadow map, one HDR pass, bloom, finish. Knows nothing about booking.

use crate::{mesh::Mesh, shaders as sh};
use glam::{Mat4, Vec2, Vec3, Vec4};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    HtmlCanvasElement, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlRenderbuffer, WebGlTexture,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

type Res<T> = Result<T, JsValue>;

pub struct Program {
    id: WebGlProgram,
    gl: Gl,
}
impl Program {
    fn loc(&self, name: &str) -> Option<WebGlUniformLocation> {
        // ponytail: looked up by name on every set; cache the locations if CPU time ever shows up
        self.gl.get_uniform_location(&self.id, name)
    }
    pub fn f(&self, n: &str, v: f32) -> &Self {
        self.gl.uniform1f(self.loc(n).as_ref(), v);
        self
    }
    pub fn i(&self, n: &str, v: i32) -> &Self {
        self.gl.uniform1i(self.loc(n).as_ref(), v);
        self
    }
    pub fn v2(&self, n: &str, v: Vec2) -> &Self {
        self.gl.uniform2f(self.loc(n).as_ref(), v.x, v.y);
        self
    }
    pub fn v3(&self, n: &str, v: Vec3) -> &Self {
        self.gl.uniform3f(self.loc(n).as_ref(), v.x, v.y, v.z);
        self
    }
    pub fn v4(&self, n: &str, v: Vec4) -> &Self {
        self.gl.uniform4f(self.loc(n).as_ref(), v.x, v.y, v.z, v.w);
        self
    }
    pub fn m(&self, n: &str, v: &Mat4) -> &Self {
        self.gl.uniform_matrix4fv_with_f32_array(self.loc(n).as_ref(), false, &v.to_cols_array());
        self
    }
    pub fn on(&self) -> &Self {
        self.gl.use_program(Some(&self.id));
        self
    }
}

/// A mesh on the GPU with its instances: position + mirror, colour + flag.
pub struct Model {
    vao: WebGlVertexArrayObject,
    data: [WebGlBuffer; 2],
    inst: WebGlBuffer,
    count: i32,
    pub n: i32,
}

struct Target {
    fbo: WebGlFramebuffer,
    tex: WebGlTexture,
    w: i32,
    h: i32,
}

/// One rung of the quality ladder.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Level {
    pub scale: f64,
    pub msaa: i32,
    pub bloom: bool,
}

pub struct Gpu {
    pub gl: Gl,
    pub canvas: HtmlCanvasElement,
    pub back: Program,
    pub solid: Program,
    pub shell: Program,
    shadow_solid: Program,
    down: Program,
    up: Program,
    finish: Program,
    empty: WebGlVertexArrayObject,
    shadow: Target,
    msaa: Option<(WebGlFramebuffer, [WebGlRenderbuffer; 2])>,
    colour: Option<Target>,
    chain: Vec<Target>,
    pub size: (i32, i32),
    level: Level,
    half_float: bool,
}

const SHADOW: i32 = 2048;

impl Gpu {
    pub fn new(canvas: HtmlCanvasElement, level: Level) -> Res<Self> {
        let opts = js_sys::Object::new();
        for (k, v) in [("antialias", false), ("alpha", false), ("depth", false)] {
            js_sys::Reflect::set(&opts, &k.into(), &v.into())?;
        }
        js_sys::Reflect::set(&opts, &"powerPreference".into(), &"high-performance".into())?;
        let gl: Gl = canvas.get_context_with_context_options("webgl2", &opts)?.ok_or("WebGL 2 is not available")?.dyn_into()?;
        let half_float = gl.get_extension("EXT_color_buffer_float")?.is_some();
        let prog = |vs: &str, fs: &str| program(&gl, vs, fs);
        let lit = |fs: &str| format!("{}{}{}", sh::COMMON, sh::LIGHT, fs);
        let back = prog(sh::FULL_VS, &format!("{}{}", sh::COMMON, sh::BACK_FS))?;
        let solid = prog(sh::VS, &lit(sh::SOLID_FS))?;
        let shell = prog(sh::VS, &lit(sh::SHELL_FS))?;
        let shadow_solid = prog(sh::VS, sh::SHADOW_FS)?;
        let down = prog(sh::FULL_VS, sh::DOWN_FS)?;
        let up = prog(sh::FULL_VS, sh::UP_FS)?;
        let finish = prog(sh::FULL_VS, sh::FINISH_FS)?;

        let tex = gl.create_texture().ok_or("texture")?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&tex));
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, Gl::DEPTH_COMPONENT24, SHADOW, SHADOW);
        for (k, v) in [
            (Gl::TEXTURE_COMPARE_MODE, Gl::COMPARE_REF_TO_TEXTURE),
            (Gl::TEXTURE_COMPARE_FUNC, Gl::LEQUAL),
            (Gl::TEXTURE_MIN_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_MAG_FILTER, Gl::LINEAR),
            (Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE),
            (Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(Gl::TEXTURE_2D, k, v as i32);
        }
        let fbo = gl.create_framebuffer().ok_or("framebuffer")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
        gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::DEPTH_ATTACHMENT, Gl::TEXTURE_2D, Some(&tex), 0);
        gl.draw_buffers(&js_sys::Array::of1(&Gl::NONE.into()));
        let shadow = Target { fbo, tex, w: SHADOW, h: SHADOW };
        let empty = gl.create_vertex_array().ok_or("vao")?;
        Ok(Gpu {
            gl,
            canvas,
            back,
            solid,
            shell,
            shadow_solid,
            down,
            up,
            finish,
            empty,
            shadow,
            msaa: None,
            colour: None,
            chain: vec![],
            size: (0, 0),
            level,
            half_float,
        })
    }

    pub fn chip(&self) -> String {
        self.gl.get_parameter(Gl::RENDERER).ok().and_then(|v| v.as_string()).unwrap_or_default()
    }

    pub fn model(&self, m: &Mesh) -> Res<Model> {
        let gl = &self.gl;
        let vao = gl.create_vertex_array().ok_or("vao")?;
        gl.bind_vertex_array(Some(&vao));
        let vb = gl.create_buffer().ok_or("buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&vb));
        gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, bytemuck::cast_slice(&m.v), Gl::STATIC_DRAW);
        for (at, n, off) in [(0, 3, 0), (1, 3, 12), (2, 4, 24)] {
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_with_i32(at, n, Gl::FLOAT, false, 40, off);
        }
        let ib = gl.create_buffer().ok_or("buffer")?;
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, Some(&ib));
        gl.buffer_data_with_u8_array(Gl::ELEMENT_ARRAY_BUFFER, bytemuck::cast_slice(&m.i), Gl::STATIC_DRAW);
        let inst = gl.create_buffer().ok_or("buffer")?;
        gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&inst));
        for (at, off) in [(3, 0), (4, 16)] {
            gl.enable_vertex_attrib_array(at);
            gl.vertex_attrib_pointer_with_i32(at, 4, Gl::FLOAT, false, 32, off);
            gl.vertex_attrib_divisor(at, 1);
        }
        gl.bind_vertex_array(None);
        let mut model = Model { vao, data: [vb, ib], inst, count: m.i.len() as i32, n: 0 };
        self.instances(&mut model, &[[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]]);
        Ok(model)
    }

    pub fn instances(&self, m: &mut Model, data: &[[f32; 8]]) {
        self.gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&m.inst));
        self.gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, bytemuck::cast_slice(data), Gl::DYNAMIC_DRAW);
        m.n = data.len() as i32;
    }

    pub fn draw(&self, m: &Model) {
        self.gl.bind_vertex_array(Some(&m.vao));
        self.gl.draw_elements_instanced_with_i32(Gl::TRIANGLES, m.count, Gl::UNSIGNED_INT, 0, m.n);
    }

    pub fn forget(&self, m: &Model) {
        self.gl.delete_vertex_array(Some(&m.vao));
        m.data.iter().chain([&m.inst]).for_each(|b| self.gl.delete_buffer(Some(b)));
    }
    pub fn forget_picture(&self, t: &WebGlTexture) {
        self.gl.delete_texture(Some(t));
    }

    /// Upload a 2D canvas (the livery lettering and the route board).
    pub fn picture(&self, old: Option<WebGlTexture>, c: &HtmlCanvasElement) -> Res<WebGlTexture> {
        let gl = &self.gl;
        let t = old.or_else(|| gl.create_texture()).ok_or("texture")?;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&t));
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 1);
        gl.pixel_storei(Gl::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
        gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(
            Gl::TEXTURE_2D,
            0,
            Gl::SRGB8_ALPHA8 as i32,
            Gl::RGBA,
            Gl::UNSIGNED_BYTE,
            c,
        )?;
        gl.pixel_storei(Gl::UNPACK_FLIP_Y_WEBGL, 0);
        gl.generate_mipmap(Gl::TEXTURE_2D);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
        Ok(t)
    }
    pub fn bind(&self, unit: u32, t: &WebGlTexture) {
        self.gl.active_texture(Gl::TEXTURE0 + unit);
        self.gl.bind_texture(Gl::TEXTURE_2D, Some(t));
    }
    pub fn bind_shadow(&self) {
        self.bind(1, &self.shadow.tex);
    }

    fn target(&self, w: i32, h: i32) -> Res<Target> {
        let gl = &self.gl;
        let tex = gl.create_texture().ok_or("texture")?;
        gl.active_texture(Gl::TEXTURE0);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&tex));
        gl.tex_storage_2d(Gl::TEXTURE_2D, 1, self.format(), w, h);
        for k in [Gl::TEXTURE_MIN_FILTER, Gl::TEXTURE_MAG_FILTER] {
            gl.tex_parameteri(Gl::TEXTURE_2D, k, Gl::LINEAR as i32);
        }
        for k in [Gl::TEXTURE_WRAP_S, Gl::TEXTURE_WRAP_T] {
            gl.tex_parameteri(Gl::TEXTURE_2D, k, Gl::CLAMP_TO_EDGE as i32);
        }
        let fbo = gl.create_framebuffer().ok_or("framebuffer")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
        gl.framebuffer_texture_2d(Gl::FRAMEBUFFER, Gl::COLOR_ATTACHMENT0, Gl::TEXTURE_2D, Some(&tex), 0);
        Ok(Target { fbo, tex, w, h })
    }
    fn format(&self) -> u32 {
        // without float targets the picture still works, it just clips before the tone curve
        if self.half_float { Gl::RGBA16F } else { Gl::RGBA8 }
    }

    pub fn set_level(&mut self, l: Level) {
        self.level = l;
        self.size = (0, 0);
    }

    /// Match the drawing size to the element. Returns true when it changed.
    pub fn fit(&mut self) -> Res<bool> {
        let k = self.level.scale;
        let w = ((self.canvas.client_width() as f64 * k) as i32).max(2);
        let h = ((self.canvas.client_height() as f64 * k) as i32).max(2);
        if (w, h) == self.size {
            return Ok(false);
        }
        self.size = (w, h);
        self.canvas.set_width(w as u32);
        self.canvas.set_height(h as u32);
        let gl = self.gl.clone();
        for t in self.colour.take().into_iter().chain(self.chain.drain(..)) {
            gl.delete_framebuffer(Some(&t.fbo));
            gl.delete_texture(Some(&t.tex));
        }
        if let Some((f, rs)) = self.msaa.take() {
            gl.delete_framebuffer(Some(&f));
            rs.iter().for_each(|r| gl.delete_renderbuffer(Some(r)));
        }
        let most = gl.get_parameter(Gl::MAX_SAMPLES)?.as_f64().unwrap_or(0.0) as i32;
        let fbo = gl.create_framebuffer().ok_or("framebuffer")?;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));
        let buf = |fmt: u32, at: u32| -> Res<WebGlRenderbuffer> {
            let r = gl.create_renderbuffer().ok_or("renderbuffer")?;
            gl.bind_renderbuffer(Gl::RENDERBUFFER, Some(&r));
            gl.renderbuffer_storage_multisample(Gl::RENDERBUFFER, self.level.msaa.min(most), fmt, w, h);
            gl.framebuffer_renderbuffer(Gl::FRAMEBUFFER, at, Gl::RENDERBUFFER, Some(&r));
            Ok(r)
        };
        let rs = [buf(self.format(), Gl::COLOR_ATTACHMENT0)?, buf(Gl::DEPTH_COMPONENT24, Gl::DEPTH_ATTACHMENT)?];
        self.msaa = Some((fbo, rs));
        self.colour = Some(self.target(w, h)?);
        let (mut a, mut b) = (w / 2, h / 2);
        while self.level.bloom && self.chain.len() < 5 && a.min(b) > 8 {
            let t = self.target(a, b)?;
            self.chain.push(t);
            (a, b) = (a / 2, b / 2);
        }
        Ok(true)
    }

    /// Start the shadow pass. Draw with `shell` (uGlass = 2) and the returned program.
    pub fn begin_shadow(&self) -> &Program {
        let gl = &self.gl;
        // the map can't be read while it is being drawn
        gl.active_texture(Gl::TEXTURE1);
        gl.bind_texture(Gl::TEXTURE_2D, None);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&self.shadow.fbo));
        gl.viewport(0, 0, SHADOW, SHADOW);
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_mask(true);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        &self.shadow_solid
    }

    pub fn begin(&self) {
        let gl = &self.gl;
        gl.bind_framebuffer(Gl::FRAMEBUFFER, self.msaa.as_ref().map(|m| &m.0));
        gl.viewport(0, 0, self.size.0, self.size.1);
        gl.depth_mask(true);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        gl.disable(Gl::BLEND);
        self.bind_shadow();
    }
    pub fn fullscreen(&self) {
        self.gl.bind_vertex_array(Some(&self.empty));
        self.gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }
    pub fn depth(&self, on: bool) {
        if on { self.gl.enable(Gl::DEPTH_TEST) } else { self.gl.disable(Gl::DEPTH_TEST) }
    }
    pub fn blend(&self, on: bool) {
        self.gl.depth_mask(!on);
        if on {
            self.gl.enable(Gl::BLEND);
            self.gl.blend_func(Gl::ONE, Gl::ONE_MINUS_SRC_ALPHA);
        } else {
            self.gl.disable(Gl::BLEND);
        }
    }

    pub fn end(&self, time: f32, exposure: f32) {
        let gl = &self.gl;
        let Some(colour) = &self.colour else { return };
        let (w, h) = self.size;
        self.blend(false);
        self.depth(false);
        gl.bind_framebuffer(Gl::READ_FRAMEBUFFER, self.msaa.as_ref().map(|m| &m.0));
        gl.bind_framebuffer(Gl::DRAW_FRAMEBUFFER, Some(&colour.fbo));
        gl.blit_framebuffer(0, 0, w, h, 0, 0, w, h, Gl::COLOR_BUFFER_BIT, Gl::NEAREST);
        let px = |t: &Target| Vec2::new(1.0 / t.w as f32, 1.0 / t.h as f32);
        let into = |t: &Target| {
            gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&t.fbo));
            gl.viewport(0, 0, t.w, t.h);
        };
        self.down.on().i("uTex", 0);
        let mut src = colour;
        for (k, t) in self.chain.iter().enumerate() {
            into(t);
            self.bind(0, &src.tex);
            self.down.f("uFirst", if k == 0 { 1.0 } else { 0.0 }).v2("uPx", px(src) * 0.5);
            self.fullscreen();
            src = t;
        }
        self.up.on().i("uTex", 0);
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::ONE, Gl::ONE);
        for k in (1..self.chain.len()).rev() {
            into(&self.chain[k - 1]);
            self.bind(0, &self.chain[k].tex);
            self.up.v2("uPx", px(&self.chain[k]) * 0.5);
            self.fullscreen();
        }
        gl.disable(Gl::BLEND);
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.viewport(0, 0, w, h);
        self.bind(2, &self.chain.first().unwrap_or(colour).tex);
        self.bind(0, &colour.tex);
        let bloom = if self.chain.is_empty() { 0.0 } else { 0.4 };
        self.finish.on().i("uTex", 0).i("uBloom", 2).f("uBloomOn", bloom).f("uTime", time).f("uExposure", exposure).v2("uPx", px(colour));
        self.fullscreen();
    }
}

fn program(gl: &Gl, vs: &str, fs: &str) -> Res<Program> {
    let id = gl.create_program().ok_or("program")?;
    for (kind, src) in [(Gl::VERTEX_SHADER, vs), (Gl::FRAGMENT_SHADER, fs)] {
        let s = gl.create_shader(kind).ok_or("shader")?;
        gl.shader_source(&s, src);
        gl.compile_shader(&s);
        if !gl.get_shader_parameter(&s, Gl::COMPILE_STATUS).as_bool().unwrap_or(false) {
            return Err(gl.get_shader_info_log(&s).unwrap_or_default().into());
        }
        gl.attach_shader(&id, &s);
    }
    gl.link_program(&id);
    if !gl.get_program_parameter(&id, Gl::LINK_STATUS).as_bool().unwrap_or(false) {
        return Err(gl.get_program_info_log(&id).unwrap_or_default().into());
    }
    Ok(Program { id, gl: gl.clone() })
}
