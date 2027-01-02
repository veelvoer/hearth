//! The glass dock: the four places on a pill of glass and a round New chat button, over the page at the bottom left (the phone's bar: LiquidGlass.kt).
//! Drawn in this order: the page under the dock is copied and blurred → the page fades away behind the dock → one shader draws the glass (veil, bent edges,
//! the lens, the glint, the light under the pointer) → icons and words, as normal shapes, so they are always sharp. Where there is no glass
//! (HEARTH_NO_GLASS=1, or this computer's GL cannot do it) the same dock has a solid tone.
use crate::svg;
use crate::theme::{self, Tok};
use crate::ui;
use eframe::egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Id, Order as Layer, PointerButton, Pos2, Rect, Rounding, Sense, Shape, Stroke, WidgetInfo, WidgetType};
use eframe::egui_glow::{self, ShaderVersion};
use eframe::glow::{self, HasContext as _};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

// ───────── where everything stands ─────────
/// How high the dock is, how far it stays from the edges, and the room every list behind it has at its end.
pub const H: f32 = 64.0; pub const EDGE: f32 = 12.0; pub const ROOM: f32 = H + 24.0;
const PAD: f32 = 5.0; const GAP: f32 = 8.0; const MAX_CELL: f32 = 66.0;
/// What the dock casts around itself, and how far the blur looks: the part of the page that is copied is this much bigger than the dock.
const AROUND: f32 = 32.0;
pub const PLACES: [(&str, &str); 4] = [("sessions", "Chats"), ("house", "Home"), ("history", "History"), ("settings", "Settings")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout { pub bar: Rect, pub add: Rect, pub cell: f32, pub names: bool, pub lens_h: f32 }
impl Layout {
    /// The middle of a place, counted from the left of the bar.
    pub fn middle(&self, i: usize) -> f32 { PAD + self.cell * (i as f32 + 0.5) }
    /// The place that is nearest to this spot (counted from the left of the bar).
    pub fn nearest(&self, x: f32) -> usize { ((x - PAD) / self.cell).floor().clamp(0.0, 3.0) as usize }
    fn cell_rect(&self, i: usize) -> Rect { Rect::from_min_size(pos2(self.bar.left() + PAD + self.cell * i as f32, self.bar.top()), vec2(self.cell, self.bar.height())) }
    pub fn all(&self) -> Rect { self.bar.union(self.add) }
    fn moved(mut self, dy: f32) -> Self { let d = vec2(0.0, dy); self.bar = self.bar.translate(d); self.add = self.add.translate(d); self }
}
/// The dock at the bottom left of `area`, inside a column of this width. Names under the icons when the longest one (`name_w`) fits.
pub fn layout(area: Rect, column: f32, name_w: f32) -> Layout {
    let add = if column >= 290.0 { H } else if column >= 200.0 { 56.0 } else { 48.0 };
    let cell = ((column - GAP - add - 2.0 * PAD) / 4.0).clamp(24.0, MAX_CELL); let names = cell >= name_w + 8.0;
    let bar = Rect::from_min_size(pos2(area.left() + EDGE, area.bottom() - EDGE - H), vec2(cell * 4.0 + 2.0 * PAD, H));
    let add = Rect::from_center_size(pos2(bar.right() + GAP + add / 2.0, bar.center().y), vec2(add, add));
    Layout { bar, add, cell, names, lens_h: if names { H - 2.0 * PAD } else { cell.clamp(40.0, 48.0) } }
}

// ───────── how the lens moves ─────────
/// The exact answer of a spring after `dt` seconds, so it moves the same at every frame rate. `z` 1: straight to its goal; a bit less: past it by a hair.
fn spring(x: f32, v: f32, to: f32, w: f32, z: f32, dt: f32) -> (f32, f32) {
    let d = x - to;
    if z >= 1.0 { let k = v + w * d; let e = (-w * dt).exp(); return (to + (d + k * dt) * e, (v - w * k * dt) * e); }
    let wd = w * (1.0 - z * z).sqrt(); let e = (-z * w * dt).exp(); let (s, c) = (wd * dt).sin_cos(); let b = (v + z * w * d) / wd;
    (to + e * (d * c + b * s), e * ((b * wd - z * w * d) * c - (d * wd + z * w * b) * s))
}
/// Where the lens is: two ends on springs, the front one quicker, so it stretches while it travels; and how far it is lifted off the bar.
#[derive(Clone, Copy, Default, Debug)]
pub struct Lens { pub front: f32, pub tail: f32, pub lift: f32, vf: f32, vt: f32, vl: f32, ready: bool }
impl Lens {
    pub fn snap(&mut self, x: f32) { *self = Lens { front: x, tail: x, ready: true, ..Default::default() }; }
    /// `dt` seconds on towards `goal`. True when everything stands still.
    pub fn step(&mut self, dt: f32, goal: f32, held: bool, cell: f32) -> bool {
        let mut left = dt;
        while left > 1e-6 { let h = left.min(1.0 / 240.0); left -= h;
            let up = held || (self.front - goal).abs().max((self.tail - goal).abs()) > cell * 0.16;
            (self.front, self.vf) = if held { spring(self.front, self.vf, goal, 42.0, 1.0, h) } else { spring(self.front, self.vf, goal, 30.0, 0.88, h) };
            (self.tail, self.vt) = spring(self.tail, self.vt, goal, if held { 26.0 } else { 22.0 }, 1.0, h);
            (self.lift, self.vl) = if up { spring(self.lift, self.vl, 1.0, 30.0, 1.0, h) } else { spring(self.lift, self.vl, 0.0, 18.0, 0.85, h) };
        }
        let far = (self.front - goal).abs().max((self.tail - goal).abs());
        let still = !held && far < 0.3 && self.vf.abs() < 5.0 && self.vt.abs() < 5.0 && self.lift.abs() < 0.004 && self.vl.abs() < 0.04;
        if still { self.snap(goal); } still
    }
    /// How it looks when it is `part` (0 to 1) on its way from one spot to another.
    fn on_the_way(from: f32, to: f32, part: f32, cell: f32) -> Lens { let mut l = Lens::default(); l.snap(from); for _ in 0..480 { if (l.front - from) / (to - from) >= part { break; } l.step(1.0 / 240.0, to, false, cell); } l }
    /// Its shape on the bar: at rest just inside the bar; lifted a little wider and higher.
    fn shape(&self, l: &Layout, sink: f32) -> Rect {
        let lift = self.lift.clamp(0.0, 1.1); let tail = self.tail.clamp(self.front - l.cell * 0.5, self.front + l.cell * 0.5);
        let half = l.cell / 2.0 * (1.0 + 0.06 * lift); let h = l.lens_h + 12.0 * lift;
        let (a, b) = ((self.front.min(tail) - half).max(-2.0), (self.front.max(tail) + half).min(l.bar.width() + 2.0));
        Rect::from_min_max(pos2(l.bar.left() + a, l.bar.center().y - h / 2.0), pos2(l.bar.left() + b, l.bar.center().y + h / 2.0)).shrink(1.5 * sink)
    }
}

// ───────── the colours ─────────
/// The look of the glass, made of the app's own colours.
#[derive(Clone, Copy, Debug)]
pub struct Look { tint: Color32, veil: (f32, f32), mark: Color32, rim: (f32, f32), edge: f32, fall: f32, cap: f32, light: f32 }
impl Look {
    pub fn of(t: &Tok) -> Look {
        // cap: how bright the page may shine through a dark bar, so the words on it can always be read
        if t.dark { Look { tint: t.high, veil: (0.68, 0.58), mark: t.secondary_container, rim: (0.20, 0.02), edge: 0.0, fall: 0.26, cap: 0.54, light: 0.07 } }
        else { Look { tint: t.low, veil: (0.74, 0.66), mark: t.secondary_container, rim: (0.90, 0.40), edge: 0.06, fall: 0.12, cap: 1.0, light: 0.35 } }
    }
    /// The dock without glass: a plain tone that stands out from the page.
    fn solid(t: &Tok) -> Color32 { t.high }
}
/// The words on the lens: the accent, as far as it can be read there.
fn chosen(t: &Tok) -> Color32 { theme::readable(t.primary, t.secondary_container, t.on_surface, 4.5) }
fn quiet(t: &Tok) -> Color32 { ui::lerp(t.surface, t.on_surface, 0.90) }

// ───────── the glass itself (GL) ─────────
/// A name for the one shader source that works everywhere: GL 2 (120), GL 3 and up (140), GLES 2 (100) and GLES 3 (300 es).
fn source(v: ShaderVersion, vertex: bool, body: &str) -> String {
    let new = v.is_new_shader_interface();
    let (i, o) = if new { if vertex { ("in", "out") } else { ("", "in") } } else if vertex { ("attribute", "varying") } else { ("", "varying") };
    let mut s = String::from(v.version_declaration());
    if v.is_embedded() { s.push_str("#ifdef GL_FRAGMENT_PRECISION_HIGH\nprecision highp float;\n#else\nprecision mediump float;\n#endif\n"); }
    if vertex { s.push_str(&format!("#define IN {i}\n")); } s.push_str(&format!("#define LINK {o}\n"));
    if !vertex { s.push_str(if new { "#define TEX texture\nout vec4 f_color;\n#define COLOR f_color\n" } else { "#define TEX texture2D\n#define COLOR gl_FragColor\n" }); }
    s.push_str(body); s
}
const VERT: &str = "
IN vec2 a_pos;
LINK vec2 v_uv;
void main() { v_uv = a_pos; gl_Position = vec4(a_pos * 2.0 - 1.0, 0.0, 1.0); }
";
/// Smaller: 16 samples that together see every pixel. What lies outside the window is the nearest pixel inside it (u_see: the part that is really there).
const DOWN: &str = "
LINK vec2 v_uv;
uniform sampler2D u_tex; uniform vec2 u_step; uniform vec4 u_see;
void main() {
    vec3 c = vec3(0.0);
    for (int i = 0; i < 4; i++) for (int j = 0; j < 4; j++) c += TEX(u_tex, clamp(v_uv + (vec2(float(i), float(j)) - 1.5) * 0.25 * u_step, u_see.xy, u_see.zw)).rgb;
    COLOR = vec4(c / 16.0, 1.0);
}
";
/// Soft, in one direction.
const BLUR: &str = "
LINK vec2 v_uv;
uniform sampler2D u_tex; uniform vec2 u_step; uniform float u_sigma;
void main() {
    vec3 c = vec3(0.0); float n = 0.0;
    for (int i = -8; i <= 8; i++) { float x = float(i); float w = exp(-x * x / (2.0 * u_sigma * u_sigma)); c += TEX(u_tex, v_uv + u_step * x).rgb * w; n += w; }
    COLOR = vec4(c / n, 1.0);
}
";
/// All the glass in one go. Everything is in pixels from the top left of the copied part; a box is its middle and half its size.
const GLASS: &str = "
LINK vec2 v_uv;
uniform sampler2D u_tex; uniform vec2 u_size; uniform float u_px;
uniform vec4 u_bar; uniform vec4 u_lens; uniform vec4 u_add; uniform vec3 u_round;
uniform float u_lift; uniform float u_seen;
uniform vec3 u_tint; uniform vec2 u_veil; uniform vec3 u_mark; uniform vec3 u_button;
uniform vec4 u_rim;    // the glint, the faint edge, the dark line on a white page, the shadow
uniform vec4 u_light;  // where the pointer is, how strong, how wide
uniform float u_cap;
float edge(vec2 p, vec2 b, float r) { vec2 q = abs(p) - b + r; return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r; }
// the blurred page: a bit more vivid, never so bright that words get lost
vec3 page(vec2 p) {
    vec2 q = clamp(p, vec2(0.5), u_size - 0.5); vec3 c = TEX(u_tex, vec2(q.x / u_size.x, 1.0 - q.y / u_size.y)).rgb;
    float l = dot(c, vec3(0.2126, 0.7152, 0.0722)); c = clamp(mix(vec3(l), c, 1.2), 0.0, 1.0);
    return c * min(1.0, u_cap / max(l, 0.001));
}
// the page through a piece of glass: bigger in the middle, bent at the edge. amount is at most half of band: more would fold the picture back over itself
vec3 through(vec2 p, vec4 box, float r, float zoom, float band, float amount) {
    vec2 c = p - box.xy; float d = edge(c, box.zw, r);
    vec2 n = vec2(edge(c + vec2(1.0, 0.0), box.zw, r) - edge(c - vec2(1.0, 0.0), box.zw, r), edge(c + vec2(0.0, 1.0), box.zw, r) - edge(c - vec2(0.0, 1.0), box.zw, r));
    n /= max(length(n), 0.001); float t = clamp(1.0 + d / band, 0.0, 1.0);
    return page(box.xy + c / zoom - n * t * t * amount);
}
vec3 veil(vec3 c, vec3 tint, vec2 a, vec2 p, vec4 box) { return mix(c, tint, mix(a.x, a.y, clamp((p.y - box.y) / (2.0 * box.w) + 0.5, 0.0, 1.0))); }
// the light on the edge: a glint at the top left and the bottom right, in between almost nothing
vec3 glint(vec3 c, vec2 p, vec4 box, float d, vec2 k) {
    vec2 s = 2.0 * box.zw; float q = clamp(dot(p - box.xy + box.zw, s) / dot(s, s), 0.0, 1.0);
    float a = q < 0.32 ? mix(k.x, k.y, q / 0.32) : q > 0.68 ? mix(k.y, k.x * 0.85, (q - 0.68) / 0.32) : k.y;
    return mix(c, vec3(1.0), a * clamp(0.5 + 0.5 * u_px - abs(d + 0.5 * u_px), 0.0, 1.0));
}
float fall(vec2 p, vec4 box, float r) { float d = edge(p - box.xy - vec2(0.0, 5.0 * u_px), box.zw, r); float x = clamp(0.5 - d / (36.0 * u_px), 0.0, 1.0); return x * x * (3.0 - 2.0 * x); }
vec4 over(vec4 under, vec3 c, float a) { return vec4(c * a, a) + under * (1.0 - a); }
void main() {
    vec2 p = vec2(v_uv.x, 1.0 - v_uv.y) * u_size;
    float db = edge(p - u_bar.xy, u_bar.zw, u_round.x); float da = edge(p - u_add.xy, u_add.zw, u_round.z); float dl = edge(p - u_lens.xy, u_lens.zw, u_round.y);
    vec2 lp = p - u_light.xy; float shine = u_light.z * exp(-dot(lp, lp) / (u_light.w * u_light.w));
    // the shadow falls only outside the glass: through it you would see it as dirt
    vec4 o = vec4(0.0, 0.0, 0.0, u_rim.w * max(fall(p, u_bar, u_round.x), fall(p, u_add, u_round.z)));
    float line = clamp(0.5 + 0.5 * u_px - abs(min(db, da) - 0.5 * u_px), 0.0, 1.0); o = over(o, vec3(0.0), u_rim.z * line);
    float cb = clamp(0.5 - db, 0.0, 1.0);
    if (cb > 0.0) {
        vec3 c = mix(veil(through(p, u_bar, u_round.x, 1.0, 16.0 * u_px, 7.5 * u_px), u_tint, u_veil, p, u_bar), vec3(1.0), shine);
        o = over(o, glint(c, p, u_bar, db, u_rim.xy), cb);
    }
    float ca = clamp(0.5 - da, 0.0, 1.0);
    if (ca > 0.0) {
        vec3 c = mix(veil(through(p, u_add, u_round.z, 1.0, 14.0 * u_px, 6.5 * u_px), u_button, vec2(0.94, 0.88), p, u_add), vec3(1.0), shine * 0.6);
        o = over(o, glint(c, p, u_add, da, vec2(0.42, 0.05)), ca);
    }
    float lift = clamp(u_lift, 0.0, 1.0);
    if (u_seen > 0.0) {
        o = over(o, vec3(0.0), 0.5 * u_rim.w * lift * u_seen * fall(p, u_lens, u_round.y) * clamp(0.5 + dl, 0.0, 1.0));
        float cl = clamp(0.5 - dl, 0.0, 1.0) * u_seen;
        if (cl > 0.0) {
            vec3 c = veil(through(p, u_lens, u_round.y, 1.03 + 0.11 * lift, 15.0 * u_px, 7.0 * u_px), u_tint, u_veil, p, u_lens);
            c = mix(mix(c, u_mark, 0.85 - 0.45 * lift), vec3(1.0), shine);
            o = over(o, glint(c, p, u_lens, dl, u_rim.xy * lift), cl);
        }
    }
    // a hair of noise, or the soft colours show steps
    float noise = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5;
    COLOR = vec4(clamp(o.rgb + noise / 255.0 * o.a, 0.0, 1.0), o.a);
}
";

struct Prog { id: glow::Program, at: Vec<(&'static str, glow::UniformLocation)> }
impl Prog {
    unsafe fn on(&self, gl: &glow::Context) { gl.use_program(Some(self.id)); if let Some(l) = self.loc("u_tex") { gl.uniform_1_i32(Some(l), 0); } }
    fn loc(&self, n: &str) -> Option<&glow::UniformLocation> { self.at.iter().find(|x| x.0 == n).map(|x| &x.1) }
    unsafe fn set(&self, gl: &glow::Context, n: &str, v: &[f32]) { let l = self.loc(n); if l.is_none() { return; } match *v { [a] => gl.uniform_1_f32(l, a), [a, b] => gl.uniform_2_f32(l, a, b), [a, b, c] => gl.uniform_3_f32(l, a, b, c), [a, b, c, d] => gl.uniform_4_f32(l, a, b, c, d), _ => {} } }
}
const UNIFORMS: [&str; 22] = ["u_tex", "u_step", "u_see", "u_sigma", "u_size", "u_px", "u_bar", "u_lens", "u_add", "u_round", "u_lift", "u_seen", "u_tint", "u_veil", "u_mark", "u_button", "u_rim", "u_light", "u_cap", "a_pos", "v_uv", "f_color"];

/// What is made on the graphics card. Everything in it is thrown away by `free`.
struct Gl { down: Option<Prog>, blur: Option<Prog>, glass: Option<Prog>, quad: Option<glow::Buffer>, vao: Option<glow::VertexArray>, fbo: Option<glow::Framebuffer>, tex: Vec<glow::Texture>, size: (i32, i32, i32), rgb: bool, check: bool }
/// The part of the window that is copied, in pixels from the top left; it may stick out of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part { x: i32, y: i32, w: i32, h: i32 }
impl Part {
    fn of(r: Rect, ppp: f32) -> Part { Part { x: (r.left() * ppp).round() as i32, y: (r.top() * ppp).round() as i32, w: (r.width() * ppp).round().max(1.0) as i32, h: (r.height() * ppp).round().max(1.0) as i32 } }
    /// What of it is inside the window: (left, top, right, bottom).
    fn inside(&self, [w, h]: [u32; 2]) -> Option<[i32; 4]> { let r = [self.x.max(0), self.y.max(0), (self.x + self.w).min(w as i32), (self.y + self.h).min(h as i32)]; (r[2] > r[0] && r[3] > r[1]).then_some(r) }
}
/// How much smaller the blurred picture is: small enough that 17 samples are a full blur, never smaller (that would show as blocks).
fn smaller(ppp: f32) -> i32 { [2, 4].into_iter().find(|f| BLUR_R * ppp / *f as f32 <= 3.2).unwrap_or(8) }
const BLUR_R: f32 = 5.7;   // what Android makes of a blur of 9 dp

/// The first thing GL complains about (and the rest is thrown away).
unsafe fn complaint(gl: &glow::Context) -> Option<u32> { let mut first = None; for _ in 0..8 { let e = gl.get_error(); if e == glow::NO_ERROR { break; } first = first.or(Some(e)); } first }

/// Can this GL draw into a texture? Every GLES and every GL 3 can, an older one only with this extension. Asked first: a call that the driver does not have is a panic, not an error.
fn draws_into_textures(gles: bool, major: u32, has: impl Fn(&str) -> bool) -> bool { gles || major >= 3 || has("GL_ARB_framebuffer_object") }

impl Gl {
    unsafe fn new(gl: &glow::Context, v: ShaderVersion) -> Result<Gl, String> {
        let ver = gl.version(); if !draws_into_textures(ver.is_embedded, ver.major, |e| gl.supported_extensions().contains(e)) { return Err(format!("GL {}.{} cannot draw into a texture", ver.major, ver.minor)); }
        let _ = complaint(gl);
        let mut g = Gl { down: None, blur: None, glass: None, quad: None, vao: None, fbo: None, tex: vec![], size: (0, 0, 0), rgb: false, check: true };
        match g.fill(gl, v) { Ok(()) => Ok(g), Err(e) => { g.free(gl); Err(e) } }
    }
    unsafe fn fill(&mut self, gl: &glow::Context, v: ShaderVersion) -> Result<(), String> {
        self.down = Some(program(gl, v, DOWN)?); self.blur = Some(program(gl, v, BLUR)?); self.glass = Some(program(gl, v, GLASS)?);
        let quad = gl.create_buffer()?; self.quad = Some(quad);
        gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad)); let pts: Vec<u8> = [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0].iter().flat_map(|x| x.to_ne_bytes()).collect(); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &pts, glow::STATIC_DRAW);
        // the same question as egui asks: with its own vertex array bound, ours may not change it
        let ver = gl.version(); let vaos = ver.major >= 3 || gl.supported_extensions().iter().any(|e| e.ends_with("ARB_vertex_array_object") || e.ends_with("OES_vertex_array_object"));
        if vaos { let a = gl.create_vertex_array()?; self.vao = Some(a); gl.bind_vertex_array(Some(a)); gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0); gl.enable_vertex_attrib_array(0); gl.bind_vertex_array(None); }
        gl.bind_buffer(glow::ARRAY_BUFFER, None);
        self.fbo = Some(gl.create_framebuffer()?);
        for _ in 0..3 { let t = gl.create_texture()?; self.tex.push(t); gl.bind_texture(glow::TEXTURE_2D, Some(t));
            for (k, x) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] { gl.tex_parameter_i32(glow::TEXTURE_2D, k, x as i32); } }
        gl.bind_texture(glow::TEXTURE_2D, None);
        // GLES does not copy a window without alpha into a texture with alpha
        self.rgb = v.is_embedded() && gl.get_parameter_i32(0x0D55 /* ALPHA_BITS */) == 0;
        complaint(gl).map_or(Ok(()), |e| Err(format!("GL error 0x{e:X} while the glass was made")))
    }
    unsafe fn free(&mut self, gl: &glow::Context) {
        for p in [self.down.take(), self.blur.take(), self.glass.take()].into_iter().flatten() { gl.delete_program(p.id); }
        for t in self.tex.drain(..) { gl.delete_texture(t); } if let Some(b) = self.quad.take() { gl.delete_buffer(b); } if let Some(a) = self.vao.take() { gl.delete_vertex_array(a); } if let Some(f) = self.fbo.take() { gl.delete_framebuffer(f); }
    }
    unsafe fn rect(&self, gl: &glow::Context) {
        if self.vao.is_some() { gl.bind_vertex_array(self.vao); gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4); gl.bind_vertex_array(None); return; }
        gl.bind_buffer(glow::ARRAY_BUFFER, self.quad); gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0); gl.enable_vertex_attrib_array(0);
        gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4); gl.disable_vertex_attrib_array(0); gl.bind_buffer(glow::ARRAY_BUFFER, None);
    }
    /// Copies this part of what is painted so far and blurs it. `screen` is the framebuffer egui paints on; it is bound again afterwards.
    unsafe fn look_behind(&mut self, gl: &glow::Context, part: Part, win: [u32; 2], ppp: f32, screen: Option<glow::Framebuffer>) -> Result<(), String> {
        let Some([x0, y0, x1, y1]) = part.inside(win) else { return Ok(()) };
        let (Some(down), Some(blur), &[raw, a, b]) = (&self.down, &self.blur, self.tex.as_slice()) else { return Err("no shaders".into()) };
        let f = smaller(ppp); let (sw, sh) = ((part.w + f - 1) / f, (part.h + f - 1) / f);
        gl.active_texture(glow::TEXTURE0);
        if self.size != (part.w, part.h, f) {
            let _ = complaint(gl); self.size = (part.w, part.h, f); self.check = true;
            let gles2 = gl.version().is_embedded && gl.version().major < 3;
            for (t, w, h, rgb) in [(raw, part.w, part.h, self.rgb), (a, sw, sh, false), (b, sw, sh, false)] { let fmt = if rgb { glow::RGB } else { glow::RGBA };
                gl.bind_texture(glow::TEXTURE_2D, Some(t)); gl.tex_image_2d(glow::TEXTURE_2D, 0, if gles2 { fmt } else if rgb { glow::RGB8 } else { glow::RGBA8 } as i32, w, h, 0, fmt, glow::UNSIGNED_BYTE, None); }
        }
        // GL counts from the bottom; so does the texture
        gl.bind_texture(glow::TEXTURE_2D, Some(raw)); gl.copy_tex_sub_image_2d(glow::TEXTURE_2D, 0, x0 - part.x, part.y + part.h - y1, x0, win[1] as i32 - y1, x1 - x0, y1 - y0);
        gl.disable(glow::SCISSOR_TEST); gl.disable(glow::BLEND); gl.bind_framebuffer(glow::FRAMEBUFFER, self.fbo); gl.viewport(0, 0, sw, sh);
        let to = |t| gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(t), 0);
        to(a); let mut whole = true; if self.check { whole = gl.check_framebuffer_status(glow::FRAMEBUFFER) == glow::FRAMEBUFFER_COMPLETE; }
        if whole {
            let (w, h) = (part.w as f32, part.h as f32);
            down.on(gl); down.set(gl, "u_step", &[f as f32 / w, f as f32 / h]); down.set(gl, "u_see", &[(x0 - part.x) as f32 / w + 0.5 / w, (part.y + part.h - y1) as f32 / h + 0.5 / h, (x1 - part.x) as f32 / w - 0.5 / w, (part.y + part.h - y0) as f32 / h - 0.5 / h]); self.rect(gl);
            blur.on(gl); blur.set(gl, "u_sigma", &[BLUR_R * ppp / f as f32]);
            to(b); gl.bind_texture(glow::TEXTURE_2D, Some(a)); blur.set(gl, "u_step", &[1.0 / sw as f32, 0.0]); self.rect(gl);
            to(a); gl.bind_texture(glow::TEXTURE_2D, Some(b)); blur.set(gl, "u_step", &[0.0, 1.0 / sh as f32]); self.rect(gl);
        }
        gl.bind_framebuffer(glow::FRAMEBUFFER, screen); gl.bind_texture(glow::TEXTURE_2D, None); gl.use_program(None);
        if !whole { return Err("the graphics card cannot draw into a texture".into()); }
        self.trouble(gl)
    }
    /// The glass, over what is on the screen now.
    unsafe fn paint(&mut self, gl: &glow::Context, s: &Scene, part: Part, win: [u32; 2], ppp: f32, clip: [i32; 4]) -> Result<(), String> {
        let (Some(p), Some(page)) = (&self.glass, self.tex.get(1)) else { return Err("no shaders".into()) };
        let bx = |r: Rect| [r.center().x * ppp - part.x as f32, r.center().y * ppp - part.y as f32, r.width() / 2.0 * ppp, r.height() / 2.0 * ppp]; let c3 = |c: Color32| [c.r() as f32 / 255.0, c.g() as f32 / 255.0, c.b() as f32 / 255.0];
        gl.enable(glow::SCISSOR_TEST); gl.scissor(clip[0], clip[1], clip[2], clip[3]); gl.viewport(part.x, win[1] as i32 - part.y - part.h, part.w, part.h);
        gl.enable(glow::BLEND); gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD); gl.blend_func_separate(glow::ONE, glow::ONE_MINUS_SRC_ALPHA, glow::ONE_MINUS_DST_ALPHA, glow::ONE);
        gl.active_texture(glow::TEXTURE0); gl.bind_texture(glow::TEXTURE_2D, Some(*page)); p.on(gl);
        let k = &s.look; let r = |b: Rect| b.width().min(b.height()) / 2.0 * s.round * ppp;
        p.set(gl, "u_size", &[part.w as f32, part.h as f32]); p.set(gl, "u_px", &[ppp]); p.set(gl, "u_bar", &bx(s.bar)); p.set(gl, "u_lens", &bx(s.lens)); p.set(gl, "u_add", &bx(s.add)); p.set(gl, "u_round", &[r(s.bar), r(s.lens), r(s.add)]);
        p.set(gl, "u_lift", &[s.lift]); p.set(gl, "u_seen", &[s.seen]); p.set(gl, "u_tint", &c3(k.tint)); p.set(gl, "u_veil", &[k.veil.0, k.veil.1]); p.set(gl, "u_mark", &c3(k.mark)); p.set(gl, "u_button", &c3(s.button));
        p.set(gl, "u_rim", &[k.rim.0, k.rim.1, k.edge, k.fall]); p.set(gl, "u_cap", &[k.cap]); p.set(gl, "u_light", &[s.light.0.x * ppp - part.x as f32, s.light.0.y * ppp - part.y as f32, s.light.1 * k.light, 46.0 * ppp]);
        self.rect(gl);
        gl.bind_texture(glow::TEXTURE_2D, None); gl.use_program(None);
        let r = self.trouble(gl); self.check = false; r
    }
    /// Asks GL for errors, only when something is new: asking makes the card wait.
    unsafe fn trouble(&self, gl: &glow::Context) -> Result<(), String> { if !self.check { return Ok(()); } complaint(gl).map_or(Ok(()), |e| Err(format!("GL error 0x{e:X}"))) }
}
unsafe fn program(gl: &glow::Context, v: ShaderVersion, body: &str) -> Result<Prog, String> {
    let id = gl.create_program()?; let mut made = vec![]; let mut bad = None;
    for (kind, src) in [(glow::VERTEX_SHADER, source(v, true, VERT)), (glow::FRAGMENT_SHADER, source(v, false, body))] {
        match gl.create_shader(kind) { Ok(s) => { gl.shader_source(s, &src); gl.compile_shader(s); made.push(s); if gl.get_shader_compile_status(s) { gl.attach_shader(id, s); } else { bad = Some(gl.get_shader_info_log(s)); } } Err(e) => bad = Some(e) } }
    if bad.is_none() { gl.bind_attrib_location(id, 0, "a_pos"); gl.link_program(id); if !gl.get_program_link_status(id) { bad = Some(gl.get_program_info_log(id)); } }
    for s in made { gl.detach_shader(id, s); gl.delete_shader(s); }
    if let Some(e) = bad { gl.delete_program(id); let _ = complaint(gl); return Err(format!("shader: {}", e.trim())); }
    Ok(Prog { id, at: UNIFORMS.iter().filter(|n| n.starts_with("u_")).filter_map(|n| gl.get_uniform_location(id, n).map(|l| (*n, l))).collect() })
}

