//! Mods: small add-ons for the desktop app, each one a single `.hearthmod` text file that people can share.
//!
//! ```text
//! ---
//! id: compact-chat
//! name: Compact chat
//! description: Smaller messages
//! version: 1
//! author: someone
//! ---
//! === css ===
//! .col { font-size: 14px; }
//! === js ===
//! console.log('hello from a mod');
//! ```
//! The AI in Settings writes these files; the app loads the enabled ones (CSS live, JS after a reload).
use crate::util::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const MAX_MOD: usize = 300_000;

pub struct Mod { pub script: String, pub phone: Value, pub native: Value, pub id: String, pub name: String, pub description: String, pub version: String, pub author: String, pub css: String, pub js: String }

fn ok_id(id: &str) -> bool { !id.is_empty() && id.len() <= 40 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !id.starts_with('-') }

/// Reads one mod file's text. Err = what is wrong, in plain words.
pub fn parse(text: &str) -> Result<Mod, String> {
    if text.len() > MAX_MOD { return Err("This mod file is too big (300 KB at most).".into()); }
    let t = text.replace("\r\n", "\n"); let t = t.trim_start_matches('\u{feff}');
    let Some(rest) = t.strip_prefix("---\n") else { return Err("A mod file starts with a --- header (id, name, description…).".into()) };
    let Some(end) = rest.find("\n---") else { return Err("The header of the mod file is not closed with ---.".into()) };
    let (head, body) = (&rest[..end], rest[end + 4..].trim_start_matches('\n'));
    let mut m = Mod { script: String::new(), phone: Value::Null, native: Value::Null, id: String::new(), name: String::new(), description: String::new(), version: "1".into(), author: String::new(), css: String::new(), js: String::new() };
    for l in head.lines() { if let Some((k, v)) = l.split_once(':') { let v = v.trim().to_string(); match k.trim() { "id" => m.id = v, "name" => m.name = v, "description" => m.description = v, "version" => m.version = v, "author" => m.author = v, _ => {} } } }
    if !ok_id(&m.id) { return Err("The id must be 1 to 40 characters: small letters, digits and dashes (like compact-chat).".into()); }
    if m.name.trim().is_empty() { return Err("The mod needs a name.".into()); }
    // sections: "=== css ===" and "=== js ==="
    let mut cur = ""; let mut script = String::new(); let (mut css, mut js, mut phone, mut native) = (String::new(), String::new(), serde_json::Map::new(), serde_json::Map::new());
    for l in body.lines() {
        match l.trim() { "=== css ===" => { cur = "css"; continue } "=== js ===" => { cur = "js"; continue } "=== phone ===" => { cur = "phone"; continue } "=== native ===" => { cur = "native"; continue } "=== script ===" => { cur = "script"; continue } _ => {} }
        match cur {
            "script" => { script.push_str(l); script.push('\n') }
            "css" => { css.push_str(l); css.push('\n') } "js" => { js.push_str(l); js.push('\n') }
            "phone" => if let Some((k, v)) = l.split_once(':') { let (k, v) = (k.trim(), v.trim()); let hex = v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit());
                match k {
                    "accent" | "background" | "card" | "text" if hex => { phone.insert(k.into(), json!(v)); }
                    "text-scale" => if let Ok(x) = v.parse::<f64>() { phone.insert(k.into(), json!(x.clamp(0.8, 1.4))); },
                    "theme" if v == "dark" || v == "light" => { phone.insert(k.into(), json!(v)); }
                    "corners" if v == "sharp" || v == "normal" || v == "round" => { phone.insert(k.into(), json!(v)); }
                    "animations" if v == "on" || v == "off" => { phone.insert(k.into(), json!(v == "on")); }
                    _ => {} } },
            "native" => if let Some((k, v)) = l.split_once(':') { let (k, v) = (k.trim(), v.trim());
                // any setting of Hearth Native: the app knows its own keys and ignores the rest (see the mod maker's list)
                if !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_lowercase() || c == '-') && !v.is_empty() && v.len() <= 120 && !v.contains('\n') {
                    let val = match v { "on" | "true" => json!(true), "off" | "false" => json!(false), _ => v.parse::<f64>().map(|x| json!(x)).unwrap_or_else(|_| json!(v)) };
                    native.insert(k.into(), val); } },
            _ => {}
        }
    }
    m.native = if native.is_empty() { Value::Null } else { Value::Object(native) };
    m.script = script.trim().to_string();
    m.css = css.trim().to_string(); m.js = js.trim().to_string(); m.phone = if phone.is_empty() { Value::Null } else { Value::Object(phone) };
    if m.css.is_empty() && m.js.is_empty() && m.script.is_empty() && m.phone.is_null() && m.native.is_null() { return Err("The mod has nothing in it: add a === css === or === js === section (computer) or a === phone === section (phone).".into()); }
    Ok(m)
}

pub fn dir(base: &Path) -> PathBuf { base.join("mods") }
/// The folder the AI works in (it writes the mod files into ../mods from there).
pub fn work_dir(base: &Path) -> PathBuf { base.join("mods-work") }

fn view(m: &Mod, on: bool, full: bool) -> Value {
    let mut v = json!({"id": m.id, "name": m.name, "description": m.description, "version": m.version, "author": m.author, "enabled": on, "hasJs": !m.js.is_empty(), "hasCss": !m.css.is_empty(), "hasPhone": !m.phone.is_null(), "phone": m.phone, "hasNative": !m.native.is_null(), "hasScript": !m.script.is_empty(), "native": m.native, "size": m.css.len() + m.js.len()});
    if full { set(&mut v, "css", json!(m.css)); set(&mut v, "js", json!(m.js)); }
    v
}

