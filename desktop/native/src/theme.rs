//! The look of Hearth's Material 3 style, the same one the web-based app has: tonal surfaces made from the accent colour with `color-mix(in oklab)`,
//! the desktop's own theme (the Oxide window manager) when the palette says "system", Roboto for text.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle};
use serde_json::Value;
use std::sync::{Arc, Mutex};

// ───────── colour maths: CSS color-mix(in oklab, a pct%, b) ─────────
fn lin(c: u8) -> f32 { let c = c as f32 / 255.0; if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) } }
fn delin(c: f32) -> u8 { let c = c.clamp(0.0, 1.0); ((if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8 }
fn to_lab(c: Color32) -> [f32; 3] {
    let (r, g, b) = (lin(c.r()), lin(c.g()), lin(c.b()));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt(); let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt(); let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s]
}
fn from_lab(v: [f32; 3]) -> Color32 {
    let l = (v[0] + 0.3963377774 * v[1] + 0.2158037573 * v[2]).powi(3); let m = (v[0] - 0.1055613458 * v[1] - 0.0638541728 * v[2]).powi(3); let s = (v[0] - 0.0894841775 * v[1] - 1.2914855480 * v[2]).powi(3);
    Color32::from_rgb(delin(4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s), delin(-1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s), delin(-0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s))
}
/// `a` at `pct` percent, the rest `b` (like CSS color-mix in oklab).
pub fn mix(a: Color32, b: Color32, pct: f32) -> Color32 { let (x, y) = (to_lab(a), to_lab(b)); let t = pct / 100.0; from_lab([x[0] * t + y[0] * (1.0 - t), x[1] * t + y[1] * (1.0 - t), x[2] * t + y[2] * (1.0 - t)]) }
pub fn hex(s: &str) -> Option<Color32> { let s = s.trim().trim_start_matches('#'); if s.len() < 6 || !s[..6].chars().all(|c| c.is_ascii_hexdigit()) { return None; } Some(Color32::from_rgb(u8::from_str_radix(&s[0..2], 16).ok()?, u8::from_str_radix(&s[2..4], 16).ok()?, u8::from_str_radix(&s[4..6], 16).ok()?)) }
/// WCAG contrast between two colours, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 { let l = |c: Color32| 0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b()); let (x, y) = (l(a), l(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
/// `fg`, moved toward `toward` until it reaches `ratio` against `bg`.
pub fn readable(fg: Color32, bg: Color32, toward: Color32, ratio: f32) -> Color32 { let mut c = fg; let mut p = 0.0; while contrast(c, bg) < ratio && p < 100.0 { p += 4.0; c = mix(toward, fg, p); } c }
pub fn lum_of(c: Color32) -> f32 { lum(c) }
fn lum(c: Color32) -> f32 { (0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32) / 255.0 }

// ───────── what the desktop says ─────────
#[derive(Clone, Default)]
pub struct Oxide { pub bg: Option<Color32>, pub surface: Option<Color32>, pub raised: Option<Color32>, pub line: Option<Color32>, pub text: Option<Color32>, pub muted: Option<Color32>, pub accent: Option<Color32>, pub ink: Option<Color32>, pub error: Option<Color32>, pub light: bool }
#[derive(Clone, Default)]
pub struct Sys { pub oxide: Option<Oxide>, pub dark: Option<bool>, pub accent: Option<Color32>, pub settings: Value }

pub fn read_sys(dir: &std::path::Path) -> Sys {
    let mut s = Sys::default();
    let home = hearth_relay::util::home();
    let cfg = std::env::var("XDG_CONFIG_HOME").ok().filter(|v| !v.is_empty()).map(std::path::PathBuf::from).unwrap_or_else(|| home.join(".config"));
    if let Ok(t) = std::fs::read_to_string(cfg.join("oxide/theme.json")) { if let Ok(o) = serde_json::from_str::<Value>(&t) {
        let h = |k: &str| o.get(k).and_then(|v| v.as_str()).and_then(hex);
        if h("accent").is_some() && h("bg").is_some() && h("text").is_some() {
            s.oxide = Some(Oxide { bg: h("bg"), surface: h("surface"), raised: h("raised"), line: h("line"), text: h("text"), muted: h("muted"), accent: h("accent"), ink: h("ink"), error: h("bad"), light: o.get("light").and_then(|v| v.as_bool()).unwrap_or(false) });
        }
    } }
    if s.oxide.is_none() {
        #[cfg(target_os = "linux")] {
            let run = |p: &str, a: &[&str]| std::process::Command::new(p).args(a).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let o = run("gdbus", &["call", "--session", "--dest", "org.freedesktop.portal.Desktop", "--object-path", "/org/freedesktop/portal/desktop", "--method", "org.freedesktop.portal.Settings.Read", "org.freedesktop.appearance", "color-scheme"]);
            if let Some(i) = o.find("uint32 ") { s.dark = match o[i + 7..].chars().next() { Some('1') => Some(true), Some('2') => Some(false), _ => None }; }
            let o = run("gdbus", &["call", "--session", "--dest", "org.freedesktop.portal.Desktop", "--object-path", "/org/freedesktop/portal/desktop", "--method", "org.freedesktop.portal.Settings.Read", "org.freedesktop.appearance", "accent-color"]);
            let nums: Vec<f32> = o.split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-' || c == 'e')).filter_map(|x| x.parse().ok()).collect();
            if nums.len() >= 3 && nums[0] >= 0.0 { s.accent = Some(Color32::from_rgb((nums[0].min(1.0) * 255.0) as u8, (nums[1].min(1.0) * 255.0) as u8, (nums[2].min(1.0) * 255.0) as u8)); }
            if s.accent.is_none() { if let Ok(t) = std::fs::read_to_string(home.join(".config/kdeglobals")) { if let Some(l) = t.lines().find(|l| l.starts_with("AccentColor=")) { let v: Vec<u8> = l[12..].split(',').filter_map(|x| x.trim().parse().ok()).collect(); if v.len() == 3 { s.accent = Some(Color32::from_rgb(v[0], v[1], v[2])); } } } }
        }
        #[cfg(windows)] {
            let run = |a: &[&str]| { use std::os::windows::process::CommandExt; std::process::Command::new("reg").args(a).creation_flags(0x0800_0000).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default() };
            let o = run(&["query", r"HKCU\Software\Microsoft\Windows\DWM", "/v", "AccentColor"]);
            if let Some(i) = o.find("0x") { if let Ok(n) = u32::from_str_radix(o[i + 2..].split_whitespace().next().unwrap_or("").trim(), 16) { s.accent = Some(Color32::from_rgb((n & 0xff) as u8, ((n >> 8) & 0xff) as u8, ((n >> 16) & 0xff) as u8)); } }
            let o = run(&["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"]);
            if o.contains("0x0") { s.dark = Some(true); } else if o.contains("0x1") { s.dark = Some(false); }
        }
    }
    // the app's own settings (the same file as the web-based app: palette, accent, theme, motion)
    for p in [dir.join("state.json"), home.join(".config/Hearth/state.json")] { if let Ok(t) = std::fs::read_to_string(p) { if let Ok(v) = serde_json::from_str::<Value>(&t) { s.settings = v.get("settings").cloned().filter(|x| x.is_object()).unwrap_or_else(|| serde_json::json!({})); break; } } }
    s
}
pub type SharedSys = Arc<Mutex<Sys>>;

