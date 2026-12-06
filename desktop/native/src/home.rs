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
fn fam_color(t: &Tok, k: &str) -> Color32 { match k { "opus" => t.primary, "sonnet" => Color32::from_rgb(217, 164, 65), "haiku" => Color32::from_rgb(106, 155, 204), _ => Color32::from_rgb(156, 154, 146) } }
fn money(v: f64) -> String { if v >= 100.0 { format!("${}", v.round() as i64) } else if v >= 1.0 { format!("${v:.2}") } else if v > 0.0 && v < 0.01 { format!("${v:.3}") } else { format!("${v:.2}") } }
fn fmt_n(v: f64) -> String { if v >= 1e9 { format!("{:.1}B", v / 1e9) } else if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e3 { format!("{:.0}k", v / 1e3) } else { format!("{}", v.round() as i64) } }
fn fmt_big(v: f64) -> String { if v >= 1e9 { format!("{:.1}B", v / 1e9) } else if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e3 { format!("{:.1}k", v / 1e3) } else { format!("{}", v.round() as i64) } }
fn dur_ms(ms: f64) -> String { let m = (ms / 60000.0).max(0.0) as i64; if m < 60 { format!("{m}m") } else if m < 1440 { format!("{}h {}m", m / 60, m % 60) } else { format!("{}d {}h", m / 1440, (m % 1440) / 60) } }
fn at_time(ms: f64, week: bool) -> String { chrono::DateTime::from_timestamp_millis(ms as i64).map(|d| d.with_timezone(&chrono::Local).format(if week { "%a %I:%M %p" } else { "%I:%M %p" }).to_string()).unwrap_or_default() }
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
            ui::row2(ui, 100.0, |ui| {
                let g = if self.flag("hello", false) { hello_word() } else { format!("{}.", greeting()) };
                ui.label(RichText::new(g).font(ui::medium(44.0)).color(t.on_surface));
                ui.label(RichText::new(format!("{}{}", chrono::Local::now().format("%A, %B %-d"), if plan_name.is_empty() { String::new() } else { format!("  ·  Claude {plan_name}") })).size(14.5).color(t.on_variant));
            }, |ui| { if ui::icon_button(ui, &t, "refresh_cw", "Refresh the numbers now", Kind::Text, true).clicked() { let a = self.api.clone(); std::thread::spawn(move || { a.load_usage(); a.load_home(); }); } });
            ui.add_space(8.0);
            ui.horizontal_wrapped(|ui| {
                if !online { let (r, _) = ui.allocate_exact_size(vec2(160.0, 26.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(13.0), t.high); ui.painter().circle_filled(pos2(r.left() + 14.0, r.center().y), 4.0, Color32::from_rgb(217, 164, 65)); ui.painter().text(pos2(r.left() + 26.0, r.center().y), egui::Align2::LEFT_CENTER, "Server unreachable", egui::FontId::proportional(12.5), t.on_surface); }
                if usage["at"].is_number() { ui.label(ui::muted(&t, &format!("Usage updated {}", ui::ago_long(n(&usage, "at"))), 12.5)); }
            });
            ui.add_space(10.0);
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
                let pct = l.as_ref().map(|l| if l.resets > 0.0 && l.resets < now { 0.0 } else { l.pct }).unwrap_or(0.0);
                ui::ring(ui, &t, Id::new(("ring", name)), pct, 150.0);
                ui.add_space(8.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).font(ui::medium(17.0)).color(t.on_surface)); ui.add_space(4.0);
                    let Some(l) = l else { ui.label(ui::muted(&t, "No data yet", 13.0)); return; };
                    let live = l.resets > now;
                    ui.horizontal_wrapped(|ui| { ui.label(RichText::new(if live { format!("Resets in {}", dur_ms(l.resets - now)) } else { "Fresh window".into() }).size(14.5).color(t.on_surface)); if live { ui.label(ui::muted(&t, &format!("· {}", at_time(l.resets, win > 86400e3 * 2.0)), 12.0)); } });
                    if live {
                        let start = l.resets - win; let el = (now - start).clamp(1.0, win); let frac = el / win;
                        let (projected, hits) = if frac < 0.04 || l.pct <= 0.0 { (l.pct, None) } else { let p = l.pct / frac; (p, if p > 100.0 { Some(start + el * 100.0 / l.pct) } else { None }) };
                        let d = l.pct - frac * 100.0; let word = if d > 5.0 { "Ahead of pace" } else if d < -5.0 { "Under pace" } else { "On pace" };
                        ui.horizontal_wrapped(|ui| {
                            let c = if word == "Ahead of pace" { Color32::from_rgb(217, 164, 65) } else { t.ok };
                            let g = ui.painter().layout_no_wrap(word.into(), ui::medium(12.5), t.on_surface); let (r, _) = ui.allocate_exact_size(vec2(g.size().x + 34.0, 26.0), Sense::hover());
                            ui.painter().rect_filled(r, Rounding::same(13.0), t.high); ui.painter().circle_filled(pos2(r.left() + 13.0, r.center().y), 3.5, c); ui.painter().galley(pos2(r.left() + 24.0, r.center().y - g.size().y / 2.0), g, t.on_surface);
                            ui.label(ui::muted(&t, &if let Some(h) = hits { format!("Limit in {}", dur_ms(h - now)) } else if projected > 0.0 { format!("~{}% by reset", projected.min(100.0).floor() as i64) } else { String::new() }, 12.5)); });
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
    fn week_plan(&mut self, ui: &mut Ui, p: &Value) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::row2(ui, 190.0, |ui| { ui.label(ui::label_m(&t, "Your week, day by day", 13.5).color(t.on_variant)); }, |ui| { if p["days"].is_array() { ui.label(ui::muted(&t, "Drag a handle to plan a day", 12.5)); } });
            ui.add_space(6.0);
            if p.is_null() { ui.label(ui::muted(&t, "Loading…", 13.0)); return; }
            if let Some(e) = p["_error"].as_str() { ui.label(RichText::new(e).size(13.0).color(t.error)); return; }
            if p["unavailable"].is_string() { ui.label(ui::muted(&t, &s(p, "unavailable"), 13.0)); return; }
            let days = arr(&p["days"]); if days.is_empty() { ui.label(ui::muted(&t, "No weekly reading yet.", 13.0)); return; }
            if let Some(t0) = self.wp_hold { if std::sync::Arc::as_ptr(&self.d("weekplan")) as usize != self.wp_ptr || t0.elapsed().as_secs() > 6 { self.wp_hold = None; self.wp_drag = None; } else { ui.ctx().request_repaint_after(std::time::Duration::from_millis(60)); } }
            let mut planned: Vec<f64> = days.iter().map(|d| n(d, "planned").max(0.0)).collect();
            if let Some((k, v)) = self.wp_drag.filter(|(k, _)| *k < days.len()) { // the days after the dragged handle share what is left, evenly
                let before: f64 = planned[..k].iter().sum(); planned[k] = v;
                let fixed_after: f64 = (k + 1..days.len()).filter(|i| b(&days[*i], "fixed") && s(&days[*i], "state") != "past").map(|i| planned[i]).sum();
                let free: Vec<usize> = (k + 1..days.len()).filter(|i| !b(&days[*i], "fixed") && s(&days[*i], "state") != "past").collect();
                let rest = (100.0 - before - v - fixed_after).max(0.0); for i in &free { planned[*i] = rest / free.len().max(1) as f64; } }
            let w = ui.available_width(); let (r0, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover()); let bar = r0;
            let tint = theme::mix(t.primary, t.container, 24.0);
            let mut at = 0.0f64; let mut centers = vec![]; let mut bounds = vec![];
            for (k, d) in days.iter().enumerate() {
                let wv = planned[k]; let x0 = bar.left() + (at / 100.0) as f32 * w; let x1 = bar.left() + ((at + wv) / 100.0) as f32 * w;
                let seg = egui::Rect::from_min_max(pos2(x0 + if k == 0 { 0.0 } else { 1.0 }, bar.top()), pos2(x1 - if k == days.len() - 1 { 0.0 } else { 1.0 }, bar.bottom()));
                let rd = Rounding { nw: if k == 0 { 16.0 } else { 3.0 }, sw: if k == 0 { 16.0 } else { 3.0 }, ne: if k == days.len() - 1 { 16.0 } else { 3.0 }, se: if k == days.len() - 1 { 16.0 } else { 3.0 } };
                if seg.width() > 0.5 {
                    ui.painter().rect_filled(seg, rd, tint);
                    let u = if wv > 0.0 { (n(d, "used") / wv).clamp(0.0, 1.0) as f32 } else { 0.0 };
                    if u > 0.0 { ui.painter().rect_filled(egui::Rect::from_min_size(seg.min, vec2(seg.width() * u, seg.height())), rd, t.primary); }
                    if s(d, "state") == "today" || b(d, "fixed") { ui.painter().rect_stroke(seg, rd, egui::Stroke::new(1.5, if b(d, "fixed") { t.on_surface.gamma_multiply(0.6) } else { t.primary })); }
                }
                centers.push((x0 + x1) / 2.0); bounds.push(x1); at += wv;
            }
            // the handles between two days
            let mut drag_end: Option<(usize, f64)> = None;
            for k in 0..days.len().saturating_sub(1) { let d = &days[k]; if s(d, "state") == "past" || b(d, "start") { continue; }
                let kr = egui::Rect::from_center_size(pos2(bounds[k], bar.center().y), vec2(24.0, 40.0)); let id = Id::new(("wpknob", k));
                let resp = ui.interact(kr, id, Sense::drag()).on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
                if resp.dragged() { if let Some(pp) = resp.interact_pointer_pos() { let before: f64 = (0..k).map(|i| n(&days[i], "planned")).sum(); let xp = ((pp.x - bar.left()) / w * 100.0) as f64;
                    let v = (((xp - before).clamp(n(d, "used"), 100.0 - before)) * 2.0).round() / 2.0; self.wp_drag = Some((k, v)); } }
                if resp.drag_stopped() { drag_end = self.wp_drag; }
                ui.painter().rect_filled(kr, Rounding::same(12.0), t.lowest); for dx in [-2.5f32, 2.5] { ui.painter().line_segment([pos2(kr.center().x + dx, kr.center().y - 7.0), pos2(kr.center().x + dx, kr.center().y + 7.0)], egui::Stroke::new(1.6, t.on_surface.gamma_multiply(if resp.hovered() || resp.dragged() { 1.0 } else { 0.7 }))); }
                if resp.dragged() { if let Some((_, v)) = self.wp_drag { ui.painter().text(pos2(bounds[k], bar.top() - 10.0), egui::Align2::CENTER_BOTTOM, format!("{} {}%", WD_FULL[n(d, "wd") as usize % 7], v), ui::medium(12.5), t.on_surface); } } }
            if let Some((k, v)) = drag_end.filter(|(k, _)| *k < days.len()) { self.wp_post(n(&days[k], "wd"), json!(v)); }
            // the names under their own piece of the bar; names that would touch step down a line
            let mut last = [-1e9f32; 3]; let mut rows = 1usize; let mut label_rects = vec![];
            for (k, d) in days.iter().enumerate() { let c = centers[k]; let mut r = 0; while r < 2 && c - last[r] < 46.0 { r += 1; } last[r] = c; rows = rows.max(r + 1);
                label_rects.push(egui::Rect::from_center_size(pos2(c, bar.bottom() + 8.0 + r as f32 * 40.0 + 20.0), vec2(46.0, 38.0))); let _ = d; }
            ui.add_space(8.0); let (_, _) = ui.allocate_exact_size(vec2(w, rows as f32 * 40.0 + 4.0), Sense::hover());
            for (k, d) in days.iter().enumerate() {
                let lr = label_rects[k]; let past = s(d, "state") == "past" || b(d, "start"); let wd = n(d, "wd") as i64; let sel = self.wp_sel == Some(wd);
                let resp = ui.interact(lr, Id::new(("wplabel", k)), if past { Sense::hover() } else { Sense::click() });
                if sel || resp.hovered() { ui.painter().rect_filled(lr, Rounding::same(10.0), if sel { t.secondary_container } else { t.on_surface.gamma_multiply(0.06) }); }
                let nm = format!("{}{}", s(d, "name"), if b(d, "fixed") { " •" } else { "" });
                ui.painter().text(pos2(lr.center().x, lr.top() + 11.0), egui::Align2::CENTER_CENTER, nm, ui::medium(12.0), if past { t.on_variant } else { t.on_surface });
                ui.painter().text(pos2(lr.center().x, lr.top() + 27.0), egui::Align2::CENTER_CENTER, format!("{}%", if past { n(d, "used") } else { planned[k] }), ui::medium(12.0), if past { t.on_variant } else { t.on_surface });
                if !past && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { self.wp_sel = if sel { None } else { Some(wd) }; }
            }
            ui.add_space(6.0);
            ui.label(ui::muted(&t, &format!("{}% left{}.", n(p, "left"), if n(p, "autoDays") > 0.0 { format!(" · the {} day{} without a pin share it evenly, {}% each", n(p, "autoDays"), if n(p, "autoDays") > 1.0 { "s" } else { "" }, n(p, "autoEach")) } else { String::new() }), 12.0));
            ui.horizontal_wrapped(|ui| { for (c, l) in [(t.primary, "Already used"), (tint, "Planned")] { let (r, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover()); ui.painter().rect_filled(r, Rounding::same(3.0), c); ui.label(ui::muted(&t, l, 12.0)); ui.add_space(8.0); } ui.label(ui::muted(&t, "• pinned by you", 12.0)); });
            if let Some(wd) = self.wp_sel { if let Some(d) = days.iter().find(|d| n(d, "wd") as i64 == wd) { if s(d, "state") != "past" && !b(d, "start") {
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("{}: share of the whole week", WD_FULL[wd as usize % 7])).size(13.0).color(t.on_surface));
                    if !self.form.contains_key("wp_val") { self.form.insert("wp_val".into(), format!("{}", if b(d, "fixed") { n(d, "target") } else { n(d, "planned").round() })); }
                    let mut v = self.val("wp_val"); ui.add(egui::TextEdit::singleline(&mut v).desired_width(70.0)); self.form.insert("wp_val".into(), v);
                    ui.label(ui::muted(&t, "%", 13.0));
                                        if ui::button(ui, &t, "Pin", Kind::Filled, true).clicked() { if let Ok(x) = self.val("wp_val").trim().parse::<f64>() { if (0.0..=100.0).contains(&x) { self.wp_post(wd as f64, json!(x)); self.wp_sel = None; self.form.remove("wp_val"); } } }
                    if b(d, "fixed") && ui::button(ui, &t, "Share evenly", Kind::Outlined, true).clicked() { self.wp_post(wd as f64, Value::Null); self.wp_sel = None; self.form.remove("wp_val"); }
                    if ui::button(ui, &t, "Close", Kind::Outlined, true).clicked() { self.wp_sel = None; self.form.remove("wp_val"); }
                }); } } }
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
            ui.horizontal(|ui| { svg::icon(ui.painter(), "devices", ui.cursor().min + vec2(8.0, 8.0), 14.0, t.on_variant); ui.add_space(20.0); ui.label(ui::muted(&t, if s(r, "scope") == "account" { "All your devices" } else { "This computer only" }, 12.5)); });
            ui.add_space(6.0);
            let first = n(tt, "first"); let since = chrono::DateTime::from_timestamp_millis(first as i64).map(|d| d.format("since %-d %b %Y").to_string()).unwrap_or_default();
            let tiles: Vec<(&str, String, String)> = vec![
                ("API value", money(n(tt, "cost")), "what it would cost per token".into()), ("Tokens used", fm(n(tt, "tokens")), format!("{} written · {} read fresh", fm(n(tt, "out")), fm(n(tt, "in") + n(tt, "cw")))),
                ("Cached reads", fm(n(tt, "cr")), format!("saved about {}", money(n(tt, "cacheSaved")))), ("Sessions", format!("{}", n(tt, "sessions") as i64), format!("{} active days", n(tt, "activeDays") as i64)),
                ("Messages", fm(n(tt, "messages")), format!("{} prompts from you", n(tt, "prompts") as i64)), ("Longest streak", format!("{} {}", n(tt, "longestStreak") as i64, if n(tt, "longestStreak") == 1.0 { "day" } else { "days" }), if n(tt, "currentStreak") > 0.0 { format!("now {}", n(tt, "currentStreak") as i64) } else { "not today".into() }),
                ("Favorite model", if s(r, "favorite").is_empty() { "–".into() } else { s(r, "favorite") }, arr(&r["models"]).first().map(|m| format!("{}% of the cost", (n(m, "cost") / n(tt, "cost").max(0.0001) * 100.0).round() as i64)).unwrap_or_default()),
                ("Longest session", dur_ms(n(tt, "longestSessionMs")), since)];
            let cols = if ui.available_width() >= 720.0 { 4 } else { 2 };
            for chunk in tiles.chunks(cols) { ui.columns(cols, |c| for (i, (lab, v, sub)) in chunk.iter().enumerate() { ui::card(&mut c[i], &t, t.low, R_M, 12.0, |ui| { ui.set_width(ui.available_width()); ui.label(ui::muted(&t, lab, 12.0)); ui.label(RichText::new(v).font(ui::medium(21.0)).color(t.on_surface)); ui.label(ui::muted(&t, sub, 11.5)); }); }); ui.add_space(8.0); }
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
                ("By project", arr(&r["projects"]).iter().take(6).map(|p| (s(p, "cwd").trim_end_matches('/').rsplit('/').take(2).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("/"), n(p, "cost"), format!("{} tok · {} chats", fm(n(p, "tokens")), n(p, "sessions") as i64), n(p, "cost"))).collect())];
            for (title, list) in rows { if list.is_empty() { continue; } ui.label(ui::muted(&t, title, 12.5)); ui.add_space(4.0);
                for (name, cost, sub, _) in list { ui.horizontal(|ui| { let (nr, _) = ui.allocate_exact_size(vec2(130.0, 22.0), Sense::hover()); ui::fit_text(ui.painter(), pos2(nr.left(), nr.center().y), egui::Align2::LEFT_CENTER, &name, egui::FontId::proportional(13.0), t.on_surface, 126.0);
                    let wbar = (ui.available_width() - 250.0).clamp(30.0, 400.0); let (br, _) = ui.allocate_exact_size(vec2(wbar, 8.0), Sense::hover()); ui.painter().rect_filled(br, Rounding::same(4.0), t.highest);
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

fn limit_of(v: &Value) -> Option<api::Limit> { v.is_object().then(|| api::Limit { pct: n(v, "pct"), resets: n(v, "resetsAt") }) }
fn hello_word() -> String {
    const H: [&str; 12] = ["Hello!", "Olá!", "Hola!", "Bonjour!", "Ciao!", "Hallo!", "Hej!", "Merhaba!", "Salut!", "Namaste!", "Konnichiwa!", "Hei!"];
    let d = chrono::Local::now().format("%j").to_string().parse::<usize>().unwrap_or(0); H[d % H.len()].to_string()
}
fn pep_line() -> &'static str {
    const P: [&str; 8] = ["You are doing better than you think.", "Small steps still count.", "One thing at a time. You got this.", "Take a sip of water and carry on.", "Good work does not have to be loud.", "Ship it, then rest.", "Today is a good day to finish something.", "Breathe. The tests will pass."];
    let d = chrono::Local::now().format("%j").to_string().parse::<usize>().unwrap_or(0); P[d % P.len()]
}
