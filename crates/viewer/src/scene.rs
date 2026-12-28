use crate::{
    Palette, View,
    gl::{self, Numbers, Program},
    palette::{Rgb, linear},
    tiles::{self, LEVELS, Tile},
};
use ground::{Grid, Ground, Line, sun::Sun};
use wasm_bindgen::JsCast;
use web_sys::{
    HtmlCanvasElement, ImageBitmap, WebGl2RenderingContext as Gl, WebGlBuffer, WebGlContextAttributes,
    WebGlPowerPreference, WebGlTexture, WebGlVertexArrayObject,
};

/// What the ground is painted with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Satellite,
    Relief,
    Slope,
}

/// How to draw the ground.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub surface: Surface,
    pub contours: bool,
    /// The colour of the page around the picture, which plain surfaces fade into.
    pub paper: [u8; 3],
}

/// Which routes to draw, and how.
pub struct Strokes<'a> {
    pub chosen: Option<&'a str>,
    pub hovered: Option<&'a str>,
    pub shown: &'a dyn Fn(&str) -> bool,
    /// How much of each line to draw, from 0 to 1.
    pub reveal: f64,
}

/// A mountain to show.
#[derive(Clone, Copy)]
pub struct Model<'a> {
    pub ground: &'a Ground,
    pub photo: &'a ImageBitmap,
    pub photo_far: &'a ImageBitmap,
    /// Metres between contour lines.
    pub contour: f64,
}

/// Everything on the graphics card, for one canvas.
pub struct Scene {
    gl: Gl,
    canvas: HtmlCanvasElement,
    terrain: Program,
    sky: Program,
    route: Program,
    meshes: Vec<Mesh>,
    blank: Option<WebGlVertexArrayObject>,
    /// The detailed square, then its surroundings.
    squares: Vec<Square>,
    contour: f64,
    lines: Vec<Ribbon>,
    sun: [f64; 3],
    palette: Palette,
    /// Pixels on the screen for each one on the page.
    sharpness: f64,
}

/// One of the tile meshes in [`LEVELS`].
struct Mesh {
    shape: Option<WebGlVertexArrayObject>,
    starts: Option<WebGlBuffer>,
    count: i32,
}

struct Square {
    n: usize,
    half: f64,
    step: f64,
    tiles: Vec<Tile>,
    heights: Option<WebGlTexture>,
    facing: Option<WebGlTexture>,
    photo: Option<WebGlTexture>,
    /// Metres in one pixel of the photo.
    grain: f64,
    /// Only the detailed square has shadows.
    sunlit: Option<WebGlTexture>,
}

/// A route as a strip of triangles.
struct Ribbon {
    id: String,
    shape: Option<WebGlVertexArrayObject>,
    corners: Option<WebGlBuffer>,
    count: i32,
    length: f64,
    color: Rgb,
}

impl Scene {
    /// `None` if this browser can't draw with WebGL 2.
    pub fn new(canvas: HtmlCanvasElement) -> Option<Self> {
        let wishes = WebGlContextAttributes::new();
        wishes.set_alpha(false);
        wishes.set_antialias(true);
        wishes.set_power_preference(WebGlPowerPreference::HighPerformance);
        let gl: Gl = canvas.get_context_with_context_options("webgl2", &wishes).ok()??.dyn_into().ok()?;
        let program = |vertex, fragment| {
            let made = Program::new(&gl, vertex, fragment);
            made.map_err(|e| web_sys::console::error_1(&e.into())).ok()
        };
        let terrain = program(include_str!("shaders/terrain.vert"), include_str!("shaders/terrain.frag"))?;
        let sky = program(include_str!("shaders/sky.vert"), include_str!("shaders/sky.frag"))?;
        let route = program(include_str!("shaders/route.vert"), include_str!("shaders/route.frag"))?;
        let meshes = LEVELS.iter().map(|&span| Mesh::new(&gl, span)).collect();
        let blank = gl.create_vertex_array();
        Some(Self {
            gl,
            canvas,
            terrain,
            sky,
            route,
            meshes,
            blank,
            squares: Vec::new(),
            contour: 100.0,
            lines: Vec::new(),
            sun: [0.5, 0.7, 0.5],
            palette: Palette::at(45.0),
            sharpness: 1.0,
        })
    }

