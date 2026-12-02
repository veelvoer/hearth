//! The icons of the app: the same Lucide icons the web-based app uses, drawn as lines (so they stay sharp at any size).
//! A tiny SVG reader: path (M L H V C S Q A Z, relative too), rect, circle, line, polyline, ellipse.
use eframe::egui::{pos2, Color32, Painter, Pos2, Shape, Stroke};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

type Poly = (Vec<Pos2>, bool);   // points in the 24x24 box, closed?
static CACHE: OnceLock<Mutex<HashMap<String, std::sync::Arc<Vec<Poly>>>>> = OnceLock::new();
static SRC: OnceLock<Value> = OnceLock::new();

fn attr(tag: &str, name: &str) -> Option<String> {
    let k = format!("{name}=\""); let mut from = 0;
    while let Some(i) = tag[from..].find(&k) { let i = from + i; if i == 0 || tag.as_bytes()[i - 1] == b' ' { let r = &tag[i + k.len()..]; return r.find('"').map(|e| r[..e].to_string()); } from = i + 1; }
    None
}
fn num(tag: &str, n: &str) -> f32 { attr(tag, n).and_then(|v| v.parse().ok()).unwrap_or(0.0) }

fn arc(out: &mut Vec<Pos2>, p0: Pos2, rx: f32, ry: f32, phi: f32, fa: bool, fs: bool, p1: Pos2) {
    if rx == 0.0 || ry == 0.0 { out.push(p1); return; }
    let (mut rx, mut ry) = (rx.abs(), ry.abs()); let (s, c) = phi.to_radians().sin_cos();
    let dx = (p0.x - p1.x) / 2.0; let dy = (p0.y - p1.y) / 2.0;
    let x1 = c * dx + s * dy; let y1 = -s * dx + c * dy;
    let l = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry); if l > 1.0 { let k = l.sqrt(); rx *= k; ry *= k; }
    let sign = if fa == fs { -1.0 } else { 1.0 };
    let num_ = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0); let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let co = if den == 0.0 { 0.0 } else { sign * (num_ / den).sqrt() };
    let cxp = co * rx * y1 / ry; let cyp = -co * ry * x1 / rx;
    let cx = c * cxp - s * cyp + (p0.x + p1.x) / 2.0; let cy = s * cxp + c * cyp + (p0.y + p1.y) / 2.0;
    let ang = |ux: f32, uy: f32, vx: f32, vy: f32| { let a = (ux * vx + uy * vy) / ((ux * ux + uy * uy).sqrt() * (vx * vx + vy * vy).sqrt()); let mut t = a.clamp(-1.0, 1.0).acos(); if ux * vy - uy * vx < 0.0 { t = -t; } t };
    let th1 = ang(1.0, 0.0, (x1 - cxp) / rx, (y1 - cyp) / ry); let mut dth = ang((x1 - cxp) / rx, (y1 - cyp) / ry, (-x1 - cxp) / rx, (-y1 - cyp) / ry);
    if !fs && dth > 0.0 { dth -= std::f32::consts::TAU; } else if fs && dth < 0.0 { dth += std::f32::consts::TAU; }
    let n = ((dth.abs() * rx.max(ry)) / 0.6).ceil().max(4.0) as usize;
    for i in 1..=n { let t = th1 + dth * i as f32 / n as f32; let (st, ct) = t.sin_cos(); out.push(pos2(c * rx * ct - s * ry * st + cx, s * rx * ct + c * ry * st + cy)); }
}

