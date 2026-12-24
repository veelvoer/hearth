//! Settings → Devices → Computers and servers.
use crate::api::{arr, b, s};
use crate::app::App;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, RichText, Ui};
use serde_json::{json, Value};

impl App {
    pub fn computers_card(&mut self, ui: &mut Ui) {
        let t = self.t;
        // answers of the background work
        let done = self.d("conn_done");
        if done.is_object() { self.api.put("conn_done", Value::Null); self.form.remove("conn_busy");
            if let Some(e) = done["error"].as_str() { self.form.insert("conn_msg".into(), e.to_string()); }
            else { self.form.remove("conn_msg"); for k in ["pair_open", "pair_addr", "pair_code", "pair_name"] { self.form.remove(k); } self.api.toast(format!("Connected to {}. Your chats arrive in a few seconds.", s(&done, "name"))); self.mach_cache.borrow_mut().0 = std::time::Instant::now() - std::time::Duration::from_secs(60); self.last_fetch = std::time::Instant::now() - std::time::Duration::from_secs(60); } }
        let found = self.d("conn_found");
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::row2(ui, 150.0, |ui| { ui::card_head(ui, &t, "server", "Your servers", ""); },
                |ui| { let busy = !self.val("conn_scan").is_empty(); if ui::button(ui, &t, if busy { "Scanning…" } else { "Scan the Wi-Fi" }, Kind::Text, !busy).clicked() { self.form.insert("conn_scan".into(), "1".into()); let a = self.api.clone();
                    std::thread::spawn(move || { let f = crate::connect::discover(); a.put("conn_found", json!(f.iter().map(|x| json!({"name": x.0, "host": x.1, "port": x.2})).collect::<Vec<_>>())); }); } });
            ui.label(ui::muted(&t, "The computers and servers this app talks to. Chats run on whichever you pick. Add a server with its address (or pairing link) and its 6-digit code.", 12.5)); ui.add_space(8.0);
            if found.is_array() { self.form.remove("conn_scan"); }
            // this computer and what it is connected to
            let this = json!({"id": "", "name": super::settings::hostname(), "host": "", "port": 0, "secure": false});
            for m in std::iter::once(this).chain(self.machines()) { let id = s(&m, "id");
                let test = self.d(&format!("conn_{id}"));
                ui::row2(ui, 190.0, |ui| { ui.horizontal(|ui| { { ui::dot(ui, if id.is_empty() { t.ok } else if test["ok"].as_bool() == Some(true) { t.ok } else if test["ok"].as_bool() == Some(false) { t.error } else { t.outline }, 8.0); }
                            ui.vertical(|ui| { ui.label(RichText::new(s(&m, "name")).size(14.5).color(t.on_surface));
                                ui.label(ui::muted(&t, &(if id.is_empty() { "This computer".to_string() } else { format!("{} · {}", if b(&m, "secure") || b(&m, "server") { "Server" } else { "Computer" }, s(&m, "host")) }), 12.5));
                                if !id.is_empty() && test["text"].is_string() { ui.label(RichText::new(s(&test, "text")).size(11.5).color(if test["ok"].as_bool() == Some(true) { t.on_variant } else { t.error })); } }); }); },
                    |ui| { if !id.is_empty() { if ui::button(ui, &t, "Remove", Kind::DangerText, true).clicked() { crate::connect::remove_machine(&self.dir, &id); self.mach_cache.borrow_mut().0 = std::time::Instant::now() - std::time::Duration::from_secs(60); self.api.toast("Removed."); }
                        if ui::button(ui, &t, "Check", Kind::Text, true).clicked() { crate::api::Api::hub_gate_reset(); let (a, mm, key) = (self.api.clone(), m.clone(), format!("conn_{id}")); a.put(&key, json!({"text": "Checking…"})); std::thread::spawn(move || { let r = crate::connect::test(&mm); a.put(&key, r); }); } } });
                ui.add_space(16.0); }
            // what the scan found
            for f in arr(&found) { if self.machines().iter().any(|m| s(m, "host") == s(&f, "host")) { continue; }
                ui::row2(ui, 90.0, |ui| { ui.label(RichText::new(s(&f, "name")).size(14.0).color(t.on_surface)); ui.label(ui::muted(&t, &format!("found on your network · {}", s(&f, "host")), 12.0)); },
                    |ui| { if ui::button(ui, &t, "Pair", Kind::Tonal, true).clicked() { let h = if f["port"].as_u64() == Some(47601) { s(&f, "host") } else { format!("{}:{}", s(&f, "host"), f["port"]) }; self.form.insert("pair_open".into(), "1".into()); self.form.insert("pair_addr".into(), h); self.form.insert("pair_name".into(), s(&f, "name")); } }); ui.add_space(4.0); }
            if found.is_array() && arr(&found).is_empty() { ui.label(ui::muted(&t, "No other Hearth computer answered on this network.", 12.5)); ui.add_space(4.0); }
            let msg = self.val("conn_msg"); if !msg.is_empty() { ui.label(RichText::new(&msg).size(13.0).color(t.error)); ui.add_space(6.0); }
            if self.val("pair_open").is_empty() { if ui::button(ui, &t, "Add a server", Kind::Outlined, true).clicked() { self.form.insert("pair_open".into(), "1".into()); } }
            else {
                ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                    ui.label(ui::label_m(&t, "Add a server", 14.0)); ui.add_space(6.0);
                    self.input(ui, "pair_name", "Name (optional)", false);
                    self.input(ui, "pair_addr", "Address or pairing link: https://… or hearth://… or 192.168.1.20", false);
                    self.input(ui, "pair_code", "6-digit code (or a key, not needed with a link)", false);
                    ui.label(ui::muted(&t, "On the server, run `hearth-server code` to get the code. It works for ten minutes.", 11.5)); ui.add_space(8.0);
                    let busy = !self.val("conn_busy").is_empty();
                    ui.horizontal(|ui| {
                        let ok = !self.val("pair_addr").trim().is_empty() && (!self.val("pair_code").trim().is_empty() || { let a = self.val("pair_addr").to_lowercase(); a.contains("token=") || a.contains("code=") || a.contains("key=") }) && !busy;
                        if ui::button(ui, &t, if busy { "Connecting…" } else { "Connect" }, Kind::Filled, ok).clicked() {
                            self.form.remove("conn_msg"); self.form.insert("conn_busy".into(), "1".into());
                            let (a, dir, n, h, c) = (self.api.clone(), self.dir.clone(), self.val("pair_name"), self.val("pair_addr"), self.val("pair_code"));
                            std::thread::spawn(move || match crate::connect::add_machine(&dir, &n, &h, &c) { Ok(name) => a.put("conn_done", json!({"name": name})), Err(e) => a.put("conn_done", json!({"error": e})) });
                        }
                        if busy { ui::spinner(ui, &t, 16.0); }
                        if ui::button(ui, &t, "Cancel", Kind::Text, !busy).clicked() { self.form.remove("pair_open"); self.form.remove("conn_msg"); }
                    });
                });
            }
        });
    }

    /// Every paired phone or computer has a key of its own, so a lost one can be cut off alone.
    pub fn access_card(&mut self, ui: &mut Ui) {
        let t = self.t; let keys = self.d("keys");
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "lock", "Devices with access", "Each phone or computer that was paired has its own key. Remove one and it can no longer open Hearth, until you pair it again.");
            if self.failed(ui, &keys) { return; }
            let devs: Vec<Value> = arr(&keys["keys"]).into_iter().filter(|k| s(k, "scope") == "device").collect();
            if devs.is_empty() { ui.label(ui::muted(&t, "No paired devices yet. Phones paired with an older version use the main key and are not listed.", 13.0)); return; }
            for k in &devs { let (id, name) = (s(k, "id"), s(k, "name")); let ask = self.val("key_ask") == id;
                ui::row2(ui, if ask { 200.0 } else { 100.0 }, |ui| { ui.label(RichText::new(&name).size(14.5).color(t.on_surface)); ui.label(ui::muted(&t, &if ask { "Remove it? It must pair again to get back in.".to_string() } else { seen(k) }, 12.5)); }, |ui| {
                    if ask { if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove("key_ask"); } if ui::button(ui, &t, "Remove", Kind::Danger, true).clicked() { self.key_remove(&id); self.form.remove("key_ask"); } }   // Cancel stands where "Remove" was: a double press removes nothing
                    else if ui::button(ui, &t, "Remove", Kind::DangerText, true).clicked() { self.form.insert("key_ask".into(), id.clone()); } });
                ui.add_space(8.0); }
            ui.separator(); ui.add_space(4.0);
            if self.val("key_ask") == "all" {
                ui.label(RichText::new(if devs.len() == 1 { "Remove the paired device? It must pair again to get back in.".to_string() } else { format!("Remove all {} paired devices? Each one must pair again to get back in.", devs.len()) }).size(14.0).color(t.on_surface)); ui.add_space(4.0);
                ui.horizontal(|ui| { if ui::button(ui, &t, "Remove all", Kind::Danger, true).clicked() { self.form.remove("key_ask"); let a = self.api.clone(); std::thread::spawn(move || { match a.hcall("POST", "/keys/revoke-all-devices", Some(json!({}))) { Ok(_) => a.toast("All devices were removed."), Err(e) => a.toast(e) } a.hfetch("keys", "/keys", false); }); }
                    if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove("key_ask"); } });
            } else { ui::row2(ui, 130.0, |ui| { ui.label(ui::muted(&t, "Lost a device? Remove all, then pair the ones you still have again.", 12.5)); }, |ui| { if ui::button(ui, &t, "Remove all…", Kind::DangerText, true).clicked() { self.form.insert("key_ask".into(), "all".into()); } }); }
        });
    }
    fn key_remove(&self, id: &str) { let (a, id) = (self.api.clone(), id.to_string()); std::thread::spawn(move || { match a.hcall("DELETE", &format!("/keys?id={}", crate::api::q(&id)), None) { Ok(_) => a.toast("Removed."), Err(e) => a.toast(e) } a.hfetch("keys", "/keys", false); }); }

    /// Keys for somebody or something else: they can chat, but change nothing on the server and reach no other computer.
    pub fn limited_card(&mut self, ui: &mut Ui) {
        let t = self.t; let keys = self.d("keys"); let fresh = self.d("freshlimited");
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            ui::card_head(ui, &t, "user", "Limited keys", "For a helper, a tablet on the wall or a script. A limited key can read and write chats, but cannot approve commands, use Auto, change the server or reach your other computers.");
            if self.failed(ui, &keys) { return; }
            if fresh.is_object() { ui::card(ui, &t, t.secondary_container, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                ui.label(RichText::new(format!("The key for “{}”. Copy it now: it is shown only once.", s(&fresh, "name"))).font(ui::medium(13.5)).color(t.on_secondary_container));
                ui.add(egui::Label::new(RichText::new(s(&fresh, "key")).monospace().size(12.5).color(t.on_secondary_container)).wrap());
                ui.horizontal(|ui| { if ui::button(ui, &t, "Copy", Kind::Filled, true).clicked() { ui.ctx().copy_text(s(&fresh, "key")); self.api.toast("Key copied."); } if ui::button(ui, &t, "Done", Kind::Text, true).clicked() { self.api.put("freshlimited", Value::Null); } }); }); ui.add_space(8.0); }
            let list: Vec<Value> = arr(&keys["keys"]).into_iter().filter(|k| s(k, "scope") != "device").collect();
            for k in &list { let id = s(k, "id"); let ask = self.val("key_ask") == id;
                ui::row2(ui, if ask { 200.0 } else { 100.0 }, |ui| { ui.label(RichText::new(s(k, "name")).size(14.5).color(t.on_surface)); ui.label(ui::muted(&t, &if ask { "Delete it? Whatever uses it stops working.".to_string() } else { seen(k) }, 12.5)); }, |ui| {
                    if ask { if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove("key_ask"); } if ui::button(ui, &t, "Delete", Kind::Danger, true).clicked() { self.key_remove(&id); self.form.remove("key_ask"); } }   // Cancel stands where "Delete" was: a double press removes nothing
                    else if ui::button(ui, &t, "Delete", Kind::DangerText, true).clicked() { self.form.insert("key_ask".into(), id.clone()); } });
                ui.add_space(8.0); }
            if list.is_empty() { ui.label(ui::muted(&t, "No limited keys yet.", 13.0)); ui.add_space(6.0); }
            self.input(ui, "lk_name", "Who or what is it for? e.g. Kitchen tablet", false);
            if ui::button(ui, &t, "Make a limited key", Kind::Outlined, !self.val("lk_name").trim().is_empty()).clicked() { let (a, name) = (self.api.clone(), self.val("lk_name").trim().to_string()); self.form.remove("lk_name");
                std::thread::spawn(move || { match a.hcall("POST", "/keys", Some(json!({"name": name}))) { Ok(r) => a.put("freshlimited", r), Err(e) => a.toast(e) } a.hfetch("keys", "/keys", false); }); }
        });
    }
}
fn seen(k: &Value) -> String { let at = crate::api::n(k, "lastSeen"); let ip = s(k, "lastIp"); if at <= 0.0 { "Not used yet".into() } else { format!("Last seen {}{}", ui::ago_long(at), if ip.is_empty() { String::new() } else { format!(" · {ip}") }) } }
