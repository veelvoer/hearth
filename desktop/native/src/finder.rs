//! "Find a setting": the parts of the settings pages, how well they fit what was typed, and the light on the part you went to.
use eframe::egui::{self, vec2, Id, Rect, Rounding, Stroke, Ui};
use crate::theme::Tok;

/// (page, the title it has there, other words people use for it)
pub const PARTS: [(&str, &str, &str); 41] = [
    ("devices", "Connect your phone", "qr code scan pair mobile android"), ("devices", "Sync", "projects chats files same"), ("devices", "Your devices", "computers"), ("devices", "Your servers", "add server address key vps"),
    ("devices", "Devices with access", "remove revoke lost phone who"), ("devices", "Limited keys", "guest share friend restrict"),
    ("look", "Colors", "design appearance look style theme colours dark light"), ("look", "Mode", "dark light theme design"), ("look", "Accent color", "colour palette design theme"),
    ("look", "Text size", "bigger smaller font zoom letters"), ("look", "Width of the chat", "wide full window column"), ("look", "Send with Ctrl+Enter", "enter key new line"), ("look", "Glass dock", "bar tabs side rail menu navigation transparent blur places"), ("look", "Animations", "motion movement slow lag"), ("look", "Start when I log in", "startup boot autostart"),
    ("notifications", "Alerts", "warning threshold usage limit percent"), ("notifications", "Session reset", "new session fresh limit"), ("notifications", "Notifications", "message done question ok popup"), ("notifications", "Also while the app is open", "focus"),
    ("safety", "Safety", "budget limit money"), ("safety", "Plain language", "simple words easy"), ("safety", "A plan with every task", "steps checklist"), ("safety", "Snapshot before every run", "undo restore"), ("safety", "Nightly backup of the chats", "save restore copy"), ("safety", "Never allow", "block forbid rules command deny"), ("safety", "Guard against hidden orders", "prompt injection attack web page mail trick"),
    ("routines", "Routines", "schedule automatic every day cron"), ("routines", "What Claude remembers", "memory notes"), ("updates", "Updates", "version new install"),
    ("help", "Support", "contact email bug question idea"), ("help", "Keys", "keyboard shortcuts hotkeys ctrl"),
    ("server", "Server memory", "ram slow"), ("server", "When your usage runs out", "continue limit reached resume"), ("server", "Health check", "doctor problem broken diagnose"),
    ("tools", "Add a tool for Claude", "github calendar mail catalog mcp"), ("tools", "Tools (MCP servers)", "custom connect url"), ("keys", "Server permissions", "root bypass full auto folder"), ("keys", "API keys", "anthropic token secret money"),
    ("mods", "Mods", "design add-on change theme own custom"), ("mods", "Mod maker (AI)", "design create make own custom"), ("phone", "Phone mods", "design mobile android app"),
];

fn words(s: &str) -> Vec<String> { s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_string()).collect() }
/// In how many letters two words differ; the second may go on.
fn off(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().take(a.chars().count() + 1).collect()); let mut row: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() { let mut n = vec![i; b.len() + 1]; for j in 1..=b.len() { n[j] = (n[j - 1] + 1).min(row[j] + 1).min(row[j - 1] + usize::from(a[i - 1] != b[j - 1])); } row = n; }
    row.into_iter().min().unwrap_or(99)
}
/// How well a name and its words fit what was typed (0 is best, None is not at all). Every word has to fit; a typing mistake is forgiven.
pub fn fits(typed: &str, title: &str, other: &str) -> Option<usize> {
    let ask = words(typed); if ask.is_empty() { return None; } let (t, w) = (words(title), words(other)); let mut sum = 0;
    for a in &ask { let n = a.chars().count();
        sum += if t.first().map(|x| x.starts_with(a)).unwrap_or(false) { 0 } else if t.iter().any(|x| x.starts_with(a)) { 1 } else if w.iter().any(|x| x.starts_with(a)) { 2 }
            else if n >= 3 && t.iter().chain(&w).any(|x| x.contains(a.as_str())) { 3 } else if n >= 4 && t.iter().chain(&w).any(|x| off(a, x) <= n / 4) { 5 } else { return None }; }
    Some(sum)
}
/// What fits: (page, the part or nothing for the whole page). A page that fits by another word opens at its best part.
pub fn find(q: &str, pages: &[(String, &str, &str, &str, &str)]) -> Vec<(String, Option<&'static str>, Option<&'static str>)> {
    let parts: Vec<(usize, usize)> = PARTS.iter().enumerate().filter_map(|(i, p)| fits(q, p.1, p.2).map(|n| (n * 2 + 1, i))).filter(|(_, i)| pages.iter().any(|p| p.0 == PARTS[*i].0)).collect();
    let mut out: Vec<(usize, String, Option<&'static str>, Option<&'static str>)> = parts.iter().map(|(n, i)| (*n, PARTS[*i].0.to_string(), Some(PARTS[*i].1), Some(PARTS[*i].1))).collect();
    for p in pages {
        let by_name = fits(q, p.2, ""); let Some(n) = by_name.or_else(|| fits(q, p.2, p.4).map(|n| n + 1)) else { continue };
        let best = if by_name.is_some() { None } else { parts.iter().filter(|(_, i)| PARTS[*i].0 == p.0).min_by_key(|(n, _)| *n).map(|(_, i)| PARTS[*i].1) };
        out.push((n * 2, p.0.clone(), None, best));
    }
    out.sort_by_key(|x| x.0);
    // a part with the same name as its page ("Updates", "Mods") is there once
    let whole: Vec<(String, &str)> = out.iter().filter(|x| x.2.is_none()).filter_map(|x| pages.iter().find(|p| p.0 == x.1).map(|p| (x.1.clone(), p.2))).collect();
    out.retain(|x| x.2.map(|t| !whole.iter().any(|(id, n)| *id == x.1 && *n == t)).unwrap_or(true));
    out.into_iter().take(14).map(|x| (x.1, x.2, x.3)).collect()
}