fn path(d: &str) -> Vec<Poly> {
    // tokens: command letters and numbers (numbers may run together: "1.5.5" or "-2-3")
    let mut toks: Vec<String> = vec![]; let b: Vec<char> = d.chars().collect(); let mut i = 0;
    let (mut cur_cmd, mut argn) = (' ', 0usize);
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_alphabetic() { toks.push(c.to_string()); cur_cmd = c; argn = 0; i += 1; }
        else if (cur_cmd == 'a' || cur_cmd == 'A') && (argn % 7 == 3 || argn % 7 == 4) && (c == '0' || c == '1') { toks.push(c.to_string()); argn += 1; i += 1; }   // the two flags of an arc are one digit each, often written together: "0 00-2.4"
        else if c == '-' || c == '.' || c.is_ascii_digit() { let mut j = i; let mut dot = false; if b[j] == '-' { j += 1; } while j < b.len() { if b[j].is_ascii_digit() { j += 1; } else if b[j] == '.' && !dot { dot = true; j += 1; } else if (b[j] == 'e' || b[j] == 'E') && j + 1 < b.len() { j += 1; if b[j] == '-' { j += 1; } } else { break; } } toks.push(b[i..j].iter().collect()); argn += 1; i = j; }
        else { i += 1; }
    }
    let mut polys: Vec<Poly> = vec![]; let mut cur: Vec<Pos2> = vec![]; let (mut p, mut start) = (pos2(0.0, 0.0), pos2(0.0, 0.0)); let mut cmd = 'M'; let mut last_c = pos2(0.0, 0.0); let mut last_q = pos2(0.0, 0.0); let mut prev_q = false; let mut k = 0;
    let n = |k: &mut usize| -> f32 { let v = toks.get(*k).and_then(|t| t.parse().ok()).unwrap_or(0.0); *k += 1; v };
    let flag = |k: &mut usize| -> bool { let t = toks.get(*k).cloned().unwrap_or_default(); *k += 1; t.starts_with('1') };
    while k < toks.len() {
        if toks[k].chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) { cmd = toks[k].chars().next().unwrap(); k += 1; if cmd == 'Z' || cmd == 'z' { if !cur.is_empty() { polys.push((std::mem::take(&mut cur), true)); } p = start; continue; } }
        let rel = cmd.is_ascii_lowercase(); let o = if rel { p } else { pos2(0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            'M' => { let q = pos2(o.x + n(&mut k), o.y + n(&mut k)); if !cur.is_empty() { polys.push((std::mem::take(&mut cur), false)); } cur.push(q); p = q; start = q; cmd = if rel { 'l' } else { 'L' }; }
            'L' => { let q = pos2(o.x + n(&mut k), o.y + n(&mut k)); cur.push(q); p = q; }
            'H' => { let q = pos2(if rel { p.x } else { 0.0 } + n(&mut k), p.y); cur.push(q); p = q; }
            'V' => { let q = pos2(p.x, if rel { p.y } else { 0.0 } + n(&mut k)); cur.push(q); p = q; }
            'C' => { let a = pos2(o.x + n(&mut k), o.y + n(&mut k)); let bb = pos2(o.x + n(&mut k), o.y + n(&mut k)); let e = pos2(o.x + n(&mut k), o.y + n(&mut k)); for t in 1..=10 { let t = t as f32 / 10.0; let u = 1.0 - t; cur.push(pos2(u * u * u * p.x + 3.0 * u * u * t * a.x + 3.0 * u * t * t * bb.x + t * t * t * e.x, u * u * u * p.y + 3.0 * u * u * t * a.y + 3.0 * u * t * t * bb.y + t * t * t * e.y)); } last_c = bb; p = e; }
            'S' => { let a = pos2(2.0 * p.x - last_c.x, 2.0 * p.y - last_c.y); let bb = pos2(o.x + n(&mut k), o.y + n(&mut k)); let e = pos2(o.x + n(&mut k), o.y + n(&mut k)); for t in 1..=10 { let t = t as f32 / 10.0; let u = 1.0 - t; cur.push(pos2(u * u * u * p.x + 3.0 * u * u * t * a.x + 3.0 * u * t * t * bb.x + t * t * t * e.x, u * u * u * p.y + 3.0 * u * u * t * a.y + 3.0 * u * t * t * bb.y + t * t * t * e.y)); } last_c = bb; p = e; }
            'Q' => { let a = pos2(o.x + n(&mut k), o.y + n(&mut k)); last_q = a; let e = pos2(o.x + n(&mut k), o.y + n(&mut k)); for t in 1..=8 { let t = t as f32 / 8.0; let u = 1.0 - t; cur.push(pos2(u * u * p.x + 2.0 * u * t * a.x + t * t * e.x, u * u * p.y + 2.0 * u * t * a.y + t * t * e.y)); } p = e; }
            'T' => { let a = if prev_q { pos2(2.0 * p.x - last_q.x, 2.0 * p.y - last_q.y) } else { p }; last_q = a; let e = pos2(o.x + n(&mut k), o.y + n(&mut k)); for t in 1..=8 { let t = t as f32 / 8.0; let u = 1.0 - t; cur.push(pos2(u * u * p.x + 2.0 * u * t * a.x + t * t * e.x, u * u * p.y + 2.0 * u * t * a.y + t * t * e.y)); } p = e; }
            'A' => { let (rx, ry, phi) = (n(&mut k), n(&mut k), n(&mut k)); let fa = flag(&mut k); let fs = flag(&mut k); let e = pos2(o.x + n(&mut k), o.y + n(&mut k)); arc(&mut cur, p, rx, ry, phi, fa, fs, e); p = e; }
            _ => { k += 1; }
        }
        prev_q = matches!(cmd.to_ascii_uppercase(), 'Q' | 'T');
    }
    if !cur.is_empty() { polys.push((cur, false)); }
    polys
}

