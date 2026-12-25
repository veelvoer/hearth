//! Home: the same page as in the web-based app, card by card.
use crate::api::{self, arr, b, n, s};
use crate::app::App;
use crate::pages::page;
use crate::svg;
use crate::theme::{self, Tok, R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align, Color32, Id, Layout, Margin, RichText, Rounding, Sense, Ui};
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

const RANGES: [(u32, &str); 6] = [(1, "Today"), (7, "7 days"), (14, "14 days"), (30, "30 days"), (90, "90 days"), (0, "All time")];
const FAM: [(&str, &str); 4] = [("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku"), ("other", "Other")];
const WD_FULL: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
fn now_ms() -> f64 { chrono::Utc::now().timestamp_millis() as f64 }
/// Four colours that stay apart from each other and from the card (3:1), dark and light.
fn fam_color(t: &Tok, k: &str) -> Color32 { let c = match (k, t.dark) { ("opus", _) => t.primary, ("sonnet", true) => Color32::from_rgb(217, 164, 65), ("sonnet", false) => Color32::from_rgb(168, 116, 16), ("haiku", true) => Color32::from_rgb(106, 155, 204), ("haiku", false) => Color32::from_rgb(62, 112, 163), (_, true) => Color32::from_rgb(156, 154, 146), _ => Color32::from_rgb(118, 113, 102) }; theme::readable(c, t.container, t.on_surface, 3.0) }
/// "$0.27": always cents, the same way everywhere.
pub fn money(v: f64) -> String { if v >= 100.0 { format!("${}", v.round() as i64) } else if v > 0.0 && v < 0.005 { "under $0.01".into() } else { format!("${v:.2}") } }
fn fmt_n(v: f64) -> String { if v >= 1e9 { format!("{:.1}B", v / 1e9) } else if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e3 { format!("{:.0}k", v / 1e3) } else { format!("{}", v.round() as i64) } }
fn fmt_big(v: f64) -> String { if v >= 1e9 { format!("{:.1}B", v / 1e9) } else if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e3 { format!("{:.1}k", v / 1e3) } else { format!("{}", v.round() as i64) } }
fn dur_ms(ms: f64) -> String { let m = (ms / 60000.0).max(0.0) as i64; if m < 60 { format!("{m}m") } else if m < 1440 { format!("{}h {}m", m / 60, m % 60) } else { format!("{}d {}h", m / 1440, (m % 1440) / 60) } }
fn at_time(ms: f64, week: bool) -> String { ui::time_of(ms, week) }
fn greeting() -> &'static str { let h = chrono::Local::now().format("%H").to_string().parse::<u32>().unwrap_or(12); if h < 5 { "Late night" } else if h < 12 { "Good morning" } else if h < 18 { "Good afternoon" } else { "Good evening" } }

/// 1 .. n columns of the given widths (stacked when the page is narrow).
fn grid(ui: &mut Ui, widths: &[f32], f: impl FnMut(&mut Ui, usize)) { grid_h(ui, widths, &[], f) }
/// The same; the columns marked in `hide` are left out (a mod hid them) and the rest share the width.
fn grid_h(ui: &mut Ui, widths: &[f32], hide: &[bool], mut f: impl FnMut(&mut Ui, usize)) {
    let keep: Vec<usize> = (0..widths.len()).filter(|i| !hide.get(*i).copied().unwrap_or(false)).collect(); if keep.is_empty() { return; }
    let widths: Vec<f32> = keep.iter().map(|i| widths[*i]).collect(); let widths = &widths[..]; let mut f = |ui: &mut Ui, j: usize| f(ui, keep[j]);
    let total = ui.available_width(); let sum: f32 = widths.iter().sum(); let cnt = widths.len(); let gap = 14.0;
    if total < 720.0 && cnt > 1 { for i in 0..cnt { f(ui, i); ui.add_space(gap); } return; }
    let usable = total - gap * (cnt as f32 - 1.0);
    ui.horizontal_top(|ui| { ui.spacing_mut().item_spacing.x = gap; for i in 0..cnt { ui.vertical(|ui| { ui.set_width(usable * widths[i] / sum); f(ui, i); }); } });
    ui.add_space(gap);
}
/// What a beta feature says about the period: (value, small line).
pub fn fun_line(id: &str, r: &Value) -> Option<(String, String)> {
    let t = &r["totals"]; if !t.is_object() { return None; } let out = n(t, "out"); let days: &[Value] = r["days"].as_array().map(|a| &a[..]).unwrap_or(&[]); let cost = n(t, "cost");
    let hm = |h: f64| if h < 1.0 { format!("{} min", (h * 60.0).round() as i64) } else { format!("{h:.1} hours") };
    match id {
        "water" => (out > 0.0).then(|| { let ml = out / 1000.0 * 2.0; (format!("≈ {}", if ml < 1000.0 { format!("{} ml", ml.round() as i64) } else { format!("{:.1} L", ml / 1000.0) }), "A rough guess: about 2 ml per 1,000 tokens written".into()) }),
        "energy" => (out > 0.0).then(|| { let wh = out / 1000.0 * 0.3; (format!("≈ {}", if wh < 1000.0 { format!("{} Wh", wh.round() as i64) } else { format!("{:.1} kWh", wh / 1000.0) }), format!("About {:.1} phone charges", wh / 15.0)) }),
        "coffee" => (cost > 0.0).then(|| (format!("≈ {} cups", (cost / 4.0).round() as i64), format!("At API prices of ${}, a coffee at $4", cost.round() as i64))),
        "words" => (out > 0.0).then(|| (format!("≈ {} words", fmt_big(out * 0.75)), format!("About {} book pages", (out * 0.75 / 300.0).round() as i64))),
        "streak" => Some((format!("{} day{}", n(t, "currentStreak") as i64, if n(t, "currentStreak") == 1.0 { "" } else { "s" }), format!("Best streak: {} days", n(t, "longestStreak") as i64))),
        "favorite" => (!s(r, "favorite").is_empty()).then(|| (s(r, "favorite"), "Did most of your work".into())),
        "busiest" => days.iter().max_by(|a, c| n(a, "tokens").partial_cmp(&n(c, "tokens")).unwrap()).filter(|d| n(d, "tokens") > 0.0).map(|d| (s(d, "date"), format!("{} tokens that day", fmt_big(n(d, "tokens"))))),
        "weekend" => { let (mut we, mut all) = (0.0, 0.0); for d in days { all += n(d, "tokens"); if let Ok(dt) = chrono::NaiveDate::parse_from_str(&s(d, "date"), "%Y-%m-%d") { use chrono::Datelike; let w = dt.weekday().num_days_from_sunday(); if w == 0 || w == 6 { we += n(d, "tokens"); } } } (all > 0.0).then(|| (format!("{}%", (we / all * 100.0).round() as i64), "Of your work is on a Saturday or Sunday".into())) }
        "longest" => { let m = (n(t, "longestSessionMs") / 60000.0).round() as i64; (m > 0).then(|| (if m >= 60 { format!("{}h {}m", m / 60, m % 60) } else { format!("{m}m") }, "Your longest session in one go".into())) }
        "co2" => (out > 0.0).then(|| { let g = out / 1000.0 * 0.3 * 0.4; (format!("≈ {}", if g < 1000.0 { format!("{} g", g.round() as i64) } else { format!("{:.1} kg", g / 1000.0) }), format!("Like driving {} meters in a car", (g / 0.12).round() as i64)) }),
        "timesaved" => (out > 0.0).then(|| (format!("≈ {}", hm(out * 0.75 / 40.0 / 60.0)), "Of typing, at 40 words a minute".into())),
        "bulb" => (out > 0.0).then(|| (format!("≈ {}", hm(out / 1000.0 * 0.3 / 10.0)), "Of a 10 watt LED bulb".into())),
        "bottles" => (out > 0.0).then(|| (format!("≈ {:.1} bottles", out / 1000.0 * 2.0 / 500.0), "Of half a litre each".into())),
        "pizza" => (cost > 0.0).then(|| (format!("≈ {:.1} pizzas", cost / 15.0), "At $15 a pizza".into())),
        "perprompt" => (n(t, "prompts") > 0.0 && cost > 0.0).then(|| (format!("${:.2}", cost / n(t, "prompts")), "Per prompt, on average, at API prices".into())),
        "cache" => (n(t, "cacheSaved") > 0.0).then(|| (format!("${}", n(t, "cacheSaved").round() as i64), "Saved by caching, at API prices".into())),
        _ => None,
    }
}