/// What is painted this frame, in points.
#[derive(Clone, Copy)]
struct Scene { look: Look, bar: Rect, lens: Rect, add: Rect, round: f32, lift: f32, seen: f32, button: Color32, light: (Pos2, f32) }

/// The glass of this window: what is on the card, and whether it works here.
pub struct Glass { state: AtomicU8, gl: Mutex<Option<Gl>> }
impl Glass {
    /// Makes everything and tries it once, so a card that cannot do it is known before the first picture.
    pub fn new(gl: Option<&glow::Context>) -> Arc<Glass> {
        let g = Arc::new(Glass { state: AtomicU8::new(0), gl: Mutex::new(None) }); let Some(gl) = gl else { return g };
        if std::env::var("HEARTH_NO_GLASS").map(|v| !v.is_empty() && v != "0").unwrap_or(false) { return g; }
        g.make(gl, ShaderVersion::get(gl)); g
    }
    fn make(&self, gl: &glow::Context, v: ShaderVersion) {
        // caught: this runs while Hearth starts, and a driver that lacks something may cost the glass, never the app
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { Gl::new(gl, v).and_then(|mut g| {
            let r = Rect::from_min_size(pos2(0.0, 0.0), vec2(64.0, 64.0)); let part = Part::of(r, 1.0); let win = [64, 64]; let t = theme::tokens(&Default::default(), true, None);
            let s = Scene { look: Look::of(&t), bar: r, lens: r, add: r, round: 1.0, lift: 0.5, seen: 1.0, button: t.primary, light: (r.center(), 1.0) };
            let ok = g.look_behind(gl, part, win, 1.0, None).and_then(|_| g.paint(gl, &s, part, win, 1.0, [0, 0, 64, 64])); gl.disable(glow::SCISSOR_TEST);
            if let Err(e) = ok { g.free(gl); return Err(e); } Ok(g) }) })).unwrap_or_else(|_| Err("the driver lacks something".into()));
        match r { Ok(g) => { *self.lock() = Some(g); self.state.store(1, Ordering::Relaxed); } Err(e) => self.broke(&e) }
    }
    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Gl>> { self.gl.lock().unwrap_or_else(|e| e.into_inner()) }
    pub fn works(&self) -> bool { self.state.load(Ordering::Relaxed) == 1 }
    fn broke(&self, why: &str) { self.state.store(2, Ordering::Relaxed); eprintln!("Hearth: no glass on this computer, the dock has a solid tone ({why})"); }
    /// Gives everything back to the card.
    pub fn free(&self, gl: &glow::Context) { self.state.store(0, Ordering::Relaxed); if let Some(mut g) = self.lock().take() { unsafe { g.free(gl); } } }
    fn run(&self, ctx: &egui::Context, f: impl FnOnce(&mut Gl) -> Result<(), String>) { if !self.works() { return; } let r = match self.lock().as_mut() { Some(g) => f(g), None => Ok(()) }; if let Err(e) = r { self.broke(&e); ctx.request_repaint(); } }
    /// The first shape of the dock: looks at what is under it.
    fn behind(self: &Arc<Self>, ctx: &egui::Context, area: Rect) -> Shape {
        let (g, c) = (self.clone(), ctx.clone());
        call(area, move |i, p| g.run(&c, |g| unsafe { g.look_behind(p.gl(), Part::of(area, i.pixels_per_point), i.screen_size_px, i.pixels_per_point, p.intermediate_fbo()) }))
    }
    fn glass(self: &Arc<Self>, ctx: &egui::Context, area: Rect, s: Scene) -> Shape {
        let (g, c) = (self.clone(), ctx.clone());
        call(area, move |i, p| g.run(&c, |g| { let k = i.clip_rect_in_pixels(); unsafe { g.paint(p.gl(), &s, Part::of(area, i.pixels_per_point), i.screen_size_px, i.pixels_per_point, [k.left_px, k.from_bottom_px, k.width_px, k.height_px]) } }))
    }
}
fn call(rect: Rect, f: impl Fn(egui::PaintCallbackInfo, &egui_glow::Painter) + Send + Sync + 'static) -> Shape { Shape::Callback(egui::PaintCallback { rect, callback: Arc::new(egui_glow::CallbackFn::new(f)) }) }

// ───────── the dock ─────────
/// What the dock has to know this frame.
pub struct View<'a> {
    /// The page it floats over, the width of the column it has to fit in, and how far to the right the page fades away behind it.
    pub area: Rect, pub column: f32, pub fade_to: f32,
    /// The place you are at (None on a page of a mod), and how many chats wait for you.
    pub at: Option<usize>, pub asks: usize,
    /// How the server is doing: 0 well, 1 missed an answer, 2 gone. `status`: may it be shown?
    pub server: u8, pub status: bool,
    /// A chat has the whole (narrow) window: the dock slides away.
    pub away: bool, pub key: &'a str,
}
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Pick { Place(usize), New }

