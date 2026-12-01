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

#[derive(Clone, Copy, PartialEq)] pub enum Kind { Filled, Tonal, Outlined, Text }

pub fn button(ui: &mut Ui, t: &Tok, label: &str, kind: Kind, enabled: bool) -> Response {
    let font = medium(14.0);
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.on_surface);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 32.0, 40.0), if enabled { Sense::click() } else { Sense::hover() });
    let (h, p, _) = state(ui, &resp, false, "b");
    let r = rect.shrink(p * 1.0);
    let (fill, fg, stroke) = match kind {
        Kind::Filled => (lerp(t.primary, lerp(t.primary, t.on_primary, 0.12), h), t.on_primary, Stroke::NONE),
        Kind::Tonal => (lerp(t.secondary_container, lerp(t.secondary_container, t.on_secondary_container, 0.1), h), t.on_secondary_container, Stroke::NONE),
        Kind::Outlined => (lerp(Color32::TRANSPARENT, t.primary.gamma_multiply(0.1), h), t.primary, Stroke::new(1.0, t.outline)),
        Kind::Text => (lerp(Color32::TRANSPARENT, t.primary.gamma_multiply(0.1), h), t.primary, Stroke::NONE),
    };
    let k = if enabled { 1.0 } else { 0.4 };
    ui.painter().rect(r, Rounding::same(r.height() / 2.0), fill.gamma_multiply(k), Stroke::new(stroke.width, stroke.color.gamma_multiply(k)));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, font, fg.gamma_multiply(k));
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A filter chip: outlined; filled with the secondary container when selected.
pub fn chip(ui: &mut Ui, t: &Tok, label: &str, on: bool) -> Response {
    let font = medium(13.0);
    let g = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.on_surface);
    let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + 30.0, 32.0), Sense::click());
    let (h, p, a) = state(ui, &resp, on, "c");
    let r = rect.shrink(p * 0.8);
    let fill = lerp(lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.08), h), t.secondary_container, a);
    ui.painter().rect(r, Rounding::same(r.height() / 2.0), fill, Stroke::new(1.0, lerp(t.outline, Color32::TRANSPARENT, a)));
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, font, lerp(t.on_variant, t.on_secondary_container, a).max_alpha());
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}
trait Opaque { fn max_alpha(self) -> Color32; }
impl Opaque for Color32 { fn max_alpha(self) -> Color32 { Color32::from_rgb(self.r(), self.g(), self.b()) } }

/// A round icon button: plain, tonal (selected) or filled.
pub fn icon_button(ui: &mut Ui, t: &Tok, name: &str, tip: &str, kind: Kind, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(40.0, 40.0), if enabled { Sense::click() } else { Sense::hover() });
    let (h, p, _) = state(ui, &resp, false, "i");
    let r = rect.shrink(p * 1.5);
    let (fill, fg) = match kind { Kind::Filled => (lerp(t.primary, lerp(t.primary, t.on_primary, 0.14), h), t.on_primary), Kind::Tonal => (lerp(t.secondary_container, t.on_secondary_container.gamma_multiply(0.9), h * 0.12), t.on_secondary_container), _ => (lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.1), h), t.on_variant) };
    let k = if enabled { 1.0 } else { 0.4 };
    ui.painter().circle_filled(r.center(), r.width() / 2.0, fill.gamma_multiply(k));
    svg::icon(ui.painter(), name, r.center(), 22.0, fg.gamma_multiply(k));
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

pub fn card<R>(ui: &mut Ui, t: &Tok, fill: Color32, radius: f32, margin: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none().fill(fill).rounding(Rounding::same(radius)).inner_margin(egui::Margin::same(margin)).show(ui, add).inner
}
pub fn dot(ui: &mut Ui, c: Color32, size: f32) { let (r, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover()); ui.painter().circle_filled(r.center(), size / 2.0, c); }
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
pub fn ring(ui: &mut Ui, t: &Tok, id: Id, pct: f64, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let v = if t.motion { ui.ctx().animate_value_with_time(id, pct as f32, 0.8) } else { pct as f32 };
    let c = rect.center(); let r = size / 2.0 - 8.0; let w = 12.0;
    let pt = ui.painter();
    arc(pt, c, r, 0.0, std::f32::consts::TAU, Stroke::new(w, t.outline_variant.gamma_multiply(1.6)));
    let end = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (v / 100.0).clamp(0.0, 1.0);
    if v > 0.4 { arc(pt, c, r, -std::f32::consts::FRAC_PI_2, end, Stroke::new(w, t.primary)); pt.circle_filled(pos2(c.x + end.cos() * r, c.y + end.sin() * r), w / 2.0, t.primary); pt.circle_filled(pos2(c.x, c.y - r), w / 2.0, t.primary); }
    cookie(pt, c, r - 20.0, 9, 0.055, t.primary_container.gamma_multiply(0.75));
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
    if ui.input(|i| i.focused) { ui.ctx().request_repaint_after(std::time::Duration::from_millis(20)); }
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