impl App {
    fn hr(&self) -> u32 { self.setting("homeRange").as_u64().map(|v| v as u32).filter(|v| RANGES.iter().any(|r| r.0 == *v)).unwrap_or(30) }
    fn range_label(&self) -> String { RANGES.iter().find(|r| r.0 == self.hr()).map(|r| r.1.to_lowercase()).unwrap_or_default() }

    pub fn home_page(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.mod_slot(ui, "home");
        self.api.range.store(self.hr(), Ordering::Relaxed);
        let (stats, stats2, recap, report, usage, plan_d, hist) = (self.d("stats"), self.d("stats2"), self.d("recap"), self.d("report"), self.d("usage"), self.d("weekplan"), self.d("history"));
        let (online, sessions, plan_name) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.online, st.sessions.clone(), st.plan_name.clone()) };
        let hr = self.hr(); let label = self.range_label();
        ui::lap("before");
        let hidden: Vec<String> = self.nm_s("home-hide").map(|v| v.split(',').map(|x| x.trim().to_string()).collect()).unwrap_or_default();
        let hid = |k: &str| hidden.iter().any(|x| x == k);
        if let Ok(v) = self.val("test_scroll").parse::<f32>() { self.form.remove("test_scroll"); ui.ctx().data_mut(|d| d.insert_temp(Id::new("test_scroll"), v)); }
        page(ui, "home", |ui| {
            ui::lap("page");
            // last week at a glance, on Monday and Tuesday
            let wd = chrono::Local::now().format("%u").to_string().parse::<u32>().unwrap_or(0);
            let wk = chrono::Local::now().format("%G-%V").to_string();
            if (wd == 1 || wd == 2) && recap.is_object() && !b(&recap, "empty") && self.setting("recapClosed").as_str() != Some(&wk) {
                ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
                    ui::row2(ui, 90.0, |ui| { ui.label(ui::label_m(&t, "Your last 7 days", 13.5).color(t.on_variant)); ui.add_space(6.0);
                        ui.label(RichText::new(format!("You used Claude on {} days: {} prompts in {} chats.", n(&recap, "activeDays") as i64, n(&recap, "prompts") as i64, n(&recap, "sessions") as i64)).size(15.0).color(t.on_surface));
                        let busiest = chrono::NaiveDate::parse_from_str(&s(&recap["busiest"], "date"), "%Y-%m-%d").map(|d| d.format("%A").to_string()).unwrap_or_default();
                        ui.label(ui::muted(&t, &format!("Busiest day: {busiest} · mostly {} · Worth about ${} at API prices. Streak: {} days.", s(&recap, "favorite"), n(&recap, "cost").round() as i64, n(&recap, "streak") as i64), 13.0)); },
                        |ui| { if ui::button(ui, &t, "Close", Kind::Outlined, true).clicked() { self.set_setting("recapClosed", json!(wk.clone())); } });
                }); ui.add_space(14.0);
            }
            ui::lap("recap");
            // greeting
            let sess_n = sessions.len(); let _ = sess_n;
            ui::row2(ui, 120.0, |ui| {
                let g = if self.flag("hello", false) { hello_word() } else { format!("{}.", greeting()) };
                ui.label(RichText::new(g).font(ui::medium(38.0)).color(t.on_surface));
                ui.label(RichText::new(format!("{}{}", chrono::Local::now().format("%A, %B %-d"), if plan_name.is_empty() { String::new() } else { format!("  ·  Claude {plan_name}") }) + (if usage["at"].is_number() { format!("  ·  updated {}", ui::ago_long(n(&usage, "at"))) } else { String::new() }).as_str()).size(14.5).color(t.on_variant));
            }, |ui| { if ui::icon_text(ui, &t, "refresh_cw", "Refresh", false).clicked() { let a = self.api.clone(); std::thread::spawn(move || { a.load_usage(); a.load_home(); }); } });
            if !online { ui.add_space(8.0); ui.horizontal_wrapped(|ui| {
                { let (r, _) = ui.allocate_exact_size(vec2(160.0, 26.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(13.0), t.high); ui.painter().circle_filled(pos2(r.left() + 14.0, r.center().y), 4.0, Color32::from_rgb(217, 164, 65)); ui.painter().text(pos2(r.left() + 26.0, r.center().y), egui::Align2::LEFT_CENTER, "Server unreachable", egui::FontId::proportional(12.5), t.on_surface); }
            }); }
            ui.add_space(10.0);
            // the first time there is nothing to count: say what comes here instead of a page of zeros
            if stats.is_object() && n(&stats["totals"], "messages") == 0.0 && n(&stats["totals"], "prompts") == 0.0 && sessions.is_empty() && usage["session"].is_null() {
                ui.add_space(20.0);
                ui::card(ui, &t, t.container, R_L, 28.0, |ui| { ui.set_width(ui.available_width());
                    ui.label(RichText::new("Here you see how much of your plan you use").font(ui::medium(22.0)).color(t.on_surface)); ui.add_space(6.0);
                    ui.add(egui::Label::new(ui::muted(&t, "How full this session and this week are, when they start again, and what you did with Claude. It fills up by itself after your first chat.", 14.0)).wrap()); ui.add_space(14.0);
                    ui.horizontal(|ui| { if ui::button(ui, &t, "Start your first chat", Kind::Filled, true).clicked() { self.start_new_chat(); } if ui::button(ui, &t, "Connect your phone", Kind::Outlined, true).clicked() { self.tab = crate::app::Tab::Settings; self.goto_setting("devices"); } });
                });
                return;
            }
            ui.horizontal_wrapped(|ui| { ui.label(ui::muted(&t, "Show", 12.5)); for (v, l) in RANGES { if ui::chip(ui, &t, l, hr == v).clicked() { self.set_setting("homeRange", json!(v)); self.api.range.store(v, Ordering::Relaxed); let a = self.api.clone(); std::thread::spawn(move || a.load_home()); } } });
            ui.add_space(14.0);
            ui::lap("greeting+chips");
            // the two limits
            let (sess, week) = (limit_of(&usage["session"]), limit_of(&usage["week"]));
            grid(ui, &[1.0, 1.0], |ui, i| { if i == 0 { self.limit_panel(ui, "Session", &sess, 5.0 * 3600e3, &Value::Null); } else { self.limit_panel(ui, "Week", &week, 7.0 * 86400e3, &usage); } });
            ui::lap("limits");
            // the week, day by day
            if !hid("week") { self.week_plan(ui, &plan_d); ui.add_space(14.0); }
            ui::lap("weekplan");
            // usage and cost
            if !hid("usage") { self.usage_cost(ui, &report, &label); ui.add_space(14.0); }
            if !stats.is_object() || stats["_error"].is_string() { ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::muted(&t, if stats["_error"].is_string() { "The server could not be reached." } else { "Reading your Claude Code activity…" }, 13.0)); }); return; }
            ui::lap("usage cost");
            // numbers
            ui::lap("c0");
            let days: &[Value] = stats["days"].as_array().map(|a| &a[..]).unwrap_or(&[]);
            ui::lap("c1-days");
            let inr: Vec<&Value> = if hr == 0 { days.iter().collect() } else { days.iter().rev().take(hr as usize).rev().collect() };
            let prev: &[Value] = { let d2: &[Value] = stats2["days"].as_array().map(|a| &a[..]).unwrap_or(&[]); if hr > 0 && d2.len() > days.len().min(hr as usize) { &d2[..d2.len().saturating_sub(hr as usize)] } else { &[] } };
            ui::lap("c2-prev");
            let work = |d: &Value| n(d, "in") + n(d, "out") + n(d, "cw");
            let sum = |l: &[&Value], f: &dyn Fn(&Value) -> f64| l.iter().map(|d| f(d)).sum::<f64>();
            let (tt, cr) = (sum(&inr, &work), sum(&inr, &|d| n(d, "cr"))); let fresh = sum(&inr, &|d| n(d, "in") + n(d, "cw"));
            let (msgs, sess_c) = (sum(&inr, &|d| n(d, "msgs")), sum(&inr, &|d| n(d, "sessions")));
            let pv: Vec<&Value> = prev.iter().collect();
            let (pt, pm, ps) = (sum(&pv, &work), sum(&pv, &|d| n(d, "msgs")), sum(&pv, &|d| n(d, "sessions")));
            let per = if hr == 1 { "today".to_string() } else { format!("· {label}") }; let vs = if hr == 1 { "vs yesterday".to_string() } else { format!("vs the {label} before") };
            ui::lap("kpi-calc");
            let live = sessions.iter().filter(|x| x.live).count();
            let dl = |a: f64, p: f64| if p > 0.0 { Some((a - p) / p * 100.0) } else { None };
            let tiles = [(format!("Tokens {per}"), (tt, 0u8), format!("{} written · {} cached reads", fmt_n(sum(&inr, &|d| n(d, "out"))), fmt_n(cr)), dl(tt, pt)),
                (format!("Messages {per}"), (msgs, 1u8), if pv.is_empty() { String::new() } else { format!("{} {vs}", pm as i64) }, dl(msgs, pm)),
                (format!("Sessions {per}"), (sess_c, 1u8), format!("{live} open right now"), dl(sess_c, ps)),
                ("Cache hit rate".to_string(), (if cr + fresh > 0.0 { (cr / (cr + fresh) * 100.0).round() } else { -1.0 }, 2u8), "Higher is cheaper".to_string(), None)];
            ui::lap("kpi-tiles-built");
            let w = ui.available_width(); let cols = if w >= 720.0 { 4 } else { 2 };
            if !hid("numbers") {
            for chunk in tiles.chunks(cols) { ui.columns(cols, |c| for (i, (lab, v, sub, d)) in chunk.iter().enumerate() { ui::card(&mut c[i], &t, t.low, R_M, 16.0, |ui| { ui.set_width(ui.available_width());
                let shown = ui::count(ui, Id::new(("kpi", lab.as_str())), v.0, t.motion); let txt = match v.1 { 0 => fmt_n(shown), 1 => format!("{}", shown.round() as i64), _ => if v.0 < 0.0 { "–".into() } else { format!("{}%", shown.round() as i64) } };
                ui.label(ui::muted(&t, lab, 12.5)); ui.label(RichText::new(txt).font(ui::medium(32.0)).color(t.on_surface));
                ui.horizontal_wrapped(|ui| { ui.label(ui::muted(&t, sub, 12.0)); if let Some(d) = d { ui.label(RichText::new(format!("{} {}% {}", if *d > 0.0 { "+" } else { "-" }, d.abs().round() as i64, if hr == 1 { "vs yesterday" } else { "vs before" })).size(12.0).color(if *d > 0.0 { t.ok } else { t.error })); } }); }); }); ui.add_space(12.0); }
            }
            ui::lap("kpis");
            // fun facts (beta)
            if self.flag("betaUnlocked", false) && !hid("fun") {
                let on = self.setting("betaOn"); let on = on.as_object().cloned().unwrap_or_default();
                let lines: Vec<(String, (String, String), String)> = crate::settings::FUN_FEATURES.iter().filter(|f| on.get(f.0).and_then(|x| x.as_bool()).unwrap_or(false)).filter_map(|f| fun_line(f.0, &report).map(|l| (f.1.to_string(), l, f.0.to_string()))).collect();
                if !lines.is_empty() { ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, &format!("Fun facts · {label}"), 13.5).color(t.on_variant)); ui.add_space(8.0);
                    let cols = if ui.available_width() >= 700.0 { 4 } else { 2 };
                    for chunk in lines.chunks(cols) { ui.columns(cols, |c| for (i, (title, (v, sub), id)) in chunk.iter().enumerate() { ui::card(&mut c[i], &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                        let (r, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover()); ui.painter().circle_filled(r.center(), 14.0, t.primary_container); svg::icon(ui.painter(), crate::settings::fun_icon(id), r.center(), 16.0, t.on_primary_container);
                        ui.label(RichText::new(v).font(ui::medium(20.0)).color(t.on_surface)); ui.label(ui::label_m(&t, title, 13.0)); ui.label(ui::muted(&t, sub, 11.5)); }); }); ui.add_space(8.0); } }); ui.add_space(14.0); }
                if self.flag("pep", false) { ui.label(ui::muted(&t, pep_line(), 14.0)); ui.add_space(12.0); }
            }
            ui::lap("fun");
            // charts
            let shown: Vec<Value> = if hr == 0 { days.iter().rev().take(90).rev().cloned().collect() } else if hr == 1 { let d2 = arr(&stats2["days"]); if d2.is_empty() { inr.iter().map(|d| (*d).clone()).collect() } else { d2 } } else { inr.iter().map(|d| (*d).clone()).collect() };
            grid_h(ui, &[3.0, 2.0], &[hid("charts"), hid("charts")], |ui, i| { if i == 0 { self.tokens_chart(ui, &shown, &stats, &label, hr); } else { self.spark_chart(ui, &hist); } });
            ui::lap("charts");
            grid_h(ui, &[3.0, 2.0], &[hid("heatmap"), hid("projects")], |ui, i| { if i == 0 { ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::label_m(&t, &format!("When you work with Claude · {label}"), 13.5).color(t.on_variant)); ui.add_space(10.0); self.heatmap(ui, &stats["heat"]); }); }
                else { self.bar_card(ui, &format!("Top projects · {label}"), arr(&stats["projects"]).iter().take(6).map(|p| (s(p, "cwd").trim_end_matches('/').rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"), n(p, "tokens"), None)).collect(), false); } });
            grid_h(ui, &[1.0, 1.0], &[hid("models"), hid("tools")], |ui, i| { if i == 0 {
                let m: Vec<(String, f64, Option<Color32>)> = FAM.iter().filter_map(|(k, nm)| stats["models"][*k].as_f64().filter(|v| *v > 0.0).map(|v| (nm.to_string(), v, Some(fam_color(&t, k))))).collect();
                self.bar_card(ui, &format!("Models · {label}"), m, false);
            } else {
                let mut tl: Vec<(String, f64, Option<Color32>)> = stats["tools"].as_object().map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0), None)).collect()).unwrap_or_default();
                tl.sort_by(|a, c| c.1.partial_cmp(&a.1).unwrap()); tl.truncate(7); self.bar_card(ui, &format!("Most used tools · {label}"), tl, true); } });
            ui::lap("heat+projects+models");
            // open sessions
            if !hid("sessions") {
            ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
                ui.label(ui::label_m(&t, "Open Claude Code sessions", 13.5).color(t.on_variant)); ui.add_space(6.0);
                let l: Vec<&api::Sess> = sessions.iter().filter(|x| x.live).collect();
                if l.is_empty() { ui.label(ui::muted(&t, "None right now. Start `claude` in a terminal and it shows up here.", 13.0)); }
                for x in l { ui::card(ui, &t, t.low, R_M, 12.0, |ui| { ui.set_width(ui.available_width());
                    ui::row2(ui, 90.0, |ui| { ui.horizontal(|ui| { ui::dot(ui, t.ok, 8.0); ui.label(ui::label_m(&t, if x.title.is_empty() { "Chat" } else { &x.title }, 14.0)); }); ui.label(ui::muted(&t, &format!("{}{}", x.cwd.rsplit('/').next().unwrap_or(""), if x.busy { " · working" } else { "" }), 12.0)); },
                        |ui| { if ui::button(ui, &t, "Open", Kind::Outlined, true).clicked() { self.tab = crate::app::Tab::Chats; self.open(&x.id); } }); }); ui.add_space(6.0); }
            });
            }
        });
    }

    /// Sets a day's share. The bar keeps showing what you dragged until the answer of the server has arrived, so nothing jumps back.
    fn wp_post(&mut self, day: f64, pct: Value) {
        let tz = -chrono::Local::now().offset().local_minus_utc() / 60; let a = self.api.clone();
        self.wp_hold = Some(std::time::Instant::now()); self.wp_ptr = std::sync::Arc::as_ptr(&self.d("weekplan")) as usize;
        std::thread::spawn(move || match a.hcall("POST", "/weekplan", Some(json!({"day": day, "pct": pct, "tz": tz}))) { Ok(r) => a.put("weekplan", r), Err(e) => { a.toast(e); a.hfetch("weekplan", &format!("/weekplan?tz={tz}"), false); } });
    }

    fn limit_panel(&mut self, ui: &mut Ui, name: &str, l: &Option<api::Limit>, win: f64, usage: &Value) {
        let t = self.t; let now = now_ms();
        ui::card(ui, &t, t.container, R_L, 22.0, |ui| { ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let pct = l.as_ref().map(|l| if l.resets > 0.0 && l.resets < now { 0.0 } else { l.pct });
                ui::ring(ui, &t, Id::new(("ring", name)), pct, 150.0);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).font(ui::medium(17.0)).color(t.on_surface)); ui.add_space(4.0);
                    let Some(l) = l else { ui.label(ui::muted(&t, "Send Claude a message and your limit shows up here.", 13.5)); return; };
                    let live = l.resets > now;
                    ui.horizontal_wrapped(|ui| { ui.label(RichText::new(if live { format!("Resets in {}", dur_ms(l.resets - now)) } else { "Fresh window".into() }).size(14.5).color(t.on_surface)); if live { ui.label(ui::muted(&t, &format!("·\u{a0}{}", at_time(l.resets, win > 86400e3 * 2.0)), 12.0)); } });
                    if live {
                        let start = l.resets - win; let el = (now - start).clamp(1.0, win); let frac = el / win;
                        let (projected, hits) = if frac < 0.04 || l.pct <= 0.0 { (l.pct, None) } else { let p = l.pct / frac; (p, if p > 100.0 { Some(start + el * 100.0 / l.pct) } else { None }) };
                        let d = l.pct - frac * 100.0; let word = if d > 5.0 { "Using it fast" } else if d < -5.0 { "Plenty left" } else { "Just about enough" };
                        ui.horizontal_wrapped(|ui| {
                            let c = if word == "Using it fast" { theme::readable(Color32::from_rgb(217, 164, 65), t.high, t.on_surface, 3.0) } else { t.ok };
                            let g = ui.painter().layout_no_wrap(word.into(), ui::medium(12.5), t.on_surface); let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 34.0, 26.0), Sense::hover());
                            ui.painter().rect_filled(r, Rounding::same(13.0), t.high); ui.painter().circle_filled(pos2(r.left() + 13.0, r.center().y), 3.5, c); ui.painter().galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, t.on_surface);
                            ui.label(ui::muted(&t, &if let Some(h) = hits.filter(|_| word == "Using it fast") { format!("full in {}", dur_ms(h - now)) } else if projected > 0.0 { format!("~{}% by reset", projected.min(100.0).floor() as i64) } else { String::new() }, 12.5)); });
                    }
                    if win > 86400e3 * 2.0 { for (nm, k) in [("Opus", "opus"), ("Sonnet", "sonnet")] { if let Some(x) = limit_of(&usage[k]) { let v = if x.resets > 0.0 && x.resets < now { 0.0 } else { x.pct };
                        ui.add_space(6.0); ui::row2(ui, 40.0, |ui| { ui.label(ui::muted(&t, nm, 12.5)); }, |ui| { ui.label(RichText::new(format!("{}%", v.floor() as i64)).size(12.5).color(t.on_surface)); });
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().min(260.0), 6.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(3.0), t.highest); ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * (v / 100.0) as f32, 6.0)), Rounding::same(3.0), t.primary); } } }
                });
            });
        });
        ui.add_space(14.0);
    }

    // ───────── the week, day by day ─────────
    /// Seven columns of the same width, oldest day first: what a day used (filled) and what it may use (outlined). Drag inside a column, or choose a day and press − and +.
    fn week_plan(&mut self, ui: &mut Ui, p: &Value) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "Your week, day by day", 13.5).color(t.on_variant)); ui.add_space(4.0);
            if p.is_null() { ui.label(ui::muted(&t, "Loading…", 13.0)); return; }
            if let Some(e) = p["_error"].as_str() { ui.label(RichText::new(e).size(13.0).color(t.error)); return; }
            if p["unavailable"].is_string() { ui.label(ui::muted(&t, &s(p, "unavailable"), 13.0)); return; }
            let days = week_days(&arr(&p["days"])); if days.is_empty() { ui.label(ui::muted(&t, "No weekly reading yet.", 13.0)); return; }
            let left = n(p, "left");
            ui.add(egui::Label::new(RichText::new(week_line(n(p, "used"), left, n(p, "end"), now_ms())).font(ui::medium(18.0)).color(t.on_surface)).wrap()); ui.add_space(12.0);
            if let Some(t0) = self.wp_hold { if std::sync::Arc::as_ptr(&self.d("weekplan")) as usize != self.wp_ptr || t0.elapsed().as_secs() > 6 { self.wp_hold = None; self.wp_drag = None; } else { ui.ctx().request_repaint_after(std::time::Duration::from_millis(60)); } }
            let real: Vec<f64> = days.iter().map(|d| d.planned).collect(); let mut planned = real.clone();
            if let Some((k, v)) = self.wp_drag.filter(|(k, _)| *k < days.len()) { planned = week_share(&days, left, k, v); }
            // the height of a column: the biggest day fills it (it stands still while you drag)
            let top = days.iter().zip(&real).map(|(d, v)| v.max(d.used)).fold(20.0, f64::max) * 1.08;
            let (w, h, gap) = (ui.available_width(), 132.0f32, 8.0f32); let cw = (w - gap * 6.0) / 7.0; let mut drag_end: Option<(usize, f64)> = None;
            let (area, _) = ui.allocate_exact_size(vec2(w, 22.0 + h + 28.0), Sense::hover()); let (y0, y1) = (area.top() + 22.0, area.top() + 22.0 + h);
            let tint = theme::mix(t.primary, t.container, 22.0);
            for (k, d) in days.iter().enumerate() {
                let x = area.left() + k as f32 * (cw + gap); let col = egui::Rect::from_min_max(pos2(x, area.top()), pos2(x + cw, area.bottom())); let sel = self.wp_sel == Some(d.wd) && !d.past;
                let resp = ui.interact(col, Id::new(("wpcol", k)), if d.past { Sense::hover() } else { Sense::click_and_drag() });
                if sel || (!d.past && resp.hovered()) { ui.painter().rect_filled(col.expand2(vec2(3.0, 3.0)), Rounding::same(12.0), if sel { t.highest } else { t.high }); }
                let bw = cw.min(72.0); let bx = col.center().x - bw / 2.0; let yy = |v: f64| y1 - (h * (v / top).clamp(0.0, 1.0) as f32); let r8 = Rounding::same(7.0);
                let v = if d.past { d.used } else { planned[k] };
                if !d.past && v > 0.0 { let r = egui::Rect::from_min_max(pos2(bx, yy(v).min(y1 - 4.0)), pos2(bx + bw, y1)); ui.painter().rect(r, r8, tint, egui::Stroke::new(1.5, t.outline)); }
                if d.used > 0.0 { let r = egui::Rect::from_min_max(pos2(bx, yy(d.used).min(y1 - 4.0)), pos2(bx + bw, y1)); ui.painter().rect_filled(r, r8, t.primary); }
                ui.painter().line_segment([pos2(bx, y1), pos2(bx + bw, y1)], egui::Stroke::new(if d.today { 3.0 } else { 1.5 }, if d.today { t.primary } else { t.outline }));
                let lab = if d.past && d.used <= 0.0 { "0%".to_string() } else if d.today && self.wp_drag.map(|(x, _)| x != k).unwrap_or(true) { pct_s(d.used) } else { pct_s(v) };   // today: what is used, the same number as in the sentence
                ui.painter().text(pos2(col.center().x, yy(v.max(d.used)).min(y1 - 4.0) - 10.0), egui::Align2::CENTER_CENTER, lab, ui::medium(13.0), if d.past { t.on_variant } else { t.on_surface });
                ui.painter().text(pos2(col.center().x, y1 + 15.0), egui::Align2::CENTER_CENTER, if d.today && cw > 58.0 { "Today".to_string() } else { WD_FULL[d.wd as usize % 7][..3].to_string() }, if d.today { ui::medium(13.0) } else { egui::FontId::proportional(13.0) }, if d.past { t.on_variant } else { t.on_surface });
                if d.fixed { ui.painter().circle_filled(pos2(col.center().x, y1 + 26.0), 2.5, t.primary); }
                if d.past { continue; }
                if resp.drag_started() { self.wp_sel = Some(d.wd); ui.ctx().data_mut(|m| m.insert_temp(Id::new("wp_from"), planned[k] as f32)); }
                if resp.dragged() { let from = ui.ctx().data(|m| m.get_temp::<f32>(Id::new("wp_from"))).unwrap_or(planned[k] as f32); let origin = ui.input(|i| i.pointer.press_origin()).map(|p| p.y); if let (Some(o), Some(pp)) = (origin, resp.interact_pointer_pos()) {
                    let v = (from as f64 + ((o - pp.y) / h) as f64 * top).clamp(d.used, d.used + left).round(); self.wp_drag = Some((k, v)); } }
                if resp.drag_stopped() { drag_end = self.wp_drag; }
                if resp.on_hover_cursor(egui::CursorIcon::ResizeVertical).clicked() { self.wp_sel = if sel { None } else { Some(d.wd) }; }
            }
            if let Some((k, v)) = drag_end.filter(|(k, _)| *k < days.len()) { self.wp_post(days[k].wd as f64, json!((v - days[k].extra).max(0.0))); }
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| { for (c, l) in [(t.primary, "Used"), (tint, "Planned")] { let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover()); ui.painter().rect(r, Rounding::same(3.0), c, egui::Stroke::new(1.0, t.outline)); ui.label(ui::muted(&t, l, 12.5)); ui.add_space(8.0); }
                if days.iter().any(|d| d.fixed) { let (r, _) = ui.allocate_exact_size(vec2(8.0, 12.0), Sense::hover()); ui.painter().circle_filled(r.center(), 2.5, t.primary); ui.label(ui::muted(&t, "Set by you. The other days share the rest.", 12.5)); } });
            ui.add_space(6.0);
            match self.wp_sel.and_then(|wd| days.iter().position(|d| d.wd == wd && !d.past)) {
                None => { ui.label(ui::muted(&t, "To plan a day, press it, or drag its column up or down.", 13.0)); }
                Some(k) => { let d = &days[k]; let cur = planned[k];
                    ui.horizontal_wrapped(|ui| {
                        ui.label(ui::label_m(&t, &format!("{} may use", if d.today { "Today" } else { WD_FULL[d.wd as usize % 7] }), 14.0));
                        // steps of five, on the fives
                        let (lo, hi) = (d.used, d.used + left); let mut set = None;
                        if ui::icon_button(ui, &t, "minus", "Less", Kind::Tonal, cur > lo + 0.05).clicked() { set = Some((((cur - 0.05) / 5.0).floor() * 5.0).max(lo)); }
                        let (r, _) = ui.allocate_exact_size(vec2(52.0, 40.0), Sense::hover()); ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, pct_s(cur), ui::medium(18.0), t.on_surface);
                        if ui::icon_button(ui, &t, "plus", "More", Kind::Tonal, cur < hi - 0.05).clicked() { set = Some((((cur + 0.05) / 5.0).ceil() * 5.0).min(hi)); }
                        ui.label(ui::muted(&t, "of the week", 13.0));
                        if let Some(v) = set { self.wp_drag = Some((k, v)); self.wp_post(d.wd as f64, json!(((v - d.extra).max(0.0) * 10.0).round() / 10.0)); }
                        if d.fixed && ui::button(ui, &t, "Share evenly again", Kind::Text, true).clicked() { self.wp_post(d.wd as f64, Value::Null); }
                    }); }
            }
        });
    }

    // ───────── usage and cost ─────────
    fn usage_cost(&mut self, ui: &mut Ui, r: &Value, label: &str) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, &format!("Usage and cost · {label}"), 13.5).color(t.on_variant)); ui.add_space(6.0);
            if r.is_null() { ui.label(ui::muted(&t, "Counting your tokens…", 13.0)); return; }
            if let Some(e) = r["_error"].as_str() { ui.label(RichText::new(e).size(13.0).color(t.error)); return; }
            let tt = &r["totals"]; let fm = fmt_n;
            ui.horizontal(|ui| { let (ir, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover()); svg::icon(ui.painter(), "devices", ir.center(), 15.0, t.on_variant); ui.label(ui::muted(&t, if s(r, "scope") == "account" { "All your devices" } else { "This computer only" }, 12.5)); });
            ui.add_space(6.0);
            let first = n(tt, "first"); let since = chrono::DateTime::from_timestamp_millis(first as i64).map(|d| d.format("since %-d %b %Y").to_string()).unwrap_or_default();
            let tiles: Vec<(&str, String, String)> = vec![
                ("Would cost via API", money(n(tt, "cost")), "included in your plan".into()), ("Tokens used", fm(n(tt, "tokens")), format!("{} written · {} read fresh", fm(n(tt, "out")), fm(n(tt, "in") + n(tt, "cw")))),
                ("Cached reads", fm(n(tt, "cr")), if n(tt, "cacheSaved") > 0.0 { format!("saved about {}", money(n(tt, "cacheSaved"))) } else { "read again for less".into() }), ("Sessions", format!("{}", n(tt, "sessions") as i64), format!("{} active days", n(tt, "activeDays") as i64)),
                ("Messages", fm(n(tt, "messages")), format!("{} prompts from you", n(tt, "prompts") as i64)), ("Longest streak", format!("{} {}", n(tt, "longestStreak") as i64, if n(tt, "longestStreak") == 1.0 { "day" } else { "days" }), if n(tt, "currentStreak") > 0.0 { format!("now {}", n(tt, "currentStreak") as i64) } else { "not today".into() }),
                ("Favorite model", if s(r, "favorite").is_empty() { "–".into() } else { s(r, "favorite") }, arr(&r["models"]).first().map(|m| format!("{}% of the cost", (n(m, "cost") / n(tt, "cost").max(0.0001) * 100.0).round() as i64)).unwrap_or_default()),
                ("Longest session", dur_ms(n(tt, "longestSessionMs")), since)];
            let cols = if ui.available_width() >= 720.0 { 4 } else { 2 };
            for chunk in tiles.chunks(cols) { ui.columns(cols, |c| for (i, (lab, v, sub)) in chunk.iter().enumerate() { ui::card(&mut c[i], &t, t.low, R_M, 12.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::muted(&t, lab, 12.0)); ui.label(RichText::new(v).font(ui::medium(21.0)).color(t.on_surface)); ui.with_layout(Layout::top_down(Align::Min), |ui| ui.label(ui::muted(&t, sub, 12.0))); }); }); ui.add_space(8.0); }
            let rd: &[Value] = r["days"].as_array().map(|a| &a[..]).unwrap_or(&[]); let weekly = rd.len() > 100;
            let bars: Vec<(String, f64, f64)> = if weekly { rd.chunks(7).map(|c| (s(&c[0], "date"), c.iter().map(|x| n(x, "cost")).sum::<f64>(), c.iter().map(|x| n(x, "tokens")).sum::<f64>())).collect() } else { rd.iter().map(|d| (s(d, "date"), n(d, "cost"), n(d, "tokens"))).collect() };
            ui.label(ui::muted(&t, &format!("Cost per {}", if weekly { "week" } else { "day" }), 12.5)); ui.add_space(4.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 90.0), Sense::hover());
            let mx = bars.iter().map(|d| d.1).fold(0.0001, f64::max); let bw = rect.width() / bars.len().max(1) as f32;
            for (i, d) in bars.iter().enumerate() { let h = if d.1 > 0.0 { ((d.1 / mx) as f32 * rect.height()).max(3.0) } else { 0.0 };
                if h > 0.0 { ui.painter().rect_filled(egui::Rect::from_min_max(pos2(rect.left() + i as f32 * bw + bw.min(2.0) / 2.0, rect.bottom() - h), pos2(rect.left() + (i as f32 + 1.0) * bw - bw.min(2.0) / 2.0, rect.bottom())), Rounding::same(2.0), t.primary); } }
            if let Some(pp) = resp.hover_pos() { let i = ((pp.x - rect.left()) / bw) as usize; if let Some(d) = bars.get(i) { resp.on_hover_text(format!("{}: {} · {} tokens", d.0, money(d.1), fm(d.2))); } }
            ui.add_space(10.0);
            let total = n(tt, "cost");
            let rows: [(&str, Vec<(String, f64, String, f64)>); 2] = [
                ("By model", arr(&r["models"]).iter().map(|m| (s(m, "label"), n(m, "cost"), format!("{} tok · {} cached", fm(n(m, "in") + n(m, "out") + n(m, "cw")), fm(n(m, "cr"))), n(m, "cost"))).collect()),
                ("By project", arr(&r["projects"]).iter().take(6).map(|p| (s(p, "cwd").trim_end_matches('/').rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"), n(p, "cost"), format!("{} tok · {} chat{}", fm(n(p, "tokens")), n(p, "sessions") as i64, if n(p, "sessions") == 1.0 { "" } else { "s" }), n(p, "cost"))).collect())];
            for (title, list) in rows { if list.is_empty() { continue; } ui.label(ui::muted(&t, title, 12.5)); ui.add_space(4.0);
                for (name, cost, sub, _) in list { ui.horizontal(|ui| { let (nr, _) = ui.allocate_exact_size(vec2(130.0, 22.0), Sense::hover()); ui::fit_text(ui.painter(), pos2(nr.left(), nr.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(13.0), t.on_surface, 126.0);
                    let wbar = (ui.available_width() - 250.0).clamp(30.0, 400.0); let (br, _) = ui.allocate_exact_size(vec2(wbar, 8.0), Sense::hover()); ui.painter().rect(br, Rounding::same(4.0), t.highest, egui::Stroke::new(1.0, t.outline_variant));
                    ui.painter().rect_filled(egui::Rect::from_min_size(br.min, vec2(br.width() * (cost / total.max(0.0001)).clamp(0.02, 1.0) as f32, 8.0)), Rounding::same(4.0), t.primary);
                    ui.label(ui::muted(&t, &sub, 11.5)); ui.with_layout(Layout::right_to_left(Align::Center), |ui| ui.label(RichText::new(money(cost)).font(ui::medium(13.0)).color(t.on_surface))); }); } ui.add_space(8.0); }
            ui.label(ui::muted(&t, &s(r, "note"), 11.5));
        });
    }

    // ───────── charts ─────────
    fn tokens_chart(&mut self, ui: &mut Ui, days: &[Value], stats: &Value, label: &str, hr: u32) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, &format!("Tokens per day · {}", if hr == 0 { "last 90 days".to_string() } else if hr == 1 { "yesterday and today".to_string() } else { label.to_string() }), 13.5).color(t.on_variant)); ui.add_space(6.0);
            ui.horizontal(|ui| { for (k, nm) in FAM { if stats["models"][k].as_f64().unwrap_or(0.0) > 0.0 { let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(3.0), fam_color(&t, k)); ui.label(ui::muted(&t, nm, 12.0)); ui.add_space(6.0); } } });
            ui.add_space(6.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 240.0), Sense::hover());
            let (l, top, bot) = (rect.left() + 40.0, rect.top() + 10.0, rect.bottom() - 22.0);
            let total = |d: &Value| FAM.iter().map(|(k, _)| n(&d["fam"], k)).sum::<f64>();
            let mx = days.iter().map(|d| total(d)).fold(1.0, f64::max);
            let p10 = 10f64.powf(mx.log10().floor()); let nice = (mx / p10 * 2.0).ceil() / 2.0 * p10;
            for i in 0..=4 { let v = nice * i as f64 / 4.0; let y = bot - (bot - top) * i as f32 / 4.0; ui.painter().line_segment([pos2(l, y), pos2(rect.right(), y)], egui::Stroke::new(1.0, t.outline_variant)); ui.painter().text(pos2(l - 6.0, y), egui::Align2::RIGHT_CENTER, fmt_n(v), egui::FontId::proportional(10.5), t.on_variant); }
            let cnt = days.len().max(1); let bw = (rect.right() - l) / cnt as f32; let gap = (bw * 0.28).min(6.0);
            for (i, d) in days.iter().enumerate() { let mut y = bot;
                for (k, _) in FAM { let v = n(&d["fam"], k); if v <= 0.0 { continue; } let hh = (bot - top) * (v / nice) as f32; ui.painter().rect_filled(egui::Rect::from_min_max(pos2(l + i as f32 * bw + gap / 2.0, y - hh), pos2(l + (i as f32 + 1.0) * bw - gap / 2.0, y)), Rounding::same(2.0), fam_color(&t, k)); y -= hh; }
                if cnt <= 16 || i % 3 == 0 { let txt = chrono::NaiveDate::parse_from_str(&s(d, "date"), "%Y-%m-%d").map(|x| x.format(if cnt <= 16 { "%a" } else { "%-d %b" }).to_string()).unwrap_or_default(); ui.painter().text(pos2(l + i as f32 * bw + bw / 2.0, rect.bottom() - 6.0), egui::Align2::CENTER_CENTER, txt, egui::FontId::proportional(10.5), t.on_variant); } }
            if let Some(pp) = resp.hover_pos() { let i = ((pp.x - l) / bw).floor(); if i >= 0.0 { if let Some(d) = days.get(i as usize) {
                let mut tip = chrono::NaiveDate::parse_from_str(&s(d, "date"), "%Y-%m-%d").map(|x| x.format("%A %-d %b").to_string()).unwrap_or_default();
                for (k, nm) in FAM { let v = n(&d["fam"], k); if v > 0.0 { tip += &format!("\n{nm}  {}", fmt_n(v)); } } if n(d, "msgs") > 0.0 { tip += &format!("\n{} messages", n(d, "msgs") as i64); }
                resp.on_hover_text(tip); } } }
        });
    }
    fn spark_chart(&mut self, ui: &mut Ui, hist: &Value) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, "Limits, last 48 hours", 13.5).color(t.on_variant)); ui.add_space(6.0);
            ui.horizontal(|ui| { for (c, l) in [(t.primary, "Session"), (t.on_surface, "Week")] { let (r, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(3.0), c); ui.label(ui::muted(&t, l, 12.0)); ui.add_space(6.0); } });
            ui.add_space(8.0);
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 170.0), Sense::hover());
            let now = now_ms(); let from = now - 864e5 * 2.0; let data: Vec<&Value> = hist.as_array().map(|a| a.iter().filter(|x| n(x, "t") >= from).collect()).unwrap_or_default();
            let x = |tm: f64| rect.left() + 4.0 + (rect.width() - 8.0) * ((tm - from) / (now - from)) as f32; let y = |v: f64| rect.bottom() - 6.0 - (rect.height() - 14.0) * (v / 100.0) as f32;
            for v in [0.0, 50.0, 100.0] { ui.painter().line_segment([pos2(rect.left(), y(v)), pos2(rect.right(), y(v))], egui::Stroke::new(1.0, t.outline_variant)); }
            if data.len() < 2 { ui.painter().text(pos2(rect.left() + 8.0, rect.center().y), egui::Align2::LEFT_CENTER, "Collecting samples…", egui::FontId::proportional(12.0), t.on_variant); return; }
            for (key, col, wd) in [("w", t.on_surface, 1.5f32), ("s", t.primary, 2.0)] { let mut seg: Vec<egui::Pos2> = vec![]; let mut prev: Option<f64> = None;
                for d in &data { let v = n(d, key); if prev.map(|p| v < p - 5.0).unwrap_or(false) { if seg.len() > 1 { ui.painter().add(egui::Shape::line(std::mem::take(&mut seg), egui::Stroke::new(wd, col))); } else { seg.clear(); } } seg.push(pos2(x(n(d, "t")), y(v))); prev = Some(v); }
                if seg.len() > 1 { ui.painter().add(egui::Shape::line(seg, egui::Stroke::new(wd, col))); } }
        });
    }
    fn heatmap(&self, ui: &mut Ui, heat: &Value) {
        let t = self.t; let rows: Vec<Vec<f64>> = arr(heat).iter().map(|r| arr(r).iter().map(|v| v.as_f64().unwrap_or(0.0)).collect()).collect();
        let mx = rows.iter().flatten().cloned().fold(1.0, f64::max); let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
        let cw = ((ui.available_width() - 34.0) / 24.0).clamp(8.0, 34.0); let ch = (cw * 0.85).max(12.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(34.0 + cw * 24.0, 16.0 + 7.0 * (ch + 3.0)), Sense::hover());
        for h in (0..24).step_by(6) { ui.painter().text(pos2(rect.left() + 34.0 + h as f32 * cw + cw / 2.0, rect.top() + 6.0), egui::Align2::CENTER_CENTER, h.to_string(), egui::FontId::proportional(10.5), t.on_variant); }
        for (d, row) in rows.iter().enumerate() { let y = rect.top() + 16.0 + d as f32 * (ch + 3.0);
            ui.painter().text(pos2(rect.left(), y + ch / 2.0), egui::Align2::LEFT_CENTER, names.get(d).unwrap_or(&""), egui::FontId::proportional(10.5), t.on_variant);
            for (h, v) in row.iter().enumerate() { let c = if *v > 0.0 { theme::mix(t.primary, t.outline_variant, (18.0 + 82.0 * v / mx) as f32) } else { t.outline_variant.gamma_multiply(0.7) };
                ui.painter().rect_filled(egui::Rect::from_min_size(pos2(rect.left() + 34.0 + h as f32 * cw, y), vec2(cw - 3.0, ch)), Rounding::same(3.0), c); } }
        if let Some(pp) = resp.hover_pos() { let h = ((pp.x - rect.left() - 34.0) / cw).floor(); let d = ((pp.y - rect.top() - 16.0) / (ch + 3.0)).floor(); if h >= 0.0 && d >= 0.0 { if let Some(v) = rows.get(d as usize).and_then(|r| r.get(h as usize)) { resp.on_hover_text(format!("{} {}:00 · {} message{}", names[d as usize % 7], h as i64, *v as i64, if *v == 1.0 { "" } else { "s" })); } } }
    }
    fn bar_card(&self, ui: &mut Ui, title: &str, items: Vec<(String, f64, Option<Color32>)>, times: bool) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui.label(ui::label_m(&t, title, 13.5).color(t.on_variant)); ui.add_space(8.0);
            if items.is_empty() { ui.label(ui::muted(&t, "No activity yet", 13.0)); return; }
            let mx = items.iter().map(|i| i.1).fold(1.0, f64::max);
            for (name, v, c) in items { ui.horizontal(|ui| { ui.spacing_mut().item_spacing.y = 0.0; ui.vertical(|ui| { ui.set_width(ui.available_width());
                ui::row2(ui, 80.0, |ui| { ui.label(RichText::new(&name).size(13.0).color(t.on_surface)); }, |ui| { ui.label(ui::muted(&t, &if times { format!("{}×", v as i64) } else { fmt_n(v) }, 12.5)); });
                let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(4.0), t.highest);
                ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * (v / mx) as f32, 8.0)), Rounding::same(4.0), c.unwrap_or(t.primary)); ui.add_space(8.0); }); }); }
        });
    }
}

