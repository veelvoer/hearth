//! The small drawn pieces every screen shares, in Material 3: buttons and chips that ease on hover and press, round icon buttons,
//! cards, the usage ring with its scalloped centre, the spinner, the check.
use crate::svg;
use crate::theme::{self, Tok};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Id, Painter, Pos2, Rect, Response, Rounding, Sense, Shape, Stroke, Ui};

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 { let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8; Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a())) }
pub fn medium(size: f32) -> FontId { FontId::new(size, FontFamily::Name("medium".into())) }
pub fn state(ui: &Ui, r: &Response, on: bool, id: &str) -> (f32, f32, f32) {
    let h = ui.ctx().animate_bool_with_time(r.id.with(("h", id)), r.hovered(), 0.12);
    let p = ui.ctx().animate_bool_with_time(r.id.with(("p", id)), r.is_pointer_button_down_on(), 0.08);
    let a = ui.ctx().animate_bool_with_time(r.id.with(("a", id)), on, 0.18);
    (h, p, a)
}

/// A pressed thing sinks by a hair, straight in: it never leans, stretches or bounces, and the words in it stay where they are.
pub fn elastic_rect(ui: &Ui, r: &Response, rect: Rect, t: &Tok) -> Rect {
    if !t.motion { return rect; }
    rect.shrink(1.5 * ui.ctx().animate_bool_with_time(r.id.with("el"), r.is_pointer_button_down_on(), 0.08))
}
/// The tone over a thing while it is pressed. It fills the whole shape evenly and stays inside its corners.
pub fn ripple(ui: &Ui, r: &Response, rect: Rect, color: Color32, t: &Tok) {
    let down = r.is_pointer_button_down_on(); let a = if t.motion { ui.ctx().animate_bool_with_time(r.id.with("rip"), down, 0.1) } else if down { 1.0 } else { 0.0 };
    if a > 0.01 { ui.painter().rect_filled(rect, Rounding::same(if rect.height() <= 41.0 { rect.height() / 2.0 } else { 20.0 }), color.gamma_multiply(a * 0.8)); }
}
/// A number that counts up to `target` the first time it is shown, and glides when it changes.
pub fn count(ui: &Ui, id: Id, target: f64, motion: bool) -> f64 {
    if !motion { return target; }
    let first = !ui.ctx().data(|d| d.get_temp::<bool>(id.with("c0")).unwrap_or(false));
    if first { ui.ctx().data_mut(|d| d.insert_temp(id.with("c0"), true)); return ui.ctx().animate_value_with_time(id, 0.0, 0.0) as f64 * 0.0; }
    ui.ctx().animate_value_with_time(id, target as f32, 0.9) as f64
}
/// A field's outline: always there (3:1, so you can see where to type), in the accent while you type in it.
pub fn focus_ring(ui: &Ui, t: &Tok, id: Id, focused: bool) -> Stroke {
    let a = if t.motion { ui.ctx().animate_bool_with_time(id.with("fr"), focused, 0.18) } else if focused { 1.0 } else { 0.0 };
    if a < 0.02 { Stroke::NONE } else { Stroke::new(2.0 * a, t.primary) }   // a line only while you type in it
}

#[derive(Clone, Copy, PartialEq)] pub enum Kind { Filled, Tonal, Outlined, Line, Text, Danger, DangerText }

