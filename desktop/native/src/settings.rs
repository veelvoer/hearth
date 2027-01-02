//! Settings: the same menu as the web-based app (groups on the left, a search, the cards of one place on the right).
use crate::api::{self, arr, b, n, s};
use crate::app::App;
use crate::svg;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, pos2, vec2, Align, Color32, Id, Layout, Margin, RichText, Rounding, ScrollArea, Sense, Shape, Ui};
use serde_json::{json, Value};

/// id, title, what it shows
pub const FUN_FEATURES: [(&str, &str, &str); 16] = [
    ("water", "Water used", "A rough guess of the water that cooling the data centres took for what Claude wrote."),
    ("energy", "Energy used", "The electricity behind your replies, shown as phone charges."),
    ("coffee", "Coffee money", "What your Claude work would have cost at API prices, counted in cups of coffee."),
    ("words", "Words written", "How much Claude wrote for you, in words and book pages."),
    ("streak", "Streak", "How many days in a row you used Claude Code."),
    ("favorite", "Favourite model", "The model that did most of your work."),
    ("busiest", "Busiest day", "The day you used Claude the most."),
    ("weekend", "Weekend share", "How much of your work happens on a Saturday or Sunday."),
    ("longest", "Longest chat", "Your longest session in one go."),
    ("cache", "Cache savings", "What caching saved you, at API prices."),
    ("co2", "CO₂", "A rough guess of the CO₂ behind the electricity, shown as meters driven in a car."),
    ("timesaved", "Time saved", "How long it would have taken to type what Claude wrote, at 40 words a minute."),
    ("bulb", "Light bulb", "The energy used, as hours of a 10 watt LED bulb."),
    ("bottles", "Water bottles", "The water estimate, as bottles of half a litre."),
    ("pizza", "Pizza money", "What your Claude work would have cost at API prices, in pizzas of 15 dollars."),
    ("perprompt", "Cost per prompt", "What one prompt of yours is worth on average, at API prices."),
];
pub const FUN_TOYS: [(&str, &str, &str); 6] = [
    ("confetti", "Confetti", "A burst of confetti when Claude finishes."),
    ("sounds", "Little sounds", "A tiny beep when you send and when Claude is done."),
    ("pep", "Daily pep talk", "A kind line on Home, a new one every day."),
    ("hello", "Hello, world", "Home greets you in another language each day."),
    ("ember", "Ember", "A little flame on Home. Poke it."),
    ("verbs", "Playful status words", "Words like Pondering… and Flibbertigibbeting… while Claude is working."),
];
pub fn fun_icon(id: &str) -> &'static str { match id { "water" => "droplets", "energy" => "zap", "coffee" => "coffee", "words" => "type", "streak" | "ember" => "flame", "favorite" => "star", "busiest" => "calendar_days", "weekend" => "sun", "longest" => "timer", "cache" => "database", "co2" => "cloud", "timesaved" => "hourglass", "bulb" => "bulb", "bottles" => "cup_soda", "pizza" => "pizza", "perprompt" => "receipt", "confetti" => "party", "sounds" => "volume", "pep" => "heart", "hello" => "hand", "verbs" => "wand_sparkles", _ => "sparkle" } }
/// id, icon, label, group, words the search also looks at
pub const NAV: [(&str, &str, &str, &str, &str); 13] = [
    ("devices", "devices", "Computers and servers", "", "sync your devices computers servers connect phone qr code scan pair projects chats"),
    ("look", "paint", "Look and feel", "", "design appearance style mode theme dark light accent color animations startup login"),
    ("notifications", "bell", "Notifications and alerts", "", "alerts call me notify needs your ok question done test"),
    ("safety", "lock", "Safety", "", "safety backup budget limit plan plain language improve never allow access lost remove limited keys devices"),
    ("routines", "calendar_clock", "Routines", "", "routine schedule remember notes memory what it did"),
    ("updates", "cloud_download", "Updates", "", "update version github release"),
    ("help", "support", "Help and support", "", "support contact email bug keys keyboard shortcuts"),
    ("about", "info", "About", "", "version source release notes"),
    ("server", "server", "Server", "Advanced", "memory usage runs out health check"),
    ("tools", "tool", "Tools for Claude", "Advanced", "tool command mcp add"),
    ("keys", "key_round", "Keys and permissions", "Advanced", "api key keys permissions root full auto"),
    ("mods", "puzzle", "Mods", "Advanced", "mods add-on look change theme code share export import mod maker ai"),
    ("phone", "smartphone", "Phone mods", "Advanced", "phone mods mobile android app accent colour text size dark light corners animations mod maker ai"),
];