    /// Replaces the mountain, and takes its routes away.
    pub fn show(&mut self, model: Model) {
        let gl = &self.gl;
        for square in self.squares.drain(..) {
            [square.heights, square.facing, square.photo, square.sunlit]
                .iter()
                .for_each(|t| gl.delete_texture(t.as_ref()));
        }
        for line in self.lines.drain(..) {
            line.delete(gl);
        }
        let shading = model.ground.shading();
        let near = Square::new(gl, &model.ground.near, &shading.near, model.photo, true);
        let far = Square::new(gl, &model.ground.far, &shading.far, model.photo_far, false);
        self.squares = vec![near, far];
        self.contour = model.contour;
    }

    /// Puts the sun in its place.
    pub fn light(&mut self, ground: &Ground, sun: Sun) {
        let [east, north, up] = sun.towards;
        self.sun = [east, up, -north];
        self.palette = Palette::at(sun.height);
        if let Some(near) = self.squares.first() {
            let (gl, n) = (&self.gl, near.n as i32);
            gl.bind_texture(Gl::TEXTURE_2D, near.sunlit.as_ref());
            gl.pixel_storei(Gl::UNPACK_ALIGNMENT, 1);
            let _ = gl.tex_sub_image_2d_with_i32_and_i32_and_u32_and_type_and_opt_u8_array(
                Gl::TEXTURE_2D,
                0,
                0,
                0,
                n,
                n,
                Gl::RED,
                Gl::UNSIGNED_BYTE,
                Some(&ground.shadow(sun.towards)),
            );
        }
    }

    /// Adds a route, or replaces the one with the same name.
    pub fn put(&mut self, id: &str, line: &Line, color: [u8; 3]) {
        self.remove(id);
        self.lines.push(Ribbon::new(&self.gl, id, line, color));
    }

    pub fn remove(&mut self, id: &str) {
        if let Some(i) = self.lines.iter().position(|line| line.id == id) {
            self.lines.remove(i).delete(&self.gl);
        }
    }

    /// Sets the size on the page, and how many pixels of the screen to use for each one there.
    pub fn resize(&mut self, width: f64, height: f64, sharpness: f64) {
        self.sharpness = sharpness;
        let pixels = |length: f64| (length * sharpness).round().max(1.0) as u32;
        let (width, height) = (pixels(width), pixels(height));
        if (self.canvas.width(), self.canvas.height()) != (width, height) {
            self.canvas.set_width(width);
            self.canvas.set_height(height);
        }
    }

    /// Gives the graphics card back at once. Browsers only allow a few of these at a time.
    pub fn close(&self) {
        if let Ok(Some(extension)) = self.gl.get_extension("WEBGL_lose_context") {
            let lose = js_sys::Reflect::get(&extension, &"loseContext".into());
            if let Ok(lose) = lose.and_then(|f| f.dyn_into::<js_sys::Function>()) {
                let _ = lose.call0(&extension);
            }
        }
    }

    /// `away` is how far the camera is from what it aims at.
    pub fn draw(&self, view: &View, away: f64, look: Look, strokes: &Strokes) {
        let gl = &self.gl;
        if self.squares.is_empty() || gl.is_context_lost() {
            return;
        }
        gl.viewport(0, 0, self.canvas.width() as i32, self.canvas.height() as i32);
        gl.clear(Gl::DEPTH_BUFFER_BIT);
        // Plain surfaces fade into the page instead of the sky.
        let plain = look.surface != Surface::Satellite;
        let haze = if plain { linear(look.paper) } else { self.palette.haze };
        let glow = if plain { [0.0; 3] } else { self.palette.glow };
        self.draw_sky(view, haze, glow);
        self.draw_ground(view, away, look, haze, glow);
        self.draw_routes(view, away, strokes);
        gl.bind_vertex_array(None);
    }

    fn draw_sky(&self, view: &View, haze: Rgb, glow: Rgb) {
        let (gl, sky) = (&self.gl, &self.sky);
        gl.disable(Gl::DEPTH_TEST);
        sky.start();
        sky.triple("right", view.right);
        sky.triple("up", view.up);
        sky.triple("ahead", view.ahead);
        sky.pair("spread", view.spread);
        sky.triple("sun", self.sun);
        sky.triple("top", self.palette.top);
        sky.triple("haze", haze);
        sky.triple("glow", glow);
        gl.bind_vertex_array(self.blank.as_ref());
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }

    fn draw_ground(&self, view: &View, away: f64, look: Look, haze: Rgb, glow: Rgb) {
        let (gl, terrain) = (&self.gl, &self.terrain);
        let (near, far) = (&self.squares[0], &self.squares[1]);
        let plain = look.surface != Surface::Satellite;
        gl.enable(Gl::DEPTH_TEST);
        gl.depth_func(Gl::LEQUAL);
        terrain.start();
        terrain.matrix("matrix", &view.matrix);
        terrain.triple("eye", at(view));
        terrain.triple("sun", self.sun);
        terrain.triple("sunlight", self.palette.sun);
        terrain.triple("skylight", self.palette.sky);
        terrain.triple("haze", haze);
        terrain.triple("glow", glow);
        terrain.int("surface", look.surface as i32);
        terrain.int("contours", (look.contours || look.surface == Surface::Relief) as i32);
        terrain.number("band", self.contour);
        terrain.number("edge", far.half);
        terrain.number("fog", far.half * if plain { 0.95 } else { 0.86 } + away * 0.72);
        terrain.number("hole", near.half - near.step * 0.5);
        for (unit, name) in ["heights", "facing", "sunlit", "photo"].iter().enumerate() {
            terrain.int(name, unit as i32);
        }
        // How many pixels tall something of one metre is, one metre ahead.
        let pixels = self.canvas.height() as f64 / 2.0 / view.spread[1];
        for (square, detailed) in [(near, true), (far, false)] {
            let pictures = [&square.heights, &square.facing, &square.sunlit, &square.photo];
            for (unit, picture) in pictures.into_iter().enumerate() {
                gl.active_texture(Gl::TEXTURE0 + unit as u32);
                gl.bind_texture(Gl::TEXTURE_2D, picture.as_ref().or(square.facing.as_ref()));
            }
            terrain.number("reach", square.half);
            terrain.number("spacing", square.step);
            terrain.number("skirt", if detailed { 90.0 } else { 260.0 });
            terrain.number("grain", square.grain);
            terrain.int("count", square.n as i32);
            terrain.int("detailed", detailed as i32);
            let covered = |tile: &Tile| !detailed && tile.within(near.half);
            let levels = tiles::choose(&square.tiles, square.step, view, pixels, covered);
            for (mesh, starts) in self.meshes.iter().zip(&levels).filter(|(_, starts)| !starts.is_empty()) {
                gl.bind_vertex_array(mesh.shape.as_ref());
                gl::corners(gl, mesh.starts.as_ref(), starts, Gl::DYNAMIC_DRAW);
                let copies = starts.len() as i32 / 2;
                gl.draw_elements_instanced_with_i32(Gl::TRIANGLES, mesh.count, Gl::UNSIGNED_SHORT, 0, copies);
            }
        }
        gl.active_texture(Gl::TEXTURE0);
    }

    fn draw_routes(&self, view: &View, away: f64, strokes: &Strokes) {
        let (gl, route) = (&self.gl, &self.route);
        let rank = |line: &Ribbon| (is(strokes.chosen, line), is(strokes.hovered, line));
        let lines: Vec<&Ribbon> = self.lines.iter().filter(|line| (strokes.shown)(&line.id)).collect();
        // The one that matters most goes on top.
        let weight = |line: &&Ribbon| rank(line).0 as u32 as f64 * 2.0 + rank(line).1 as u32 as f64;
        let order = ground::order(&lines.iter().map(weight).collect::<Vec<_>>());
        route.start();
        route.matrix("matrix", &view.matrix);
        route.pair("window", [self.canvas.width() as f64, self.canvas.height() as f64]);
        route.triple("eye", at(view));
        route.number("lift", (self.squares[0].step * 0.45).max(6.0));
        gl.enable(Gl::BLEND);
        gl.blend_func(Gl::SRC_ALPHA, Gl::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        for line in order.into_iter().map(|i| lines[i]) {
            let (chosen, hovered) = rank(line);
            let faint = strokes.chosen.is_some() && !chosen && !hovered;
            let core = self.sharpness
                * if chosen {
                    5.0
                } else if hovered {
                    4.6
                } else if faint {
                    2.4
                } else {
                    3.4
                };
            gl.bind_vertex_array(line.shape.as_ref());
            route.triple("core", line.color);
            route.number("end", line.length * strokes.reveal + 0.01);
            if chosen || hovered {
                // Dashes where the mountain is in the way.
                gl.depth_func(Gl::GREATER);
                route.triple("casing", line.color);
                route.number("width", core * 0.8);
                route.number("coreWidth", core * 0.8);
                route.number("opacity", 0.92);
                route.number("dash", (away * 0.0125).max(24.0));
                gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, line.count);
                gl.depth_func(Gl::LEQUAL);
            }
            route.triple("casing", [1.0; 3]);
            route.number("width", core + self.sharpness * if faint { 1.4 } else { 2.8 });
            route.number("coreWidth", core);
            route.number("opacity", if faint { 0.62 } else { 1.0 });
            route.number("dash", 0.0);
            gl.draw_arrays(Gl::TRIANGLE_STRIP, 0, line.count);
        }
        gl.disable(Gl::BLEND);
        gl.depth_mask(true);
    }
}