fn key() -> Id { Id::new("spot") }
/// From now on the part with this title lights up when it is drawn.
pub fn aim(ctx: &egui::Context, title: &str) { let now = ctx.input(|i| i.time); ctx.data_mut(|d| { d.insert_temp(key(), (title.to_lowercase(), now, -1.0f64)); }); }
/// Is this the part? Scrolls to it the first moments, and says how bright it is now.
fn light(ui: &mut Ui, rect: Rect, title: &str, seek: bool) -> f32 {
    let Some((want, set, mut at)) = ui.ctx().data(|d| d.get_temp::<(String, f64, f64)>(key())) else { return 0.0 };
    if !title.to_lowercase().starts_with(&want) { return 0.0; }
    let now = ui.input(|i| i.time);
    if at < 0.0 { if now - set > 8.0 { ui.ctx().data_mut(|d| d.remove::<(String, f64, f64)>(key())); return 0.0; } at = now; ui.ctx().data_mut(|d| d.insert_temp(key(), (want, set, at))); }
    let el = (now - at) as f32; if el > 3.2 { ui.ctx().data_mut(|d| d.remove::<(String, f64, f64)>(key())); return 0.0; }
    if seek && el < 0.6 { ui.scroll_to_rect(rect.expand2(vec2(0.0, 40.0)), if rect.height() < 200.0 { Some(egui::Align::Center) } else { Some(egui::Align::Min) }); }
    if el < 0.25 || el > 2.3 { ui.ctx().request_repaint(); } else { ui.ctx().request_repaint_after(std::time::Duration::from_secs_f32(2.31 - el)); }
    (el / 0.25).min(1.0) * (1.0 - ((el - 2.3) / 0.9).clamp(0.0, 1.0))
}
/// A card's heading: when it is the part you searched for, its whole card lights up.
pub fn head(ui: &mut Ui, rect: Rect, title: &str) { let a = light(ui, rect, title, true); if a > 0.0 { ui.ctx().data_mut(|d| d.insert_temp(Id::new("lit_card"), a)); } }
pub fn card(ui: &Ui) -> f32 { ui.ctx().data_mut(|d| { let a = d.get_temp::<f32>(Id::new("lit_card")).unwrap_or(0.0); if a > 0.0 { d.remove::<f32>(Id::new("lit_card")); } a }) }
/// Lights up this place when it is the part you searched for.
pub fn spot(ui: &mut Ui, t: &Tok, rect: Rect, title: &str) {
    let a = light(ui, rect, title, true); if a <= 0.0 { return; }
    let r = rect.expand2(vec2(8.0, 5.0)); let p = ui.painter(); p.rect(r, Rounding::same(12.0), t.primary.gamma_multiply(0.14 * a), Stroke::new(2.0, t.primary.gamma_multiply(a)));
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pages() -> Vec<(String, &'static str, &'static str, &'static str, &'static str)> { crate::settings::NAV.iter().map(|x| (x.0.to_string(), x.1, x.2, x.3, x.4)).collect() }
    #[test] fn finds_the_part_and_not_only_the_page() {
        let r = find("design", &pages()); assert!(r.iter().any(|x| x.0 == "look" && x.1 == Some("Colors")), "{r:?}"); assert!(r.iter().any(|x| x.0 == "look" && x.1.is_none() && x.2 == Some("Colors")), "{r:?}");
        assert_eq!(r.iter().filter(|x| x.0 == "mods" && x.1 != Some("Mod maker (AI)")).count(), 1, "{r:?}");
        assert_eq!(find("text size", &pages())[0].1, Some("Text size")); assert_eq!(find("appeariance", &pages())[0].0, "look"); assert_eq!(find("dark", &pages())[0].0, "look"); assert!(find("qwzx", &pages()).is_empty()); assert!(find("  ", &pages()).is_empty());
    }
    #[test] fn every_part_is_really_on_a_page() {   // a title that changes in the code has to change here too
        let code: String = ["settings.rs", "settings2.rs", "settings3.rs", "settings4.rs", "settings5.rs", "settings6.rs", "phone.rs", "mcpui.rs"].iter().map(|f| std::fs::read_to_string(format!("{}/src/{f}", env!("CARGO_MANIFEST_DIR"))).unwrap()).collect();
        for p in PARTS { assert!(code.contains(&format!("\"{}\"", p.1)), "{} is not in the settings pages", p.1); assert!(pages().iter().any(|x| x.0 == p.0), "{}", p.0); }
    }
}
