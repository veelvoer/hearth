//! Running mod scripts inside the app: loading them, giving them events, drawing what they record and doing what they ask.
use crate::api::{arr, b, s};
use crate::app::{App, Tab};
use crate::script::{self, Action, Cmd, Host, Kind, ModRt, Panel};
use crate::theme::Tok;
use crate::ui::{self, Kind as BKind};
use eframe::egui::{self, Align2, Id, Margin, RichText, Rounding, Ui};
use rhai::Dynamic;
use serde_json::{json, Map as JMap, Value};
use std::{cell::RefCell, rc::Rc, sync::Arc, time::Instant};

fn tab_of(n: &str) -> Option<Tab> { match n.to_lowercase().as_str() { "chats" | "chat" => Some(Tab::Chats), "home" => Some(Tab::Home), "history" => Some(Tab::History), "settings" => Some(Tab::Settings), _ => None } }
pub fn tab_name(t: &Tab) -> &'static str { match t { Tab::Chats => "chats", Tab::Home => "home", Tab::History => "history", Tab::Settings => "settings" } }

fn state_file(dir: &std::path::Path, id: &str) -> std::path::PathBuf { dir.join("mod-state").join(format!("{id}.json")) }
fn expand(p: &str) -> std::path::PathBuf { if let Some(r) = p.strip_prefix("~/") { hearth_relay::util::home().join(r) } else { std::path::PathBuf::from(p) } }

impl App {
    pub fn mods_active(&self) -> bool { !self.mods_rt.is_empty() }

    fn mod_state_load(&self, id: &str) -> JMap<String, Value> {
        std::fs::read_to_string(state_file(&self.dir, id)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
    }
    fn mod_state_save(&self, rt: &ModRt) {
        let p = state_file(&self.dir, &rt.id); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        let text = Value::Object(rt.host.borrow().state.clone()).to_string();
        let tmp = p.with_extension("tmp"); if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::rename(&tmp, &p); }
    }

