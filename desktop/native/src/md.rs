//! A small Markdown renderer for Claude's answers: headings, paragraphs, lists, quotes, code blocks, **bold**, *italic*, `code`, links.
use crate::theme::Tok;
use eframe::egui::{self, text::LayoutJob, Color32, FontFamily, FontId, Frame, Margin, RichText, Rounding, Stroke, TextFormat, Ui};

fn inline(text: &str, size: f32, p: &Tok, base: Color32) -> LayoutJob {
    let mut job = LayoutJob::default();
    let prop = FontId::new(size, FontFamily::Proportional); let mono = FontId::new(size - 1.0, FontFamily::Monospace);
    let chars: Vec<char> = text.chars().collect();
    let (mut i, mut buf) = (0, String::new());
    let flush = |job: &mut LayoutJob, buf: &mut String, bold: bool, ital: bool| {
        if buf.is_empty() { return; }
        job.append(buf, 0.0, TextFormat { font_id: prop.clone(), color: if bold { p.on_surface } else { crate::ui::lerp(base, p.on_variant, 0.22) }, italics: ital, underline: if bold { Stroke::NONE } else { Stroke::NONE }, ..Default::default() }); buf.clear();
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

pub fn render(ui: &mut Ui, text: &str, p: &Tok) {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i]; let t = l.trim_start();
        if t.starts_with("```") {
            let mut code = String::new(); i += 1;
            while i < lines.len() && !lines[i].trim_start().starts_with("```") { code.push_str(lines[i]); code.push('\n'); i += 1; }
            i += 1;
            Frame::none().fill(p.high).rounding(Rounding::same(10.0)).inner_margin(Margin::same(10.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                egui::ScrollArea::horizontal().id_salt(("code", i)).show(ui, |ui| ui.label(RichText::new(code.trim_end()).monospace().size(13.0).color(p.on_surface)));
            });
            continue;
        }
        if t.is_empty() { ui.add_space(4.0); i += 1; continue; }
        if let Some(h) = t.strip_prefix("### ").or_else(|| t.strip_prefix("## ")).or_else(|| t.strip_prefix("# ")) {
            let size = if t.starts_with("###") { 15.5 } else if t.starts_with("##") { 17.0 } else { 19.0 };
            ui.add_space(6.0); ui.label(RichText::new(h.replace("**", "")).size(size).strong().color(p.on_surface)); i += 1; continue;
        }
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
        while i < lines.len() { let n = lines[i].trim_start(); if n.is_empty() || n.starts_with("```") || n.starts_with('#') || n.starts_with("- ") || n.starts_with("* ") || n.starts_with("> ") || n.find(". ").map(|k| k > 0 && k <= 3 && n[..k].chars().all(|c| c.is_ascii_digit())).unwrap_or(false) { break; } para.push(' '); para.push_str(n); i += 1; }
        ui.add(egui::Label::new(inline(&para, 14.5, p, p.on_surface)).wrap_mode(egui::TextWrapMode::Wrap));
    }
}