pub struct Dock {
    pub glass: Arc<Glass>, lens: Lens, cell: f32, then: f64, drag: Option<f32>, light: Pos2,
    /// For pictures: the lens stands still this far (0 to 1) between two places; glass on, a solid tone, or the side bar, whatever the setting says.
    pub frozen: Option<(usize, usize, f32)>, pub forced: Option<Force>, pub server: Option<u8>,
    /// Where the dock is now (with the words above it), when it is there.
    pub over: Option<Rect>,
}
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Force { Glass, Solid, SideBar }

impl Dock {
    pub fn new(glass: Arc<Glass>) -> Dock { Dock { glass, lens: Lens::default(), cell: 0.0, then: 0.0, drag: None, light: Pos2::ZERO, frozen: None, forced: None, server: None, over: None } }
    fn id() -> Id { Id::new("glass_dock") }
    /// No dock this frame (a window of one chat, or the side bar).
    pub fn none(&mut self) { self.over = None; self.drag = None; ui::set_dock(0.0, None); }

    /// The dock, and what you chose on it. Called before the page is drawn: the page then is the new one in the same frame.
    pub fn show(&mut self, ctx: &egui::Context, t: &Tok, v: View) -> Option<Pick> {
        let id = Self::id(); let ppp = ctx.pixels_per_point();
        let state = if v.status { self.server.unwrap_or(v.server) } else { 0 };
        let gone = ui::glide(ctx, id.with("away"), if v.away { 1.0 } else { 0.0 }, 26.0, t.motion);
        if v.away && gone > 0.985 { self.none(); self.words(ctx, t, state, pos2(v.area.center().x, v.area.top() + 92.0), Align2::CENTER_TOP, v.area.width() - 32.0); return None; }
        let font = ui::medium(11.0); let name_w = ctx.fonts(|f| PLACES.iter().map(|p| f.layout_no_wrap(p.1.into(), font.clone(), t.on_surface).size().x).fold(0.0, f32::max));
        let snap = |x: f32| (x * ppp).round() / ppp; let whole = |r: Rect| Rect::from_min_max(pos2(snap(r.left()), snap(r.top())), pos2(snap(r.right()), snap(r.bottom())));
        let rest = layout(v.area, v.column, name_w); let mut l = rest.moved(snap(gone * (H + EDGE + 8.0))); l.bar = whole(l.bar); l.add = whole(l.add);
        let all = l.all(); let round = ui::look().1.min(1.0); let glass = self.glass.works() && self.forced != Some(Force::Solid); let mut pick = None;
        egui::Area::new(id).order(LAYER).fixed_pos(all.min).constrain(false).movable(false).sense(NO_SENSE).fade_in(false).show(ctx, |ui| {
            ui.set_clip_rect(ctx.screen_rect()); ui.allocate_rect(all, Sense::hover());
            // below the dock the page has faded away completely: what you cannot see there cannot be clicked either (the wheel still works there)
            if !v.away { ui.interact(Rect::from_min_max(pos2(v.area.left(), rest.bar.bottom()), pos2(v.fade_to, v.area.bottom())), id.with("edge"), Sense { click: true, drag: true, focusable: false }); }
            // ── what you do with it: a place can be clicked, and the lens can be dragged along the places (the drag lies under the places, so both work)
            let bar = ui.interact(l.bar, id.with("bar"), Sense { click: false, drag: true, focusable: false });
            let cells: Vec<egui::Response> = (0..4).map(|i| ui.interact(l.cell_rect(i), id.with(i), Sense::click())).collect();
            let add = ui.interact(l.add, id.with("new"), Sense::click());
            for (i, r) in cells.iter().enumerate() {
                if r.clicked() { pick = Some(Pick::Place(i)); }
                let name = if i == 0 && v.asks > 0 { format!("{}, {} waiting for you", PLACES[i].1, v.asks) } else { PLACES[i].1.to_string() };
                r.widget_info(|| WidgetInfo::selected(WidgetType::SelectableLabel, true, v.at == Some(i), &name));
            }
            if add.clicked() { pick = Some(Pick::New); } add.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, "New chat"));
            let pointer = ctx.input(|i| i.pointer.interact_pos());
            // only the left button moves the lens, and only letting go of it chooses; Esc takes the move back (and means nothing else then)
            let esc = bar.drag_stopped() && self.drag.is_some() && ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
            let let_go = !esc && bar.drag_stopped_by(PointerButton::Primary);
            if let Some(p) = pointer.filter(|_| let_go || bar.dragged_by(PointerButton::Primary)) {
                let near = (p.y - l.bar.center().y).abs() < H * 2.2;   // let go far away from the dock: nothing is chosen
                if let_go { if self.drag.take().is_some() && near { pick = Some(Pick::Place(l.nearest(p.x - l.bar.left()))); } }
                else if self.drag.is_some() || ctx.input(|i| i.pointer.is_decidedly_dragging()) { self.drag = Some(p.x - l.bar.left()); ctx.set_cursor_icon(CursorIcon::Grabbing); }
            } else { self.drag = None; }

            // ── where the lens goes
            let at = match pick { Some(Pick::Place(i)) => Some(i), Some(Pick::New) => Some(0), None => v.at };
            let goal = self.drag.map(|x| x.clamp(l.middle(0), l.middle(3))).unwrap_or_else(|| l.middle(at.unwrap_or_else(|| l.nearest(self.lens.front))));
            let now = ctx.input(|i| i.time); let dt = (now - self.then) as f32; self.then = now; let dt = if (0.0..0.1).contains(&dt) { dt } else { 1.0 / 60.0 };   // after a rest it starts from here
            if let Some((a, b, part)) = self.frozen { self.lens = Lens::on_the_way(l.middle(a), l.middle(b), part, l.cell); }
            else if !self.lens.ready || !t.motion || self.cell != l.cell { self.lens.snap(goal); }
            else if (self.lens.front != goal || self.drag.is_some() || self.lens.lift != 0.0) && !self.lens.step(dt, goal, self.drag.is_some(), l.cell) { ctx.request_repaint(); }
            self.cell = l.cell;
            let fade = |k: &str, on: bool, secs: f32| ctx.animate_bool_with_time(id.with(k), on, if t.motion { secs } else { 0.0 });
            let seen = fade("seen", v.at.is_some(), 0.18);

            // ── the light under the pointer, and what is hovered and pressed
            let over = pointer.filter(|p| ctx.input(|i| i.pointer.has_pointer()) && (ui.rect_contains_pointer(all) || self.drag.is_some()) && (l.bar.contains(*p) || l.add.contains(*p) || self.drag.is_some()));
            let lit = fade("lit", over.is_some(), 0.18); if let Some(p) = over { self.light = if lit < 0.05 || !t.motion { p } else { pos2(ui::glide(ctx, id.with("lx"), p.x, 30.0, true), ui::glide(ctx, id.with("ly"), p.y, 30.0, true)) }; if lit < 0.05 { for (k, x) in [("lx", p.x), ("ly", p.y)] { ui::glide(ctx, id.with(k), x, 30.0, false); } } }
            let hot: Vec<(f32, f32)> = cells.iter().map(|r| { let (h, p, _) = ui::state(ui, r, false, "dock"); (h, if t.motion { p } else if r.is_pointer_button_down_on() { 1.0 } else { 0.0 }) }).collect();
            let (ah, _, _) = ui::state(ui, &add, false, "dock"); let add_r = ui::elastic_rect(ui, &add, l.add, t); let button = ui::lerp(t.primary, t.on_primary, ah * 0.12);
            let sink = v.at.map(|i| hot[i].1).unwrap_or(0.0); let lens = self.lens.shape(&l, if t.motion { sink } else { 0.0 });

            // ── the glass
            let p = ui.painter(); let part = Rect::from_min_max(all.min - vec2(AROUND, AROUND), all.max + vec2(AROUND, AROUND));
            if glass { p.add(self.glass.behind(ctx, part)); }
            if !v.away { p.add(page_fade(Rect::from_min_max(pos2(v.area.left(), rest.bar.top() - 20.0), pos2(v.fade_to, v.area.bottom())), t.surface)); }
            let (rb, ra) = (Rounding::same(H / 2.0 * round), Rounding::same(add_r.height() / 2.0 * round)); let look = Look::of(t);
            if glass {   // the plain shape under the glass: should the card fail right now, there is no hole
                p.rect_filled(l.bar.shrink(1.5), rb, Look::solid(t)); p.rect_filled(add_r.shrink(1.5), ra, button);
                p.add(self.glass.glass(ctx, part, Scene { look, bar: l.bar, lens, add: add_r, round, lift: self.lens.lift, seen, button, light: (self.light, lit) }));
            } else {
                let shade = egui::epaint::Shadow { offset: vec2(0.0, 4.0), blur: 18.0, spread: 0.0, color: Color32::from_black_alpha((look.fall * 220.0) as u8) };
                p.add(shade.as_shape(l.bar, rb)); p.add(shade.as_shape(add_r, ra)); p.rect_filled(l.bar, rb, Look::solid(t)); p.rect_filled(add_r, ra, button);
                let b = lens.intersect(l.bar.shrink(2.0)); p.rect_filled(b, Rounding::same(b.width().min(b.height()) / 2.0 * round), look.mark.gamma_multiply(seen));
            }

            // ── icons and words. An icon changes exactly where the lens passes over it
            let (on, off) = (chosen(t), quiet(t));
            for (i, r) in cells.iter().enumerate() {
                let c = l.cell_rect(i); let (ic, tc) = if l.names { (c.center() - vec2(0.0, 8.0), c.center() + vec2(0.0, 13.0)) } else { (c.center(), c.center()) };
                let rest = Rect::from_center_size(c.center(), vec2(c.width(), l.lens_h)); let pill = Rounding::same(rest.width().min(rest.height()) / 2.0 * round);
                let far = 1.0 - ((lens.intersect(c).width().max(0.0) / c.width()) * seen).clamp(0.0, 1.0); let (h, down) = hot[i];
                if h * far > 0.01 && self.drag.is_none() { p.rect_filled(rest.shrink(1.0 + 1.5 * down), pill, t.on_surface.gamma_multiply((0.07 + 0.05 * down) * h * far)); }
                let draw = |p: &egui::Painter, full: bool| { let col = if full { on } else { off };
                    svg::icon(p, &if full { format!("solid:{}", PLACES[i].0) } else { PLACES[i].0.to_string() }, ic, 22.0, col);
                    if l.names { p.text(tc, Align2::CENTER_CENTER, PLACES[i].1, font.clone(), col); } };
                let (a, b) = if seen > 0.5 { (lens.left().max(c.left()), lens.right().min(c.right())) } else { (c.left(), c.left()) };
                if b - a >= c.width() - 1.0 { draw(p, true); } else if b <= a { draw(p, false); } else {
                    let strip = |x0: f32, x1: f32| Rect::from_min_max(pos2(x0, c.top() - 4.0), pos2(x1, c.bottom() + 4.0));
                    if a > c.left() { draw(&p.with_clip_rect(strip(c.left(), a)), false); } if b < c.right() { draw(&p.with_clip_rect(strip(b, c.right())), false); } draw(&p.with_clip_rect(strip(a, b)), true); }
                if i == 0 && v.asks > 0 { let b = ic + vec2(12.0, -9.0); p.circle_filled(b, 8.0, theme::danger().0); p.text(b, Align2::CENTER_CENTER, v.asks.min(9).to_string(), ui::medium(10.5), theme::danger().1); }
                if i == 3 && v.status && state == 0 { p.circle_filled(ic + vec2(11.0, 8.0), 2.5, t.ok); }   // all is well: a small quiet mark, nothing more
                if r.has_focus() { p.rect_stroke(rest.shrink(2.0), pill, Stroke::new(2.0_f32, t.primary)); }
            }
            svg::icon(p, "plus", l.add.center(), 26.0, t.on_primary);
            if add.has_focus() { p.rect_stroke(l.add.expand(2.5), Rounding::same((l.add.height() / 2.0 + 2.5) * round), Stroke::new(2.0_f32, t.primary)); p.rect_stroke(l.add.shrink(2.0), Rounding::same((l.add.height() / 2.0 - 2.0) * round), Stroke::new(2.0_f32, t.on_primary)); }

            // ── tips
            let busy = self.drag.is_some();
            for (i, r) in cells.into_iter().enumerate() { let r = if busy { r } else { r.on_hover_cursor(CursorIcon::PointingHand) };
                let mut tip = if l.names { format!("{}+{}", v.key, i + 1) } else { format!("{}  {}+{}", PLACES[i].1, v.key, i + 1) }; if i == 3 && v.status { tip.push('\n'); tip.push_str(tip_of(state)); } if !busy { r.on_hover_text(tip); } }
            add.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(format!("New chat  {}+N", v.key));
            // the wheel over the dock scrolls the page under it
            let under = pointer.filter(|_| ui.rect_contains_pointer(all)); ui::set_dock(ROOM + if state > 0 { 40.0 } else { 0.0 }, under);
        });
        let up = self.words(ctx, t, state, pos2(l.bar.left(), l.bar.top() - 8.0), Align2::LEFT_BOTTOM, v.column);
        self.over = Some(up.map(|r| r.union(all)).unwrap_or(all));
        if pick.is_some() { ctx.request_repaint(); }
        pick
    }

    /// The server is lost, or coming back: that is said in words, in a small chip.
    fn words(&self, ctx: &egui::Context, t: &Tok, state: u8, at: Pos2, pivot: Align2, w: f32) -> Option<Rect> {
        if state == 0 { return None; } let id = Self::id().with("server");
        let (text, c) = if state == 1 { ("Reconnecting…", Color32::from_rgb(217, 164, 65)) } else { ("No connection. Trying again…", t.error) };
        let g = ctx.fonts(|f| f.layout_no_wrap(text.into(), ui::medium(12.5), t.on_surface)); let size = vec2((g.size().x + 40.0).min(w), 32.0);
        let a = if t.motion { ui::age(ctx, id) } else { 9.0 };
        // not "interactable": the wheel then goes to whatever is under the chip. It still has its tip, and a click does not fall through it
        let r = egui::Area::new(id).order(LAYER).pivot(pivot).fixed_pos(at).movable(false).interactable(false).sense(NO_SENSE).fade_in(false).show(ctx, |ui| ui::enter(ui, a, 8.0, |ui| {
            let (r, resp) = ui.allocate_exact_size(size, Sense::hover()); ui.painter().rect_filled(r, Rounding::same(16.0 * ui::look().1.min(1.0)), t.highest); ui.painter().circle_filled(pos2(r.left() + 16.0, r.center().y), 4.0, c);
            ui::fit_text(ui.painter(), pos2(r.left() + 28.0, r.center().y), Align2::LEFT_CENTER, text, ui::medium(12.5), t.on_surface, r.width() - 38.0);
            resp.widget_info(|| WidgetInfo::labeled(WidgetType::Label, true, text)); resp.on_hover_text(tip_of(state)); }));
        Some(r.response.rect)
    }
}
/// Over the page and under everything that floats: the windows of mods (Middle), menus and dialogs. In their own layer a click on the dock would lift it, and the fade behind it, over those windows.
const LAYER: Layer = Layer::PanelResizeLine;
/// The dock itself is not a stop for the Tab key, only what is on it.
const NO_SENSE: Sense = Sense { click: false, drag: false, focusable: false };
fn tip_of(state: u8) -> &'static str { match state { 0 => "The server answers", 1 => "The server missed an answer. Hearth tries again by itself.", _ => "The server does not answer. Hearth keeps trying by itself." } }
/// The page ends a little above the edge of the window: it fades away behind the dock, or a line of words would stick out below it, cut through its letters. The glass still sees the whole page.
fn page_fade(r: Rect, page: Color32) -> Shape {
    let mut m = egui::Mesh::default(); let solid = r.bottom() - EDGE;
    for (y, c) in [(r.top(), Color32::TRANSPARENT), (solid, page), (r.bottom(), page)] { m.colored_vertex(pos2(r.left(), y), c); m.colored_vertex(pos2(r.right(), y), c); }
    for i in [0u32, 2] { m.add_triangle(i, i + 1, i + 2); m.add_triangle(i + 1, i + 2, i + 3); }
    Shape::mesh(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    const NAME: f32 = 42.0;   // "Settings" at 11 px
    fn page(w: f32, h: f32) -> Rect { Rect::from_min_size(Pos2::ZERO, vec2(w, h)) }

    /// At every width of the list (and a few that are far too small) the dock stays inside its column and in the window, and every part can be hit.
    #[test] fn it_fits_at_every_width() {
        let mut named = false;
        for c in 180..=1600 { let c = c as f32; let l = layout(page(c.max(600.0), 480.0), c, NAME);
            assert!(l.add.right() <= EDGE + c + 0.01, "{c}: {l:?}"); assert_eq!(l.bar.left(), EDGE); assert_eq!(l.bar.bottom(), 480.0 - EDGE); assert_eq!(l.bar.height(), H); assert!(l.bar.right() + GAP <= l.add.left() + 0.01); assert!((l.add.center().y - l.bar.center().y).abs() < 0.01);
            assert!(l.add.width() >= 48.0 && l.add.width() == l.add.height() && l.cell <= MAX_CELL); if c >= 208.0 { assert!(l.cell >= 30.0, "{c}: {}", l.cell); }
            if l.names { assert!(l.cell >= NAME + 8.0); named = true; } else { assert!(!named, "the names went away again at {c}"); assert!(l.cell < NAME + 8.0); }
            for i in 0..4 { assert!(l.bar.expand(0.01).contains_rect(l.cell_rect(i))); } assert!(l.lens_h <= H - 2.0 * PAD); }
        assert!(layout(page(1180.0, 780.0), 328.0, NAME).names, "the normal window has names");
    }
    /// It stands in the same spot on every page and only the column counts, not the window; on a page that starts further to the right (a panel of a mod) it goes along.
    #[test] fn the_same_spot_everywhere() {
        let a = layout(page(1180.0, 780.0), 328.0, NAME); let b = layout(page(2400.0, 780.0), 328.0, NAME); assert_eq!(a, b);
        let c = layout(page(1180.0, 780.0).translate(vec2(200.0, 0.0)), 328.0, NAME); assert_eq!(c.bar.left(), a.bar.left() + 200.0);
    }
    #[test] fn the_nearest_place() {
        for c in [208.0, 254.0, 328.0, 600.0] { let l = layout(page(900.0, 600.0), c, NAME);
            for i in 0..4 { assert_eq!(l.nearest(l.middle(i)), i); assert_eq!(l.nearest(l.middle(i) + l.cell * 0.49), i); assert_eq!(l.nearest(l.middle(i) - l.cell * 0.49), i); }
            assert_eq!(l.nearest(-500.0), 0); assert_eq!(l.nearest(5000.0), 3); }
    }
    /// The lens arrives, soon, goes past its goal by a hair at most, and lies down again; also when the goal changes on the way.
    #[test] fn the_lens_settles() {
        for fps in [24.0f32, 60.0, 144.0, 240.0] { for to in [61.0f32, -184.0] { let mut l = Lens::default(); l.snap(0.0); let (mut t, mut top, mut high) = (0.0, 0.0f32, 0.0f32);
            for k in 0.. { let goal = if t < 0.08 { -to } else { to }; let still = l.step(1.0 / fps, goal, false, 61.0); t += 1.0 / fps; if t > 0.2 { top = top.max(l.front / to); } high = high.max(l.lift); if still && goal == to { break; } assert!(k < 2000, "never still: {l:?}"); }
            assert_eq!((l.front, l.tail, l.lift), (to, to, 0.0)); assert!(t < 0.9, "{fps}: {t} s"); assert!(top < 1.02, "{fps}: {top}"); assert!(high > 0.5 && high < 1.05, "{high}"); } }
    }
    #[test] fn the_same_at_every_frame_rate() {
        let at = |fps: f32, secs: f32| { let mut l = Lens::default(); l.snap(0.0); for _ in 0..(fps * secs).round() as i32 { l.step(1.0 / fps, 183.0, false, 61.0); } l };
        for secs in [0.05, 0.1, 0.2, 0.3] { let a = at(240.0, secs); for fps in [20.0, 60.0, 100.0] { let b = at(fps, secs); assert!((a.front - b.front).abs() < 0.5 && (a.tail - b.tail).abs() < 0.5 && (a.lift - b.lift).abs() < 0.03, "{fps} {secs}: {a:?} {b:?}"); } }
        assert!((at(60.0, 0.12).front - 183.0).abs() < 20.0, "a click is answered at once: {:?}", at(60.0, 0.12));
    }
    #[test] fn halfway_stays_on_the_bar() {
        let l = layout(page(1180.0, 780.0), 328.0, NAME);
        for (a, b) in [(0, 3), (3, 0), (1, 2)] { let m = Lens::on_the_way(l.middle(a), l.middle(b), 0.5, l.cell); let part = (m.front - l.middle(a)) / (l.middle(b) - l.middle(a)); assert!(part > 0.45 && part < 0.65, "{part}"); assert!(m.lift > 0.3); let s = m.shape(&l, 0.0); assert!(s.width() > l.cell && l.bar.expand(4.0).contains_rect(s), "{s:?}"); }
        let mut r = Lens::default(); for i in 0..4 { r.snap(l.middle(i)); let s = r.shape(&l, 0.0); assert!(l.cell_rect(i).expand(0.01).contains_rect(s), "{s:?}"); }
    }
    /// A list behind the dock: its last row can be scrolled clear of it, the wheel works over the dock too, and with a chat on the screen the dock is gone and asks for nothing.
    #[test] fn the_last_row_comes_clear() {
        let ctx = egui::Context::default(); theme::fonts(&ctx); let t = theme::tokens(&Default::default(), true, None); let mut d = Dock::new(Glass::new(None)); let (mut now, mut last, mut offset) = (0.0, Rect::NOTHING, 0.0);
        let mut frame = |d: &mut Dock, away: bool, events: Vec<egui::Event>| { now += 0.016;
            let out = ctx.run(egui::RawInput { screen_rect: Some(page(700.0, 500.0)), time: Some(now), events, focused: true, ..Default::default() }, |ctx| {
                d.show(ctx, &t, View { area: ctx.available_rect(), column: 328.0, fade_to: 340.0, at: Some(0), asks: 0, server: 0, status: true, away, key: "Ctrl" });
                egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| { let r = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| { for _ in 0..40 { last = ui.allocate_exact_size(vec2(300.0, 52.0), Sense::click()).0; } ui::dock_end(ui); }); offset = r.state.offset.y; });
            }); (last, offset, out.viewport_output[&egui::ViewportId::ROOT].repaint_delay.as_secs_f32()) };
        for _ in 0..40 { frame(&mut d, false, vec![]); } let dock = d.over.unwrap(); assert_eq!(dock.bottom(), 500.0 - EDGE);
        frame(&mut d, false, vec![egui::Event::PointerMoved(dock.center())]); frame(&mut d, false, vec![]);
        for _ in 0..60 { frame(&mut d, false, vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -120.0), modifiers: Default::default() }]); } for _ in 0..60 { frame(&mut d, false, vec![]); }
        let (row, y, rest) = frame(&mut d, false, vec![]); assert!(y > 1000.0, "the wheel over the dock did nothing: {y}"); assert!(row.bottom() <= dock.top() - 8.0, "{row:?} is behind {dock:?}"); assert!(rest > 1.0, "{rest}");
        for _ in 0..40 { frame(&mut d, true, vec![]); } assert!(d.over.is_none()); assert_eq!(ui::dock_room(), 0.0); assert!(frame(&mut d, true, vec![]).2 > 1.0);
        for _ in 0..40 { frame(&mut d, false, vec![]); } assert_eq!(d.over, Some(dock));
    }
    /// What the mouse means, without a graphics card. A page of rows that can be clicked, in a window of 700 x 500, and a window of a mod over the corner when `float` is set.
    struct Desk { ctx: egui::Context, d: Dock, t: Tok, now: f64, at: usize, server: u8, away: bool, float: bool, row: Option<usize>, y: f32, win: bool, esc: bool, page: bool }
    impl Desk {
        fn new() -> Desk { let ctx = egui::Context::default(); theme::fonts(&ctx); let mut s = Desk { ctx, d: Dock::new(Glass::new(None)), t: theme::tokens(&Default::default(), true, None), now: 0.0, at: 1, server: 0, away: false, float: false, row: None, y: 0.0, win: false, esc: false, page: true }; s.rest(); s }
        fn frame(&mut self, events: Vec<egui::Event>) -> Option<Pick> { self.ms(16.0, events) }
        fn ms(&mut self, ms: f64, events: Vec<egui::Event>) -> Option<Pick> {
            self.now += ms / 1000.0; let input = egui::RawInput { screen_rect: Some(page(700.0, 500.0)), time: Some(self.now), events, focused: true, ..Default::default() }; let mut pick = None;
            let Desk { ctx, d, t, at, server, away, float, row, y, win, esc, page, .. } = self;
            let _ = ctx.run(input, |ctx| {
                if *float { egui::Window::new("mod").id(Id::new("mod")).fixed_pos(pos2(20.0, 380.0)).title_bar(false).resizable(false).show(ctx, |ui| { *win |= ui.add_sized(vec2(260.0, 90.0), egui::Button::new("of a mod")).clicked(); }); }
                let p = d.show(ctx, t, View { area: ctx.available_rect(), column: 328.0, fade_to: 700.0, at: Some(*at), asks: 0, server: *server, status: true, away: *away, key: "Ctrl" }); pick = pick.or(p); *esc = ctx.input(|i| i.key_pressed(egui::Key::Escape));
                egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| { let r = egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| { for i in 0..40 { if ui.allocate_exact_size(vec2(690.0, 52.0), Sense::click()).1.clicked() { *row = Some(i); } } if *page { ui::dock_end(ui); } }); *y = r.state.offset.y; });
            }); pick
        }
        fn rest(&mut self) { for _ in 0..40 { self.frame(vec![]); } }
        fn to(&mut self, p: Pos2) -> Option<Pick> { self.frame(vec![egui::Event::PointerMoved(p)]) }
        fn press(&mut self, pos: Pos2, button: PointerButton, pressed: bool) -> Option<Pick> { self.frame(vec![egui::Event::PointerButton { pos, button, pressed, modifiers: Default::default() }]) }
        fn click(&mut self, p: Pos2) -> Option<Pick> { self.to(p); self.to(p); self.press(p, PointerButton::Primary, true); let r = self.press(p, PointerButton::Primary, false); r.or(self.frame(vec![])) }
        fn wheel(&mut self, p: Pos2) -> f32 { self.to(p); self.to(p); let was = self.y; for _ in 0..6 { self.frame(vec![egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: vec2(0.0, -40.0), modifiers: Default::default() }]); } self.rest(); self.y - was }
        fn place(&self, i: usize) -> Pos2 { let l = layout(page(700.0, 500.0), 328.0, NAME); pos2(l.bar.left() + l.middle(i), l.bar.center().y) }
    }
    /// Only letting go of the left button chooses a place: Esc takes the move back, the other buttons never move the lens.
    #[test] fn only_the_left_button_drags() {
        use PointerButton::*; let mut s = Desk::new(); let (from, to) = (s.place(1), s.place(3));
        let drag = |s: &mut Desk, b: PointerButton| { s.to(from); s.press(from, b, true); for k in 1..=6 { assert_eq!(s.to(from + (to - from) * k as f32 / 6.0), None); } };
        drag(&mut s, Primary); assert!(s.d.drag.is_some()); assert_eq!(s.press(to, Primary, false), Some(Pick::Place(3)));
        drag(&mut s, Primary); let key = egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() };
        assert_eq!(s.frame(vec![key.clone()]), None, "Esc chose a place"); assert!(s.d.drag.is_none()); assert!(!s.esc, "the page heard that Esc too"); assert_eq!(s.to(to), None); assert_eq!(s.press(to, Primary, false), None); s.rest(); let l = layout(page(700.0, 500.0), 328.0, NAME); assert!((s.d.lens.front - l.middle(1)).abs() < 1.0, "the lens is back: {:?}", s.d.lens);
        s.frame(vec![key]); assert!(s.esc, "without a move Esc is for the page");
        for b in [Secondary, Middle] { drag(&mut s, b); assert!(s.d.drag.is_none(), "{b:?}"); assert_eq!(s.press(to, b, false), None, "{b:?}");
            s.to(from); s.press(from, b, true); for _ in 0..10 { assert_eq!(s.ms(150.0, vec![]), None); } assert_eq!(s.press(from, b, false), None, "{b:?} held"); s.rest(); }
        // another button on the way: nothing is chosen by that one
        drag(&mut s, Primary); s.press(to, Secondary, true); assert_eq!(s.press(to, Secondary, false), None); assert_eq!(s.press(to, Primary, false), None); s.rest(); assert_eq!(s.click(from), Some(Pick::Place(1)));
    }
    /// Under the dock the page is gone: no click gets there, the wheel does; a hair above the dock the page is itself.
    #[test] fn what_you_cannot_see_cannot_be_clicked() {
        let mut s = Desk::new(); let l = layout(page(700.0, 500.0), 328.0, NAME);
        for p in [pos2(60.0, 494.0), pos2(4.0, 490.0), pos2(600.0, 498.0), pos2(l.add.right(), 499.0), pos2(l.bar.center().x, l.bar.bottom() + 2.0)] { assert_eq!(s.click(p), None, "{p:?}"); assert_eq!(s.row, None, "a click at {p:?} fell through"); }
        for p in [pos2(60.0, 410.0), pos2(600.0, 470.0)] { s.row = None; s.click(p); assert_eq!(s.row, Some(((p.y + s.y) / 55.0) as usize), "{p:?}"); }
        for p in [pos2(60.0, 494.0), pos2(600.0, 494.0), s.place(1)] { assert!(s.wheel(p) > 100.0, "the wheel at {p:?}"); }
        s.away = true; s.rest(); s.row = None; s.click(pos2(60.0, 494.0)); assert!(s.row.is_some(), "with the dock away the page is whole");
    }
    /// The chip about the server lies over the list: the wheel goes on working there, also where no dock is and in a list that knows nothing of it; a click does not fall through.
    #[test] fn the_wheel_over_the_chip() {
        for away in [false, true] { for page in [true, false] { let mut s = Desk::new(); s.server = 2; s.away = away; s.page = page; s.rest();
            let p = if away { pos2(350.0, 108.0) } else { s.d.over.unwrap().left_top() + vec2(60.0, 14.0) }; assert!(s.wheel(p) > 100.0, "away {away}, page {page}: {}", s.y); assert_eq!(s.click(p), None); assert_eq!(s.row, None, "away {away}: a click fell through the chip");
            s.rest(); s.to(p + vec2(3.0, 0.0)); for _ in 0..30 { s.ms(50.0, vec![]); } assert!(s.ctx.memory(|m| m.layer_ids().any(|l| l.order == Layer::Tooltip && m.areas().is_visible(&l))), "away {away}: the chip has no tip"); } }
    }
    /// A window of a mod stays over the dock and its fade, also after a click on the dock.
    #[test] fn windows_of_mods_stay_on_top() {
        let mut s = Desk::new(); s.server = 2; s.float = true; s.rest(); let p = s.place(1); assert_eq!(s.click(p), None); assert!(s.win, "the window is over the dock");
        s.win = false; let add = layout(page(700.0, 500.0), 328.0, NAME).add.center() + vec2(18.0, 0.0); assert_eq!(s.click(add), Some(Pick::New)); s.rest();
        let order: Vec<Id> = s.ctx.memory(|m| m.layer_ids().map(|l| l.id).collect()); let at = |id: Id| order.iter().position(|x| *x == id).unwrap(); assert!(at(Id::new("mod")) > at(Dock::id()) && at(Id::new("mod")) > at(Dock::id().with("server"))); assert_eq!(s.click(p), None); assert!(s.win);
    }
    #[test] fn an_old_driver_gets_the_solid_dock() {
        for (gles, major, ext, can) in [(false, 2, "", false), (false, 2, "GL_EXT_framebuffer_object", false), (false, 2, "GL_ARB_framebuffer_object", true), (false, 3, "", true), (true, 2, "", true)] { assert_eq!(draws_into_textures(gles, major, |e| e == ext), can, "{gles} {major} {ext}"); }
    }
    /// One source, four dialects: each has only the words of its own version.
    #[test] fn every_gl_version_gets_its_own_words() {
        use ShaderVersion::*;
        for (v, first) in [(Gl120, "#version 120\n"), (Gl140, "#version 140\n"), (Es100, "#version 100\n"), (Es300, "#version 300 es\n")] { let new = v.is_new_shader_interface();
            for (vertex, body) in [(true, VERT), (false, DOWN), (false, BLUR), (false, GLASS)] { let s = source(v, vertex, body);
                assert!(s.starts_with(first)); assert_eq!(s.matches("#version").count(), 1); assert!(s.contains("void main()")); assert_eq!(s.matches('{').count(), s.matches('}').count()); assert_eq!(s.matches('(').count(), s.matches(')').count()); assert!(s.is_ascii());
                assert_eq!(s.contains("precision"), v.is_embedded(), "{v:?}"); assert_eq!(s.contains("attribute") || s.contains("varying"), !new); assert_eq!(s.contains("gl_FragColor"), !new && !vertex); assert_eq!(s.contains("out vec4 f_color"), new && !vertex);
                if !vertex { assert!(s.contains(if new { "#define TEX texture\n" } else { "#define TEX texture2D\n" })); }
                for l in s.lines().filter(|l| l.contains("uniform ")) { for u in l.split(';').filter_map(|d| d.trim().strip_prefix("uniform ")) { let n = u.split_whitespace().last().unwrap(); assert!(UNIFORMS.contains(&n), "{n} is never looked up"); } } } }
    }
    #[test] fn the_copy_stays_in_the_window() {
        let p = Part::of(Rect::from_min_max(pos2(-20.0, 700.0), pos2(360.0, 800.0)), 1.5); assert_eq!(p, Part { x: -30, y: 1050, w: 570, h: 150 });
        assert_eq!(p.inside([1770, 1170]), Some([0, 1050, 540, 1170])); assert_eq!(p.inside([1770, 1000]), None); assert_eq!(p.inside([0, 0]), None);
        for ppp in [0.7f32, 1.0, 1.25, 1.5, 2.0, 3.0] { let f = smaller(ppp) as f32; let s = BLUR_R * ppp / f; assert!(s <= 4.3 && s >= 1.6, "{ppp}: {s}"); }
    }
    /// The words on the dock can be read (4.5:1) in every palette, whatever lies under the glass: nothing, the accent, or white and black.
    #[test] fn words_on_the_glass_can_be_read() {
        for set in [serde_json::json!({}), serde_json::json!({"palette": "custom", "customAccent": "#3A86E8"}), serde_json::json!({"palette": "custom", "customAccent": "#2E9A4E"}), serde_json::json!({"palette": "custom", "customAccent": "#6B8299"})] { for look in ["dark", "light"] {
            let t = theme::tokens(&theme::Sys { settings: set.clone(), ..Default::default() }, true, Some(look)); let k = Look::of(&t);
            for back in [t.surface, t.primary, t.secondary_container, Color32::WHITE, Color32::BLACK] {
                let l = (0.2126 * back.r() as f32 + 0.7152 * back.g() as f32 + 0.0722 * back.b() as f32) / 255.0; let back = ui::lerp(Color32::BLACK, back, (k.cap / l.max(0.001)).min(1.0));
                for a in [k.veil.0, k.veil.1] { let bar = ui::lerp(back, k.tint, a); let c = theme::contrast(quiet(&t), bar); assert!(c >= 4.5, "{look} {set} {back:?}: {c:.2}"); let lens = ui::lerp(bar, k.mark, 0.85); let c = theme::contrast(chosen(&t), lens); assert!(c >= 4.0, "lens {look} {set} {back:?}: {c:.2}"); } }
            assert!(theme::contrast(quiet(&t), Look::solid(&t)) >= 4.5); assert!(theme::contrast(chosen(&t), t.secondary_container) >= 4.5); assert!(theme::contrast(t.on_primary, t.primary) >= 3.0);
        } }
    }
}