    /// What scripts can read about the app. The slow part (chat list, settings) is rebuilt twice a second; the quick part on every change.
    fn mods_snapshot(&mut self) -> Arc<Value> {
        if self.mods_static_at.elapsed().as_millis() > 500 || self.mods_static.is_null() {
            self.mods_static_at = Instant::now();
            let (sessions, run_busy) = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); (st.sessions.iter().take(300).map(|x| json!({"id": x.id, "title": x.title, "cwd": x.cwd, "mtime": x.mtime, "busy": x.busy, "pinned": x.pinned, "machine": x.machine, "tokens": x.tokens, "cost": x.cost, "model": x.model})).collect::<Vec<_>>(), st.run.is_some()) };
            let mut data = JMap::new();
            { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); for (k, v) in st.data.iter() { if k.starts_with("mod_") || matches!(k.as_str(), "stats" | "usage" | "week" | "projects" | "stats2" | "report") { data.insert(k.clone(), (**v).clone()); } } }
            let settings = self.sys.lock().unwrap_or_else(|e| e.into_inner()).settings.clone();
            self.mods_static = json!({"sessions": sessions, "settings": settings, "data": data, "run": run_busy});
        }
        let chat = self.sel.clone().unwrap_or_default();
        let messages: Vec<Value> = if chat.is_empty() { vec![] } else { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.msgs.get(&chat).map(|m| m.iter().rev().take(40).rev().map(|x| json!({"role": x.role, "text": x.text, "name": x.name})).collect()).unwrap_or_default() };
        let mut v = self.mods_static.clone();
        v["chat"] = json!(chat); v["tab"] = json!(tab_name(&self.tab)); v["composer"] = json!(self.composer); v["dark"] = json!(self.t.dark); v["busy"] = json!(!chat.is_empty() && self.is_busy(&chat)); v["messages"] = json!(messages);
        Arc::new(v)
    }

    /// Keeps the running scripts in step with the mods that are switched on.
    pub fn mods_sync(&mut self, ctx: &egui::Context) {
        if self.mods_check.elapsed().as_millis() < 600 { return; }
        self.mods_check = Instant::now();
        let mods = self.d("mods");
        if !mods["mods"].is_array() { return; }   // not loaded (or the server did not answer): leave what runs alone
        let full = self.setting("modsFull").as_bool() == Some(true);
        let want: Vec<(String, String)> = arr(&mods["mods"]).into_iter().filter(|m| b(m, "enabled")).filter_map(|m| { let sc = s(&m, "script"); if sc.is_empty() { None } else { Some((s(&m, "id"), sc)) } }).collect();
        let gone: Vec<usize> = (0..self.mods_rt.len()).filter(|i| !want.iter().any(|(id, _)| *id == self.mods_rt[*i].id)).collect();
        for i in gone.into_iter().rev() { let rt = self.mods_rt.remove(i); self.mod_state_save(&rt); self.mods_errors.remove(&rt.id); self.nat_cache.borrow_mut().0 = Instant::now() - std::time::Duration::from_secs(60); if self.mod_page.as_ref().map(|p| p.0 == rt.id).unwrap_or(false) { self.mod_page = None; } }
        let snap = self.mods_snapshot();
        for (id, src) in want {
            let h = script::hash_text(&src);
            if let Some(rt) = self.mods_rt.iter().find(|r| r.id == id && r.hash == h) { rt.host.borrow_mut().full = full; continue; }
            if self.mods_failed.get(&id) == Some(&h) { continue; }
            if let Some(i) = self.mods_rt.iter().position(|r| r.id == id) { let old = self.mods_rt.remove(i); self.mod_state_save(&old); }
            match ModRt::load(&id, &src, self.mod_state_load(&id), full, snap.clone()) {
                Ok(mut rt) => { self.mods_errors.remove(&id); self.mods_failed.remove(&id); rt.event("on_start", vec![]); self.mods_rt.push(rt); self.nat_cache.borrow_mut().0 = Instant::now() - std::time::Duration::from_secs(60); }
                Err(e) => { self.mods_failed.insert(id.clone(), h); self.mods_errors.insert(id, e); }
            }
        }
        self.mods_flush(ctx);
    }

    /// Per frame: fresh data for the scripts, the once-a-second tick and the key events.
    pub fn mods_frame(&mut self, ctx: &egui::Context) {
        if self.mods_rt.is_empty() { return; }
        let snap = self.mods_snapshot();
        for rt in &self.mods_rt { rt.host.borrow_mut().snap = snap.clone(); }
        if self.mods_tick_at.elapsed().as_secs_f32() >= 1.0 { self.mods_tick_at = Instant::now(); for rt in self.mods_rt.iter_mut() { rt.event("on_tick", vec![]); } }
        let tab = tab_name(&self.tab).to_string(); if tab != self.mods_prev_tab { self.mods_prev_tab = tab.clone(); for rt in self.mods_rt.iter_mut() { rt.event("on_tab", vec![Dynamic::from(tab.clone())]); } }
        if self.mods_rt.iter().any(|r| r.has("on_key")) {
            let keys: Vec<String> = ctx.input(|i| i.events.iter().filter_map(|e| match e {
                egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } => {
                    let f = format!("{key:?}"); let is_f = f.starts_with('F') && f[1..].chars().all(|c| c.is_ascii_digit());
                    if !(modifiers.ctrl || modifiers.alt || modifiers.command || is_f) { return None; }
                    Some(format!("{}{}{}{}", if modifiers.ctrl || modifiers.command { "ctrl+" } else { "" }, if modifiers.alt { "alt+" } else { "" }, if modifiers.shift { "shift+" } else { "" }, f.to_lowercase().trim_start_matches("num")))
                }
                _ => None }).collect());
            for k in keys { for rt in self.mods_rt.iter_mut() { rt.event("on_key", vec![Dynamic::from(k.clone())]); } }
        }
        self.mods_flush(ctx);
    }

    /// Scripts hear that a chat was opened.
    pub fn mods_chat_opened(&mut self, id: &str) {
        if self.mods_rt.is_empty() { return; }
        let title = self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().find(|x| x.id == id).map(|x| x.title.clone()).unwrap_or_default();
        for rt in self.mods_rt.iter_mut() { rt.event("on_chat_open", vec![Dynamic::from(id.to_string()), Dynamic::from(title.clone())]); }
    }

    /// A message is about to be sent: scripts may change it (return a text) or stop it (return false or an empty text).
    pub fn mods_before_send(&mut self, text: String) -> Option<String> {
        let mut text = text;
        for rt in self.mods_rt.iter_mut() {
            if let Some(r) = rt.event("on_send", vec![Dynamic::from(text.clone())]) {
                if let Ok(t) = r.clone().into_string() { if t.trim().is_empty() { return None; } text = t; }
                else if r.as_bool() == Ok(false) { return None; }
            }
        }
        Some(text)
    }

    /// Does what the scripts asked for, and saves what they remember.
    pub fn mods_flush(&mut self, ctx: &egui::Context) {
        let mut todo: Vec<(String, Action)> = vec![]; let mut changed = false;
        for rt in self.mods_rt.iter() {
            for a in rt.take_actions() { todo.push((rt.id.clone(), a)); }
            let dirty = { let mut h = rt.host.borrow_mut(); let d = h.state_dirty; h.state_dirty = false; d }; if dirty { self.mod_state_save(rt); }
            let sig = Value::Object(rt.host.borrow().overrides.clone()).to_string();
            if self.mods_over.get(&rt.id) != Some(&sig) { self.mods_over.insert(rt.id.clone(), sig); changed = true; }
        }
        if changed { self.nat_cache.borrow_mut().0 = Instant::now() - std::time::Duration::from_secs(60); }
        for (id, a) in todo { self.mod_do(ctx, &id, a); }
    }

    fn mod_do(&mut self, ctx: &egui::Context, id: &str, a: Action) {
        let api = self.api.clone();
        match a {
            Action::Toast(t) => api.toast(t),
            Action::Tab(n) => if let Some(t) = tab_of(&n) { self.tab = t; },
            Action::Chat(c) => { self.tab = Tab::Chats; self.mod_page = None; self.open(&c); }
            Action::NewChat(cwd) => { self.fresh_prefs(); self.tab = Tab::Chats; self.mod_page = None; self.newc = true; self.sel = None; if !cwd.is_empty() { self.new_cwd = cwd; } }
            Action::Page(p) => self.mod_page = if p.is_empty() { None } else { Some((id.to_string(), p)) },
            Action::Composer(t) => { self.composer = t; self.tab = Tab::Chats; }
            Action::Send(t) => { self.tab = Tab::Chats; self.composer = t; let cid = self.sel.clone().unwrap_or_default(); let busy = !cid.is_empty() && self.is_busy(&cid); self.submit(&cid, busy); }
            Action::Notify(t, bd) => crate::app::notify(&t, &bd),
            Action::Url(u) => if u.starts_with("http://") || u.starts_with("https://") || u.starts_with("mailto:") { crate::settings::open_url(&u) },
            Action::Copy(t) => ctx.copy_text(t),
            Action::Setting(k, v) => self.set_setting(&k, v),
            Action::Pin(c, on) => api.pin(c, on),
            Action::Fetch { key, path, hub } => { std::thread::spawn(move || { let r = if hub { api.hcall("GET", &path, None) } else { api.call("GET", &path, None) }; api.put(&format!("mod_{key}"), r.unwrap_or_else(|e| json!({"_error": e}))); }); }
            Action::Post { path, body, hub } => { std::thread::spawn(move || { let r = if hub { api.hcall("POST", &path, Some(body)) } else { api.call("POST", &path, Some(body)) }; if let Err(e) = r { api.toast(e); } }); }
            Action::Shell { key, cmd } => { std::thread::spawn(move || {
                #[cfg(windows)] let out = std::process::Command::new("cmd").args(["/C", &cmd]).output();
                #[cfg(not(windows))] let out = std::process::Command::new("sh").args(["-c", &cmd]).output();
                let v = match out { Ok(o) => json!({"out": String::from_utf8_lossy(&o.stdout[..o.stdout.len().min(400_000)]), "err": String::from_utf8_lossy(&o.stderr[..o.stderr.len().min(100_000)]), "code": o.status.code().unwrap_or(-1)}), Err(e) => json!({"_error": e.to_string(), "code": -1}) };
                api.put(&format!("mod_{key}"), v); }); }
            Action::Http { key, url } => { std::thread::spawn(move || {
                let v = match ureq::get(&url).timeout(std::time::Duration::from_secs(20)).call() {
                    Ok(r) => { let status = r.status(); let mut body = String::new(); use std::io::Read; let _ = r.into_reader().take(2_000_000).read_to_string(&mut body); let json = serde_json::from_str::<Value>(&body).unwrap_or(Value::Null); json!({"status": status, "body": body, "json": json}) }
                    Err(e) => json!({"_error": e.to_string(), "status": 0}) };
                api.put(&format!("mod_{key}"), v); }); }
            Action::Append { path, text } => { use std::io::Write; let p = expand(&path); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } let r = std::fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes())); if let Err(e) = r { api.toast(format!("A mod could not write {path}: {e}")); } }
            Action::Write { path, text } => { let p = expand(&path); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); } if let Err(e) = std::fs::write(&p, text) { api.toast(format!("A mod could not write {path}: {e}")); } }
        }
    }

    // ───────── drawing ─────────

    /// The panels of scripts that sit around the page: top, bottom, left, right and floating windows. Called before the page itself.
    pub fn mod_panels(&mut self, ctx: &egui::Context) {
        if self.mods_rt.is_empty() { return; }
        let t = self.t; let mut rts = std::mem::take(&mut self.mods_rt);
        for rt in rts.iter_mut() {
            let panels: Vec<Panel> = rt.host.borrow().panels.iter().filter(|p| p.open && matches!(p.mount.as_str(), "top" | "bottom" | "left" | "right" | "window")).cloned().collect();
            for p in panels {
                let id = Id::new(("modpanel", &rt.id, &p.id));
                let frame = egui::Frame::none().fill(t.container).inner_margin(Margin::symmetric(16.0, 10.0));
                match p.mount.as_str() {
                    "top" | "bottom" => {
                        let cmds = rt.draw(&p.func, &p.id); let host = rt.host.clone();
                        let panel = if p.mount == "top" { egui::TopBottomPanel::top(id) } else { egui::TopBottomPanel::bottom(id) };
                        panel.frame(frame).show(ctx, |ui| { if p.h > 0.0 { ui.set_min_height(p.h); } render(ui, &t, &host, &cmds); });
                    }
                    "left" | "right" => {
                        let cmds = rt.draw(&p.func, &p.id); let host = rt.host.clone();
                        let panel = if p.mount == "left" { egui::SidePanel::left(id) } else { egui::SidePanel::right(id) };
                        panel.frame(frame).default_width(p.w.max(120.0)).resizable(true).show(ctx, |ui| { egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| render(ui, &t, &host, &cmds)); });
                    }
                    _ => {
                        let cmds = rt.draw(&p.func, &p.id); let host = rt.host.clone();
                        let mut open = true;
                        let mut w = egui::Window::new(RichText::new(&p.title).font(ui::medium(14.0)).color(t.on_surface)).id(id).open(&mut open).default_width(p.w.max(160.0)).collapsible(true).resizable(true)
                            .frame(egui::Frame::none().fill(t.container).rounding(Rounding::same(16.0)).inner_margin(Margin::same(14.0)).stroke(egui::Stroke::new(1.0, t.outline_variant)));
                        if p.x >= 0.0 && p.y >= 0.0 { w = w.default_pos(egui::pos2(p.x, p.y)); }
                        if p.h > 0.0 { w = w.default_height(p.h); }
                        w.show(ctx, |ui| { egui::ScrollArea::vertical().auto_shrink([true, true]).max_height(ctx.screen_rect().height() * 0.8).show(ui, |ui| render(ui, &t, &host, &cmds)); });
                        if !open { for q in rt.host.borrow_mut().panels.iter_mut() { if q.id == p.id { q.open = false; } } }
                    }
                }
            }
        }
        self.mods_rt = rts;
        self.mods_flush(ctx);
    }

    /// Panels that sit inside a page: `home`, `chat`, `settings`, or a whole `page`. Returns true when something was drawn.
    pub fn mod_slot(&mut self, ui: &mut Ui, mount: &str) -> bool {
        if self.mods_rt.is_empty() { return false; }
        let t = self.t; let mut rts = std::mem::take(&mut self.mods_rt); let mut any = false;
        for rt in rts.iter_mut() {
            let panels: Vec<Panel> = rt.host.borrow().panels.iter().filter(|p| p.open && p.mount == mount).cloned().collect();
            for p in panels {
                let cmds = rt.draw(&p.func, &p.id); let host = rt.host.clone(); any = true;
                if mount == "page" { continue; }
                ui::card(ui, &t, t.container, 20.0, 16.0, |ui| { ui.set_width(ui.available_width()); if !p.title.is_empty() && p.title != p.id { ui.label(ui::label_m(&t, &p.title, 14.0)); ui.add_space(6.0); } render(ui, &t, &host, &cmds); });
                ui.add_space(12.0);
            }
        }
        self.mods_rt = rts;
        any
    }

    /// A page made by a script, shown instead of the usual page (with a way back).
    pub fn mod_page_view(&mut self, ui: &mut Ui) {
        let Some((mid, pid)) = self.mod_page.clone() else { return };
        let t = self.t; let mut rts = std::mem::take(&mut self.mods_rt);
        let mut close = false;
        if let Some(rt) = rts.iter_mut().find(|r| r.id == mid) {
            let p = rt.host.borrow().panels.iter().find(|p| p.id == pid && p.mount == "page").cloned();
            match p {
                Some(p) => {
                    ui.horizontal(|ui| { if ui::icon_button(ui, &t, "back", "Back", BKind::Text, true).clicked() { close = true; } ui.label(ui::label_m(&t, &p.title, 18.0)); });
                    ui.add_space(8.0);
                    let cmds = rt.draw(&p.func, &p.id); let host = rt.host.clone();
                    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| { ui.set_max_width(ui.available_width().min(1100.0)); render(ui, &t, &host, &cmds); ui::dock_end(ui); });
                }
                None => close = true,
            }
        } else { close = true; }
        self.mods_rt = rts;
        if close { self.mod_page = None; }
    }

    /// Settings → Mods: the switch for what scripts may do, their errors and their pages.
    pub fn mods_script_card(&mut self, ui: &mut Ui) {
        let t = self.t;
        let full = self.setting("modsFull").as_bool() == Some(true);
        if self.sw(ui, "Let mod scripts use this computer", "Scripts can then run commands, read and write files and use the internet. Switch this on only for mods you trust. Without it they can still change how Hearth looks and add panels.", full) { self.set_setting("modsFull", json!(!full)); }
        ui.add_space(8.0);
        let mut errs: Vec<(String, String)> = self.mods_errors.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for rt in &self.mods_rt { if !rt.error.is_empty() { errs.push((rt.id.clone(), rt.error.clone())); } }
        for (id, e) in errs { ui.label(RichText::new(format!("{id}: {e}")).size(12.0).color(t.error)); ui.add_space(4.0); }
        let mut pages: Vec<(String, Panel)> = vec![];
        for rt in &self.mods_rt { for p in rt.host.borrow().panels.iter().filter(|p| p.mount == "page") { pages.push((rt.id.clone(), p.clone())); } }
        if !pages.is_empty() { ui.horizontal_wrapped(|ui| { for (mid, p) in pages { if ui::chip(ui, &t, &p.title, false).clicked() { self.mod_page = Some((mid, p.id)); } } }); ui.add_space(8.0); }
    }
}