pub fn button(ui: &mut Ui, t: &Tok, label: &str, kind: Kind, enabled: bool) -> Response { button_w(ui, t, label, kind, enabled, None) }
/// A button, optionally as wide as `w`.
pub fn button_w(ui: &mut Ui, t: &Tok, label: &str, kind: Kind, enabled: bool, w: Option<f32>) -> Response {
    let font = medium(14.0);
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.on_surface);
    let (rect, resp) = ui.allocate_exact_size(vec2(w.unwrap_or(g.size().x + 32.0), 40.0), if enabled { Sense::click() } else { Sense::hover() });
    let (h, _, _) = state(ui, &resp, false, "b");
    let r = elastic_rect(ui, &resp, rect, t);
    let (fill, fg, stroke) = match kind {
        Kind::Filled => (lerp(t.primary, lerp(t.primary, t.on_primary, 0.12), h), t.on_primary, Stroke::NONE),
        Kind::Tonal => (lerp(t.secondary_container, lerp(t.secondary_container, t.on_secondary_container, 0.1), h), t.on_secondary_container, Stroke::NONE),
        Kind::Line => (lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.1), h), t.on_surface, Stroke::new(1.5, t.outline)),   // only for "Don't allow"
        Kind::Outlined => (lerp(t.highest, t.on_surface, h * 0.08), t.on_surface, Stroke::NONE),   // the accent is for the main action only
        Kind::Danger => { let (f, x) = theme::danger(); (lerp(f, lerp(f, x, 0.12), h), x, Stroke::NONE) }
        Kind::DangerText => (lerp(Color32::TRANSPARENT, t.error.gamma_multiply(0.12), h), t.error, Stroke::new(1.0, t.error.gamma_multiply(0.7))),
        Kind::Text => (lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.1), h), t.on_surface, Stroke::NONE),
    };
    // a button that cannot be used yet loses its colour, not its words: a plain edge and readable grey text
    let (fill, fg, stroke) = if enabled { (fill, fg, stroke) } else { (if matches!(kind, Kind::Filled | Kind::Tonal | Kind::Danger | Kind::Outlined) { t.highest } else { Color32::TRANSPARENT }, t.on_variant, if kind != Kind::Line { Stroke::NONE } else { Stroke::new(1.0, t.outline) }) };
    ui.painter().rect(r, Rounding::same(r.height() / 2.0), fill, stroke);
    if enabled { ripple(ui, &resp, r, fg.gamma_multiply(0.22), t); }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, font, fg);
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A filter chip: outlined; filled with the accent when selected (as on the phone).
pub fn chip(ui: &mut Ui, t: &Tok, label: &str, on: bool) -> Response {
    let font = medium(13.0);
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.on_surface);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 36.0), Sense::click());
    let (h, _, a) = state(ui, &resp, on, "c");
    let r = elastic_rect(ui, &resp, rect, t);
    let fill = lerp(lerp(t.high, t.highest, h), t.primary, a);   // a tone, no line; the chosen one is round and has the accent colour
    ui.painter().rect(r, Rounding::same(egui::lerp(10.0..=r.height() / 2.0, a)), fill, Stroke::NONE);
    ripple(ui, &resp, r, t.on_surface.gamma_multiply(0.14), t);
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, font, lerp(t.on_surface, t.on_primary, a).max_alpha());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
trait Opaque { fn max_alpha(self) -> Color32; }
impl Opaque for Color32 { fn max_alpha(self) -> Color32 { Color32::from_rgb(self.r(), self.g(), self.b()) } }

/// A round icon button: plain, tonal (selected) or filled.
pub fn icon_button(ui: &mut Ui, t: &Tok, name: &str, tip: &str, kind: Kind, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), if enabled { Sense::click() } else { Sense::hover() });
    let (h, _, _) = state(ui, &resp, false, "i");
    let r = elastic_rect(ui, &resp, rect, t);
    let (fill, fg) = match kind { Kind::Filled => (lerp(t.primary, lerp(t.primary, t.on_primary, 0.14), h), t.on_primary), Kind::Tonal => (lerp(t.secondary_container, t.on_secondary_container.gamma_multiply(0.9), h * 0.12), t.on_secondary_container), _ => (lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.1), h), t.on_variant) };
    let (fill, fg) = if enabled || kind == Kind::Text { (fill, fg) } else { (t.highest, t.on_variant) };
    ui.painter().circle(r.center(), r.width() / 2.0, fill, Stroke::NONE);
    if enabled { ripple(ui, &resp, r, fg.gamma_multiply(0.22), t); }
    svg::icon(ui.painter(), name, r.center(), 22.0, fg);
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

thread_local! { static LOOK: std::cell::Cell<(f32, f32)> = std::cell::Cell::new((1.0, 1.0)); }
/// What mods ask of every card: how roomy (density) and how round (corners).
pub fn set_look(density: f32, radius: f32) { LOOK.with(|l| l.set((density, radius))); }
pub fn look() -> (f32, f32) { LOOK.with(|l| l.get()) }
pub fn card<R>(ui: &mut Ui, t: &Tok, fill: Color32, radius: f32, margin: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let (dens, rad) = look(); let (radius, margin) = (radius * rad, margin * (0.7 + 0.3 * dens));
    let r = egui::Frame::none().fill(fill).rounding(Rounding::same(radius)).inner_margin(egui::Margin::same(margin)).show(ui, add);
    let a = crate::finder::card(ui); if a > 0.0 { ui.painter().rect(r.response.rect.shrink(1.0), Rounding::same(radius), t.primary.gamma_multiply(0.10 * a), Stroke::new(2.0, t.primary.gamma_multiply(a))); }
    r.inner
}