/// One column of the week.
#[derive(Clone, Debug)]
struct WDay { wd: i64, used: f64, planned: f64, past: bool, today: bool, fixed: bool, extra: f64 }   // extra: the part of the column that belongs to the other piece of the reset day (the server counts a target without it)
/// Seven days: when the week resets in the middle of a day, that weekday comes twice (its last hours first, its first hours at the end); they are one column: at the end, or at the front on the reset day itself.
fn week_days(l: &[Value]) -> Vec<WDay> {
    let mut out: Vec<WDay> = vec![]; let mut early: Option<WDay> = None;
    for d in l { let x = WDay { wd: n(d, "wd") as i64, used: n(d, "used"), planned: n(d, "planned").max(0.0), past: s(d, "state") == "past", today: s(d, "state") == "today", fixed: b(d, "fixed"), extra: 0.0 };
        if b(d, "start") && l.len() > 7 { early = Some(x); continue; }
        out.push(x); }
    if let Some(e) = early { match out.iter().rposition(|d| d.wd == e.wd) {
        Some(i) if e.past => { let d = &mut out[i]; d.used += e.used; d.planned += e.used; d.extra = e.used; }
        Some(i) => { let d = out.remove(i); out.insert(0, WDay { planned: e.planned + d.planned, extra: e.planned, fixed: d.fixed, ..e }); }
        None => out.insert(0, e) } }
    out
}
/// While a day is dragged: that day gets `v`, the days nobody set share what is left, in the same proportions as before.
fn week_share(days: &[WDay], left: f64, k: usize, v: f64) -> Vec<f64> {
    let mut out: Vec<f64> = days.iter().map(|d| d.planned).collect(); let more = |d: &WDay| (d.planned - d.used).max(0.0);
    let fixed: f64 = days.iter().enumerate().filter(|(i, d)| *i != k && !d.past && d.fixed).map(|(_, d)| more(d)).sum();
    let free: Vec<usize> = days.iter().enumerate().filter(|(i, d)| *i != k && !d.past && !d.fixed).map(|(i, _)| i).collect();
    let rest = (left - fixed - (v - days[k].used)).max(0.0); let sum: f64 = free.iter().map(|i| more(&days[*i])).sum();
    out[k] = v; for i in &free { out[*i] = days[*i].used + if sum > 0.0 { rest * more(&days[*i]) / sum } else { rest / free.len() as f64 }; }
    out
}
fn pct_s(v: f64) -> String { format!("{}%", v.round() as i64) }
/// "You used 61% this week. 39% left until Sunday."
fn week_line(used: f64, left: f64, end: f64, now: f64) -> String {
    let day = |ms: f64| chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.with_timezone(&chrono::Local)); let when = match (day(end), day(now)) { (Some(e), Some(n)) if e.date_naive() == n.date_naive() => format!("today {}", ui::time_of(end, false)), (Some(e), _) => e.format("%A").to_string(), _ => "the reset".into() };
    if left <= 0.0 { format!("You used all of this week. It starts again {}{when}.", if when.starts_with("today") { "" } else { "on " }) } else { format!("You used {} this week. {} left until {when}.", pct_s(used), pct_s(left)) }
}