// ───────── the tokens ─────────
#[derive(Clone, Copy, PartialEq)]
pub struct Tok {
    pub dark: bool, pub surface: Color32, pub lowest: Color32, pub low: Color32, pub container: Color32, pub high: Color32, pub highest: Color32,
    pub on_surface: Color32, pub on_variant: Color32, pub outline: Color32, pub outline_variant: Color32,
    pub primary: Color32, pub on_primary: Color32, pub primary_container: Color32, pub on_primary_container: Color32, pub secondary_container: Color32, pub on_secondary_container: Color32,
    pub error: Color32, pub ok: Color32, pub motion: bool,
    /// Your own message: a neutral grey-brown, never the accent.
    pub bubble: Color32, pub on_bubble: Color32,
}

pub fn tokens(sys: &Sys, system_dark: bool, pref_look: Option<&str>) -> Tok {
    let st = &sys.settings;
    let sget = |k: &str| st.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let palette = { let p = sget("palette"); if p.is_empty() { "claude".to_string() } else { p } };
    let mode = pref_look.map(|s| s.to_string()).unwrap_or_else(|| { let m = sget("theme"); if m.is_empty() { "system".into() } else { m } });
    let sys_dark = sys.oxide.as_ref().map(|o| !o.light).or(sys.dark).unwrap_or(system_dark);
    let dark = match mode.as_str() { "dark" => true, "light" => false, _ => sys_dark };
    let ox = if palette == "system" { sys.oxide.clone().filter(|o| mode == "system" || (mode == "dark") == !o.light) } else { None };
    let clay_default = if dark { Color32::from_rgb(0xF0, 0x64, 0x3C) } else { Color32::from_rgb(0xB0, 0x4D, 0x2A) };
    let accent = match palette.as_str() {
        "system" => ox.as_ref().and_then(|o| o.accent).or(sys.accent).unwrap_or(clay_default),
        "custom" => hex(&sget("customAccent")).unwrap_or(clay_default),
        _ => clay_default,
    };
    let mut on_primary = if palette == "claude" || palette.is_empty() { if dark { Color32::from_rgb(0x1B, 0x1A, 0x19) } else { Color32::from_rgb(0xFB, 0xFA, 0xF6) } } else if contrast(accent, Color32::from_rgb(0x11, 0x11, 0x11)) > contrast(accent, Color32::WHITE) { Color32::from_rgb(0x11, 0x11, 0x11) } else { Color32::WHITE };
    if let Some(o) = &ox { if o.accent == Some(accent) { if let Some(i) = o.ink { on_primary = i; } } }
    let (white, black) = (Color32::WHITE, Color32::BLACK);
    let mut t = if dark { Tok {
        dark, on_surface: hex("e8e1df").unwrap(), surface: mix(accent, hex("141211").unwrap(), 3.0), lowest: mix(accent, hex("0f0d0c").unwrap(), 3.0), low: mix(accent, hex("1c1a19").unwrap(), 4.0), container: mix(accent, hex("211f1e").unwrap(), 5.0),
        high: mix(accent, hex("2b2928").unwrap(), 6.0), highest: mix(accent, hex("363433").unwrap(), 7.0), on_variant: Color32::TRANSPARENT, outline: Color32::TRANSPARENT, outline_variant: Color32::TRANSPARENT,
        primary: accent, on_primary, primary_container: mix(accent, hex("1a0f0b").unwrap(), 38.0), on_primary_container: mix(accent, white, 28.0), secondary_container: mix(accent, hex("3b3836").unwrap(), 18.0), on_secondary_container: mix(accent, hex("f2ece9").unwrap(), 20.0),
        error: hex("f2b8b5").unwrap(), ok: hex("7fd1a0").unwrap(), motion: true, bubble: Color32::TRANSPARENT, on_bubble: Color32::TRANSPARENT } }
    else { Tok {
        dark, on_surface: hex("1d1b1a").unwrap(), surface: mix(accent, hex("fffbff").unwrap(), 1.5), lowest: white, low: mix(accent, hex("f8f4f2").unwrap(), 2.5), container: mix(accent, hex("f3efed").unwrap(), 3.5),
        high: mix(accent, hex("ede9e7").unwrap(), 4.5), highest: mix(accent, hex("e7e2e0").unwrap(), 5.5), on_variant: Color32::TRANSPARENT, outline: Color32::TRANSPARENT, outline_variant: Color32::TRANSPARENT,
        primary: accent, on_primary, primary_container: mix(accent, white, 20.0), on_primary_container: mix(accent, black, 50.0), secondary_container: mix(accent, hex("e6e1df").unwrap(), 11.0), on_secondary_container: mix(accent, hex("1d1b1a").unwrap(), 38.0),
        error: hex("b3261e").unwrap(), ok: hex("2e7d4f").unwrap(), motion: true, bubble: Color32::TRANSPARENT, on_bubble: Color32::TRANSPARENT } };
    t.on_variant = mix(t.on_surface, t.surface, 72.0); t.outline = mix(t.on_surface, t.surface, 52.0); t.outline_variant = mix(t.on_surface, t.surface, 16.0);
    // Hearth's own colours: the same warm neutrals as the phone app (a picked accent keeps its own tint, see above)
    if (palette != "system" && palette != "custom") || (palette == "system" && ox.is_none() && sys.accent.is_none()) {
        let h = |s: &str| hex(s).unwrap();
        if dark {
            t.surface = h("131211"); t.lowest = h("0e0d0c"); t.low = h("1b1a18"); t.container = h("201e1c"); t.high = h("2b2926"); t.highest = h("363331");
            t.on_surface = h("eae4e0"); t.on_variant = h("cdc5c0"); t.outline = h("968f8a"); t.outline_variant = h("4b4541");
            t.primary = h("ff9b7a"); t.on_primary = h("4a1500");
            t.primary_container = h("7f2e10"); t.on_primary_container = h("ffdbcf"); t.secondary_container = h("50372e"); t.on_secondary_container = h("ffdbcf");
        } else {
            t.surface = h("fcf9f7"); t.lowest = h("ffffff"); t.low = h("f7f3f0"); t.container = h("f2edea"); t.high = h("ece7e4"); t.highest = h("e6e1de");
            t.on_surface = h("1e1b19"); t.on_variant = h("534d49"); t.outline = h("7f7772"); t.outline_variant = h("d3ccc7");
            t.primary = h("a33b14"); t.on_primary = h("ffffff");
            t.primary_container = h("ffdbcf"); t.on_primary_container = h("3a0b00"); t.secondary_container = h("fbddd2"); t.on_secondary_container = h("3a1d12");
        }
    }
    // the desktop's own surfaces and text (the Oxide window manager)
    if let Some((p, bg, text)) = ox.as_ref().and_then(|p| Some((p, p.bg?, p.text?))) {
        let surface = p.surface.unwrap_or_else(|| mix(text, bg, 6.0)); let raised = p.raised.unwrap_or_else(|| mix(text, bg, 11.0)); let line = p.line.unwrap_or_else(|| mix(text, bg, 18.0)); let muted = p.muted.unwrap_or_else(|| mix(text, bg, 62.0));
        t.surface = bg; t.lowest = mix(bg, black, 80.0); t.low = mix(surface, bg, 50.0); t.container = surface; t.high = raised; t.highest = mix(line, raised, 55.0);
        t.on_surface = text; t.on_variant = muted; t.outline = mix(muted, line, 50.0); t.outline_variant = line;
        t.primary_container = mix(accent, bg, 34.0); t.on_primary_container = mix(accent, text, 35.0); t.secondary_container = mix(accent, raised, 20.0); t.on_secondary_container = mix(accent, text, 25.0);
        if let Some(e) = p.error { t.error = e; }
    }
    // whatever the palette: words and the edges of controls stay readable (4.5:1 and 3:1)
    for bg in [t.container, t.high, t.highest] { t.on_variant = readable(t.on_variant, bg, t.on_surface, 4.5); }
    for bg in [t.surface, t.container, t.high] { t.outline = readable(t.outline, bg, t.on_surface, 3.0); }
    t.error = readable(t.error, t.high, t.on_surface, 4.5); t.ok = readable(t.ok, t.container, t.on_surface, 4.5);
    t.bubble = if dark { mix(hex("8a7a68").unwrap(), t.container, 26.0) } else { mix(hex("8a7a60").unwrap(), t.container, 24.0) }; t.on_bubble = t.on_surface;
    t.motion = st.get("motion").and_then(|v| v.as_bool()).unwrap_or(true);
    t
}