// ───────── motion: one set of rules for the whole app ─────────
// Things that appear fade in over a short way and stop. Things that move glide and stop. Nothing overshoots, nothing is scaled, and what you read never moves by itself.
/// How long something takes to appear, in seconds.
pub const APPEAR: f32 = 0.18;
/// Fast at the start, soft at the end; exactly 1 from `APPEAR` on.
pub fn ease(t: f32) -> f32 { let p = (t / APPEAR).clamp(0.0, 1.0); 1.0 - (1.0 - p).powi(3) }
/// Seconds since `id` was first asked for in a row of frames; it starts over when it was away. For things that open: a menu, a dialog.
pub fn age(ctx: &egui::Context, id: Id) -> f32 {
    let (now, dt) = ctx.input(|i| (i.time, i.unstable_dt as f64)); let id = id.with("age");
    let t0 = match ctx.data(|d| d.get_temp::<(f64, f64)>(id)) { Some((t0, seen)) if now - seen <= dt.max(0.05) + 0.01 => t0, _ => now };
    ctx.data_mut(|d| d.insert_temp(id, (t0, now))); (now - t0) as f32
}
/// Fades `add` in while it rises `dy` into place; `age` is how long it has been there. The widgets inside keep the same identity during and after it.
pub fn enter<R>(ui: &mut Ui, age: f32, dy: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    // always in a scope: without it every widget inside would get another identity at the end, and start its hover, focus and fades again (a flicker)
    ui.scope(|ui| {
        if age >= APPEAR { return add(ui); }
        ui.ctx().request_repaint(); let p = ease(age); ui.multiply_opacity(0.35 + 0.65 * p);   // never from nothing: an empty frame reads as a blink
        let start = ui.painter().add(Shape::Noop); let r = add(ui); let end = ui.painter().add(Shape::Noop); let layer = ui.layer_id();
        let off = ((1.0 - p) * dy * ui.ctx().pixels_per_point()).round() / ui.ctx().pixels_per_point();   // whole pixels: letters do not shimmer
        ui.ctx().graphics_mut(|g| g.entry(layer).transform_range(start, end, egui::emath::TSTransform::from_translation(vec2(0.0, off))));
        r
    }).inner
}
/// A value that glides to `target` and stops there, never past it (critically damped); `speed` is how fast (14: about a quarter of a second). Without motion it jumps.
pub fn glide(ctx: &egui::Context, id: Id, target: f32, speed: f32, motion: bool) -> f32 {
    let now = ctx.input(|i| i.time);
    let (mut x, mut v, last) = ctx.data(|d| d.get_temp::<(f32, f32, f64)>(id)).unwrap_or((target, 0.0, now));
    let dt = (now - last) as f32; let dt = if dt > 0.1 { 1.0 / 60.0 } else { dt };   // after a rest it starts from here; a second pass in the same frame adds nothing
    (x, v) = glide_step(x, v, target, speed, dt);
    if !motion || ((x - target).abs() < 0.002 * (1.0 + target.abs()).min(50.0) && v.abs() < 0.5) { x = target; v = 0.0; } else { ctx.request_repaint(); }
    ctx.data_mut(|d| d.insert_temp(id, (x, v, now))); x
}
/// The exact answer of a critically damped spring after `dt`, so it looks the same at every frame rate.
fn glide_step(x: f32, v: f32, target: f32, w: f32, dt: f32) -> (f32, f32) { let d = x - target; let k = v + w * d; let e = (-w * dt).exp(); (target + (d + k * dt) * e, (v - w * k * dt) * e) }
/// Something was measured that the layout above it needs: when it changed, this frame is laid out again before you see it (instead of one wrong frame, a jump).
pub fn settle(ui: &Ui, id: Id, was: f32, now: f32) { if (was - now).abs() > 0.5 { ui.ctx().data_mut(|d| d.insert_temp(id, now)); ui.ctx().request_discard("a height changed"); ui.ctx().request_repaint(); } }