// ───────── turning recorded commands into widgets ─────────

fn matching_end(cmds: &[Cmd], from: usize) -> usize {
    let mut depth = 1;
    for (i, c) in cmds.iter().enumerate().skip(from) { match c { Cmd::Begin(_) => depth += 1, Cmd::End => { depth -= 1; if depth == 0 { return i; } } _ => {} } }
    cmds.len()
}

pub fn render(ui: &mut Ui, t: &Tok, host: &Rc<RefCell<Host>>, cmds: &[Cmd]) {
    let mut i = 0;
    while i < cmds.len() {
        match &cmds[i] {
            Cmd::Begin(k) => {
                let end = matching_end(cmds, i + 1); let inner = &cmds[(i + 1).min(end)..end];
                match k {
                    Kind::Row => { ui.horizontal(|ui| render(ui, t, host, inner)); }
                    Kind::Col => { ui.vertical(|ui| render(ui, t, host, inner)); }
                    Kind::Wrap => { ui.horizontal_wrapped(|ui| render(ui, t, host, inner)); }
                    Kind::Card => { ui::card(ui, t, t.low, 14.0, 12.0, |ui| { ui.set_width(ui.available_width()); render(ui, t, host, inner) }); ui.add_space(6.0); }
                    Kind::Scroll(h) => { egui::ScrollArea::vertical().max_height(if *h > 0.0 { *h } else { 240.0 }).auto_shrink([false, true]).show(ui, |ui| render(ui, t, host, inner)); }
                }
                i = end + 1; continue;
            }
            Cmd::End => {}
            c => leaf(ui, t, host, c),
        }
        i += 1;
    }
}