fn limit_of(v: &Value) -> Option<api::Limit> { v.is_object().then(|| api::Limit { pct: n(v, "pct"), resets: n(v, "resetsAt") }) }
fn hello_word() -> String {
    const H: [&str; 12] = ["Hello!", "Olá!", "Hola!", "Bonjour!", "Ciao!", "Hallo!", "Hej!", "Merhaba!", "Salut!", "Namaste!", "Konnichiwa!", "Hei!"];
    let d = chrono::Local::now().format("%j").to_string().parse::<usize>().unwrap_or(0); H[d % H.len()].to_string()
}
fn pep_line() -> &'static str {
    const P: [&str; 8] = ["You are doing better than you think.", "Small steps still count.", "One thing at a time. You got this.", "Take a sip of water and carry on.", "Good work does not have to be loud.", "Ship it, then rest.", "Today is a good day to finish something.", "Breathe. The tests will pass."];
    let d = chrono::Local::now().format("%j").to_string().parse::<usize>().unwrap_or(0); P[d % P.len()]
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Vec<Value> { let d = |wd: i32, st: &str, used: f64, planned: f64, start: bool| json!({"wd": wd, "state": st, "used": used, "planned": planned, "fixed": false, "start": start});
        vec![d(0, "past", 3.0, 3.0, true), d(1, "past", 0.0, 0.0, false), d(2, "past", 0.0, 0.0, false), d(3, "past", 0.0, 0.0, false), d(4, "today", 58.0, 66.7, false), d(5, "future", 0.0, 13.0, false), d(6, "future", 0.0, 13.0, false), d(0, "future", 0.0, 4.3, false)] }
    #[test]
    fn a_week_is_always_seven_columns() { let w = week_days(&sample()); assert_eq!(w.len(), 7); assert_eq!(w[0].wd, 1); assert_eq!((w[6].wd, w[6].used, w[6].extra), (0, 3.0, 3.0)); assert!((w[6].planned - 7.3).abs() < 1e-9);
        // on the reset day itself the first piece is today
        let mut l = sample(); for (i, d) in l.iter_mut().enumerate() { d["state"] = json!(if i == 0 { "today" } else { "future" }); } let w = week_days(&l); assert_eq!(w.len(), 7); assert!(w[0].today && w[0].wd == 0 && (w[0].planned - 7.3).abs() < 1e-9); }
    #[test]
    fn a_dragged_day_takes_from_the_others() {
        let w = week_days(&sample()); let p = week_share(&w, 39.0, 4, 25.0); assert_eq!(p[4], 25.0);
        let rest: f64 = p.iter().zip(&w).map(|(v, d)| v - d.used).sum(); assert!((rest - 39.0).abs() < 1e-6, "{rest}"); assert!(p[3] >= w[3].used);
        let all = week_share(&w, 39.0, 4, 39.0); assert!((all[3] - 58.0).abs() < 1e-6);
    }
    #[test]
    fn the_week_in_one_sentence() { let now = 1_798_102_436_420.0; let e = now + 3.0 * 86_400_000.0; let l = week_line(61.0, 39.0, e, now); assert!(l.starts_with("You used 61% this week. 39% left until ") && l.ends_with("day."), "{l}"); assert_eq!(money(0.274), "$0.27"); }
}