impl App {
    pub fn d(&self, k: &str) -> std::sync::Arc<Value> { self.st.lock().unwrap_or_else(|e| e.into_inner()).data.get(k).cloned().unwrap_or_else(|| std::sync::Arc::new(Value::Null)) }
    pub fn flag(&self, k: &str, def: bool) -> bool { self.setting(k).as_bool().unwrap_or(def) }
    pub fn val(&self, k: &str) -> String { self.form.get(k).cloned().unwrap_or_default() }
    /// A text field in the surface tones; what you type is kept under `key`.
    pub fn input(&mut self, ui: &mut Ui, key: &str, hint: &str, pass: bool) {
        let t = self.t; let id = Id::new(("in", key)); let stroke = ui::focus_ring(ui, &t, id, ui.memory(|m| m.has_focus(id))); let sref = self.form.entry(key.to_string()).or_default();
        egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).stroke(stroke).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| { ui.add(egui::TextEdit::singleline(sref).id(id).hint_text(hint).password(pass).frame(false).desired_width(f32::INFINITY)); });
        ui.add_space(6.0);
    }
    /// Words on the left, a switch on the right. True when it was pressed.
    pub fn sw(&self, ui: &mut Ui, title: &str, sub: &str, on: bool) -> bool {
        let t = self.t; let mut hit = false;
        let top = ui.cursor().min; let w = ui.available_width(); ui::row2(ui, 62.0, |ui| { ui.label(RichText::new(title).size(14.0).color(t.on_surface)); if !sub.is_empty() { ui.label(ui::muted(&t, sub, 12.5)); } }, |ui| { hit = ui::toggle(ui, &t, on); });
        let r = egui::Rect::from_min_max(top, pos2(top.x + w, ui.cursor().top())); crate::finder::spot(ui, &t, r, title);
        ui.add_space(8.0); hit
    }
    /// A switch that is one of the settings of the app.
    pub fn trow(&self, ui: &mut Ui, key: &str, def: bool, title: &str, sub: &str) { let on = self.flag(key, def); if self.sw(ui, title, sub, on) { self.set_setting(key, json!(!on)); } }
    /// The note under a card when its data could not be had. True when it was drawn.
    pub fn failed(&self, ui: &mut Ui, v: &Value) -> bool {
        if v.is_null() { ui.label(ui::muted(&self.t, "Loading…", 13.0)); return true; }
        let e = s(v, "_error"); if e.is_empty() { return false; }
        let msg = if e.contains("404") || e.to_lowercase().contains("not found") || e.to_lowercase().contains("unknown") { "This server is too old for this. Update it first.".to_string() } else { e };
        ui.label(RichText::new(msg).size(13.0).color(self.t.error)); true
    }
    pub fn act(&self, path: &str, body: Value, key: &str, get: &str) { self.api.act(path, body, key, get, false); }
    pub fn small_btn(&self, ui: &mut Ui, label: &str) -> bool { ui::button(ui, &self.t, label, Kind::Outlined, true).clicked() }
    pub fn gap(&self, ui: &mut Ui) { ui.add_space(14.0); }

    /// The servers and computers the app knows (the same list the web-based app keeps).
    pub fn machines(&self) -> Vec<Value> {
        { let c = self.mach_cache.borrow(); if c.0.elapsed().as_secs() < 3 { return c.1.clone(); } }
        let v = std::fs::read_to_string(self.dir.join("state.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|j| arr(&j["machines"])).unwrap_or_default();
        *self.mach_cache.borrow_mut() = (std::time::Instant::now(), v.clone()); v
    }
    fn remove_machine(&self, id: &str) {
        let p = self.dir.join("state.json");
        if let Some(mut j) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
            if let Some(a) = j.get_mut("machines").and_then(|m| m.as_array_mut()) { a.retain(|m| s(m, "id") != id); }
            let tmp = p.with_extension("json.native-tmp"); if std::fs::write(&tmp, j.to_string()).is_ok() { let _ = std::fs::rename(&tmp, &p); }
        }
    }
    pub fn goto_setting(&mut self, id: &str) { self.set_page = id.to_string(); self.set_search.clear(); self.last_fetch = std::time::Instant::now() - std::time::Duration::from_secs(60); }

    /// Loads what the open page shows (again every few seconds while it is open).
    pub fn settings_refresh(&mut self) {
        if self.last_fetch.elapsed().as_secs() < 8 { return; }
        self.last_fetch = std::time::Instant::now();
        let (a, page) = (self.api.clone(), self.set_page.clone());
        std::thread::spawn(move || match page.as_str() {
            "devices" => { a.hfetch("sync", "/sync/status", true); a.hfetch("hubstatus", "/status", false); a.hfetch("computers", "/computers", true); }
            "safety" => { a.hfetch("safety2", "/admin/safety", false); a.hfetch("decisions", "/admin/decisions?tail=12", false); a.hfetch("opts", "/admin/options", false); a.hfetch("keys", "/keys", false); }
            "keys" => { a.hfetch("keys", "/keys", false); a.hfetch("apikeys", "/admin/apikeys", false); a.hfetch("opts", "/admin/options", false); }
            "updates" => { a.hfetch("status", "/status", true); a.hfetch("hubstatus", "/status", false); }
            "mods" => { a.load_mods(); }
            "phone" => { a.hfetch("phonemods", "/mods?full=1", false); }
            "routines" => { a.hfetch("routines", "/routines", false); a.hfetch("timeline", "/routines/timeline?tail=12", false); a.hfetch("notes", "/memory", false); }
            "server" => { a.hfetch("memory", "/admin/memory", false); a.hfetch("opts", "/admin/options", false); }
            "tools" => { a.hfetch("opts", "/admin/options", false); a.hfetch("mcp", "/mcp/catalog", false); }
            _ => {}
        });
    }

    pub fn settings_page(&mut self, ui: &mut Ui) {
        self.settings_refresh();
        let full = ui.max_rect();
        let nav_w = 300.0f32.min(full.width() * 0.4);
        let nav = egui::Rect::from_min_max(full.min + vec2(16.0, 12.0), pos2(full.min.x + nav_w, full.max.y));
        let body = egui::Rect::from_min_max(pos2(nav.max.x + 12.0, full.min.y), pos2(full.max.x, full.max.y));
        ui.allocate_ui_at_rect(nav, |ui| self.settings_nav(ui));
        ui.allocate_ui_at_rect(body, |ui| {
            let t = self.t; let avail = ui.available_width(); let w = (avail - 24.0).min(760.0);
            let sa = ui::scrolled(ui.ctx(), "settings", ScrollArea::vertical().id_salt(("settings", &self.set_page)).auto_shrink([false, false]));
            let age = if t.motion { ui::age(ui.ctx(), Id::new(("setpage", &self.set_page))) } else { 9.0 };
            let outer = ui.ctx().data(|d| d.get_temp::<f32>(Id::new("place_age"))).unwrap_or(9.0); let age = if (age - outer).abs() < 0.03 { 9.0 } else { age };   // arriving at Settings fades it all in once, not twice
            ui::enter(ui, age, 8.0, |ui| sa.show(ui, |ui| {
                ui.horizontal(|ui| { ui.add_space(4.0); ui.vertical(|ui| {
                    ui.set_width(w); ui.add_space(20.0);
                    let q = self.set_search.trim().to_lowercase();
                    let pages = self.nav_items();
                    let _ = q; let title = pages.iter().find(|p| p.0 == self.set_page).map(|p| p.2).unwrap_or("Computers and servers");
                    ui.label(RichText::new(title).font(ui::medium(34.0)).color(t.on_surface));
                    ui.add_space(12.0);
                    let id = self.set_page.clone(); self.draw_page(ui, &id);   // while you search, the page stays: what you press in the list opens
                    ui.add_space(28.0);
                }); });
                ui::dock_end(ui);
            }));
        });
    }

    fn nav_items(&self) -> Vec<(String, &'static str, &'static str, &'static str, &'static str)> {
        let mut v: Vec<_> = NAV.iter().map(|x| (x.0.to_string(), x.1, x.2, x.3, x.4)).collect();
        if self.flag("betaUnlocked", false) { let at = 7; v.insert(at, ("beta".into(), "tour", "Beta features", "", "beta fun extra cards numbers")); }
        v
    }

    fn settings_nav(&mut self, ui: &mut Ui) {
        let t = self.t;
        ui.add_space(8.0); ui.label(RichText::new("Settings").font(ui::medium(34.0)).color(t.on_surface));
        ui.add_space(14.0);
        let sid = Id::new("setsearch"); let sst = ui::focus_ring(ui, &t, sid, ui.memory(|m| m.has_focus(sid)));
        egui::Frame::none().fill(t.high).rounding(Rounding::same(24.0)).stroke(sst).inner_margin(Margin::symmetric(18.0, 12.0)).show(ui, |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.set_search).id(sid).hint_text("Find a setting").frame(false).desired_width(f32::INFINITY));
        });
        ui.add_space(10.0);
        let q = self.set_search.trim().to_lowercase();
        let items = self.nav_items();
        let marker_id = Id::new("snav_marker");
        let mut last = ""; let mut go: Option<String> = None;
        ui::scrolled(ui.ctx(), "nav", ScrollArea::vertical().id_source("snav").auto_shrink([false, false])).show(ui, |ui| {
            // the marker lives inside the list (it is cut off and scrolls with it, so it never stands empty below it); its place counts from the top of the list
            let slot = ui.painter().add(Shape::Noop); let top = ui.cursor().top(); let mut sel: Option<egui::Rect> = None;
            if !q.is_empty() {
                let hits = crate::finder::find(&q, &items); if hits.is_empty() { ui.label(ui::muted(&t, &format!("Nothing matches “{}”.", self.set_search.trim()), 13.0)); }
                let enter = ui.memory(|m| m.focused().is_none()) && ui.input(|i| i.key_pressed(egui::Key::Enter));
                for (i, (page, part, aim)) in hits.into_iter().enumerate() {
                    let Some(p) = items.iter().find(|p| p.0 == page) else { continue };
                    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, &format!("hit{page}{}", part.unwrap_or("")));
                    ui.painter().rect_filled(r, Rounding::same(20.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.07), h)); ui::ripple(ui, &resp, r, t.on_variant.gamma_multiply(0.16), &t);
                    svg::icon(ui.painter(), p.1, pos2(r.left() + 26.0, r.center().y), 20.0, t.on_variant);
                    let sub = if part.is_some() { format!("In {}", p.2) } else { "The whole page".to_string() };
                    ui::fit_text(ui.painter(), pos2(r.left() + 52.0, r.center().y - 9.0), egui::Align2::LEFT_CENTER, part.unwrap_or(p.2), ui::medium(14.5), t.on_surface, r.width() - 62.0);
                    ui::fit_text(ui.painter(), pos2(r.left() + 52.0, r.center().y + 10.0), egui::Align2::LEFT_CENTER, &sub, egui::FontId::proportional(12.5), t.on_variant, r.width() - 62.0);
                    if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() || (enter && i == 0) {   // the list stays, so you can try the next one
                        self.set_page = page.clone(); self.last_fetch = std::time::Instant::now() - std::time::Duration::from_secs(60);
                        if let Some(x) = aim { crate::finder::aim(ui.ctx(), x); }
                    }
                }
            }
            for p in items.iter().filter(|_| q.is_empty()) {
                if q.is_empty() && p.3 != last { last = p.3; ui.add_space(12.0); ui.label(ui::label_m(&t, p.3, 12.5).color(t.on_variant)); ui.add_space(4.0); }
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::click());
                let on = p.0 == self.set_page && q.is_empty();
                if on { sel = Some(r); }
                let (h, _, near) = ui::state(ui, &resp, on, &p.0);
                ui.painter().rect_filled(r, Rounding::same(24.0), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.07), h * (1.0 - near)));
                let c = ui::lerp(t.on_variant, t.on_secondary_container, near);
                ui::ripple(ui, &resp, r, c.gamma_multiply(0.16), &t);
                svg::icon(ui.painter(), p.1, pos2(r.left() + 26.0, r.center().y), 20.0, c);
                ui::fit_text(ui.painter(), pos2(r.left() + 52.0, r.center().y), egui::Align2::LEFT_CENTER, p.2, ui::medium(14.5), ui::lerp(t.on_surface, t.on_secondary_container, near), r.width() - 62.0);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { go = Some(p.0.clone()); }
            }
            if let Some(r) = sel {
                let y = top + ui::glide(ui.ctx(), marker_id, r.top() - top, 22.0, t.motion);
                ui.painter().set(slot, Shape::rect_filled(egui::Rect::from_min_size(pos2(r.left(), y), r.size()), Rounding::same(24.0), t.secondary_container));
                if self.val("nav_shown") != self.set_page { self.form.insert("nav_shown".into(), self.set_page.clone()); ui.scroll_to_rect(r.expand2(vec2(0.0, 24.0)).with_max_y(r.bottom() + 24.0 + ui::dock_room()), None); }   // the chosen place is always in view, and not behind the dock
            }
            ui::dock_end(ui);
        });
        if let Some(id) = go { self.goto_setting(&id); }
    }

    fn draw_page(&mut self, ui: &mut Ui, id: &str) {
        match id {
            "devices" => self.p_devices(ui), "updates" => self.p_updates(ui), "notifications" => self.p_notifications(ui), "look" => self.p_look(ui),
            "routines" => self.p_routines(ui), "mods" => self.p_mods(ui), "phone" => self.p_phone(ui), "server" => self.p_server(ui), "safety" => self.p_safety(ui), "keys" => self.p_keys(ui), "tools" => self.p_tools(ui), "help" => self.p_help(ui), "beta" => self.p_beta(ui), _ => self.p_about(ui),
        }
    }

    pub fn row_status(&self, ui: &mut Ui, name: &str, sub: &str, ok: bool) {
        let t = self.t;
        ui::row2(ui, 70.0, |ui| { ui.label(RichText::new(name).size(14.5).color(t.on_surface)); ui.label(ui::muted(&t, sub, 12.5)); }, |ui| ui::pill(ui, &t, ok));
        ui.add_space(6.0);
    }

    // ───────── Devices ─────────
    fn p_devices(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.phone_card(ui); self.gap(ui);
        let (sync, hub, comps, linked) = (self.d("sync"), self.d("hubstatus"), self.d("computers"), self.st.lock().unwrap_or_else(|e| e.into_inner()).linked.clone());
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "refresh_cw", "Sync", "Your project files and chats are kept the same on this computer, your server and your phone. “Sync now” checks right away.");
            if !b(&sync, "linked") { ui.label(ui::muted(&t, "Not connected to a server yet. Connect one under “Your servers” and your files and chats will stay the same everywhere.", 13.0)); return; }
            let ago = |at: f64| if at > 0.0 { ui::ago_long(at) } else { "not yet".into() };
            let (f, c) = (&sync["files"]["last"], &sync["last"]);
            self.row_status(ui, "Project files", &if f.is_object() { format!("{} files kept the same · last check {}", n(f, "files"), ago(n(f, "at"))) } else { "Waiting for the first check".into() }, b(f, "ok"));
            self.row_status(ui, "Chats", &if c.is_object() { format!("{} chats · last check {}", n(c, "localChats"), ago(n(c, "at"))) } else { "Waiting for the first check".into() }, b(c, "ok"));
            let rej = arr(&sync["files"]["rejected"]);
            if !rej.is_empty() { ui.label(ui::muted(&t, "Projects you said no to (they are not copied to this computer):", 12.5)); ui.add_space(4.0);
                for r in rej { let name = r.as_str().unwrap_or("").to_string(); ui::row2(ui, 130.0, |ui| { ui.label(RichText::new(&name).size(14.0).color(t.on_surface)); }, |ui| { if self.small_btn(ui, "Offer again") { self.api.act("/sync/projects/allow", json!({"names": [name.clone()]}), "sync", "/sync/status", true); } }); ui.add_space(4.0); } }
            ui.add_space(4.0);
            if ui::button_w(ui, &t, "Sync now", Kind::Outlined, true, Some(ui.available_width())).clicked() { self.api.act("/sync/now", json!({}), "sync", "/sync/status", true); }
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "monitor_smartphone", "Your devices", "How the server, this computer, the synced projects folder and your phone fit together.");
            let _ = &comps; let server = self.machines().into_iter().find(|m| b(m, "secure")).map(|m| json!({"name": s(&m, "name"), "online": !hub.is_null() && s(&hub, "_error").is_empty()}));
            match server {
                None => { ui.label(ui::muted(&t, "Connect your server below (paste the pairing link in “Your servers”). Then your laptop, the server and your phone work as one: chats and projects stay in sync, and work moves to your laptop whenever it is online.", 13.0)); }
                Some(sv) => {
                    let online = b(&sv, "online"); let q = n(&hub, "queued") as i64;
                    self.row_status(ui, &format!("Server · {}", s(&sv, "name")), &if online { format!("Online. {}", if q > 0 { format!("{q} task(s) waiting for your laptop.") } else { "Nothing waiting.".into() }) } else { { let e = s(&hub, "_error"); if e.contains("does not accept") { e } else if e.is_empty() { "Cannot be reached right now. It reconnects on its own.".into() } else { format!("{e}. It tries again on its own.") } } }, online);
                    let me = hostname(); let lap = s(&hub, "laptop"); let ok = online && !lap.is_empty() && lap.eq_ignore_ascii_case(&me);
                    self.row_status(ui, &format!("This laptop · {me}"), if ok { "Linked: the server hands work to it while it is online." } else if online { "Not linked yet (a moment after startup, or restart the app)." } else { "Waiting for the server." }, ok);
                    self.row_status(ui, "Phone", if n(&hub, "listeners") > 1.0 { "Connected devices are listening for updates." } else { "No phone is connected right now." }, n(&hub, "listeners") > 1.0);
                    let code = s(&self.d("phone"), "code");
                    if code.is_empty() { if self.small_btn(ui, "Add a phone") { let a = self.api.clone(); std::thread::spawn(move || match a.hcall("POST", "/pair/new", Some(json!({}))) { Ok(r) => a.put("phone", r), Err(e) => a.toast(e) }); } }
                    else { ui.label(ui::muted(&t, "On your phone: Settings → Computers and servers → Add. Enter the address and this code (valid 10 minutes):", 12.5));
                        let c6 = if code.len() == 6 { format!("{} {}", &code[..3], &code[3..]) } else { code.clone() };
                        ui.label(RichText::new(c6).monospace().size(30.0).color(t.on_surface));
                        ui.label(ui::muted(&t, &self.api.hub().0, 12.0)); }
                }
            }
        });
        self.gap(ui);
        self.computers_card(ui);
    }

    // ───────── Updates ─────────
    fn p_updates(&mut self, ui: &mut Ui) {
        let t = self.t; let cur = env!("CARGO_PKG_VERSION");
        let (up, status, hub) = (self.d("update"), self.d("status"), self.d("hubstatus"));
        if up.is_null() && self.val("upd_asked").is_empty() { self.form.insert("upd_asked".into(), "1".into()); self.api.check_update(); }
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "cloud_download", "Updates", "Hearth looks on GitHub for a newer version. The app and your server update themselves; press Update when it shows.");
            let latest = s(&up, "latest"); let newer = !latest.is_empty() && vnum(&latest) > vnum(cur);
            let ev = s(&up, "_error");
            self.row_status(ui, "This app", &if !ev.is_empty() { ev.clone() } else if latest.is_empty() { "Checking…".into() } else if newer { format!("Version {latest} is ready (you have {cur}).") } else { format!("Up to date ({cur}).") }, !newer && ev.is_empty());
            let sv = s(&hub, "version").to_string(); let sv = if sv.is_empty() { s(&status, "version") } else { sv };
            if !sv.is_empty() { self.row_status(ui, "Server", &if !latest.is_empty() && vnum(&latest) > vnum(&sv) { format!("Version {latest} is ready (it has {sv}).") } else { format!("Up to date ({sv}).") }, latest.is_empty() || vnum(&latest) <= vnum(&sv)); }
            // this computer's own background service (what chats run through when no server is linked): it can be far behind the app
            let lv = s(&status, "version"); let linked = !s(&hub, "version").is_empty();
            if linked && !lv.is_empty() { let behind = vnum(cur) > vnum(&lv); self.row_status(ui, "This computer's service", &if behind { format!("Version {lv}, older than this app ({cur}). Update it to get the newest features.") } else { format!("Up to date ({lv}).") }, !behind); }
            self.row_status(ui, "Phone app", "Updates itself.", true);
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if ui::button(ui, &t, "Check", Kind::Outlined, true).clicked() { self.api.check_update(); }
                let srv_old = !sv.is_empty() && !latest.is_empty() && vnum(&latest) > vnum(&sv);
                if srv_old && ui::button(ui, &t, "Update server", Kind::Filled, true).clicked() { self.api.update_server(); }
                if !lv.is_empty() && vnum(cur) > vnum(&lv) && ui::button(ui, &t, if linked { "Update this computer's service" } else { "Update background service" }, Kind::Filled, true).clicked() { self.api.update_local(); }
                if newer && ui::button(ui, &t, "Update now", Kind::Filled, true).clicked() { if cfg!(any(target_os = "linux", windows)) { self.api.install_update(latest.clone()); } else { open_url(&s(&up, "url")); } }
                if ui::button(ui, &t, "What changed", Kind::Outlined, true).clicked() { open_url("https://github.com/veelvoer/hearth/releases"); }
            });
            if newer && !s(&up, "body").is_empty() { ui.add_space(8.0); egui::Frame::none().fill(t.lowest).rounding(Rounding::same(R_M)).inner_margin(Margin::same(12.0)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(ui::muted(&t, &s(&up, "body").chars().take(900).collect::<String>(), 12.5)); }); }
        });
    }

    // ───────── Notifications ─────────
    fn p_notifications(&mut self, ui: &mut Ui) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "bell_ring", "Alerts", "You get a notification when your usage crosses these levels. “Session reset” tells you when a heavy 5-hour session rolls over and you have a fresh one.");
            ui.label(RichText::new("Tell me when I have used this much").size(14.0).color(t.on_surface)); ui.add_space(4.0);
            let th: Vec<i64> = self.setting("thresholds").as_array().map(|a| a.iter().filter_map(|x| x.as_i64()).collect()).unwrap_or_else(|| vec![75, 90]);
            ui.horizontal_wrapped(|ui| { for v in [50, 75, 90, 100] { if ui::chip(ui, &t, &format!("{v}%"), th.contains(&v)).clicked() { let mut x = th.clone(); if let Some(i) = x.iter().position(|y| *y == v) { x.remove(i); } else { x.push(v); } self.set_setting("thresholds", json!(x)); } } });
            ui.add_space(8.0); self.trow(ui, "notifyReset", false, "Session reset", "When a full session starts again.");
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "bell", "Notifications", "Hearth asks for your OK inside the app, like a terminal agent. A desktop notification tells you when Claude needs you, so you can answer without watching the window.");
            for (k, ti, d) in [("notifyPerm", "Needs your OK", "A tool wants to run and you have to allow it."), ("notifyQuestion", "Claude asks a question", "A question with choices waits for you."), ("notifyDone", "Claude is done or hit an error", "A chat finished while you were elsewhere.")] { self.trow(ui, k, true, ti, d); }
            self.trow(ui, "notifyFocused", false, "Also while the app is open", "Normally you only get a notification when Hearth is in the background.");
            if self.small_btn(ui, "Send a test notification") { crate::app::notify("Hearth", "This is how a notification looks."); }
        });
    }

    // ───────── Appearance ─────────
    fn p_look(&mut self, ui: &mut Ui) {
        let t = self.t;
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "paint", "Colors", "Auto follows your desktop and switches between light and dark by itself. “My desktop” uses your desktop’s accent color. The app icon follows the color you choose.");
            ui::sub(ui, &t, "Mode"); ui.add_space(4.0);
            let cur = self.setting("theme").as_str().unwrap_or("system").to_string();
            ui.horizontal(|ui| { for (k, l) in [("light", "Light"), ("system", "Auto"), ("dark", "Dark")] { if ui::chip(ui, &t, l, cur == k).clicked() { self.set_setting("theme", json!(k)); } } });
            ui.add_space(12.0); ui::sub(ui, &t, "Accent color"); ui.add_space(6.0);
            let pal = self.setting("palette").as_str().unwrap_or("claude").to_string(); let acc = self.setting("customAccent").as_str().unwrap_or("").to_lowercase();
            ui.horizontal_wrapped(|ui| {
                for (hx, name) in [("#C15F3C", "Hearth clay"), ("#3A86E8", "Blue"), ("#2E9A4E", "Green"), ("#8E3FA8", "Purple"), ("#6B8299", "Slate")] {
                    let c = crate::theme::hex(hx).unwrap_or(t.primary); let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                    let on = if hx == "#C15F3C" { pal == "claude" } else { pal == "custom" && acc == hx.to_lowercase() };
                    let a = ui.ctx().animate_bool_with_time(resp.id, on, 0.18); let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
                    ui.painter().circle_filled(r.center(), 14.0 + 2.0 * h, c);
                    if a > 0.0 { ui.painter().circle_stroke(r.center(), 15.0 + 3.0 * a, egui::Stroke::new(2.0 * a, t.on_surface)); }
                    if resp.on_hover_text(name).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { if hx == "#C15F3C" { self.set_setting("palette", json!("claude")); } else { self.set_setting("customAccent", json!(hx)); self.set_setting("palette", json!("custom")); } }
                }
                if ui::chip(ui, &t, "My desktop", pal == "system").clicked() { self.set_setting("palette", json!("system")); }
                // your own color: a round swatch that opens a color picker
                let own = crate::theme::hex(if acc.is_empty() { "#F0643C" } else { &acc }).unwrap_or(t.primary);
                let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                let on = pal == "custom" && !["#c15f3c", "#3a86e8", "#2e9a4e", "#8e3fa8", "#6b8299"].contains(&acc.as_str());
                let h = ui.ctx().animate_bool_with_time(resp.id.with("h"), resp.hovered(), 0.12);
                ui.painter().circle_filled(r.center(), 14.0 + 2.0 * h, own); ui.painter().circle_stroke(r.center(), 15.0 + 3.0 * h, egui::Stroke::new(if on { 2.0 } else { 1.0 }, if on { t.on_surface } else { t.outline }));
                svg::icon(ui.painter(), "pencil", r.center(), 14.0, if crate::theme::lum_of(own) > 0.6 { Color32::BLACK } else { Color32::WHITE });
                let pid = Id::new("accent_picker");
                if resp.on_hover_text("Pick your own color").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { ui.memory_mut(|m| m.toggle_popup(pid)); }
                let anchor = ui.interact(r, Id::new("accent_anchor"), Sense::hover());
                egui::popup_below_widget(ui, pid, &anchor, egui::PopupCloseBehavior::CloseOnClickOutside, |ui| {
                    ui.set_min_width(240.0); let mut c = own;
                    if egui::color_picker::color_picker_color32(ui, &mut c, egui::color_picker::Alpha::Opaque) { self.set_setting("customAccent", json!(format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b()))); self.set_setting("palette", json!("custom")); }
                });
            });
            ui.add_space(12.0); ui::sub(ui, &t, "Preview"); ui.add_space(6.0);
            egui::Frame::none().fill(t.lowest).rounding(Rounding::same(R_M)).inner_margin(Margin::same(14.0)).show(ui, |ui| { ui.set_width(ui.available_width());
                ui.with_layout(Layout::right_to_left(Align::Min), |ui| { egui::Frame::none().fill(t.bubble).rounding(Rounding { nw: 18.0, ne: 18.0, sw: 18.0, se: 6.0 }).inner_margin(Margin::symmetric(12.0, 8.0)).show(ui, |ui| { ui.label(RichText::new("Can you fix the tests?").color(t.on_bubble)); }); });
                ui.add_space(6.0); ui.label(RichText::new("Done — all 48 pass.").color(t.on_surface)); ui.add_space(6.0);
                ui::button(ui, &t, "Primary button", Kind::Filled, true);
            });
            ui.add_space(14.0);
            ui::sub(ui, &t, "Text size"); ui.add_space(4.0);
            let size = self.setting("textScale").as_f64().unwrap_or(1.0);
            ui.horizontal(|ui| { for (k, l) in [(0.9, "Small"), (1.0, "Normal"), (1.2, "Large"), (1.4, "Very large")] { if ui::chip(ui, &t, l, (size - k).abs() < 0.01).clicked() { self.set_setting("textScale", json!(k)); } } });
            ui.add_space(14.0);
            ui::sub(ui, &t, "Width of the chat"); ui.add_space(4.0);
            let wide = self.setting("chatWide").as_str().unwrap_or("").to_string();
            ui.horizontal(|ui| { for (k, l) in [("", "Normal"), ("wide", "Wide"), ("full", "Whole window")] { if ui::chip(ui, &t, l, wide == k).clicked() { self.set_setting("chatWide", json!(k)); } } });
            ui.add_space(14.0);
            self.trow(ui, "sendCtrl", false, "Send with Ctrl+Enter", "Enter then starts a new line."); ui.add_space(8.0);
            self.trow(ui, "glassDock", true, "Glass dock", "The places float over the page in a bar of glass at the bottom left. Off: a side bar."); ui.add_space(8.0);
            self.trow(ui, "motion", true, "Animations", "Short fades and gliding highlights. Turn off for the lightest, fastest app.");
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "rocket", "Startup", "Hearth can start when you log in.");
            let on = autostart_on();
            if self.sw(ui, "Start when I log in", "", on) { set_autostart(!on); }
        });
    }

    // ───────── Help, About, Beta ─────────
    fn p_help(&mut self, ui: &mut Ui) {
        self.support_card(ui); self.gap(ui); let t = self.t; let k = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "terminal", "Keys", "");
            for (key, what) in [(format!("{k}+N"), "New chat"), (format!("{k}+K"), "Go to a chat or a page by its name"), (format!("{k}+F"), "Find in the open chat; press again to search all chats"), (format!("{k}+1 to 4"), "Chats, Home, History, Settings"), ("Alt+Up, Alt+Down".into(), "From one of your messages to the next"), ("Up, in an empty box".into(), "What you said before"), ("Esc, twice".into(), "Stop Claude"), ("Just type".into(), "Goes into the message"), ("Shift+Enter".into(), "A new line"), (format!("{k} and +, - or 0"), "Bigger, smaller or normal text")] {
                ui::row2(ui, 190.0, |ui| { ui.label(RichText::new(what).size(14.0).color(t.on_surface)); }, |ui| { ui.label(RichText::new(key).font(ui::medium(13.0)).color(t.on_variant)); }); ui.add_space(6.0);
            }
        });
    }
    fn p_about(&mut self, ui: &mut Ui) {
        let t = self.t; let ver = env!("CARGO_PKG_VERSION");
        ui::card(ui, &t, t.container, R_L, 24.0, |ui| { ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                let (r, resp) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::click());
                egui::Image::new(egui::include_image!("../assets/logo.png")).rounding(Rounding::same(18.0)).paint_at(ui, r.shrink(4.0));
                if resp.clicked() { let now = ui.input(|i| i.time); let (cnt, last) = (self.val("taps").parse::<u32>().unwrap_or(0), self.val("tap_t").parse::<f64>().unwrap_or(-9.0)); let cnt = if now - last > 2.5 { 1 } else { cnt + 1 };
                    self.form.insert("taps".into(), cnt.to_string()); self.form.insert("tap_t".into(), now.to_string());
                    if cnt >= 10 { self.form.insert("taps".into(), "0".into()); if !self.flag("betaUnlocked", false) { self.set_setting("betaUnlocked", json!(true)); self.api.toast("Beta features unlocked. Find them in Settings."); } else { self.api.toast("Beta features are already on."); } }
                    else if cnt >= 5 && !self.flag("betaUnlocked", false) { self.api.toast(format!("{} more taps…", 10 - cnt)); } }
                ui.add_space(6.0); ui.label(RichText::new("Hearth").font(ui::medium(22.0)).color(t.on_surface)); ui.label(ui::muted(&t, &format!("Version {ver}"), 12.5));
                ui.add_space(4.0); ui.label(ui::muted(&t, "Claude Code, on your phone and your computer.", 13.5));
            });
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            for (k, v) in [("Version", ver.to_string()), ("System", format!("{} · Hearth Native (Rust)", std::env::consts::OS)), ("Made by", "Warre and Claude".to_string())] { ui::row2(ui, 220.0, |ui| { ui.label(RichText::new(k).size(14.0).color(t.on_surface)); }, |ui| { ui.label(ui::muted(&t, &v, 12.5)); }); ui.add_space(6.0); }
        });
        self.gap(ui);
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            for (ic, ti, sub, url) in [("support", "Source code", "github.com/veelvoer/hearth", "https://github.com/veelvoer/hearth"), ("tour", "Release notes", "What changed in every version", "https://github.com/veelvoer/hearth/releases")] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 54.0), Sense::click()); let (h, _, _) = ui::state(ui, &resp, false, ti);
                ui.painter().rect_filled(r, Rounding::same(R_M), ui::lerp(Color32::TRANSPARENT, t.on_surface.gamma_multiply(0.06), h));
                svg::icon(ui.painter(), ic, pos2(r.left() + 22.0, r.center().y), 20.0, t.on_variant);
                ui.painter().text(pos2(r.left() + 48.0, r.top() + 18.0), egui::Align2::LEFT_CENTER, ti, ui::medium(14.0), t.on_surface);
                ui.painter().text(pos2(r.left() + 48.0, r.top() + 38.0), egui::Align2::LEFT_CENTER, sub, egui::FontId::proportional(12.0), t.on_variant);
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { open_url(url); }
            }
        });
        ui.add_space(10.0);
        ui.label(ui::muted(&t, "Hearth is an independent app, not made by or affiliated with Anthropic. Your usage limits come from what Claude Code reports on your own computer or server; Hearth never sees your Claude login.", 12.0));
    }
    fn p_beta(&mut self, ui: &mut Ui) {
        let t = self.t;
        let on = self.setting("betaOn"); let on = on.as_object().cloned().unwrap_or_default();
        for (head, list) in [("Numbers", &FUN_FEATURES[..]), ("Just for fun", &FUN_TOYS[..])] {
            ui.label(ui::label_m(&t, head, 12.5).color(t.on_variant)); ui.add_space(6.0);
            ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
                for (id, ti, d) in list { let cur = on.get(*id).and_then(|x| x.as_bool()).unwrap_or(false);
                    ui::row2(ui, 62.0, |ui| { ui.horizontal(|ui| { let (r, _) = ui.allocate_exact_size(vec2(30.0, 30.0), Sense::hover()); ui.painter().circle_filled(r.center(), 15.0, t.primary_container); svg::icon(ui.painter(), fun_icon(id), r.center(), 17.0, t.on_primary_container); ui.vertical(|ui| { ui.label(RichText::new(*ti).size(14.0).color(t.on_surface)); ui.label(ui::muted(&t, d, 12.0)); }); }); },
                        |ui| { if ui::toggle(ui, &t, cur) { let mut m = on.clone(); m.insert(id.to_string(), json!(!cur)); self.set_setting("betaOn", Value::Object(m)); } }); ui.add_space(8.0); }
            });
            self.gap(ui);
        }
        if self.small_btn(ui, "Hide beta features") { self.set_setting("betaUnlocked", json!(false)); self.set_setting("betaOn", json!({})); self.goto_setting("about"); }
    }
}