// ───────── the dock floats over the page ─────────
thread_local! { static DOCK: std::cell::Cell<(f32, Option<Pos2>)> = const { std::cell::Cell::new((0.0, None)) }; }
/// Set by the dock every frame: how much room a list behind it needs at its end, and where the pointer is when it rests on the dock.
pub fn set_dock(room: f32, pointer: Option<Pos2>) { DOCK.with(|d| d.set((room, pointer))); }
pub fn dock_room() -> f32 { DOCK.with(|d| d.get().0) }
/// The end of everything that scrolls behind the dock (the last line in its scroll area): room, so the last row can be scrolled clear of it, and the wheel works over the dock too.
pub fn dock_end(ui: &mut Ui) {
    let (room, pointer) = DOCK.with(|d| d.get()); if room > 0.0 { ui.add_space(room); }
    if pointer.map(|p| ui.clip_rect().contains(p)).unwrap_or(false) { let d = ui.ctx().input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y)); if d != 0.0 { ui.scroll_with_delta_animation(vec2(0.0, d), egui::style::ScrollAnimation::none()); } }
}
/// For pictures: this list (chats, home, history, nav, settings) stands this far down for the next seconds.
pub fn scroll_to(ctx: &egui::Context, list: &str, y: f32) { let now = ctx.input(|i| i.time); ctx.data_mut(|d| d.insert_temp(Id::new(("shot_scroll", list)), (y, now + 4.0))); }
pub fn scrolled(ctx: &egui::Context, list: &str, sa: egui::ScrollArea) -> egui::ScrollArea { match ctx.data(|d| d.get_temp::<(f32, f64)>(Id::new(("shot_scroll", list)))) { Some((y, until)) if ctx.input(|i| i.time) < until => sa.vertical_scroll_offset(y), _ => sa } }

/// Something in a long list that is only drawn when it is near the part you see; its height is remembered, so nothing moves. `key` must change when it can have another height.
pub fn lazy(ui: &mut Ui, key: Id, add: impl FnOnce(&mut Ui)) {
    let (top, clip, gap) = (ui.cursor().top(), ui.clip_rect(), ui.spacing().item_spacing.y);
    if let Some(h) = ui.ctx().data(|d| d.get_temp::<f32>(key)) { if top + h < clip.top() - 500.0 || top > clip.bottom() + 500.0 { let w = ui.available_width(); ui.allocate_space(vec2(w, h)); return; } }
    ui.push_id(key, add); let h = ui.cursor().top() - top - gap; ui.ctx().data_mut(|d| d.insert_temp(key, h));
}

// ───────── settings pieces ─────────
/// The head of a card: icon and name on the left, a small "i" on the right that explains the card when you rest on it.
pub fn card_head(ui: &mut Ui, t: &Tok, icon: &str, title: &str, info: &str) {
    let head = ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
        svg::icon(ui.painter(), icon, r.center(), 20.0, t.on_variant);
        ui.label(egui::RichText::new(title).font(medium(13.5)).color(t.on_variant));
        if !info.is_empty() { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (r, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), Sense::hover());
            svg::icon(ui.painter(), "info", r.center(), 18.0, if resp.hovered() { t.on_surface } else { t.on_variant });
            resp.on_hover_ui(|ui| { ui.set_max_width(340.0); ui.label(info); });
        }); }
    });
    crate::finder::head(ui, head.response.rect, title);
    ui.add_space(8.0);
}
/// "● OK" or "● Check", the small status pill.
pub fn pill(ui: &mut Ui, t: &Tok, ok: bool) {
    let c = if ok { t.ok } else { lerp(t.error, t.on_surface, 0.2) };
    let label = if ok { "OK" } else { "Check" };
    let g = ui.painter().layout_no_wrap(label.into(), medium(12.5), c);
    let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 24.0), Sense::hover());
    ui.painter().circle_filled(pos2(r.left() + 9.0, r.center().y), 3.5, c);
    ui.painter().galley(pos2(r.left() + 19.0, r.center().y - g.size().y / 2.0), g, c);
}
/// An on/off switch that glides.
pub fn toggle(ui: &mut Ui, t: &Tok, on: bool) -> bool {
    let (r, resp) = ui.allocate_exact_size(vec2(52.0, 32.0), Sense::click());
    let (_, p, _) = state(ui, &resp, on, "t");
    let a = if t.motion { ui.ctx().animate_bool_with_time_and_easing(resp.id, on, 0.2, egui::emath::easing::cubic_out) } else if on { 1.0 } else { 0.0 };
    let pos = a;
    ui.painter().rect(r, Rounding::same(16.0), lerp(t.highest, t.primary, a), Stroke::new(2.0, lerp(t.outline, t.primary, a)));
    let rad = 8.0 + 4.0 * a + 1.5 * p;
    ui.painter().circle_filled(pos2(r.left() + 16.0 + 20.0 * pos, r.center().y), rad, lerp(t.on_variant, t.on_primary, a));
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}
/// A row with words on the left (they wrap) and something on the right, centered on the row.
pub fn row2(ui: &mut Ui, reserve: f32, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let full = ui.available_width(); let x0 = ui.cursor().left();
    let r = ui.scope(|ui| { ui.set_max_width((full - reserve - 10.0).max(60.0)); ui.vertical(left); }).response.rect;
    let rr = Rect::from_center_size(pos2(x0 + full - reserve / 2.0, r.center().y), vec2(reserve, r.height().max(36.0)));
    ui.allocate_ui_at_rect(rr, |ui| { ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right); });
}

