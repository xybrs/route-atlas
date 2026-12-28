//! The few things that the scene needs from WebGL 2, with less ceremony.

use web_sys::{
    ImageBitmap, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation,
};

/// A pair of shaders and the places to put their settings.
pub struct Program {
    gl: Gl,
    program: WebGlProgram,
    places: Vec<(String, WebGlUniformLocation)>,
}

impl Program {
    pub fn new(gl: &Gl, vertex: &str, fragment: &str) -> Result<Self, String> {
        let program = gl.create_program().ok_or("no program")?;
        for (kind, source) in [(Gl::VERTEX_SHADER, vertex), (Gl::FRAGMENT_SHADER, fragment)] {
            let shader = gl.create_shader(kind).ok_or("no shader")?;
            gl.shader_source(&shader, source);
            gl.compile_shader(&shader);
            if !gl.get_shader_parameter(&shader, Gl::COMPILE_STATUS).is_truthy() {
                return Err(gl.get_shader_info_log(&shader).unwrap_or_default());
            }
            gl.attach_shader(&program, &shader);
        }
        gl.link_program(&program);
        let count = gl.get_program_parameter(&program, Gl::ACTIVE_UNIFORMS).as_f64().unwrap_or(0.0) as u32;
        let places = (0..count)
            .filter_map(|i| {
                let name = gl.get_active_uniform(&program, i)?.name();
                Some((name.clone(), gl.get_uniform_location(&program, &name)?))
            })
            .collect();
        Ok(Self { gl: gl.clone(), program, places })
    }

    pub fn start(&self) {
        self.gl.use_program(Some(&self.program));
    }

    fn place(&self, name: &str) -> Option<&WebGlUniformLocation> {
        self.places.iter().find_map(|(n, place)| (n == name).then_some(place))
    }

    pub fn int(&self, name: &str, v: i32) {
        self.gl.uniform1i(self.place(name), v);
    }

    pub fn number(&self, name: &str, v: f64) {
        self.gl.uniform1f(self.place(name), v as f32);
    }

    pub fn pair(&self, name: &str, [x, y]: [f64; 2]) {
        self.gl.uniform2f(self.place(name), x as f32, y as f32);
    }

    pub fn triple(&self, name: &str, [x, y, z]: [f64; 3]) {
        self.gl.uniform3f(self.place(name), x as f32, y as f32, z as f32);
    }

    pub fn matrix(&self, name: &str, m: &[f64; 16]) {
        self.gl.uniform_matrix4fv_with_f32_array(self.place(name), false, &m.map(|v| v as f32));
    }
}

/// Numbers for each point of a square, as a picture that shaders can read.
pub fn data(gl: &Gl, kind: u32, side: usize, format: u32, numbers: Numbers, filter: u32) -> Option<WebGlTexture> {
    let texture = gl.create_texture();
    gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
    gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
    let (kind, side) = (kind as i32, side as i32);
    // This only fails when the browser is out of memory, and then the terrain stays blank.
    let _ = match numbers {
        Numbers::Floats(v) => gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
            Gl::TEXTURE_2D,
            0,
            kind,
            side,
            side,
            0,
            format,
            Gl::FLOAT,
            Some(&js_sys::Float32Array::from(v)),
        ),
        Numbers::Bytes(v) => gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(
            Gl::TEXTURE_2D,
            0,
            kind,
            side,
            side,
            0,
            format,
            Gl::UNSIGNED_BYTE,
            Some(v),
        ),
    };
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, filter as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, filter as i32);
    stop_at_edges(gl);
    texture
}

pub enum Numbers<'a> {
    Floats(&'a [f32]),
    Bytes(&'a [u8]),
}

/// A photo, with smaller copies for looking at it from afar.
pub fn photo(gl: &Gl, picture: &ImageBitmap) -> Option<WebGlTexture> {
    let texture = gl.create_texture();
    gl.bind_texture(Gl::TEXTURE_2D, texture.as_ref());
    gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 4);
    let _ = gl.tex_image_2d_with_u32_and_u32_and_image_bitmap(
        Gl::TEXTURE_2D,
        0,
        Gl::RGBA8 as i32,
        Gl::RGBA,
        Gl::UNSIGNED_BYTE,
        picture,
    );
    gl.generate_mipmap(Gl::TEXTURE_2D);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR_MIPMAP_LINEAR as i32);
    stop_at_edges(gl);
    // Keeps slopes sharp that are seen at a shallow angle. Not every graphics card can.
    const SHARPNESS: u32 = 0x84FE;
    const MOST: u32 = 0x84FF;
    if gl.get_extension("EXT_texture_filter_anisotropic").is_ok_and(|e| e.is_some()) {
        let most = gl.get_parameter(MOST).ok().and_then(|v| v.as_f64()).unwrap_or(1.0);
        gl.tex_parameterf(Gl::TEXTURE_2D, SHARPNESS, most.min(8.0) as f32);
    }
    texture
}

fn stop_at_edges(gl: &Gl) {
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
}

/// Fills a buffer with numbers for the corners of shapes.
pub fn corners(gl: &Gl, buffer: Option<&WebGlBuffer>, numbers: &[f32], usage: u32) {
    gl.bind_buffer(Gl::ARRAY_BUFFER, buffer);
    gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &js_sys::Float32Array::from(numbers), usage);
}
