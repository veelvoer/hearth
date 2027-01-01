//! Settings: the pages that talk to the server (routines, memory, safety, keys and permissions).
use crate::api::{arr, b, n, s};
use crate::app::App;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, vec2, Color32, Margin, RichText, Rounding, Sense, Ui};
use serde_json::{json, Value};

const READY: [(&str, &str, &str); 3] = [
    ("Daily digest", "Look at what changed in my projects in the last 24 hours (commits, files, chats) and summarise it in 5 short lines.", "daily"),
    ("Server check", "Check this server: disk space, memory, failed services and the Hearth health. Report only what is wrong, in plain words.", "daily7"),
    ("Weekly security look", "Look through my projects for secrets, outdated dependencies and urgent TODOs. Report what you find. Do not change anything.", "week"),
];
fn when(sc: &Value) -> String {
    if s(sc, "type") == "interval" { let m = n(sc, "minutes"); if m >= 1440.0 { format!("Every {} days", (m / 1440.0).round()) } else if m >= 60.0 { format!("Every {} hours", (m / 60.0).round()) } else { format!("Every {} minutes", m.round()) } }
    else { format!("Every day at {}", if s(sc, "at").is_empty() { "09:00".into() } else { s(sc, "at") }) }
}

impl App {
    fn text_row(&self, ui: &mut Ui, mono: bool, a: &str, b2: &str, c: Option<Color32>) {
        let t = self.t; let mut r = RichText::new(a).size(13.5).color(c.unwrap_or(t.on_surface)); if mono { r = r.monospace(); }
        ui.label(r); if !b2.is_empty() { ui.label(ui::muted(&t, b2, 12.0)); }
    }