pub fn list(base: &Path, off: &[String], full: bool) -> Value {
    let mut out = vec![]; let mut problems = vec![];
    if let Ok(rd) = std::fs::read_dir(dir(base)) {
        let mut files: Vec<_> = rd.flatten().filter(|e| e.path().extension().map(|x| x == "hearthmod").unwrap_or(false)).collect();
        files.sort_by_key(|e| e.file_name());
        for e in files {
            let name = e.file_name().to_string_lossy().to_string();
            match std::fs::read_to_string(e.path()).map_err(|e| e.to_string()).and_then(|t| parse(&t)) {
                Ok(m) => { let on = !off.contains(&m.id); out.push(view(&m, on, full)); }
                Err(why) => problems.push(json!({"file": name, "error": why})),
            }
        }
    }
    json!({"mods": out, "problems": problems})
}

pub fn read_text(base: &Path, id: &str) -> Option<String> { if !ok_id(id) { return None; } std::fs::read_to_string(dir(base).join(format!("{id}.hearthmod"))).ok() }

/// Saves an imported mod file. Err = why not.
pub fn import(base: &Path, text: &str) -> Result<Mod, String> {
    let m = parse(text)?;
    let d = dir(base); std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    write_atomic_private(&d.join(format!("{}.hearthmod", m.id)), text.replace("\r\n", "\n").as_bytes()).map_err(|e| e.to_string())?;
    Ok(m)
}

pub fn remove(base: &Path, id: &str) -> bool { ok_id(id) && std::fs::remove_file(dir(base).join(format!("{id}.hearthmod"))).is_ok() }

pub const MOD_PROMPT: &str = "You are the Hearth mod maker. Hearth is a desktop app (an HTML page: renderer files like app.js, chat.js, dashboard.js, style.css, m3.css) that runs next to a server. You change the app by writing MODS: each mod is ONE text file in the folder ../mods (relative to your working folder) named <id>.hearthmod, which the app loads by itself within seconds. Never edit the app's own files.\n\nFormat of a mod file:\n---\nid: compact-chat\nname: Compact chat\ndescription: one plain sentence\nversion: 1\nauthor: the user's name or empty\n---\n=== css ===\n(CSS, optional)\n=== js ===\n(JavaScript, optional)\n=== phone ===\n(optional lines for the phone app)\n=== native ===\n(optional lines for Hearth Native, the Rust desktop app)\n\nPhone: the Hearth phone app is changed only by an optional === phone === section of `key: value` lines (a mod can have only that section; CSS and JavaScript only run on the computer). The keys: `accent: #rrggbb` (the accent colour), `background: #rrggbb` (the page), `card: #rrggbb` (the cards), `text: #rrggbb` (the text colour), `text-scale: 1.1` (0.8 to 1.4), `theme: dark|light` (whatever the phone says), `corners: sharp|normal|round`, `animations: on|off`. Use them whenever they fit what is asked for the phone; only say something cannot be done on the phone when no key fits. Hearth Native (the desktop app written in Rust, no web page) cannot run CSS or JavaScript; it is changed only by an optional === native === section of `key: value` lines (a mod can have only that section). The keys: `accent: #rrggbb`, `background: #rrggbb`, `text-scale: 1.1` (0.8 to 1.4), `animations: on|off`, `chat-width: 900` (500 to 1600, the width of the chat column), `chat-width-resizable: on` (a handle on the edge of the chat column that you drag; the width is remembered), `chat-list-width: 340` (240 to 520), `chat-list-resizable: on` (a draggable divider between the chat list and the chat), `chat-list-groups: off` (one flat list instead of Today and Yesterday groups), `density: compact|cozy|comfortable`, `corners: sharp|normal|round` (card corners), `message-style: bubbles|flat`, `timestamps: off`, `dock-align: center|left|right` (where the dock sits outside Chats), `dock-status: off` (hides the server status pill), `home-hide: week,usage,numbers,fun,charts,heatmap,projects,models,tools,sessions` (any of these cards, comma separated), `start-page: chats|home|history|settings`. When a user asks for something Hearth Native can do with these keys, write it as a mod; a resizable chat bar or chat list is possible with the resizable keys. Only say something is impossible when no key fits. Rules: the id is small letters, digits and dashes. CSS is applied live, JavaScript runs once when the page loads (after a mod's JS changes the app reloads its page). A mod's JS runs inside the page with its globals: h(tag, attrs, ...children) builds elements, toast(text), cm (the bridge to the app: cm.relay(machineId, METHOD, path, body), cm.machines()), icon(name), S (state), SS (chat state), tab, render(), setTab(name). Use the app's CSS variables (--bg, --card, --ink, --muted, --clay, --line) so a mod follows the theme and works in dark and light. Wrap JavaScript in an IIFE with try/catch and never break the page; do not use eval or load code from the internet. Keep a mod small, readable and focused on what the user asked: one idea per mod, a short description, and a version you raise when you change it. To understand the page first, read the app's own page files in ./app (index.html, app.js, chat.js, dashboard.js, style.css, m3.css…; read only, they change with every update). Tell the user in plain words what the mod does and that they can switch it off, export it (to share) or delete it in Settings, Mods. If a mod already exists in ../mods and the user wants a change, edit that file and raise its version.";

#[cfg(test)]
mod script_tests {
    use super::*;
    #[test]
    fn a_mod_can_be_only_a_script() {
        let m = parse("---\nid: clock\nname: Clock\n---\n=== script ===\npanel(\"c\", \"top\", \"draw\");\nfn draw() { label(\"hi\"); }\n").unwrap();
        assert!(m.script.contains("fn draw()") && m.css.is_empty() && m.native.is_null());
        assert!(view(&m, true, false)["hasScript"].as_bool() == Some(true));
        assert!(parse("---\nid: nothing\nname: Nothing\n---\n").is_err());
    }
}