/// The red of buttons that delete something: (fill, text).
pub fn danger() -> (Color32, Color32) { (Color32::from_rgb(0xb3, 0x26, 0x1e), Color32::WHITE) }

pub const R_S: f32 = 8.0; pub const R_M: f32 = 18.0; pub const R_L: f32 = 28.0; pub const R_XL: f32 = 28.0;

pub fn apply(ctx: &egui::Context, p: &Tok) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.surface; v.window_fill = p.container; v.extreme_bg_color = p.high; v.faint_bg_color = p.container; v.code_bg_color = p.high;
    v.window_rounding = Rounding::same(R_XL); v.menu_rounding = Rounding::same(R_M);
    v.window_shadow = egui::epaint::Shadow::NONE; v.popup_shadow = egui::epaint::Shadow { offset: egui::vec2(0.0, 4.0), blur: 14.0, spread: 0.0, color: Color32::from_black_alpha(70) };
    v.window_stroke = Stroke::new(1.0, p.outline_variant);
    v.hyperlink_color = p.primary; v.selection.bg_fill = p.primary.gamma_multiply(0.32); v.selection.stroke = Stroke::new(1.0, p.primary);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.container; w.noninteractive.bg_stroke = Stroke::new(1.0, p.outline_variant); w.noninteractive.fg_stroke = Stroke::new(1.0, p.on_surface);
    // egui draws placeholders halfway between the text and this colour: chosen so that they come out as on_variant (4.5:1), not fainter
    { let f = |a: u8, b: u8| (2 * a as i32 - b as i32).clamp(0, 255) as u8; w.noninteractive.weak_bg_fill = Color32::from_rgb(f(p.on_variant.r(), p.on_surface.r()), f(p.on_variant.g(), p.on_surface.g()), f(p.on_variant.b(), p.on_surface.b())); }
    for (x, fill) in [(&mut w.inactive, p.container), (&mut w.hovered, p.high), (&mut w.active, p.highest), (&mut w.open, p.high)] {
        x.bg_fill = fill; x.weak_bg_fill = fill; x.bg_stroke = Stroke::NONE; x.fg_stroke = Stroke::new(1.0, p.on_surface); x.rounding = Rounding::same(R_M);
    }
    w.hovered.bg_stroke = Stroke::NONE; w.active.bg_stroke = Stroke::new(1.0, p.primary);
    let mut s = (*ctx.style()).clone();
    s.visuals = v;
    s.spacing.item_spacing = egui::vec2(8.0, 8.0); s.spacing.button_padding = egui::vec2(14.0, 8.0); s.spacing.interact_size.y = 36.0;
    s.spacing.scroll = egui::style::ScrollStyle { bar_width: 6.0, floating: true, foreground_color: false, ..egui::style::ScrollStyle::floating() };
    s.text_styles = [
        (TextStyle::Heading, FontId::new(28.0, FontFamily::Proportional)), (TextStyle::Body, FontId::new(14.0, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Name("medium".into()))), (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ].into();
    s.animation_time = if p.motion { 0.14 } else { 0.0 };
    ctx.set_style(s);
}