fn is(id: Option<&str>, line: &Ribbon) -> bool {
    id == Some(line.id.as_str())
}

/// The eye in the graphics card's directions.
fn at(view: &View) -> [f64; 3] {
    [view.eye.x, view.eye.h, -view.eye.y]
}

impl Mesh {
    fn new(gl: &Gl, span: usize) -> Self {
        let (points, triangles) = tiles::mesh(span);
        let (shape, starts) = (gl.create_vertex_array(), gl.create_buffer());
        gl.bind_vertex_array(shape.as_ref());
        gl.bind_buffer(Gl::ARRAY_BUFFER, gl.create_buffer().as_ref());
        gl.buffer_data_with_u8_array(Gl::ARRAY_BUFFER, &points, Gl::STATIC_DRAW);
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_i_pointer_with_i32(0, 3, Gl::UNSIGNED_BYTE, 0, 0);
        // Where each copy of the mesh goes.
        gl.bind_buffer(Gl::ARRAY_BUFFER, starts.as_ref());
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_with_i32(1, 2, Gl::FLOAT, false, 0, 0);
        gl.vertex_attrib_divisor(1, 1);
        gl.bind_buffer(Gl::ELEMENT_ARRAY_BUFFER, gl.create_buffer().as_ref());
        let indices = js_sys::Uint16Array::from(triangles.as_slice());
        gl.buffer_data_with_array_buffer_view(Gl::ELEMENT_ARRAY_BUFFER, &indices, Gl::STATIC_DRAW);
        gl.bind_vertex_array(None);
        Self { shape, starts, count: triangles.len() as i32 }
    }
}

impl Square {
    fn new(gl: &Gl, grid: &Grid, facing: &[f32], photo: &ImageBitmap, shadows: bool) -> Self {
        let n = grid.n;
        let sunlit = shadows.then(|| gl::data(gl, Gl::R8, n, Gl::RED, Numbers::Bytes(&vec![255; n * n]), Gl::LINEAR));
        Self {
            n,
            half: grid.half,
            step: grid.step,
            tiles: tiles::cut(grid),
            heights: gl::data(gl, Gl::R32F, n, Gl::RED, Numbers::Floats(&grid.heights), Gl::NEAREST),
            facing: gl::data(gl, Gl::RGBA16F, n, Gl::RGBA, Numbers::Floats(facing), Gl::LINEAR),
            photo: gl::photo(gl, photo),
            grain: grid.half * 2.0 / photo.width().max(1) as f64,
            sunlit: sunlit.flatten(),
        }
    }
}

impl Ribbon {
    fn new(gl: &Gl, id: &str, line: &Line, color: [u8; 3]) -> Self {
        /// Metres that a line floats above the ground.
        const FLOAT: f64 = 6.0;
        let last = line.s.len() - 1;
        let point = |i: usize| [line.x[i] as f32, (line.h[i] + FLOAT) as f32, -line.y[i] as f32];
        let mut numbers = Vec::with_capacity((last + 1) * 22);
        for (i, &s) in line.s.iter().enumerate() {
            for edge in [-1.0, 1.0] {
                numbers.extend([point(i), point(i.saturating_sub(1)), point((i + 1).min(last))].concat());
                numbers.extend([s as f32, edge]);
            }
        }
        let (shape, corners) = (gl.create_vertex_array(), gl.create_buffer());
        gl.bind_vertex_array(shape.as_ref());
        gl::corners(gl, corners.as_ref(), &numbers, Gl::STATIC_DRAW);
        for (i, size) in [3, 3, 3, 2].into_iter().enumerate() {
            gl.enable_vertex_attrib_array(i as u32);
            gl.vertex_attrib_pointer_with_i32(i as u32, size, Gl::FLOAT, false, 44, i as i32 * 12);
        }
        gl.bind_vertex_array(None);
        // The shader works in the page's own colours here, not in amounts of light.
        let color = color.map(|v| v as f64 / 255.0);
        Self { id: id.into(), shape, corners, count: line.s.len() as i32 * 2, length: line.length, color }
    }

    fn delete(self, gl: &Gl) {
        gl.delete_buffer(self.corners.as_ref());
        gl.delete_vertex_array(self.shape.as_ref());
    }
}
