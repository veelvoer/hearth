//! Settings → Mods: switch, edit, export, import and delete the mod files, and the mod maker (an AI that writes them).
use crate::api::{arr, b, s};
use crate::app::App;
use crate::theme::{R_L, R_M};
use crate::ui::{self, Kind};
use eframe::egui::{self, Margin, RichText, Rounding, Ui};
use serde_json::{json, Value};

impl App {
    fn mod_text(&self, id: &str) -> Result<String, String> { self.api.call("GET", &format!("/mods/{id}"), None).map(|v| s(&v, "text")) }
    fn mod_post(&self, body: Value) { let a = self.api.clone(); std::thread::spawn(move || { if let Err(e) = a.call("POST", "/mods", Some(body)) { a.toast(e); } a.load_mods(); }); }

    pub fn p_mods(&mut self, ui: &mut Ui) {
        let t = self.t;
        self.mod_slot(ui, "settings");
        let (mods, ai) = (self.d("mods"), self.d("modai"));
        ui::card(ui, &t, t.container, R_L, 20.0, |ui| { ui.set_width(ui.available_width());
            self.mods_script_card(ui);
            ui::card_head(ui, &t, "puzzle", "Mods", "Mods change how Hearth looks or works. Each one is a single .hearthmod file you can share. They run on this computer only. In Hearth Native a mod can change the accent and background color, the text size, the chat width and animations (a === native === section).");
            if self.failed(ui, &mods) { return; }
            let list: Vec<Value> = arr(&mods["mods"]).into_iter().filter(|m| !(b(m, "hasPhone") && !b(m, "hasNative") && !b(m, "hasCss") && !b(m, "hasJs"))).collect();   // mods for the phone only are in Phone mods
            let selecting = !self.val("mod_sel_on").is_empty();
            let picked: Vec<String> = list.iter().map(|m| s(m, "id")).filter(|id| !self.val(&format!("mod_pick_{id}")).is_empty()).collect();
            if list.len() > 1 || selecting { ui.horizontal_wrapped(|ui| {
                if ui::button(ui, &t, if selecting { "Done selecting" } else { "Select" }, if selecting { Kind::Tonal } else { Kind::Outlined }, true).clicked() { if selecting { self.form.remove("mod_sel_on"); self.form.retain(|k, _| !k.starts_with("mod_pick_")); } else { self.form.insert("mod_sel_on".into(), "1".into()); } }
                if selecting {
                    if ui::button(ui, &t, if picked.len() == list.len() { "Select none" } else { "Select all" }, Kind::Outlined, true).clicked() { for m in &list { let k = format!("mod_pick_{}", s(m, "id")); if picked.len() == list.len() { self.form.remove(&k); } else { self.form.insert(k, "1".into()); } } }
                    ui.label(ui::muted(&t, &format!("{} selected", picked.len()), 12.5));
                    for (k, l) in [("on", "Switch on"), ("off", "Switch off"), ("export", "Export"), ("delete", "Delete")] { if ui::button(ui, &t, l, if k == "delete" { Kind::DangerText } else { Kind::Outlined }, !picked.is_empty()).clicked() { match k {
                        "export" => { let texts: Vec<String> = picked.iter().filter_map(|id| self.mod_text(id).ok()).collect(); self.export_text(&if picked.len() == 1 { format!("{}.hearthmod", picked[0]) } else { "mods.hearthmod.txt".into() }, &texts.join("\n\n"), ui); }
                        "delete" => { for id in &picked { self.mod_post(json!({"id": id, "delete": true})); } self.form.retain(|k, _| !k.starts_with("mod_pick_")); }
                        _ => for id in &picked { self.mod_post(json!({"id": id, "enabled": k == "on"})); } } } }
                } }); ui.add_space(8.0); }
            for m in &list { let id = s(m, "id"); let mut pick_change: Option<bool> = None;
                ui::card(ui, &t, t.low, R_M, 14.0, |ui| { ui.set_width(ui.available_width());
                    ui::row2(ui, 62.0, |ui| { ui.horizontal(|ui| {
                            if selecting { let mut on = !self.val(&format!("mod_pick_{id}")).is_empty(); if ui.checkbox(&mut on, "").changed() { pick_change = Some(on); } }
                            ui.vertical(|ui| { ui.horizontal_wrapped(|ui| { ui.label(ui::label_m(&t, &s(m, "name"), 14.0)); ui.label(ui::muted(&t, &format!("v{}{}{}", s(m, "version"), if s(m, "author").is_empty() { String::new() } else { format!(" · {}", s(m, "author")) }, if b(m, "hasNative") { " · works in Hearth Native" } else { " · web app only" }), 12.0)); });
                                if !s(m, "description").is_empty() { ui.label(ui::muted(&t, &s(m, "description"), 12.5)); } }); }); },
                        |ui| { if ui::toggle(ui, &t, b(m, "enabled")) { self.mod_post(json!({"id": id.clone(), "enabled": !b(m, "enabled")})); } });
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        if ui::button(ui, &t, "Edit", if self.form.contains_key(&format!("mod_ask_{id}")) { Kind::Tonal } else { Kind::Outlined }, true).clicked() { let k = format!("mod_ask_{id}"); if self.form.contains_key(&k) { self.form.remove(&k); } else { self.form.insert(k, String::new()); } }
                        if ui::button(ui, &t, "Export", Kind::Outlined, true).clicked() { match self.mod_text(&id) { Ok(tx) => self.export_text(&format!("{id}.hearthmod"), &tx, ui), Err(e) => self.api.toast(e) } }
                        if ui::button(ui, &t, "Delete", Kind::DangerText, true).clicked() { self.form.insert(format!("mod_del_{id}"), "1".into()); }
                    });
                    if !self.val(&format!("mod_del_{id}")).is_empty() { ui.add_space(6.0); ui.horizontal_wrapped(|ui| { ui.label(RichText::new(format!("Delete “{}”? Export it first if you want to keep it.", s(m, "name"))).size(12.5).color(t.on_surface));
                        if ui::button(ui, &t, "Delete", Kind::Danger, true).clicked() { self.mod_post(json!({"id": id.clone(), "delete": true})); self.form.remove(&format!("mod_del_{id}")); }
                        if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove(&format!("mod_del_{id}")); } }); }
                    // Edit: just tell the AI what should change
                    let ak = format!("mod_ask_{id}");
                    if self.form.contains_key(&ak) { ui.add_space(8.0);
                        let busy = b(&ai, "busy");
                        egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 10.0)).show(ui, |ui| { let txt = self.form.get_mut(&ak).unwrap(); ui.add(egui::TextEdit::multiline(txt).hint_text("What should change? e.g. “make the handle wider” or “it does not work, fix it”").desired_rows(2).desired_width(f32::INFINITY).frame(false)); });
                        ui.add_space(6.0);
                        ui.horizontal_wrapped(|ui| {
                            if ui::button(ui, &t, if busy { "Working…" } else { "Ask the AI" }, Kind::Filled, !busy && !self.val(&ak).trim().is_empty()).clicked() {
                                let ask = format!("Change the mod “{}” ({}.hearthmod): {}", s(m, "name"), id, self.val(&ak).trim()); self.form.insert(ak.clone(), String::new()); self.api.mod_send(ask); }
                            if ui::button(ui, &t, "Edit the file by hand", Kind::Text, true).clicked() { match self.mod_text(&id) { Ok(tx) => { self.form.insert(format!("mod_edit_{id}"), tx); } Err(e) => self.api.toast(e) } }
                            if busy { ui::spinner(ui, &t, 16.0); ui.label(ui::muted(&t, &if s(&ai, "status").is_empty() { "Working…".to_string() } else { s(&ai, "status") }, 12.5)); }
                        });
                        if !busy { if let Some(last) = arr(&ai["log"]).last() { if s(last, "role") == "assistant" { ui.add_space(6.0); egui::Frame::none().fill(t.low).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(12.0, 8.0)).show(ui, |ui| { ui.set_width(ui.available_width()); ui.label(RichText::new(s(last, "text")).size(12.5).color(t.on_surface)); }); } } }
                    }
                    let ek = format!("mod_edit_{id}");
                    if self.form.contains_key(&ek) { ui.add_space(8.0);
                        egui::Frame::none().fill(t.lowest).rounding(Rounding::same(R_M)).inner_margin(Margin::same(10.0)).show(ui, |ui| { let txt = self.form.get_mut(&ek).unwrap(); egui::ScrollArea::vertical().min_scrolled_height(260.0).max_height(300.0).auto_shrink([false, false]).show(ui, |ui| { ui.add(egui::TextEdit::multiline(txt).code_editor().desired_rows(12).desired_width(f32::INFINITY).frame(false)); }); });
                        ui.add_space(6.0); ui.horizontal(|ui| {
                            if ui::button(ui, &t, "Save", Kind::Filled, true).clicked() { let v = self.val(&ek); if !v.lines().any(|l| l.starts_with("id:")) { self.api.toast("Keep the header with the id line."); } else { self.mod_post(json!({"id": id.clone(), "save": v})); self.form.remove(&ek); self.api.toast("Saved. The changes show within seconds."); } }
                            if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove(&ek); } }); }
                });
                if let Some(on) = pick_change { let k = format!("mod_pick_{id}"); if on { self.form.insert(k, "1".into()); } else { self.form.remove(&k); } }
                ui.add_space(8.0);
            }
            if list.is_empty() { ui.label(ui::muted(&t, "No mods yet. Ask the mod maker below, or add one from a friend.", 13.0)); ui.add_space(6.0); }
            for p in arr(&mods["problems"]) { ui.label(RichText::new(format!("{}: {}", s(&p, "file"), s(&p, "error"))).size(12.5).color(t.error)); }
            ui.horizontal_wrapped(|ui| {
                if ui::button(ui, &t, "Paste a mod", Kind::Outlined, true).clicked() { if self.val("mod_paste_on").is_empty() { self.form.insert("mod_paste_on".into(), "1".into()); } else { self.form.remove("mod_paste_on"); } }
                if ui::button(ui, &t, "Add a mod file…", Kind::Outlined, true).clicked() { if self.val("mod_file_on").is_empty() { self.form.insert("mod_file_on".into(), "1".into()); } else { self.form.remove("mod_file_on"); } }
            });
            if !self.val("mod_file_on").is_empty() { ui.add_space(6.0); self.input(ui, "mod_file", "Path of a .hearthmod file, e.g. ~/Downloads/compact-chat.hearthmod", false);
                if ui::button(ui, &t, "Read the file", Kind::Tonal, !self.val("mod_file").trim().is_empty()).clicked() { let p = self.val("mod_file").trim().replace('~', &hearth_relay::util::home().to_string_lossy()); match std::fs::read_to_string(&p) { Ok(tx) => { self.form.insert("mod_paste".into(), tx); self.form.insert("mod_paste_on".into(), "1".into()); self.form.remove("mod_file_on"); } Err(e) => self.api.toast(format!("Could not read the file: {e}")) } } }
            if !self.val("mod_paste_on").is_empty() { ui.add_space(6.0);
                egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::same(10.0)).show(ui, |ui| { let txt = self.form.entry("mod_paste".into()).or_default(); ui.add(egui::TextEdit::multiline(txt).code_editor().hint_text("---\nid: …").desired_rows(8).desired_width(f32::INFINITY).frame(false)); });
                ui.add_space(6.0); let txt = self.val("mod_paste");
                let has_code = txt.contains("=== js ===");
                if has_code { ui.label(RichText::new("This mod contains code that runs inside the web-based Hearth with the same access as Hearth itself. Only add mods from people you trust.").size(12.0).color(t.error)); }
                ui.label(ui::muted(&t, "It is added switched off: you switch it on yourself.", 12.0));
                ui.horizontal(|ui| { if ui::button(ui, &t, "Add the mod", Kind::Filled, !txt.trim().is_empty()).clicked() { self.mod_post(json!({"import": txt})); self.form.remove("mod_paste"); self.form.remove("mod_paste_on"); self.api.toast("Added, switched off. Switch it on when you are ready."); }
                    if ui::button(ui, &t, "Cancel", Kind::Text, true).clicked() { self.form.remove("mod_paste"); self.form.remove("mod_paste_on"); } }); }
            ui.add_space(12.0); ui.separator(); ui.add_space(8.0);
            // the mod maker
            let busy = b(&ai, "busy");
            ui::row2(ui, 170.0, |ui| { ui.label(ui::label_m(&t, "Mod maker (AI)", 14.0)); }, |ui| { if !s(&ai, "sid").is_empty() && !busy && ui::button(ui, &t, "New conversation", Kind::Text, true).clicked() { self.api.mod_reset(); } });
            ui.add_space(6.0);
            let log = arr(&ai["log"]);
            egui::ScrollArea::vertical().id_source("modlog").max_height(260.0).stick_to_bottom(true).auto_shrink([true, true]).show(ui, |ui| {
                if log.is_empty() { ui.label(ui::muted(&t, "Tell the AI what to change: “make the chat text bigger”, “use a blue accent”, “make the chat wider”. It writes a mod, you can switch it off any time.", 12.5)); }
                for m in &log { let you = s(m, "role") == "user"; let build = !you && s(m, "text").trim_start().to_uppercase().starts_with("NEEDS APP BUILD");
                    egui::Frame::none().fill(if you { t.bubble } else if build { t.secondary_container } else { t.low }).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(12.0, 8.0)).show(ui, |ui| { ui.set_width(ui.available_width()); if build { ui.label(ui::label_m(&t, "THIS NEEDS A NEW BUILD OF THE APP", 11.0).color(t.on_secondary_container)); ui.add_space(3.0); } ui.label(RichText::new(s(m, "text")).size(13.0).color(if you { t.on_bubble } else if build { t.on_secondary_container } else { t.on_surface })); }); ui.add_space(6.0); }
                if busy { ui.horizontal(|ui| { ui::spinner(ui, &t, 14.0); ui.label(ui::muted(&t, &if s(&ai, "status").is_empty() { "Working…".to_string() } else { s(&ai, "status") }, 12.5)); }); }
            });
            ui.add_space(6.0);
            egui::Frame::none().fill(t.high).rounding(Rounding::same(R_M)).inner_margin(Margin::symmetric(14.0, 9.0)).show(ui, |ui| { let txt = self.form.entry("mod_ask".into()).or_default(); ui.add(egui::TextEdit::multiline(txt).hint_text("What should the app do differently?").desired_rows(2).desired_width(f32::INFINITY).frame(false)); });
            ui.add_space(6.0);
            ui::row2(ui, 90.0, |ui| { ui.label(ui::muted(&t, "Its chats stay out of your chat list. It uses your Claude like any chat.", 12.0)); }, |ui| { if ui::button(ui, &t, "Send", Kind::Filled, !busy && !self.val("mod_ask").trim().is_empty()).clicked() { let tx = self.val("mod_ask").trim().to_string(); self.form.remove("mod_ask"); self.api.mod_send(tx); } });
        });
    }

    /// Saves text as a file in Downloads and copies it, to share.
    fn export_text(&self, name: &str, text: &str, ui: &Ui) {
        let dir = hearth_relay::util::home().join("Downloads"); let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        let ok = std::fs::write(&path, text).is_ok(); ui.ctx().copy_text(text.to_string());
        self.api.toast(if ok { format!("{name} saved in Downloads, and its text copied: send either to a friend.") } else { "Copied the text to share.".to_string() });
    }
}
