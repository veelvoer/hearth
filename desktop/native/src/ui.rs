//! The small drawn pieces every screen shares: buttons that ease on hover, icons, the usage ring, the spinner and the check.
use crate::theme::Pal;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Id, Painter, Pos2, Rect, Response, Rounding, Sense, Shape, Stroke, Ui};

pub fn lerp(a: Color32, b: Color32, t: f32) -> Color32 { let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8; Color32::from_rgba_unmultiplied(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()), f(a.a(), b.a())) }

/// A pill-shaped button: primary (accent) or quiet. Eases between its states and squeezes a little when pressed.
pub fn button(ui: &mut Ui, p: &Pal, label: &str, primary: bool, enabled: bool) -> Response {
    let font = FontId::proportional(14.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font.clone(), p.ink);
    let size = vec2(galley.size().x + 28.0, 34.0);
    let (rect, resp) = ui.allocate_exact_size(size, if enabled { Sense::click() } else { Sense::hover() });
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on() && enabled, 0.08);
    let r = rect.shrink(press * 1.5);
    let base = if primary { p.accent } else { p.card2 };
    let fill = lerp(base, if primary { lerp(p.accent, p.ink, 0.12) } else { p.line }, hover);
    let fill = if enabled { fill } else { fill.gamma_multiply(0.5) };
    ui.painter().rect_filled(r, Rounding::same(r.height() / 2.0), fill);
    let col = if primary { p.on_accent } else { p.ink };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, font, if enabled { col } else { col.gamma_multiply(0.5) });
    if enabled { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp }
}

/// A round icon button (the icon is drawn by `icon`).
pub fn icon_button(ui: &mut Ui, p: &Pal, kind: Icon, tip: &str, primary: bool, enabled: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), if enabled { Sense::click() } else { Sense::hover() });
    let hover = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered() && enabled, 0.12);
    let press = ui.ctx().animate_bool_with_time(resp.id.with("p"), resp.is_pointer_button_down_on() && enabled, 0.08);
    let r = rect.shrink(press * 2.0);
    let fill = if primary { lerp(p.accent, lerp(p.accent, p.ink, 0.15), hover) } else { lerp(Color32::TRANSPARENT, p.card2, hover) };
    ui.painter().rect_filled(r, Rounding::same(r.height() / 2.0), if enabled { fill } else { fill.gamma_multiply(0.5) });
    icon(ui.painter(), r.center(), 9.0, kind, if primary { p.on_accent } else { p.ink }.gamma_multiply(if enabled { 1.0 } else { 0.5 }));
    resp.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon { Chat, Home, Gear, Send, Stop, Plus, Sparkle, Pin, Check, Search }

/// Icons drawn as lines (so they stay sharp at any size and need no font).
pub fn icon(pt: &Painter, c: Pos2, r: f32, kind: Icon, col: Color32) {
    let st = Stroke::new(1.7, col);
    let line = |a: Pos2, b: Pos2| pt.line_segment([a, b], st);
    match kind {
        Icon::Chat => { let rc = Rect::from_center_size(c + vec2(0.0, -1.0), vec2(r * 2.0, r * 1.5)); pt.rect_stroke(rc, Rounding::same(r * 0.5), st); pt.add(Shape::line(vec![pos2(c.x - r * 0.4, rc.bottom()), pos2(c.x - r * 0.7, c.y + r * 1.05), pos2(c.x + r * 0.1, rc.bottom())], st)); }
        Icon::Home => { pt.circle_stroke(c, r, st); pt.add(Shape::line((0..=18).map(|i| { let a = -1.57 + i as f32 / 18.0 * 4.2; pos2(c.x + a.cos() * r * 0.55, c.y + a.sin() * r * 0.55) }).collect(), Stroke::new(2.4, col))); }
        Icon::Gear => { for k in 0..3 { let y = c.y + (k as f32 - 1.0) * r * 0.7; line(pos2(c.x - r, y), pos2(c.x + r, y)); let x = c.x + [-0.4, 0.45, -0.1][k] * r; pt.circle_filled(pos2(x, y), 2.6, col); } }
        Icon::Send => { pt.add(Shape::line(vec![pos2(c.x - r * 0.8, c.y + r * 0.1), pos2(c.x + r * 0.9, c.y - r * 0.9), pos2(c.x + r * 0.1, c.y + r * 0.9), pos2(c.x - r * 0.1, c.y + r * 0.15), pos2(c.x - r * 0.8, c.y + r * 0.1)], st)); }
        Icon::Stop => { pt.rect_filled(Rect::from_center_size(c, vec2(r * 1.2, r * 1.2)), Rounding::same(2.5), col); }
        Icon::Plus => { line(pos2(c.x - r * 0.8, c.y), pos2(c.x + r * 0.8, c.y)); line(pos2(c.x, c.y - r * 0.8), pos2(c.x, c.y + r * 0.8)); }
        Icon::Sparkle => { for (dx, dy, s) in [(0.0, 0.0, 1.0f32), (0.8, -0.8, 0.45), (-0.8, 0.8, 0.45)] { let m = pos2(c.x + dx * r * 0.7, c.y + dy * r * 0.7); let k = r * 0.7 * s; line(pos2(m.x - k, m.y), pos2(m.x + k, m.y)); line(pos2(m.x, m.y - k), pos2(m.x, m.y + k)); } }
        Icon::Pin => { pt.add(Shape::convex_polygon(vec![pos2(c.x - r * 0.45, c.y - r * 0.95), pos2(c.x + r * 0.45, c.y - r * 0.95), pos2(c.x + r * 0.35, c.y - r * 0.05), pos2(c.x + r * 0.75, c.y + r * 0.2), pos2(c.x - r * 0.75, c.y + r * 0.2), pos2(c.x - r * 0.35, c.y - r * 0.05)], col, Stroke::NONE)); line(pos2(c.x, c.y + r * 0.2), pos2(c.x, c.y + r * 0.95)); }
        Icon::Check => { pt.add(Shape::line(vec![pos2(c.x - r * 0.7, c.y), pos2(c.x - r * 0.2, c.y + r * 0.55), pos2(c.x + r * 0.8, c.y - r * 0.5)], Stroke::new(2.0, col))); }
        Icon::Search => { pt.circle_stroke(c + vec2(-1.0, -1.0), r * 0.6, st); line(c + vec2(r * 0.35, r * 0.35), c + vec2(r * 0.9, r * 0.9)); }
    }
}