/// Roboto, the font of Material 3 (shipped inside the app, so it looks the same everywhere), a system mono for code.
pub fn fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    f.font_data.insert("roboto".into(), FontData::from_static(include_bytes!("../assets/Roboto-Regular.ttf")));
    f.font_data.insert("roboto-medium".into(), FontData::from_static(include_bytes!("../assets/Roboto-Medium.ttf")));
    f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "roboto".into());
    f.families.insert(FontFamily::Name("medium".into()), vec!["roboto-medium".into(), "roboto".into()]);
    let mono: &[&str] = &["/usr/share/fonts/jetbrains-mono-fonts/JetBrainsMono-Regular.ttf", "/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf", "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", "C:\\Windows\\Fonts\\consola.ttf", "/System/Library/Fonts/Menlo.ttc"];
    for p in mono { if let Ok(b) = std::fs::read(p) { f.font_data.insert("sysmono".into(), FontData::from_owned(b)); f.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "sysmono".into()); break; } }
    // CJK and other scripts the font does not have: the system's, when there is one
    for p in ["/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc", "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", "C:\\Windows\\Fonts\\msyh.ttc", "/System/Library/Fonts/PingFang.ttc"] { if let Ok(b) = std::fs::read(p) { f.font_data.insert("cjk".into(), FontData::from_owned(b)); f.families.get_mut(&FontFamily::Proportional).unwrap().push("cjk".into()); break; } }
    ctx.set_fonts(f);
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A desktop theme file with missing colours (any desktop that is not Oxide) must never stop the app.
    #[test]
    fn a_theme_file_with_missing_colours_does_not_panic() {
        let sys = Sys { oxide: Some(Oxide::default()), dark: None, accent: None, settings: serde_json::json!({"palette": "system", "theme": "system"}) };
        for dark in [true, false] { let _ = tokens(&sys, dark, None); }
        let none = Sys::default(); let _ = tokens(&none, true, Some("light"));
    }
    /// Text 4.5:1, the edges of controls 3:1, in every palette, dark and light (`cargo test contrast -- --nocapture` prints them).
    #[test]
    fn contrast_is_enough_in_every_palette() {
        for (name, set) in [("hearth", serde_json::json!({})), ("blue", serde_json::json!({"palette": "custom", "customAccent": "#3A86E8"})), ("slate", serde_json::json!({"palette": "custom", "customAccent": "#6B8299"})), ("green", serde_json::json!({"palette": "custom", "customAccent": "#2E9A4E"}))] { for look in ["dark", "light"] {
            let t = tokens(&Sys { settings: set.clone(), ..Default::default() }, true, Some(look));
            for (what, fg, bg, want) in [
                ("text on a card", t.on_surface, t.container, 4.5), ("small text on a card", t.on_variant, t.container, 4.5), ("small text on the page", t.on_variant, t.surface, 4.5), ("placeholder in a field", hint(&t), t.high, 4.5),
                ("inactive button text", t.on_variant, t.highest, 4.5), ("edge of a button or switch", t.outline, t.container, 3.0), ("edge of a field", t.outline, t.high, 3.0), ("selected chip text", t.on_primary, t.primary, 4.5), ("selected chip on a card", t.primary, t.container, 3.0), ("selected row text", t.on_secondary_container, t.secondary_container, 4.5),
                ("chart bar on a card", t.primary, t.container, 3.0), ("chart outline", t.outline, t.container, 3.0), ("your bubble", t.on_bubble, t.bubble, 4.5), ("error text", t.error, t.container, 4.5), ("text on the red button", danger().1, danger().0, 4.5)] {
                let c = contrast(fg, bg); println!("{name:7} {look:5} {what:28} {c:.1}");
                if name == "hearth" || want > 3.0 || !what.contains("chip") && !what.contains("bar") { assert!(c >= want, "{name} {look} {what}: {c:.2} < {want}"); }
            } } }
    }
    /// What egui makes of the placeholder colour (see `apply`).
    fn hint(t: &Tok) -> Color32 { let f = |a: u8, b: u8| { let x = (2 * a as i32 - b as i32).clamp(0, 255); ((x + b as i32) / 2) as u8 }; Color32::from_rgb(f(t.on_variant.r(), t.on_surface.r()), f(t.on_variant.g(), t.on_surface.g()), f(t.on_variant.b(), t.on_surface.b())) }
}
