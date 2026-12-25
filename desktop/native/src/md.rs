//! A small Markdown renderer for Claude's answers: headings, paragraphs, lists, quotes, code blocks, **bold**, *italic*, `code`, links.
use crate::theme::Tok;
use eframe::egui::{self, text::LayoutJob, Color32, FontFamily, FontId, Frame, Margin, RichText, Rounding, Stroke, TextFormat, Ui};

fn inline(text: &str, size: f32, p: &Tok, base: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let prop = FontId::new(size, FontFamily::Proportional); let strong = FontId::new(size, FontFamily::Name("medium".into())); let mono = FontId::new(size - 1.0, FontFamily::Monospace);
    let chars: Vec<char> = text.chars().collect();
    let (mut i, mut buf) = (0, String::new());
    let flush = |job: &mut LayoutJob, buf: &mut String, bold: bool, ital: bool| {
        if buf.is_empty() { return; }
        job.append(buf, 0.0, TextFormat { font_id: if bold { strong.clone() } else { prop.clone() }, color: if bold { p.on_surface } else { crate::ui::lerp(base, p.on_variant, 0.22) }, italics: ital, underline: if bold { Stroke::NONE } else { Stroke::NONE }, ..Default::default() }); buf.clear();
    };
    let (mut bold, mut ital) = (false, false);
    while i < chars.len() {
        let c = chars[i];
        if c == '`' { if let Some(e) = chars[i + 1..].iter().position(|x| *x == '`') {
            flush(&mut job, &mut buf, bold, ital);
            let code: String = chars[i + 1..i + 1 + e].iter().collect();
            job.append(&code, 0.0, TextFormat { font_id: mono.clone(), color: p.on_surface, background: p.high, ..Default::default() });
            i += e + 2; continue; } }
        if c == '*' && chars.get(i + 1) == Some(&'*') { flush(&mut job, &mut buf, bold, ital); bold = !bold; i += 2; continue; }
        if c == '*' && chars.get(i + 1).map(|x| !x.is_whitespace()).unwrap_or(false) && (ital || chars[i + 1..].contains(&'*')) { flush(&mut job, &mut buf, bold, ital); ital = !ital; i += 1; continue; }
        if c == '[' { if let (Some(e), true) = (chars[i..].iter().position(|x| *x == ']'), true) { if chars.get(i + e + 1) == Some(&'(') { if let Some(q) = chars[i + e + 2..].iter().position(|x| *x == ')') {
            flush(&mut job, &mut buf, bold, ital);
            let label: String = chars[i + 1..i + e].iter().collect();
            job.append(&label, 0.0, TextFormat { font_id: prop.clone(), color: p.primary, underline: Stroke::new(1.0, p.primary), ..Default::default() });
            i += e + 2 + q + 1; continue; } } } }
        buf.push(c); i += 1;
    }
    flush(&mut job, &mut buf, bold, ital);
    job
}