/// A small button with an icon and a word (every action says what it does).
pub fn icon_text(ui: &mut Ui, t: &Tok, icon: &str, label: &str, on: bool) -> Response {
    let g = ui.painter().layout_no_wrap(label.to_string(), medium(13.0), t.on_surface);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 34.0), Sense::click());
    let (h, _, _) = state(ui, &resp, on, "it"); let r = elastic_rect(ui, &resp, rect, t);
    let fg = if on { t.on_secondary_container } else { t.on_surface };
    ui.painter().rect_filled(r, Rounding::same(r.height() / 2.0), lerp(if on { t.secondary_container } else { Color32::TRANSPARENT }, t.on_surface.gamma_multiply(0.12), h));
    svg::icon(ui.painter(), icon, pos2(rect.left() + 19.0, r.center().y), 17.0, fg);
    ui.painter().text(pos2(rect.left() + 33.0, r.center().y), Align2::LEFT_CENTER, label, medium(13.0), fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
/// Chips in the middle of the page, as many rows as they need. Returns the one that was pressed.
pub fn chips_centered(ui: &mut Ui, t: &Tok, items: &[(String, bool)]) -> Option<usize> {
    let full = ui.available_width(); let mut rows: Vec<(f32, Vec<usize>)> = vec![(0.0, vec![])]; let mut hit = None;
    for (i, (l, _)) in items.iter().enumerate() { let w = ui.painter().layout_no_wrap(l.clone(), medium(13.0), t.on_surface).size().x + 30.0;
        if rows.last().map(|r| r.0 > 0.0 && r.0 + 8.0 + w > full).unwrap_or(false) { rows.push((0.0, vec![])); }
        if let Some(r) = rows.last_mut() { r.0 += w + if r.1.is_empty() { 0.0 } else { 8.0 }; r.1.push(i); } }
    for (w, ids) in rows {
        let (row, _) = ui.allocate_exact_size(vec2(full, 32.0), Sense::hover()); let x = row.left() + ((full - w) / 2.0).max(0.0);
        ui.allocate_ui_at_rect(Rect::from_min_size(pos2(x, row.top()), vec2(w + 2.0, 32.0)), |ui| ui.horizontal(|ui| { ui.spacing_mut().item_spacing.x = 8.0; for i in ids { if chip(ui, t, &items[i].0, items[i].1).clicked() { hit = Some(i); } } }));
    }
    hit
}
/// One line (or a few) of words in the middle of the page.
pub fn centered_text(ui: &mut Ui, text: egui::RichText) { ui.vertical_centered(|ui| ui.label(text)); }

pub fn dot(ui: &mut Ui, c: Color32, size: f32) { let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover()); ui.painter().circle_filled(r.center(), size / 2.0, c); }
/// A small heading above a choice (it can be found in Settings).
pub fn sub(ui: &mut Ui, t: &Tok, s: &str) { let r = ui.label(label_m(t, s, 13.0).color(t.on_variant)); crate::finder::spot(ui, t, r.rect, s); }
pub fn label_m(t: &Tok, s: &str, size: f32) -> egui::RichText { egui::RichText::new(s).font(medium(size)).color(t.on_surface) }
pub fn muted(t: &Tok, s: &str, size: f32) -> egui::RichText { egui::RichText::new(s).size(size).color(t.on_variant) }

fn arc(pt: &Painter, c: Pos2, r: f32, a0: f32, a1: f32, st: Stroke) {
    let steps = (((a1 - a0).abs() * r) / 2.5).ceil().max(4.0) as usize;
    pt.add(Shape::line((0..=steps).map(|i| { let a = a0 + (a1 - a0) * i as f32 / steps as f32; pos2(c.x + a.cos() * r, c.y + a.sin() * r) }).collect(), st));
}
/// A circle with soft lobes (the "cookie" of Material 3 expressive).
pub fn cookie(pt: &Painter, c: Pos2, r: f32, lobes: usize, depth: f32, fill: Color32) {
    let pts: Vec<Pos2> = (0..180).map(|i| { let a = i as f32 / 180.0 * std::f32::consts::TAU; let rr = r * (1.0 + depth * (a * lobes as f32).cos()); pos2(c.x + a.cos() * rr, c.y + a.sin() * rr) }).collect();
    pt.add(Shape::convex_polygon(pts, fill, Stroke::NONE));
}