fn parse(frag: &str) -> Vec<Poly> {
    let mut out = vec![]; let mut rest = frag;
    while let Some(i) = rest.find('<') {
        let Some(e) = rest[i..].find('>') else { break };
        let tag = &rest[i + 1..i + e]; rest = &rest[i + e + 1..];
        let name = tag.split_whitespace().next().unwrap_or("");
        match name {
            "path" => { if let Some(d) = attr(tag, "d") { out.extend(path(&d)); } }
            "circle" | "ellipse" => { let (cx, cy) = (num(tag, "cx"), num(tag, "cy")); let (rx, ry) = if name == "circle" { (num(tag, "r"), num(tag, "r")) } else { (num(tag, "rx"), num(tag, "ry")) }; out.push(((0..=32).map(|k| { let a = k as f32 / 32.0 * std::f32::consts::TAU; pos2(cx + rx * a.cos(), cy + ry * a.sin()) }).collect(), true)); }
            "line" => out.push((vec![pos2(num(tag, "x1"), num(tag, "y1")), pos2(num(tag, "x2"), num(tag, "y2"))], false)),
            "polyline" | "polygon" => { let v: Vec<f32> = attr(tag, "points").unwrap_or_default().split(|c: char| c == ' ' || c == ',').filter_map(|x| x.parse().ok()).collect(); out.push((v.chunks(2).filter(|c| c.len() == 2).map(|c| pos2(c[0], c[1])).collect(), name == "polygon")); }
            "rect" => { let (x, y, w, h) = (num(tag, "x"), num(tag, "y"), num(tag, "width"), num(tag, "height")); let r = num(tag, "rx").max(num(tag, "ry")).min(w / 2.0).min(h / 2.0);
                let mut v = vec![]; let corner = |v: &mut Vec<Pos2>, cx: f32, cy: f32, a0: f32| { if r <= 0.0 { v.push(pos2(cx, cy)); return; } for k in 0..=6 { let a = a0 + k as f32 / 6.0 * std::f32::consts::FRAC_PI_2; v.push(pos2(cx + r * a.cos(), cy + r * a.sin())); } };
                corner(&mut v, x + w - r, y + r, -std::f32::consts::FRAC_PI_2); corner(&mut v, x + w - r, y + h - r, 0.0); corner(&mut v, x + r, y + h - r, std::f32::consts::FRAC_PI_2); corner(&mut v, x + r, y + r, std::f32::consts::PI); out.push((v, true)); }
            _ => {}
        }
    }
    out
}