/// "Copy" in the corner of a piece of code, while the pointer is on it.
fn copy_code(ui: &mut Ui, r: egui::Rect, code: &str, i: usize) {
    if !ui.rect_contains_pointer(r) { return; }
    let id = ui.id().with(("copycode", i)); let now = ui.input(|x| x.time); let done = ui.ctx().data(|d| d.get_temp::<f64>(id)).map(|t| now - t < 1.5).unwrap_or(false);
    let b = egui::Rect::from_min_size(egui::pos2(r.right() - 86.0, r.top() + 6.0), egui::vec2(80.0, 30.0)).intersect(r); let resp = ui.interact(b, id, egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let ink = crate::code::INK; ui.painter().rect_filled(b, Rounding::same(15.0), if resp.hovered() { egui::Color32::from_rgb(70, 66, 63) } else { egui::Color32::from_rgb(48, 45, 43) });
    crate::svg::icon(ui.painter(), if done { "check" } else { "copy" }, egui::pos2(b.left() + 17.0, b.center().y), 14.0, ink); ui.painter().text(egui::pos2(b.left() + 30.0, b.center().y), egui::Align2::LEFT_CENTER, if done { "Copied" } else { "Copy" }, crate::ui::medium(12.0), ink);
    if resp.clicked() { ui.ctx().copy_text(code.to_string()); ui.ctx().data_mut(|d| d.insert_temp(id, now)); ui.ctx().request_repaint_after(std::time::Duration::from_millis(1600)); }
}

fn is_rule(l: &str) -> bool { l.contains('-') && l.contains('|') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t')) }
fn cells(l: &str) -> Vec<String> { let t = l.trim(); let t = t.strip_prefix('|').unwrap_or(t); let t = t.strip_suffix('|').unwrap_or(t); t.split('|').map(|c| c.trim().to_string()).collect() }
fn table(ui: &mut Ui, rows: &[Vec<String>], p: &Tok, id: usize) {
    let n = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(1);
    ui.add_space(4.0);
    egui::ScrollArea::horizontal().id_salt(("table", id)).show(ui, |ui| Frame::none().fill(p.low).rounding(Rounding::same(16.0)).inner_margin(Margin::symmetric(16.0, 12.0)).show(ui, |ui| {
        egui::Grid::new(("tablegrid", id)).num_columns(n).spacing([28.0, 9.0]).show(ui, |ui| for (k, row) in rows.iter().enumerate() {
            for c in 0..n { let s = row.get(c).map(|x| x.as_str()).unwrap_or(""); let b = if k == 0 && !s.is_empty() && !s.contains("**") { format!("**{s}**") } else { s.to_string() }; ui.label(inline(&b, 14.0, p, p.on_surface)); }
            ui.end_row();
        });
    }));
    ui.add_space(4.0);
}

pub fn render(ui: &mut Ui, text: &str, p: &Tok) {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i]; let t = l.trim_start();
        if t.starts_with("```") {
            let lang = t.trim_start_matches('`').split_whitespace().next().unwrap_or("").to_string(); let mut code = String::new(); i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") { code.push_str(lines[i]); code.push('\n'); i += 1; }
            i += 1;
            let block = Frame::none().fill(crate::code::BACK).rounding(Rounding::same(16.0)).inner_margin(Margin::symmetric(16.0, 14.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::horizontal().id_salt(("code", i)).show(ui, |ui| ui.add(egui::Label::new(crate::code::paint(code.trim_end(), &lang, 13.0)).wrap_mode(egui::TextWrapMode::Extend)));
            }).response.rect;
            copy_code(ui, block, code.trim_end(), i);
            continue;
        }
        if t.is_empty() { ui.add_space(4.0); i += 1; continue; }
        if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")).or_else(|| t.strip_prefix("# ")) {
            let size = if t.starts_with("###") { 15.5 } else if t.starts_with("##") { 17.0 } else { 19.0 };
            ui.add_space(6.0); ui.label(RichText::new(h.replace("**", "")).size(size).strong().color(p.on_surface)); i += 1; continue;
        }
        if t.contains('|') && i + 1 < lines.len() && is_rule(lines[i + 1]) {
            let mut rows = vec![cells(t)]; i += 2;
            while i < lines.len() && lines[i].contains('|') { rows.push(cells(lines[i])); i += 1; }
            table(ui, &rows, p, i); continue;
        }
        if t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_')) { ui.add_space(4.0); let r = ui.allocate_space(egui::vec2(ui.available_width(), 1.0)).1; ui.painter().rect_filled(r, Rounding::ZERO, p.outline_variant); ui.add_space(4.0); i += 1; continue; }
        if let Some(q) = t.strip_prefix("> ") {
            ui.horizontal(|ui| { let r = ui.allocate_space(egui::vec2(3.0, 18.0)).1; ui.painter().rect_filled(r, Rounding::same(2.0), p.outline_variant); ui.label(inline(q, 14.5, p, p.on_variant)); });
            i += 1; continue;
        }
        let bullet = t.strip_prefix("- ").or_else(|| t.strip_prefix("* "));
        let num = t.find(". ").filter(|k| *k > 0 && *k <= 3 && t[..*k].chars().all(|c| c.is_ascii_digit()));
        if bullet.is_some() || num.is_some() {
            let indent = ((l.len() - t.len()) as f32 / 2.0).min(3.0) * 14.0;
            let (mark, body) = match (bullet, num) { (Some(b), _) => ("•".to_string(), b), (_, Some(k)) => (format!("{}.", &t[..k]), &t[k + 2..]), _ => unreachable!() };
            ui.horizontal_top(|ui| { ui.add_space(indent + 4.0); ui.label(RichText::new(mark).color(p.on_variant)); ui.add(egui::Label::new(inline(body, 14.5, p, p.on_surface)).wrap_mode(egui::TextWrapMode::Wrap)); });
            i += 1; continue;
        }
        // a paragraph: lines until a blank line or another block
        let mut para = String::from(t); i += 1;
        while i < lines.len() { let n = lines[i].trim_start(); if n.is_empty() || n.starts_with("```") || n.starts_with('#') || n.starts_with("- ") || n.starts_with("* ") || n.starts_with("> ") || (n.contains('|') && lines.get(i + 1).map(|x| is_rule(x)).unwrap_or(false)) || n.find(". ").map(|k| k > 0 && k <= 3 && n[..k].chars().all(|c| c.is_ascii_digit())).unwrap_or(false) { break; } para.push(' '); para.push_str(n); i += 1; }
        ui.add(egui::Label::new(inline(&para, 14.5, p, p.on_surface)).wrap_mode(egui::TextWrapMode::Wrap));
    }
}