fn arc(pt: &Painter, c: Pos2, r: f32, a0: f32, a1: f32, st: Stroke) {
    let steps = (((a1 - a0).abs() * r) / 3.0).ceil().max(4.0) as usize;
    pt.add(Shape::line((0..=steps).map(|i| { let a = a0 + (a1 - a0) * i as f32 / steps as f32; pos2(c.x + a.cos() * r, c.y + a.sin() * r) }).collect(), st));
}

/// The usage ring: a track, the filled part (eased towards the new value), the number inside.
pub fn ring(ui: &mut Ui, p: &Pal, id: Id, pct: f64, size: f32, hot: bool) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let v = ui.ctx().animate_value_with_time(id, pct as f32, 0.7);
    let c = rect.center(); let r = size / 2.0 - 8.0;
    arc(ui.painter(), c, r, 0.0, std::f32::consts::TAU, Stroke::new(9.0, p.card2));
    if v > 0.3 { arc(ui.painter(), c, r, -std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * (v / 100.0).clamp(0.0, 1.0), Stroke::new(9.0, if hot { p.err } else { p.accent })); }
    ui.painter().text(c, Align2::CENTER_CENTER, format!("{}%", v.round() as i32), FontId::proportional(size * 0.22), p.ink);
}

/// A turning ring: Claude is working on this step.
pub fn spinner(ui: &mut Ui, p: &Pal, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let c = rect.center(); let r = size / 2.0 - 1.5;
    arc(ui.painter(), c, r, 0.0, std::f32::consts::TAU, Stroke::new(2.2, p.accent.gamma_multiply(0.25)));
    arc(ui.painter(), c, r, t * 6.0, t * 6.0 + 1.9, Stroke::new(2.2, p.accent));
    if ui.ctx().input(|i| i.focused) { ui.ctx().request_repaint_after(std::time::Duration::from_millis(20)); }
}

pub fn done_mark(ui: &mut Ui, p: &Pal, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, p.accent);
    icon(ui.painter(), rect.center(), size * 0.32, Icon::Check, p.on_accent);
}
pub fn todo_mark(ui: &mut Ui, p: &Pal, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.painter().circle_stroke(rect.center(), size / 2.0 - 1.0, Stroke::new(1.8, p.muted));
}

pub fn card<R>(ui: &mut Ui, p: &Pal, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none().fill(p.card).rounding(Rounding::same(16.0)).stroke(Stroke::new(1.0, p.line)).inner_margin(egui::Margin::same(16.0)).show(ui, add).inner
}
pub fn label_caps(ui: &mut Ui, p: &Pal, t: &str) { ui.label(egui::RichText::new(t.to_uppercase()).size(11.5).color(p.muted).strong()); }

pub fn ago(ms: f64) -> String {
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let m = ((now - ms) / 60000.0).max(0.0) as i64;
    if m < 1 { "just now".into() } else if m < 60 { format!("{m}m") } else if m < 1440 { format!("{}h", m / 60) } else { format!("{}d", m / 1440) }
}
pub fn dur(ms: f64) -> String {
    let now = chrono::Utc::now().timestamp_millis() as f64;
    let m = ((ms - now) / 60000.0).max(0.0) as i64;
    if m >= 1440 { format!("{}d {}h", m / 1440, (m % 1440) / 60) } else if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m} min") }
}