/// Draws the icon `name` (a key of the app's icon set) centred at `c`, `size` px wide.
pub fn icon(pt: &Painter, name: &str, c: Pos2, size: f32, col: Color32) { icon_ex(pt, name, c, size, col, 0.0) }
/// The same, turned by `angle` radians around its middle.
pub fn icon_ex(pt: &Painter, name: &str, c: Pos2, size: f32, col: Color32, angle: f32) {
    let src = SRC.get_or_init(|| serde_json::from_str(include_str!("../assets/icons.json")).unwrap_or(Value::Null));
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let polys = { let mut g = cache.lock().unwrap(); g.entry(name.to_string()).or_insert_with(|| std::sync::Arc::new(src.get(name).and_then(|v| v.as_str()).map(parse).unwrap_or_default())).clone() };
    let s = size / 24.0; let o = pos2(c.x - size / 2.0, c.y - size / 2.0);
    let st = Stroke::new((2.0 * s).max(1.2), col);
    let r = st.width / 2.0;
    for (pts, closed) in polys.iter() {
        let (sn, cs) = angle.sin_cos(); let mid = pos2(o.x + 12.0 * s, o.y + 12.0 * s);
        let mut v: Vec<Pos2> = Vec::with_capacity(pts.len()); for p in pts.iter() { let mut q = pos2(o.x + p.x * s, o.y + p.y * s); if angle != 0.0 { let (dx, dy) = (q.x - mid.x, q.y - mid.y); q = pos2(mid.x + dx * cs - dy * sn, mid.y + dx * sn + dy * cs); } if v.last().map(|l: &Pos2| (l.x - q.x).abs() + (l.y - q.y).abs() > 0.05).unwrap_or(true) { v.push(q); } }
        if *closed && v.len() > 2 && (v[0].x - v[v.len() - 1].x).abs() + (v[0].y - v[v.len() - 1].y).abs() <= 0.05 { v.pop(); }
        if v.len() == 1 { pt.circle_filled(v[0], r, col); continue; }
        // Lucide lines have round ends and round corners: dots at the ends and wherever the line turns
        if !*closed { pt.circle_filled(v[0], r, col); pt.circle_filled(v[v.len() - 1], r, col); }
        for w in v.windows(3) { let (a, b2) = ((w[1].x - w[0].x, w[1].y - w[0].y), (w[2].x - w[1].x, w[2].y - w[1].y)); let (la, lb) = ((a.0 * a.0 + a.1 * a.1).sqrt(), (b2.0 * b2.0 + b2.1 * b2.1).sqrt());
            if la > 0.01 && lb > 0.01 && (a.0 * b2.0 + a.1 * b2.1) / (la * lb) < 0.97 { pt.circle_filled(w[1], r, col); } }
        if *closed { pt.add(Shape::closed_line(v, st)); } else { pt.add(Shape::line(v, st)); }
    }
}

/// The names of all icons.
pub fn names() -> Vec<&'static str> {
    let src = SRC.get_or_init(|| serde_json::from_str(include_str!("../assets/icons.json")).unwrap_or(Value::Null));
    let mut v: Vec<&'static str> = src.as_object().map(|o| o.keys().map(|k| &*Box::leak(k.clone().into_boxed_str())).collect()).unwrap_or_default(); v.sort(); v
}

#[cfg(test)]
mod tests {
    #[test]
    fn show() {
        for n in ["camera", "fire", "pizza"] {
            let src: serde_json::Value = serde_json::from_str(include_str!("../assets/icons.json")).unwrap();
            let polys = super::parse(src[n].as_str().unwrap());
            for (pts, c) in polys { let (mnx, mxx) = pts.iter().fold((99.0f32, -99.0f32), |a, p| (a.0.min(p.x), a.1.max(p.x))); let (mny, mxy) = pts.iter().fold((99.0f32, -99.0f32), |a, p| (a.0.min(p.y), a.1.max(p.y))); println!("{n}: {} pts closed={c} x {mnx:.1}..{mxx:.1} y {mny:.1}..{mxy:.1}", pts.len()); }
        }
    }
}