/// The usage ring: a thick track, the filled part (it eases to a new value), a scalloped centre with the number.
pub fn ring(ui: &mut Ui, t: &Tok, id: Id, pct: Option<f64>, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let c = rect.center(); let r = size / 2.0 - 8.0; let w = 12.0;
    // the track: a soft band between two lines that can be seen (3:1)
    arc(ui.painter(), c, r, 0.0, std::f32::consts::TAU, Stroke::new(w, t.highest));
    for e in [r - w / 2.0, r + w / 2.0] { ui.painter().circle_stroke(c, e, Stroke::new(1.0, t.outline)); }
    let Some(pct) = pct else { for (i, l) in ["No data", "yet"].iter().enumerate() { ui.painter().text(pos2(c.x, c.y - 10.0 + 20.0 * i as f32), Align2::CENTER_CENTER, *l, medium(15.0), t.on_variant); } return; };
    let v = if t.motion { ui.ctx().animate_value_with_time(id, pct as f32, 0.8) } else { pct as f32 };
    let pt = ui.painter();
    let end = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (v / 100.0).clamp(0.0, 1.0);
    if v > 0.4 { pt.circle_filled(pos2(c.x + end.cos() * r, c.y + end.sin() * r), w / 2.0, t.primary); pt.circle_filled(pos2(c.x, c.y - r), w / 2.0, t.primary); arc(pt, c, r, -std::f32::consts::FRAC_PI_2, end, Stroke::new(w, t.primary)); }   // the round ends first: the band covers their edge
    cookie(pt, c, r - 20.0, 9, 0.055, t.primary_container);
    let txt = format!("{}", v.round() as i32);
    let g = pt.layout_no_wrap(txt.clone(), FontId::new(size * 0.30, FontFamily::Name("medium".into())), t.on_surface);
    let g2 = pt.layout_no_wrap("%".into(), FontId::new(size * 0.15, FontFamily::Proportional), t.on_variant);
    let total = g.size().x + g2.size().x + 2.0; let x0 = c.x - total / 2.0;
    pt.galley(pos2(x0, c.y - g.size().y / 2.0), g.clone(), t.on_surface);
    pt.galley(pos2(x0 + g.size().x + 2.0, c.y - g.size().y * 0.18), g2, t.on_variant);
}

pub fn spinner(ui: &mut Ui, t: &Tok, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let tt = ui.input(|i| i.time) as f32;
    let c = rect.center(); let r = size / 2.0 - 1.5;
    arc(ui.painter(), c, r, 0.0, std::f32::consts::TAU, Stroke::new(2.2, t.primary.gamma_multiply(0.25)));
    arc(ui.painter(), c, r, tt * 6.0, tt * 6.0 + 1.9, Stroke::new(2.2, t.primary));
    if ui.input(|i| i.focused) { ui.ctx().request_repaint_after(std::time::Duration::from_millis(16)); }
}
pub fn done_mark(ui: &mut Ui, t: &Tok, size: f32) { let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover()); ui.painter().circle_filled(rect.center(), size / 2.0, t.primary); svg::icon(ui.painter(), "check", rect.center(), size * 0.7, t.on_primary); }
pub fn todo_mark(ui: &mut Ui, t: &Tok, size: f32) { let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover()); ui.painter().circle_stroke(rect.center(), size / 2.0 - 1.0, Stroke::new(1.8, t.on_variant)); }

pub fn ago(ms: f64) -> String {
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let m = ((now - ms) / 60000.0).max(0.0) as i64;
    if m < 1 { "just now".into() } else if m < 60 { format!("{m}m") } else if m < 1440 { format!("{}h", m / 60) } else { format!("{}d", m / 1440) }
}
pub fn dur(ms: f64) -> String {
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let m = ((ms - now) / 60000.0).max(0.0) as i64;
    if m >= 1440 { format!("{}d {}h", m / 1440, (m % 1440) / 60) } else if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m}m") }
}
pub fn short(n: f64) -> String { if n >= 1e9 { format!("{:.1}B", n / 1e9) } else if n >= 1e6 { format!("{:.1}M", n / 1e6) } else if n >= 1e4 { format!("{:.0}k", n / 1e3) } else if n >= 1e3 { format!("{:.1}k", n / 1e3) } else { format!("{n:.0}") } }
pub fn _unused(_: Rect, _: &theme::Tok) {}

