//! One set of colours (dark first, light too), the spacing scale and the fonts. Nothing else in the app picks a colour.
use eframe::egui::{self, Color32, FontData, FontDefinitions, FontFamily, FontId, Rounding, Stroke, TextStyle};

#[derive(Clone, Copy, PartialEq)]
pub struct Pal { pub dark: bool, pub bg: Color32, pub card: Color32, pub card2: Color32, pub ink: Color32, pub muted: Color32, pub line: Color32, pub accent: Color32, pub on_accent: Color32, pub ok: Color32, pub err: Color32 }

pub const ACCENTS: [(&str, [u8; 3]); 6] = [("Clay", [217, 119, 87]), ("Ocean", [90, 169, 245]), ("Forest", [111, 207, 127]), ("Grape", [185, 140, 240]), ("Rose", [242, 123, 160]), ("Mono", [200, 200, 200])];
fn rgb(c: [u8; 3]) -> Color32 { Color32::from_rgb(c[0], c[1], c[2]) }

pub fn pal(dark: bool, accent: usize) -> Pal {
    let a = rgb(ACCENTS[accent.min(ACCENTS.len() - 1)].1);
    let lum = (a.r() as f32 * 0.299 + a.g() as f32 * 0.587 + a.b() as f32 * 0.114) / 255.0;
    let on = if lum > 0.62 { Color32::from_rgb(27, 26, 25) } else { Color32::WHITE };
    if dark { Pal { dark, bg: Color32::from_rgb(27, 26, 25), card: Color32::from_rgb(37, 36, 34), card2: Color32::from_rgb(46, 44, 41), ink: Color32::from_rgb(244, 242, 236), muted: Color32::from_rgb(154, 150, 140), line: Color32::from_rgb(52, 50, 46), accent: a, on_accent: on, ok: Color32::from_rgb(76, 175, 125), err: Color32::from_rgb(229, 72, 77) } }
    else { Pal { dark, bg: Color32::from_rgb(240, 237, 230), card: Color32::from_rgb(251, 250, 246), card2: Color32::from_rgb(232, 228, 219), ink: Color32::from_rgb(38, 36, 33), muted: Color32::from_rgb(110, 105, 96), line: Color32::from_rgb(221, 216, 205), accent: a, on_accent: on, ok: Color32::from_rgb(46, 140, 95), err: Color32::from_rgb(200, 50, 55) } }
}

pub fn apply(ctx: &egui::Context, p: &Pal) {
    let mut v = if p.dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg; v.window_fill = p.card; v.extreme_bg_color = p.card; v.faint_bg_color = p.card; v.code_bg_color = p.card2;
    v.window_rounding = Rounding::same(14.0); v.menu_rounding = Rounding::same(12.0);
    v.window_shadow = egui::epaint::Shadow::NONE; v.popup_shadow = egui::epaint::Shadow::NONE;
    v.window_stroke = Stroke::new(1.0, p.line);
    v.hyperlink_color = p.accent; v.selection.bg_fill = p.accent.gamma_multiply(0.35); v.selection.stroke = Stroke::new(1.0, p.accent);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.card; w.noninteractive.bg_stroke = Stroke::new(1.0, p.line); w.noninteractive.fg_stroke = Stroke::new(1.0, p.ink);
    for (x, fill) in [(&mut w.inactive, p.card), (&mut w.hovered, p.card2), (&mut w.active, p.card2), (&mut w.open, p.card2)] {
        x.bg_fill = fill; x.weak_bg_fill = fill; x.bg_stroke = Stroke::new(1.0, p.line); x.fg_stroke = Stroke::new(1.0, p.ink); x.rounding = Rounding::same(10.0);
    }
    w.hovered.bg_stroke = Stroke::new(1.0, p.muted.gamma_multiply(0.6)); w.active.bg_stroke = Stroke::new(1.0, p.accent);
    let mut s = (*ctx.style()).clone();
    s.visuals = v;
    s.spacing.item_spacing = egui::vec2(8.0, 8.0); s.spacing.button_padding = egui::vec2(12.0, 7.0); s.spacing.interact_size.y = 32.0;
    s.spacing.scroll = egui::style::ScrollStyle { bar_width: 8.0, floating: true, foreground_color: false, ..egui::style::ScrollStyle::floating() };
    s.text_styles = [
        (TextStyle::Heading, FontId::new(22.0, FontFamily::Proportional)), (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(14.0, FontFamily::Proportional)), (TextStyle::Small, FontId::new(12.0, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, FontFamily::Monospace)),
    ].into();
    s.animation_time = 0.12;
    ctx.set_style(s);
}

/// A readable sans from the system when there is one (the built-in font is small and thin); the built-in one otherwise.
pub fn fonts(ctx: &egui::Context) {
    let mut f = FontDefinitions::default();
    let candidates: &[&str] = &[
        "/usr/share/fonts/inter/Inter-Regular.otf", "/usr/share/fonts/inter-fonts/Inter-Regular.otf", "/usr/share/fonts/truetype/inter/Inter-Regular.ttf", "/usr/share/fonts/rsms-inter-fonts/Inter-Regular.otf",
        "/usr/share/fonts/google-noto/NotoSans-Regular.ttf", "/usr/share/fonts/noto/NotoSans-Regular.ttf", "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", "/usr/share/fonts/opentelemetry/x", "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/cantarell/Cantarell-VF.otf", "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf", "/System/Library/Fonts/SFNS.ttf", "/Library/Fonts/Arial.ttf",
    ];
    for p in candidates { if let Ok(b) = std::fs::read(p) { f.font_data.insert("sys".into(), FontData::from_owned(b)); f.families.get_mut(&FontFamily::Proportional).unwrap().insert(0, "sys".into()); break; } }
    let mono: &[&str] = &["/usr/share/fonts/jetbrains-mono-fonts/JetBrainsMono-Regular.ttf", "/usr/share/fonts/liberation-mono/LiberationMono-Regular.ttf", "/usr/share/fonts/dejavu-sans-mono-fonts/DejaVuSansMono.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", "C:\\Windows\\Fonts\\consola.ttf"];
    for p in mono { if let Ok(b) = std::fs::read(p) { f.font_data.insert("sysmono".into(), FontData::from_owned(b)); f.families.get_mut(&FontFamily::Monospace).unwrap().insert(0, "sysmono".into()); break; } }
    ctx.set_fonts(f);
}