/// The real thing on a real GL, without a window: Mesa's software driver draws the dock into memory, as desktop GL and as GLES. Skipped where there is no such driver.
/// `HEARTH_PICTURES=/some/folder cargo test on_a_real_gl` also keeps the pictures.
#[cfg(all(test, target_os = "linux"))]
mod gl_tests {
    use super::*;
    use std::ffi::{c_void, CString};
    type P = *mut c_void;
    struct Egl { lib: P, dpy: P, ctx: P, surf: P }
    impl Egl {
        unsafe fn f(lib: P, n: &str) -> P { let n = CString::new(n).unwrap(); libc::dlsym(lib, n.as_ptr()) }
        unsafe fn open(es: bool, ver: (i32, i32), core: bool, w: i32, h: i32) -> Option<(Egl, glow::Context)> {
            std::env::set_var("LIBGL_ALWAYS_SOFTWARE", "1"); let lib = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW); if lib.is_null() { return None; }
            macro_rules! call { ($n:literal, ($($t:ty),*) -> $r:ty, $($a:expr),*) => {{ let f = Self::f(lib, $n); if f.is_null() { return None; } std::mem::transmute::<P, unsafe extern "C" fn($($t),*) -> $r>(f)($($a),*) }} }
            let dpy = call!("eglGetPlatformDisplay", (u32, P, *const isize) -> P, 0x31DD, std::ptr::null_mut(), std::ptr::null()); if dpy.is_null() { return None; }
            if call!("eglInitialize", (P, *mut i32, *mut i32) -> u32, dpy, std::ptr::null_mut(), std::ptr::null_mut()) == 0 { return None; }
            call!("eglBindAPI", (u32) -> u32, if es { 0x30A0 } else { 0x30A2 });
            let want = [0x3033, 1, 0x3040, if es { 4 } else { 8 }, 0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3038]; let (mut cfg, mut n): (P, i32) = (std::ptr::null_mut(), 0);
            if call!("eglChooseConfig", (P, *const i32, *mut P, i32, *mut i32) -> u32, dpy, want.as_ptr(), &mut cfg, 1, &mut n) == 0 || n == 0 { return None; }
            let attr = if es { vec![0x3098, ver.0, 0x3038] } else { vec![0x3098, ver.0, 0x30FB, ver.1, if core { 0x30FD } else { 0x3038 }, 1, 0x3038] };
            let ctx = call!("eglCreateContext", (P, P, P, *const i32) -> P, dpy, cfg, std::ptr::null_mut(), attr.as_ptr()); if ctx.is_null() { return None; }
            let size = [0x3057, w, 0x3056, h, 0x3038]; let surf = call!("eglCreatePbufferSurface", (P, P, *const i32) -> P, dpy, cfg, size.as_ptr()); if surf.is_null() { return None; }
            if call!("eglMakeCurrent", (P, P, P, P) -> u32, dpy, surf, surf, ctx) == 0 { return None; }
            let get = Self::f(lib, "eglGetProcAddress"); let get = std::mem::transmute::<P, unsafe extern "C" fn(*const libc::c_char) -> *const c_void>(get);
            Some((Egl { lib, dpy, ctx, surf }, glow::Context::from_loader_function_cstr(|n| get(n.as_ptr()))))
        }
    }
    impl Drop for Egl { fn drop(&mut self) { unsafe {
        let m = std::mem::transmute::<P, unsafe extern "C" fn(P, P, P, P) -> u32>(Self::f(self.lib, "eglMakeCurrent")); m(self.dpy, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
        let d = std::mem::transmute::<P, unsafe extern "C" fn(P, P) -> u32>(Self::f(self.lib, "eglDestroySurface")); d(self.dpy, self.surf); let d = std::mem::transmute::<P, unsafe extern "C" fn(P, P) -> u32>(Self::f(self.lib, "eglDestroyContext")); d(self.dpy, self.ctx); } } }

    /// A window in memory with a page that looks like Hearth's list of chats, and the dock over it.
    struct Film { gl: Arc<glow::Context>, painter: egui_glow::Painter, ctx: egui::Context, dock: Dock, t: Tok, size: [u32; 2], ppp: f32, now: f64, column: f32, at: usize, asks: usize, server: u8, paint: Option<(Color32, Color32)>, rest: f64, blind: bool }
    impl Film {
        fn new(gl: glow::Context, v: ShaderVersion, size: [u32; 2], ppp: f32, look: &str) -> Film {
            svg::forget(); let gl = Arc::new(gl); let painter = egui_glow::Painter::new(gl.clone(), "", Some(v), false).unwrap(); let ctx = egui::Context::default(); theme::fonts(&ctx); let t = theme::tokens(&Default::default(), true, Some(look)); theme::apply(&ctx, &t);
            let glass = Arc::new(Glass { state: AtomicU8::new(0), gl: Mutex::new(None) }); glass.make(&gl, v); assert!(glass.works(), "{v:?}");
            Film { gl, painter, ctx, dock: Dock::new(glass), t, size, ppp, now: 0.0, column: 328.0, at: 0, asks: 0, server: 0, paint: None, rest: 0.0, blind: false }
        }
        /// One frame, `ms` later. Says what was chosen.
        fn frame(&mut self, ms: f64, events: Vec<egui::Event>) -> Option<Pick> {
            self.now += ms / 1000.0; let pts = vec2(self.size[0] as f32, self.size[1] as f32) / self.ppp;
            let mut input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, pts)), time: Some(self.now), events, focused: true, ..Default::default() }; input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(self.ppp);
            let (t, mut pick) = (self.t, None); let Film { ctx, dock, column, at, asks, server, paint, .. } = self;
            let out = ctx.run(input, |ctx| {
                let area = ctx.available_rect(); pick = pick.or(dock.show(ctx, &t, View { area, column: *column, fade_to: column.min(pts.x) + 12.0, at: Some(*at), asks: *asks, server: *server, status: true, away: false, key: "Ctrl" }));
                egui::CentralPanel::default().frame(egui::Frame::none().fill(t.surface)).show(ctx, |ui| { let p = ui.painter();
                    if let Some((a, b)) = paint { let m = pts.y - EDGE - H / 2.0; p.rect_filled(Rect::from_min_max(pos2(0.0, 0.0), pos2(pts.x, m)), Rounding::ZERO, *a); p.rect_filled(Rect::from_min_max(pos2(0.0, m), pos2(pts.x, pts.y)), Rounding::ZERO, *b); return; }
                    for i in 0..((pts.y / 60.0) as usize + 1) { let y = pts.y - 24.0 - 60.0 * i as f32; let r = Rect::from_min_max(pos2(12.0, y - 26.0), pos2(12.0 + *column, y + 26.0));
                        if i == 1 { p.rect_filled(r, Rounding::same(18.0), t.secondary_container); } p.text(pos2(26.0, y - 9.0), Align2::LEFT_CENTER, ["Add a dark mode to the notes app", "Write tests for the note parser", "Why is the export so slow with a lot of notes", "Plan a weekend in Ghent"][i % 4], ui::medium(14.0), t.on_surface); p.text(pos2(26.0, y + 9.0), Align2::LEFT_CENTER, "notes-app · 12 min ago", egui::FontId::proportional(12.5), t.on_variant);
                        if i == 0 { p.circle_filled(pos2(*column - 20.0, y), 6.0, t.primary); } }
                    p.rect_filled(Rect::from_min_max(pos2(*column + 24.0, 12.0), pts.to_pos2() - vec2(12.0, 12.0)), Rounding::same(28.0), t.container);
                });
            });
            self.rest = out.viewport_output[&egui::ViewportId::ROOT].repaint_delay.as_secs_f64();
            if self.blind { for (id, d) in &out.textures_delta.set { self.painter.set_texture(*id, d); } return pick; }   // only the last one of a row is painted: software is slow
            let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point); self.painter.clear(self.size, t.surface.to_normalized_gamma_f32()); self.painter.paint_and_update_textures(self.size, out.pixels_per_point, &prims, &out.textures_delta);
            pick
        }
        fn settle(&mut self) { self.blind = true; for _ in 0..36 { self.frame(25.0, vec![]); } self.blind = false; self.frame(16.0, vec![]); }
        fn look(&self, x: f32, y: f32) -> [i32; 3] { let c = self.painter.read_screen_rgba(self.size)[((x * self.ppp) as usize, (y * self.ppp) as usize)]; [c.r() as i32, c.g() as i32, c.b() as i32] }
        fn keep(&self, name: &str) { let Some(d) = std::env::var_os("HEARTH_PICTURES") else { return }; let i = self.painter.read_screen_rgba(self.size); let px: Vec<u8> = i.pixels.iter().flat_map(|c| [c.r(), c.g(), c.b(), 255]).collect(); image::save_buffer(std::path::Path::new(&d).join(format!("{name}.png")), &px, self.size[0], self.size[1], image::ColorType::Rgba8).unwrap(); }
        fn clean(&self) { assert_eq!(unsafe { complaint(&self.gl) }, None); assert!(self.dock.glass.works()); }
        fn end(mut self) { self.dock.glass.free(&self.gl); self.painter.destroy(); assert_eq!(unsafe { complaint(&self.gl) }, None); }
    }
    fn mouse(x: f32, y: f32) -> egui::Event { egui::Event::PointerMoved(pos2(x, y)) }
    fn button(x: f32, y: f32, pressed: bool) -> egui::Event { egui::Event::PointerButton { pos: pos2(x, y), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() } }

    /// One test, one thread: a GL context belongs to the thread it was made on.
    #[test] fn on_a_real_gl() {
        let all = [("gl33", false, (3, 3), true, ShaderVersion::Gl140), ("gl21", false, (2, 1), false, ShaderVersion::Gl120), ("es3", true, (3, 0), false, ShaderVersion::Es300), ("es2", true, (2, 0), false, ShaderVersion::Es100)]; let mut done = 0;
        for (name, es, ver, core, v) in all { for (ppp, look) in if es == core || name == "gl33" { vec![(1.0f32, "dark"), (2.0, "light")] } else { vec![(1.5, "dark")] } {
            let size = [(760.0 * ppp) as u32, (420.0 * ppp) as u32]; let Some((egl, gl)) = (unsafe { Egl::open(es, ver, core, size[0] as i32, size[1] as i32) }) else { println!("no {name} here: skipped"); continue }; done += 1;
            let mut f = Film::new(gl, v, size, ppp, look); f.settle(); f.clean(); f.keep(&format!("{name}-{look}-rest")); assert!(f.rest > 1.0, "{name}: it keeps drawing at rest ({} s)", f.rest);
            // another place: the lens is lifted halfway, then lies still and nothing is drawn any more
            f.dock.frozen = Some((0, 2, 0.5)); f.at = 2; f.asks = 2; f.frame(16.0, vec![]); f.keep(&format!("{name}-{look}-half")); f.clean(); f.dock.frozen = None; f.settle(); f.keep(&format!("{name}-{look}-history")); assert!(f.rest > 1.0);
            // what is under the glass shows through it, the right way up: the top of the bar sees the top of the page
            let (a, b) = (Color32::from_rgb(200, 30, 30), Color32::from_rgb(30, 30, 200)); f.paint = Some((a, b)); f.at = 0; f.settle(); f.keep(&format!("{name}-{look}-flip"));
            let l = f.dock.over.unwrap(); let (up, down) = (f.look(l.left() + 110.0, l.top() + 7.0), f.look(l.left() + 110.0, l.bottom() - 7.0)); assert!(up[0] - up[2] > 15 && down[2] - down[0] > 15, "{name}: {up:?} {down:?}");
            // solid: nothing of the page
            f.dock.forced = Some(Force::Solid); f.settle(); f.keep(&format!("{name}-{look}-solid")); let c = f.look(l.left() + 110.0, l.top() + 7.0); let s = Look::solid(&f.t); assert_eq!(c, [s.r() as i32, s.g() as i32, s.b() as i32]); f.clean(); f.end(); drop(egl);
        } }
        // every width and zoom, and what the mouse and the keys do
        if let Some((egl, gl)) = unsafe { Egl::open(false, (3, 3), true, 900, 600) } { done += 1;
            let mut f = Film::new(gl, ShaderVersion::Gl140, [900, 600], 1.0, "dark"); f.settle();
            for (c, ppp) in [(208.0f32, 1.0f32), (254.0, 1.0), (292.0, 1.25), (328.0, 1.5), (420.0, 1.75), (208.0, 0.8)] { f.column = c; f.ppp = ppp; f.settle(); f.clean(); f.keep(&format!("width-{c}-{ppp}")); assert!(f.rest > 1.0); }
            f.column = 328.0; f.ppp = 1.0; f.server = 2; f.settle(); f.keep("server-gone"); f.server = 1; f.settle(); f.keep("server-back"); f.server = 0; f.settle();
            let l = layout(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 600.0)), 328.0, 42.0); let y = l.bar.center().y; let x = |i: usize| l.bar.left() + l.middle(i);
            f.frame(16.0, vec![mouse(x(1), y)]); f.settle(); f.keep("hover"); assert!(f.rest > 1.0, "{}", f.rest);
            f.frame(16.0, vec![button(x(1), y, true)]); f.frame(16.0, vec![]); f.keep("pressed"); assert_eq!(f.frame(16.0, vec![button(x(1), y, false)]), Some(Pick::Place(1))); f.at = 1; f.settle();
            // drag from Home to Settings: while it moves nothing is chosen, letting go chooses
            f.frame(16.0, vec![button(x(1), y, true)]); for k in 1..=10 { assert_eq!(f.frame(16.0, vec![mouse(x(1) + (x(3) - x(1)) * k as f32 / 10.0, y)]), None); if k == 6 { f.keep("drag"); } } assert_eq!(f.frame(16.0, vec![button(x(3) + 4.0, y, false)]), Some(Pick::Place(3))); f.at = 3; f.settle(); assert!(f.rest > 1.0);
            // let go far away: nothing
            f.frame(16.0, vec![button(x(3), y, true)]); f.frame(16.0, vec![mouse(x(0), y - 300.0)]); f.frame(16.0, vec![mouse(x(0), y - 310.0)]); assert_eq!(f.frame(16.0, vec![button(x(0), y - 310.0, false)]), None); f.settle();
            f.frame(16.0, vec![mouse(l.add.center().x, y)]); f.settle(); f.keep("hover-new"); f.frame(16.0, vec![button(l.add.center().x, y, true)]); assert_eq!(f.frame(16.0, vec![button(l.add.center().x, y, false)]), Some(Pick::New)); f.frame(16.0, vec![mouse(800.0, 100.0)]); f.settle();
            // Tab goes along all five, Enter and Space choose
            let key = |k: egui::Key| vec![egui::Event::Key { key: k, physical_key: None, pressed: true, repeat: false, modifiers: Default::default() }, egui::Event::Key { key: k, physical_key: None, pressed: false, repeat: false, modifiers: Default::default() }];
            for (i, want) in [Pick::Place(0), Pick::Place(1), Pick::Place(2), Pick::Place(3), Pick::New].into_iter().enumerate() { f.frame(16.0, key(egui::Key::Tab)); f.frame(16.0, vec![]); if i == 1 { f.settle(); f.keep("focus"); } if i == 4 { f.settle(); f.keep("focus-new"); } assert_eq!(f.frame(16.0, key(if i % 2 == 0 { egui::Key::Enter } else { egui::Key::Space })), Some(want)); }
            f.clean();
            // the card fails while it runs: no hole in that very picture, and a solid dock from then on
            let p = f.dock.glass.lock().as_mut().and_then(|g| g.glass.take()).unwrap(); unsafe { f.gl.delete_program(p.id); } let s = Look::solid(&f.t); let s = [s.r() as i32, s.g() as i32, s.b() as i32]; let at = (l.bar.left() + l.middle(1) - 20.0, l.bar.bottom() - 6.0);
            f.frame(16.0, vec![]); assert!(!f.dock.glass.works()); assert_eq!(f.look(at.0, at.1), s); f.frame(16.0, vec![]); assert_eq!(f.look(at.0, at.1), s); f.keep("broken"); f.end(); drop(egl); }
        println!("{done} GL contexts tried");
    }
}