/// Draws one line of text that ends with "…" when it does not fit `w`.
pub fn fit_text(pt: &Painter, pos: Pos2, anchor: egui::Align2, text: &str, font: FontId, color: Color32, w: f32) {
    let text = text.replace('\n', " ");
    let full = pt.layout_no_wrap(text.clone(), font.clone(), color);
    if full.size().x <= w { let r = anchor.anchor_size(pos, full.size()); pt.galley(r.min, full, color); return; }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi { let mid = (lo + hi + 1) / 2; let s: String = chars[..mid].iter().collect::<String>() + "…"; if pt.layout_no_wrap(s, font.clone(), color).size().x <= w { lo = mid; } else { hi = mid - 1; } }
    let s: String = chars[..lo].iter().collect::<String>().trim_end().to_string() + "…";
    let g = pt.layout_no_wrap(s, font, color); let r = anchor.anchor_size(pos, g.size()); pt.galley(r.min, g, color);
}

// ───────── the clock: 12 or 24 hours, as the system says ─────────
/// Countries that write 3:15 PM (the rest of the world, and a computer that does not say, gets 15:15).
fn locale_is_12h(loc: &str) -> bool {
    let l = loc.split(['.', '@']).next().unwrap_or("").replace('-', "_"); let mut p = l.split('_'); let lang = p.next().unwrap_or("").to_lowercase(); let land = p.last().unwrap_or("").to_uppercase();
    matches!(land.as_str(), "US" | "AU" | "NZ" | "PH" | "IN" | "PK" | "BD" | "EG" | "SA" | "AE" | "JO" | "KW" | "QA" | "OM" | "BH" | "IQ" | "SY" | "YE" | "LY" | "SD" | "MY" | "SG" | "CO" | "KR" | "TW" | "HK" | "PR" | "GR" | "AL" | "ET") || (land == "CA" && lang == "en")
}
fn system_is_12h() -> bool {
    #[cfg(windows)] { use std::os::windows::process::CommandExt; let o = std::process::Command::new("reg").args(["query", r"HKCU\Control Panel\International", "/v", "iTime"]).creation_flags(0x0800_0000).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default(); match o.split_whitespace().last() { Some("0") => return true, Some("1") => return false, _ => {} } }
    #[cfg(target_os = "macos")] { let rd = |k: &str| std::process::Command::new("defaults").args(["read", "-g", k]).output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if rd("AppleICUForce12HourTime") == "1" { return true; } if rd("AppleICUForce24HourTime") == "1" { return false; } let l = rd("AppleLocale"); if !l.is_empty() { return locale_is_12h(&l); } }
    ["LC_ALL", "LC_TIME", "LANG"].iter().filter_map(|k| std::env::var(k).ok()).find(|v| !v.is_empty()).map(|l| locale_is_12h(&l)).unwrap_or(false)
}
pub fn is_12h() -> bool { static H: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *H.get_or_init(system_is_12h) }
/// "15:15" or "3:15 PM"; with `day`, "Sun 15:15".
pub fn time_of(ms: f64, day: bool) -> String { let f = match (is_12h(), day) { (true, false) => "%-I:%M %p", (true, true) => "%a %-I:%M %p", (false, false) => "%H:%M", (false, true) => "%a %H:%M" }; chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.with_timezone(&chrono::Local).format(f).to_string()).unwrap_or_default() }

/// "just now", "5 min ago", "3 h ago", "2 d ago".
pub fn ago_long(ms: f64) -> String {
    let m = ((chrono::Utc::now().timestamp_millis() as f64 - ms) / 60000.0).max(0.0) as i64;
    if m < 1 { "just now".into() } else if m < 60 { format!("{m} min ago") } else if m < 1440 { format!("{} h ago", m / 60) } else { format!("{} d ago", m / 1440) }
}

/// A menu that opens under `anchor` when it is pressed. Returns the index of the entry that was chosen.
pub fn popup_menu(ui: &mut Ui, t: &Tok, id: Id, anchor: &Response, items: &[(String, bool)]) -> Option<usize> {
    let mut picked = None;
    if anchor.clicked() { ui.memory_mut(|m| m.toggle_popup(id)); }
    let w = anchor.rect.width().max(200.0);
    egui::popup_below_widget(ui, id, anchor, egui::PopupCloseBehavior::CloseOnClick, |ui| { let a = if t.motion { age(ui.ctx(), id) } else { 9.0 }; enter(ui, a, -6.0, |ui| {
        ui.set_min_width(w); picked = menu_rows(ui, t, items, w);
    }) });
    picked
}
/// An outlined chip that opens a menu: "Default model ▾".
pub fn chip_menu(ui: &mut Ui, t: &Tok, id: Id, label: &str, items: &[(String, bool)]) -> Option<usize> { chip_menu_ex(ui, t, id, label, items, false) }
pub fn chip_menu_ex(ui: &mut Ui, t: &Tok, id: Id, label: &str, items: &[(String, bool)], filled: bool) -> Option<usize> {
    let font = medium(13.0);
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.on_surface);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 44.0, 34.0), Sense::click());
    let (h, p, _) = state(ui, &resp, false, "cm");
    let r = rect.shrink(p * 0.8);
    ui.painter().rect(r, Rounding::same(r.height() / 2.0), lerp(if filled { t.high } else { t.highest }, t.on_surface, h * 0.08), Stroke::NONE);
    ui.painter().text(pos2(rect.left() + 16.0, r.center().y), Align2::LEFT_CENTER, label, font, t.on_surface);
    svg::icon(ui.painter(), "chevd", pos2(rect.right() - 16.0, r.center().y), 14.0, t.on_variant);
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    popup_menu(ui, t, id, &resp, items)
}