fn leaf(ui: &mut Ui, t: &Tok, host: &Rc<RefCell<Host>>, c: &Cmd) {
    match c {
        Cmd::Text { t: text, size, color, muted, mono, strong } => {
            let col = color.as_deref().and_then(crate::theme::hex).unwrap_or(if *muted { t.on_variant } else { t.on_surface });
            let mut r = RichText::new(text).size(*size).color(col);
            if *mono { r = r.monospace(); }
            if *strong { r = r.font(ui::medium(*size)).color(col); }
            ui.label(r);
        }
        Cmd::Button { id, t: text, primary, icon } => {
            let resp = if icon.is_empty() { ui::button(ui, t, text, if *primary { BKind::Filled } else { BKind::Tonal }, true) } else { ui::icon_button(ui, t, icon, text, if *primary { BKind::Filled } else { BKind::Text }, true) };
            if resp.clicked() { host.borrow_mut().clicked.insert(*id); ui.ctx().request_repaint(); }
        }
        Cmd::Chip { id, t: text, on } => { if ui::chip(ui, t, text, *on).clicked() { host.borrow_mut().clicked.insert(*id); ui.ctx().request_repaint(); } }
        Cmd::Toggle { key, t: text } => {
            let on = host.borrow().state.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
            ui.horizontal(|ui| { if ui::toggle(ui, t, on) { let mut h = host.borrow_mut(); h.state.insert(key.clone(), json!(!on)); h.state_dirty = true; } ui.label(RichText::new(text).size(13.0).color(t.on_surface)); });
        }
        Cmd::Slider { key, t: text, min, max } => {
            let mut v = host.borrow().state.get(key).and_then(|v| v.as_f64()).unwrap_or(*min);
            ui.horizontal(|ui| { ui.label(RichText::new(text).size(13.0).color(t.on_surface)); if ui.add(egui::Slider::new(&mut v, *min..=*max)).changed() { let mut h = host.borrow_mut(); h.state.insert(key.clone(), json!(v)); h.state_dirty = true; } });
        }
        Cmd::Edit { key, hint, multi } => {
            let mut v = host.borrow().state.get(key).map(|v| match v { Value::String(s) => s.clone(), o => o.to_string() }).unwrap_or_default();
            let id = Id::new(("modedit", key)); let stroke = ui::focus_ring(ui, t, id, ui.memory(|m| m.has_focus(id)));
            let changed = egui::Frame::none().fill(t.high).rounding(Rounding::same(14.0)).stroke(stroke).inner_margin(Margin::symmetric(12.0, 8.0)).show(ui, |ui| {
                let te = if *multi { egui::TextEdit::multiline(&mut v).desired_rows(3) } else { egui::TextEdit::singleline(&mut v) };
                ui.add(te.id(id).hint_text(hint.as_str()).frame(false).desired_width(ui.available_width())).changed()
            }).inner;
            if changed { let mut h = host.borrow_mut(); h.state.insert(key.clone(), json!(v)); h.state_dirty = true; }
            ui.add_space(4.0);
        }
        Cmd::Sep => { ui.add_space(4.0); let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover()); ui.painter().rect_filled(r, Rounding::ZERO, t.outline_variant); ui.add_space(4.0); }
        Cmd::Space(px) => { ui.add_space(px.clamp(0.0, 400.0)); }
        Cmd::Progress(f, text) => {
            let f = f.clamp(0.0, 1.0); let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width().min(420.0), 8.0), egui::Sense::hover());
            ui.painter().rect_filled(r, Rounding::same(4.0), t.highest); let mut fr = r; fr.set_width(r.width() * f); ui.painter().rect_filled(fr, Rounding::same(4.0), t.primary);
            if !text.is_empty() { ui.label(ui::muted(t, text, 11.5)); }
        }
        Cmd::Image(src, h) => {
            let uri = if src.starts_with("http://") || src.starts_with("https://") || src.starts_with("file://") { src.clone() } else { format!("file://{}", expand(src).to_string_lossy()) };
            let mut im = egui::Image::new(uri).rounding(Rounding::same(10.0)); if *h > 0.0 { im = im.max_height(*h); } else { im = im.max_width(ui.available_width()); }
            ui.add(im);
        }
        Cmd::Link { t: text, url } => { if ui.add(egui::Label::new(RichText::new(text).size(13.0).color(t.primary).underline()).sense(egui::Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() && (url.starts_with("http://") || url.starts_with("https://")) { crate::settings::open_url(url); } }
        Cmd::Icon(name, size) => { let (r, _) = ui.allocate_exact_size(egui::vec2(*size, *size), egui::Sense::hover()); crate::svg::icon(ui.painter(), name, r.center(), *size, t.on_surface); }
        Cmd::Begin(_) | Cmd::End => {}
    }
    let _ = Align2::CENTER_CENTER;
}