pub fn hostname() -> String { std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty()).or_else(|| std::env::var("HOSTNAME").ok()).or_else(|| std::env::var("COMPUTERNAME").ok()).unwrap_or_else(|| "this computer".into()) }
pub fn vnum(v: &str) -> (u32, u32, u32) { let mut p = v.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) }
pub fn open_url(u: &str) { let u = u.to_string(); std::thread::spawn(move || { #[cfg(target_os = "linux")] { let _ = std::process::Command::new("xdg-open").arg(&u).status(); } #[cfg(target_os = "macos")] { let _ = std::process::Command::new("open").arg(&u).status(); } #[cfg(windows)] { let _ = std::process::Command::new("cmd").args(["/C", "start", "", &u]).status(); } }); }
fn autostart_path() -> std::path::PathBuf { hearth_relay::util::home().join(".config/autostart/hearth-native.desktop") }
fn autostart_on() -> bool { autostart_path().exists() }
fn set_autostart(on: bool) {
    let p = autostart_path();
    if !on { let _ = std::fs::remove_file(&p); return; }
    if let (Some(d), Ok(exe)) = (p.parent(), std::env::current_exe()) { let _ = std::fs::create_dir_all(d); let _ = std::fs::write(&p, format!("[Desktop Entry]\nType=Application\nName=Hearth\nExec={}\nX-GNOME-Autostart-enabled=true\n", exe.display())); }
}