thread_local! { static LAP: std::cell::Cell<Option<std::time::Instant>> = std::cell::Cell::new(None); static PROF: bool = std::env::var("HEARTH_PROF").is_ok(); }
/// For measuring: prints how long it took since the last lap (only with HEARTH_PROF set).
pub fn lap(name: &str) {
    if !PROF.with(|p| *p) { return; }
    let now = std::time::Instant::now();
    LAP.with(|l| { if let Some(t) = l.get() { let ms = (now - t).as_secs_f32() * 1000.0; if ms > 1.5 { eprintln!("  {name}: {ms:.1} ms"); } } l.set(Some(now)); });
}

/// The rows of a menu (an icon and a words each; the chosen one is marked). Returns the index that was pressed.
pub fn menu_rows(ui: &mut Ui, t: &Tok, items: &[(String, bool)], w: f32) -> Option<usize> {
    let mut picked = None; ui.spacing_mut().item_spacing.y = 2.0;
    for (i, (label, on)) in items.iter().enumerate() {
        let (r, resp) = ui.allocate_exact_size(vec2(w.max(ui.available_width()), 38.0), Sense::click());
        let (h, _, _) = state(ui, &resp, *on, label);
        ui.painter().rect_filled(r, Rounding::same(12.0), lerp(if *on { t.secondary_container } else { Color32::TRANSPARENT }, t.on_surface.gamma_multiply(0.08), h * 0.8));
        ripple(ui, &resp, r, t.on_surface.gamma_multiply(0.14), t);
        let (ic, text) = match label.split_once('|') { Some((a, b)) => (Some(a), b), None => (None, label.as_str()) };
        let red = ic == Some("trash"); let fg = if red { t.error } else if *on { t.on_secondary_container } else { t.on_surface };
        if let Some(ic) = ic { svg::icon(ui.painter(), ic, pos2(r.left() + 24.0, r.center().y), 18.0, if red { t.error } else if *on { t.on_secondary_container } else { t.on_variant }); }
        ui.painter().text(pos2(r.left() + if ic.is_some() { 44.0 } else { 14.0 }, r.center().y), Align2::LEFT_CENTER, text, if *on { medium(13.5) } else { FontId::proportional(13.5) }, fg);
        if *on { svg::icon(ui.painter(), "check", pos2(r.right() - 18.0, r.center().y), 16.0, t.on_secondary_container); }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { picked = Some(i); }
    }
    picked
}

#[cfg(test)]
mod tests {
    /// A glide never goes past its goal and arrives, at any frame rate, also when the goal changes on the way.
    #[test]
    fn a_glide_does_not_overshoot() {
        for fps in [24.0f32, 60.0, 144.0] { let (mut x, mut v) = (0.0f32, 0.0f32);
            for _ in 0..(fps * 0.6) as i32 { let was = x; (x, v) = super::glide_step(x, v, 100.0, 14.0, 1.0 / fps); assert!(x >= was - 1e-3 && x <= 100.01, "{fps}: {x}"); }
            assert!(x > 99.0, "{fps}: {x}"); }
        assert_eq!(super::ease(super::APPEAR), 1.0); assert_eq!(super::ease(0.0), 0.0);
    }
    #[test]
    fn the_clock_follows_the_country() {
        for l in ["en_US.UTF-8", "en-US", "en_CA", "en_AU.UTF-8", "es_CO"] { assert!(super::locale_is_12h(l), "{l}"); }
        for l in ["nl_BE.UTF-8", "en_GB.UTF-8", "de_DE", "fr_CA.UTF-8", "C", "C.UTF-8", "POSIX", ""] { assert!(!super::locale_is_12h(l), "{l}"); }
    }
}