    // ───────── Routines ─────────
    pub fn p_routines(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (rt, tl, notes) = (self.d("routines"), self.d("timeline"), self.d("notes"));
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "calendar_clock", "Routines", "Claude works on a goal by itself, on a schedule, and writes down what it found. A new routine only reads, unless you let it edit files.");
            if self.failed(ui, &rt) { return; }
            for x in arr(&rt["routines"]) {
                let id = s(&x, "id");
                ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                    ui::row2(ui, 62.0, |ui| { ui.label(ui::label_m(&t, &s(&x, "name"), 14.0)); ui.label(ui::muted(&t, &format!("{}{}", when(&x["schedule"]), if s(&x, "mode") == "plan" { " · reads only" } else { " · can edit files" }), 12.5)); },
                        |ui| { if ui::toggle(ui, &t, b(&x, "enabled")) { self.act("/routines", json!({"update": {"id": id.clone(), "enabled": !b(&x, "enabled")}}), "routines", "/routines"); } });
                    ui.label(ui::muted(&t, &s(&x, "goal"), 12.5)); ui.add_space(6.0);
                    ui.horizontal(|ui| { if self.small_btn(ui, "Run now") { self.act("/routines", json!({"run": id.clone()}), "routines", "/routines"); } if ui::button(ui, &t, "Delete", Kind::DangerText, true).clicked() { self.act("/routines", json!({"remove": id.clone()}), "routines", "/routines"); } });
                });
                ui.add_space(8.0);
            }
            ui.label(ui::label_m(&t, "ADD A ROUTINE", 11.5).color(t.on_variant)); ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                for (name, goal, kind) in READY { if ui::chip(ui, &t, &format!("+ {name}"), false).clicked() {
                    let sc = match kind { "daily" => json!({"type": "daily", "at": "08:00"}), "daily7" => json!({"type": "daily", "at": "07:00"}), _ => json!({"type": "interval", "minutes": 10080}) };
                    self.act("/routines", json!({"add": {"name": name, "goal": goal, "schedule": sc, "mode": "plan"}}), "routines", "/routines"); } }
                if ui::chip(ui, &t, "My own…", !self.val("rt_open").is_empty()).clicked() { if self.val("rt_open").is_empty() { self.form.insert("rt_open".into(), "1".into()); } else { self.form.remove("rt_open"); } }
            });
            if !self.val("rt_open").is_empty() { ui.add_space(8.0); self.input(ui, "rt_name", "Name, e.g. Morning check", false); self.input(ui, "rt_goal", "What should Claude do? e.g. Look at my open pull requests and tell me which need me", false);
                if ui::button(ui, &t, "Add", Kind::Filled, !self.val("rt_name").trim().is_empty() && !self.val("rt_goal").trim().is_empty()).clicked() {
                    self.act("/routines", json!({"add": {"name": self.val("rt_name").trim(), "goal": self.val("rt_goal").trim(), "schedule": {"type": "daily", "at": "08:00"}, "mode": "plan"}}), "routines", "/routines"); self.form.remove("rt_open"); self.form.remove("rt_name"); self.form.remove("rt_goal"); } }
            let runs = arr(&tl["runs"]);
            if !runs.is_empty() { ui.add_space(12.0); ui.label(ui::label_m(&t, "WHAT IT DID", 11.5).color(t.on_variant)); ui.add_space(4.0);
                for x in runs {
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, &s(&x, "id"));
                    ui.painter().rect_filled(r, Rounding::same(R_M), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h));
                    let st = s(&x, "status"); ui.painter().circle_filled(egui::pos2(r.left() + 14.0, r.top() + 19.0), 4.0, if st == "done" { t.ok } else if st == "failed" { t.error } else { t.on_variant });
                    ui::fit_text(ui.painter(), egui::pos2(r.left() + 28.0, r.top() + 19.0), egui::Align2::LEFT_CENTER, &s(&x, "name"), ui::medium(13.5), t.on_surface, r.width() - 40.0);
                    let sum = if st == "running" { "Working on it…".to_string() } else { let m = s(&x, "summary").replace("**", "").replace('`', ""); let m = m.trim().to_string(); if m.is_empty() { if st == "failed" { "It did not finish.".into() } else { "Done.".into() } } else { m } };
                    ui::fit_text(ui.painter(), egui::pos2(r.left() + 28.0, r.top() + 39.0), egui::Align2::LEFT_CENTER, &sum, egui::FontId::proportional(12.0), t.on_variant, r.width() - 40.0);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && !s(&x, "session").is_empty() { self.tab = crate::app::Tab::Chats; self.open(&s(&x, "session")); }
                } }
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "brain", "What Claude remembers", "Short notes about you or how you like things. Claude gets them in every chat and routine.");
            if self.failed(ui, &notes) { return; }
            let list = arr(&notes["notes"]);
            if list.is_empty() { ui.label(ui::muted(&t, "Nothing yet. Add a note and Claude will know it from the next message on.", 13.0)); ui.add_space(6.0); }
            for x in list { let id = s(&x, "id"); ui::row2(ui, 100.0, |ui| { ui.label(RichText::new(s(&x, "text")).size(13.5).color(t.on_surface)); }, |ui| { if self.small_btn(ui, "Forget") { self.act("/memory", json!({"remove": id.clone()}), "notes", "/memory"); } }); ui.add_space(6.0); }
            self.input(ui, "note", "e.g. I use metric units and short answers", false);
            if ui::button(ui, &t, "Add a note", Kind::Outlined, !self.val("note").trim().is_empty()).clicked() { self.act("/memory", json!({"add": self.val("note").trim()}), "notes", "/memory"); self.form.remove("note"); }
        });
    }

    // ───────── Server ─────────
    pub fn p_server(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (mem, opts, sf, dec) = (self.d("memory"), self.d("opts"), self.d("safety2"), self.d("decisions"));
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "hard_drive", "Server memory", "The most memory the server program may use, as a share of the memory that is free when it starts. 75% is the default. It takes effect when the server starts again.");
            if self.failed(ui, &mem) { return; }
            let cur = n(&mem, "pct") as i64; let picked = self.val("mem_pick").parse::<i64>().unwrap_or(cur); let pk = if self.val("mem_pick").is_empty() { cur } else { picked };
            ui.horizontal_wrapped(|ui| { for (v, l) in [(25, "25%"), (50, "50%"), (75, "75% (default)"), (90, "90%"), (0, "No limit")] { if ui::chip(ui, &t, l, pk == v).clicked() { self.form.insert("mem_pick".into(), v.to_string()); } } });
            ui.add_space(6.0);
            let want = if pk == 0 { None } else { Some(((n(&mem, "availableMb") * pk as f64 / 100.0).min(n(&mem, "totalMb") * 0.9)).max(256.0).floor()) };
            ui.label(ui::muted(&t, &format!("{} MB free of {} MB. Using {} MB now. {}", n(&mem, "availableMb"), n(&mem, "totalMb"), n(&mem, "usedMb"), match want { Some(w) => format!("Limit for {pk}%: about {w} MB."), None => "No limit of its own.".into() }), 12.5));
            if pk != cur { ui.add_space(8.0); ui.horizontal(|ui| { let can = b(&mem, "canRestart");
                if ui::button(ui, &t, if can { "Save and restart the server" } else { "Save" }, Kind::Filled, true).clicked() { self.act("/admin/memory", json!({"pct": pk, "restart": can}), "memory", "/admin/memory"); self.form.remove("mem_pick"); self.api.toast(if can { "Saved. The server restarts now." } else { "Saved. It applies the next time the server starts." }); }
                if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove("mem_pick"); } }); }
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "battery_low", "When your usage runs out", "A chat that hits your plan limit stops. Hearth can ask you if it should carry on when your usage is back, or carry on without asking.");
            if self.failed(ui, &opts) { return; }
            let on = b(&opts, "autoContinue");
            if self.sw(ui, "Continue by itself when I have usage again", if on { "The chat carries on after the limit resets, and you get a heads-up." } else { "You get a notification and choose whether to continue." }, on) { self.act("/admin/options", json!({"autoContinue": !on}), "opts", "/admin/options"); }
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "heart_pulse", "Health check", "Looks at Claude Code, the projects folder, disk space and the chat files of this server, and says what to do about anything that is wrong.");
            let doc = self.d("doctor");
            if ui::button(ui, &t, if doc.is_null() { "Check now" } else { "Check again" }, Kind::Outlined, true).clicked() { let a = self.api.clone(); std::thread::spawn(move || a.hfetch("doctor", "/admin/doctor", false)); }
            if !doc.is_null() { ui.add_space(8.0); if !self.failed(ui, &doc) { for c in arr(&doc["checks"]) { self.row_status(ui, &s(&c, "name"), &format!("{}{}", s(&c, "text"), if s(&c, "fix").is_empty() { String::new() } else { format!(" {}", s(&c, "fix")) }), b(&c, "ok")); } } }
        });
    }

    /// How careful Claude is, what it may never do, and who can reach this server.
    pub fn p_safety(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (sf, dec, opts) = (self.d("safety2"), self.d("decisions"), self.d("opts")); let _ = &opts;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "shield_check", "Safety", "Before every run Hearth keeps a copy of the project, so you can undo everything Claude did. A budget stops runs that would cost more than you want. Backups copy your chats every night.");
            if self.failed(ui, &sf) { return; }
            let (bu, bk) = (&sf["budget"], &sf["backups"]);
            let go = |me: &App, patch: Value| me.act("/admin/safety", patch, "safety2", "/admin/safety");
            if self.sw(ui, "Plain language", "Claude explains in everyday words, without jargon or code unless you ask.", b(&sf, "plain")) { go(self, json!({"plain": !b(&sf, "plain")})); }
            let plans = sf["plans"].as_bool().unwrap_or(true);
            if self.sw(ui, "A plan with every task", "Off: start a message with /plan to get one anyway.", plans) { go(self, json!({"plans": !plans})); }
            // only a server that knows the guard says where it stands (older ones leave it out)
            if sf["guard"].is_boolean() || self.d("models")["guard"].as_bool() == Some(true) { let on = sf["guard"].as_bool().unwrap_or(true);
                if self.sw(ui, "Guard against hidden orders", "Web pages, files and mails can hide orders for Claude. Hearth warns Claude, tells you, and makes it ask before commands for the rest of that run.", on) { go(self, json!({"guard": !on})); } }
            let imp = s(&sf, "improve");
            if !imp.is_empty() { ui.label(RichText::new("Improve my prompts").size(14.0).color(t.on_surface)); ui.label(ui::muted(&t, "Haiku rewrites a prompt with more structure so Claude understands it better.", 12.5)); ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| { for (v, l) in [("off", "Off"), ("button", "Button"), ("auto", "Always")] { if ui::chip(ui, &t, l, imp == v).clicked() { go(self, json!({"improve": v})); } } }); ui.add_space(10.0); }
            let k = &sf["apiKey"];
            if k.is_object() {
                ui::row2(ui, 120.0, |ui| { ui.label(RichText::new("Run Claude on my API key").size(14.0).color(t.on_surface)); ui.label(ui::muted(&t, &if b(k, "set") { format!("Key ending in {}{}", s(k, "ends"), if b(k, "use") { " · in use" } else { " · not in use: your account is used" }) } else { "Off: Claude runs on your Claude account.".into() }, 12.5)); },
                    |ui| { if b(k, "set") { if ui::toggle(ui, &t, b(k, "use")) { go(self, json!({"useApiKey": !b(k, "use")})); } } else if self.small_btn(ui, "Add a key") { self.form.insert("key_open".into(), "1".into()); } });
                if !self.val("key_open").is_empty() || b(k, "set") { ui.add_space(6.0); self.input(ui, "api_key", if b(k, "set") { "Paste a new key (sk-ant-…)" } else { "sk-ant-…" }, true);
                    ui.horizontal(|ui| { if ui::button(ui, &t, if b(k, "set") { "Change key" } else { "Use this key" }, Kind::Outlined, !self.val("api_key").trim().is_empty()).clicked() { go(self, json!({"apiKey": self.val("api_key").trim(), "useApiKey": true})); self.form.remove("api_key"); self.form.remove("key_open"); }
                        if b(k, "set") && self.small_btn(ui, "Remove key") { go(self, json!({"apiKey": ""})); } }); }
                ui.add_space(10.0);
            }
            let snap = sf["snapshots"].as_bool().unwrap_or(true);
            if self.sw(ui, "Snapshot before every run", "A copy of the project folder, kept for the last 8 runs.", snap) { go(self, json!({"snapshots": !snap})); }
            for (label, key, vals) in [("Limit per day (at API prices, included in your plan)", "perDay", vec![0, 5, 10, 25, 50, 100]), ("Limit per chat", "perChat", vec![0, 2, 5, 10, 25])] {
                ui.label(ui::muted(&t, &if key == "perDay" { format!("{label} · used ${:.2}", n(bu, "usedDay")) } else { label.to_string() }, 12.5)); ui.add_space(4.0);
                let cur = n(bu, key) as i64;
                ui.horizontal_wrapped(|ui| { for v in vals { if ui::chip(ui, &t, &if v == 0 { "Off".to_string() } else { format!("${v}") }, cur == v).clicked() {
                    let (d, c) = (if key == "perDay" { v } else { n(bu, "perDay") as i64 }, if key == "perChat" { v } else { n(bu, "perChat") as i64 }); go(self, json!({"budget": {"perDay": d, "perChat": c}})); } } });
                ui.add_space(8.0);
            }
            let on = b(bk, "on");
            if self.sw(ui, "Nightly backup of the chats", "Between 2 and 5 at night, the last 7 are kept. Restoring never overwrites a chat that is newer.", on) { go(self, json!({"backups": !on})); }
            let last = arr(&bk["list"]).into_iter().next();
            ui.label(ui::muted(&t, &match &last { Some(l) => format!("Last: {}", chrono::DateTime::from_timestamp_millis(n(l, "at") as i64).map(|d| d.with_timezone(&chrono::Local).format("%-d %b").to_string() + " " + ui::time_of(n(l, "at"), false).as_str()).unwrap_or_default()), None => "No backup yet".into() }, 12.5)); ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| { if self.small_btn(ui, "Back up now") { go(self, json!({"backupNow": true})); } if let Some(l) = &last { if self.small_btn(ui, "Restore the last") { go(self, json!({"restoreBackup": s(l, "name")})); } } });
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "ban", "Never allow", "Claude asks before it runs a command. A word you add here is refused at once, without asking: for example \"rm -rf\" or \"sudo\". Below you see what was allowed and refused lately.");
            if self.failed(ui, &opts) { return; }
            for r in arr(&opts["denyRules"]) { let id = s(&r, "id"); ui::row2(ui, 100.0, |ui| { ui.label(RichText::new(s(&r, "label")).monospace().size(13.0).color(t.on_surface)); }, |ui| { if self.small_btn(ui, "Remove") { self.act("/admin/options", json!({"removeDeny": id.clone()}), "opts", "/admin/options"); } }); ui.add_space(4.0); }
            self.input(ui, "deny", "Command words, e.g. rm -rf", false);
            if ui::button(ui, &t, "Add", Kind::Outlined, !self.val("deny").trim().is_empty()).clicked() { self.act("/admin/options", json!({"addDeny": self.val("deny").trim()}), "opts", "/admin/options"); self.form.remove("deny"); }
            let lg = arr(&dec["decisions"]);
            if !lg.is_empty() { ui.add_space(10.0); ui.label(ui::label_m(&t, "LATELY", 11.5).color(t.on_variant)); ui.add_space(4.0);
                for x in lg { let res = s(&x, "result"); let c = if res.starts_with("denied") { t.error } else if res.starts_with("allowed") { t.ok } else { t.on_variant };
                    ui.horizontal_top(|ui| { ui::dot(ui, c, 8.0); ui.vertical(|ui| { ui.set_max_width(ui.available_width()); self.text_row(ui, true, &s(&x, "text").chars().take(120).collect::<String>(), &res, None); }); }); ui.add_space(4.0); } }
        });
        self.gap(ui);
        self.access_card(ui);
    }

    // ───────── Tools for Claude: tools, permissions, keys ─────────
    pub fn p_tools(&mut self, ui: &mut Ui) {
        let t = self.t;
        let (keys, opts, mcp) = (self.d("apikeys"), self.d("opts"), self.d("mcp"));
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "tool", "Add a tool for Claude", "Ready-made tools that you add with one tap. New chats can use them. Some need a key from the service.");
            if self.failed(ui, &mcp) { return; }
            for tl in arr(&mcp["tools"]) { let id = s(&tl, "id"); let needs = s(&tl, "needs"); let fk = format!("tool_{id}");
                ui::row2(ui, 90.0, |ui| { ui.label(RichText::new(s(&tl, "name")).size(14.0).color(t.on_surface)); ui.label(ui::muted(&t, &s(&tl, "about"), 12.5)); },
                    |ui| { if self.small_btn(ui, "Add") && (needs.is_empty() || !self.val(&fk).trim().is_empty()) { let (a, body) = (self.api.clone(), json!({"id": id.clone(), "secret": self.val(&fk).trim()})); std::thread::spawn(move || match a.hcall("POST", "/mcp/install", Some(body)) { Ok(r) => a.toast(if s(&r, "text").is_empty() { "Added.".into() } else { s(&r, "text") }), Err(e) => a.toast(e) }); } });
                if !needs.is_empty() { self.input(ui, &fk, &format!("Needs {needs}. Paste it here"), true); }
                ui.add_space(6.0); }
        });
    }

    /// Keys for your own programs, and how much Claude may do on the server.
    pub fn p_keys(&mut self, ui: &mut Ui) {
        let t = self.t; let (opts, keys) = (self.d("opts"), self.d("apikeys"));
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "lock", "Server permissions", "Choose how much Claude may do on your server. Nothing here applies to your own computers.");
            if self.failed(ui, &opts) { return; }
            let go = |me: &App, p: Value| me.act("/admin/options", p, "opts", "/admin/options");
            if b(&opts, "outsideAvailable") { let on = opts["outside"].as_bool().unwrap_or(true); if self.sw(ui, "Work outside the projects folder", "Browse the whole server and start a chat in any folder.", on) { go(self, json!({"outside": !on})); } }
            if b(&opts, "bypassFixed") { ui::row2(ui, 50.0, |ui| { ui.label(RichText::new("Allow Full auto").size(14.0).color(t.on_surface)); ui.label(ui::muted(&t, "Claude may run anything in a chat that is set to Full auto, without asking.", 12.5)); }, |ui| { ui.label(ui::muted(&t, "fixed", 12.0)); }); ui.add_space(8.0); }
            else if self.sw(ui, "Allow Full auto", "Claude may run anything in a chat that is set to Full auto, without asking.", b(&opts, "bypass")) { go(self, json!({"bypass": !b(&opts, "bypass")})); }
            if self.sw(ui, "Allow chats with root rights", "A chat can run as root through sudo, and Claude is told it is root. Friends’ prompts in a shared chat never run as root.", b(&opts, "root")) { go(self, json!({"root": !b(&opts, "root")})); }
            if b(&opts, "root") { let rr = &opts["rootReady"];
                ui::card(ui, &t, if b(rr, "ok") { t.low } else { t.secondary_container }, R_M, 12.0, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(if b(rr, "ok") { format!("Ready. {}", s(rr, "how")) } else { format!("Not possible yet: {}", if s(rr, "why").is_empty() { "sudo is not available.".into() } else { s(rr, "why") }) }).size(12.5).color(t.on_surface)); });
                ui.add_space(6.0); ui.horizontal_wrapped(|ui| { if self.small_btn(ui, "Check again") { go(self, json!({"recheck": true})); } if !b(rr, "ok") && !s(rr, "line").is_empty() && self.small_btn(ui, "Copy the sudoers line") { ui.ctx().copy_text(s(rr, "line")); self.api.toast("Copied. Add it with: sudo visudo"); } }); ui.add_space(8.0); }
            ui::sub(ui, &t, "Commands allowed for good"); ui.add_space(4.0);
            let rules = arr(&opts["rules"]);
            if rules.is_empty() { ui.label(ui::muted(&t, "None yet. When Claude asks to run a command, choose “Always allow”.", 12.5)); }
            for r in rules { let id = s(&r, "id"); ui::row2(ui, 100.0, |ui| { ui.label(RichText::new(if s(&r, "label").is_empty() { s(&r, "prefix") } else { s(&r, "label") }).monospace().size(13.0).color(t.on_surface)); }, |ui| { if self.small_btn(ui, "Remove") { go(self, json!({"removeRule": id.clone()})); } }); ui.add_space(4.0); }
            ui.add_space(4.0); self.input(ui, "allow", "Add a command, e.g. npm test", false);
            if ui::button(ui, &t, "Add", Kind::Outlined, !self.val("allow").trim().is_empty()).clicked() { go(self, json!({"addPrefix": self.val("allow").trim()})); self.form.remove("allow"); }
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "key_round", "API keys", "Keys for your own apps. They use your plan's usage instead of credits. Low usage keys may only use light models, high usage keys the strong ones, general keys everything.");
            if self.failed(ui, &keys) { return; }
            if !keys["keys"].is_array() { ui.label(ui::muted(&t, "This server has no API keys yet. Update it first.", 13.0)); return; }
            let fresh = self.d("freshkey");
            if fresh.is_object() { ui::card(ui, &t, t.secondary_container, R_M, 12.0, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new("Copy your key now. It is shown only once.").font(ui::medium(13.0)).color(t.on_secondary_container)); ui.label(RichText::new(s(&fresh, "key")).monospace().size(12.0).color(t.on_secondary_container));
                ui.horizontal(|ui| { if ui::button(ui, &t, "Copy", Kind::Filled, true).clicked() { ui.ctx().copy_text(s(&fresh, "key")); self.api.toast("Key copied"); } if ui::button(ui, &t, "Done", Kind::Text, true).clicked() { self.api.put("freshkey", Value::Null); } }); }); ui.add_space(8.0); }
            let list = arr(&keys["keys"]);
            for k in &list { let id = s(k, "id");
                ui::row2(ui, 170.0, |ui| { ui.label(ui::label_m(&t, &s(k, "name"), 14.0)); ui.label(ui::muted(&t, &format!("{} · …{} · {} today{}{}", s(k, "kind"), s(k, "ends"), n(k, "usedToday"), if n(k, "perDay") > 0.0 { format!("/{}", n(k, "perDay")) } else { String::new() }, if b(k, "revoked") { " · revoked" } else { "" }), 12.0)); },
                    |ui| { if ui::button(ui, &t, "Delete", Kind::DangerText, true).clicked() { self.act("/admin/apikeys/delete", json!({"id": id.clone()}), "apikeys", "/admin/apikeys"); } if !b(k, "revoked") && self.small_btn(ui, "Revoke") { self.act("/admin/apikeys/revoke", json!({"id": id.clone()}), "apikeys", "/admin/apikeys"); } });
                ui.add_space(6.0); }
            if list.is_empty() { ui.label(ui::muted(&t, "No keys yet.", 13.0)); ui.add_space(6.0); }
            ui.label(ui::muted(&t, "New key", 12.5)); ui.add_space(4.0);
            let kind = if self.val("nk_kind").is_empty() { "low".to_string() } else { self.val("nk_kind") };
            ui.horizontal_wrapped(|ui| { for (v, l) in [("low", "Low usage"), ("high", "High usage"), ("general", "General")] { if ui::chip(ui, &t, l, kind == v).clicked() { self.form.insert("nk_kind".into(), v.into()); } } });
            ui.add_space(6.0); self.input(ui, "nk_name", "Name, e.g. my bot", false); self.input(ui, "nk_days", "Expires in days (empty: never)", false); self.input(ui, "nk_perday", "Requests a day (empty: no limit)", false);
            if ui::button(ui, &t, "Make key", Kind::Filled, true).clicked() {
                let body = json!({"kind": kind, "name": self.val("nk_name"), "expiresInDays": self.val("nk_days").trim().parse::<u32>().unwrap_or(0), "perDay": self.val("nk_perday").trim().parse::<u32>().unwrap_or(0)});
                let a = self.api.clone(); std::thread::spawn(move || { match a.hcall("POST", "/admin/apikeys", Some(body)) { Ok(r) => a.put("freshkey", r), Err(e) => a.toast(e) } a.hfetch("apikeys", "/admin/apikeys", false); });
            }
        });
        self.gap(ui);
        self.limited_card(ui);
    }
}
