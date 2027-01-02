//! Everything the app knows, kept in one place and filled by background threads: the window only reads it and draws.
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub fn s(v: &Value, k: &str) -> String { v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string() }
pub fn n(v: &Value, k: &str) -> f64 { v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0) }
pub fn b(v: &Value, k: &str) -> bool { v.get(k).and_then(|x| x.as_bool()).unwrap_or(false) }
/// The name the relay will keep for a server (letters, digits, dash, underscore), so the app can find it again after saving.
pub fn clean_server_name(s: &str) -> String { s.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect::<String>().trim_matches('_').chars().take(30).collect() }
/// Text as part of an address.
pub fn q(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }
pub fn arr(v: &Value) -> Vec<Value> { v.as_array().cloned().unwrap_or_default() }

static HUB_FAILS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);   // connect failures in a row: a dead server is not hammered (2, 4, 8, 15 s apart)
static HUB_GATE: Mutex<Option<(String, Instant, String)>> = Mutex::new(None);

#[derive(Clone, Default)]
pub struct Sess { pub id: String, pub title: String, pub cwd: String, pub mtime: f64, pub busy: bool, pub talk: bool, pub live: bool, pub pinned: bool, pub label: String, pub model: String, /** What Claude has in mind, and about where Claude Code makes the chat smaller. */ pub ctx: f64, pub ctx_max: f64, /** What still runs in the background. */ pub bg: Vec<String>, pub tokens: f64, pub cost: f64, pub machine: String, pub hub: bool }
#[derive(Clone, Default)]
pub struct Msg { pub role: String, pub text: String, pub name: String, pub detail: String, pub desc: String, pub result: String, pub error: bool, pub ts: f64,
    /// You said it while Claude was working.
    pub during: bool,
    /// What an edit did: lines with - + or a space in front.
    pub change: String }
#[derive(Clone, Default)]
pub struct Step { pub text: String, pub status: String }
#[derive(Clone, Default)]
pub struct Ask { pub req: String, pub kind: String, pub session: String, pub title: String, pub text: String, pub options: Vec<String>, pub tool: String, pub cwd: String,
    /// The exact command (or file, or address), what Claude says it is for, the rule "always allow" would make, and whether the server (not this computer) is asking.
    pub detail: String, pub desc: String, pub always: String, pub hub: bool }
#[derive(Clone, Default)]
pub struct Limit { pub pct: f64, pub resets: f64 }
#[derive(Clone, Default)]
pub struct Day { pub date: String, pub tokens: f64, pub cost: f64 }
#[derive(Clone, Default)]
pub struct Proj { pub name: String, pub path: String }

/// A run that this window started and is watching (what Claude writes and does, live).
#[derive(Clone, Default)]
pub struct Run { pub key: String, pub sid: String, pub done: bool, pub error: String,
    /// What you sent, when, and everything Claude said and did since, in order: the same pieces the finished chat is made of.
    pub status: String, pub sent: String, pub at: f64, /** Said during the work, not read by Claude yet. */ pub waiting: Vec<String>, pub parts: Vec<Msg> }
impl Run {
    pub fn add_text(&mut self, x: &str) { match self.parts.last_mut() { Some(m) if m.role == "assistant" => m.text.push_str(x), _ => self.parts.push(Msg { role: "assistant".into(), text: x.into(), ..Default::default() }) } }
    pub fn text(&self) -> String { self.parts.iter().filter(|m| m.role == "assistant").map(|m| m.text.as_str()).collect::<Vec<_>>().join("\n\n") }
}
/// A step of Claude (a tool with what it was given), from the stream or from the chat file.
fn step_msg(m: &Value) -> Msg { let i = m.get("input").cloned().unwrap_or(Value::Null); Msg { role: s(m, "role"), text: s(m, "text"), name: s(m, "name"), detail: ["plan", "command", "file_path", "pattern", "path", "url"].iter().find_map(|k| i.get(*k).and_then(|x| x.as_str()).map(|x| x.to_string())).unwrap_or_default(), desc: i.get("description").and_then(|x| x.as_str()).unwrap_or("").to_string(), result: s(m, "result"), error: b(m, "error"), ts: n(m, "ts"), during: b(m, "during"), change: crate::code::change(&s(m, "name"), &i) } }

#[derive(Default)]
pub struct Store {
    pub hub_tags: Value, pub online: bool, pub fails: u8, pub fail_since: Option<Instant>, pub hub_state: u8, pub hub_linked: bool, pub hub_err: String, pub err: String, pub version: String, pub linked: String,
    pub sessions: Vec<Sess>, pub loaded: bool,
    pub msgs: HashMap<String, Vec<Msg>>, pub plans: HashMap<String, Vec<Step>>,
    pub asks: Vec<Ask>,
    pub session: Option<Limit>, pub week: Option<Limit>, pub plan_name: String,
    pub days: Vec<Day>, pub total_cost: f64,
    pub projects: Vec<Proj>, pub root: String,
    pub run: Option<Run>,
    /// Chats whose last run from this window ended with an error.
    pub failed: std::collections::HashSet<String>,
    pub safety: Value,
    pub toast: Option<(String, Instant)>,
    pub improved: Option<String>, pub improving: bool, pub unsent: Option<String>,
    pub data: HashMap<String, Arc<Value>>,
}
pub type Shared = Arc<Mutex<Store>>;

pub struct Api { pub base: String, pub token: String, pub st: Shared, pub ctx: eframe::egui::Context, pub focus: AtomicBool, pub watch: Mutex<String>, pub tab: std::sync::atomic::AtomicU8, pub dir: std::path::PathBuf, pub range: std::sync::atomic::AtomicU32, pub tails: Mutex<HashMap<String, usize>> }

impl Api {
    /// One agent per timeout, shared, so connections stay open and are reused (a new secure connection to the server for every call was slow).
    fn agent(secs: u64) -> ureq::Agent {
        static AGENTS: std::sync::OnceLock<Mutex<HashMap<u64, ureq::Agent>>> = std::sync::OnceLock::new();
        let m = AGENTS.get_or_init(|| Mutex::new(HashMap::new()));
        m.lock().unwrap_or_else(|e| e.into_inner()).entry(secs).or_insert_with(|| ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(6)).timeout(Duration::from_secs(secs)).max_idle_connections_per_host(4).build()).clone()
    }
    pub fn call(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        let req = Self::agent(20).request(method, &format!("{}{}", self.base, path)).set("Authorization", &format!("Bearer {}", self.token));
        let res = match body { Some(b) => req.send_json(b), None => req.call() };
        match res {
            Ok(r) => r.into_json::<Value>().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(c, r)) => Err(r.into_json::<Value>().ok().map(|j| s(&j, "error")).filter(|e| !e.is_empty()).unwrap_or(format!("The relay said {c}"))),
            Err(e) => Err(format!("Cannot reach the relay: {e}")),
        }
    }
    /// The place the settings cards talk to: the linked server when there is one, else this computer.
    /// Is this chat one that lives on the linked server (not on this computer)?
    pub fn is_hub(&self, id: &str) -> bool { self.st.lock().unwrap_or_else(|e| e.into_inner()).sessions.iter().any(|x| x.id == id && x.hub) }
    /// A call about one chat: to the server when the chat lives there, else to this computer.
    pub fn scall(&self, id: &str, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> { if self.is_hub(id) { self.hcall(method, path, body) } else { self.call(method, path, body) } }
    /// The server's chat list: what was loaded last (at once), and a fresh load in the background when it is over 15 s old, so a slow server never holds up the list.
    fn hub_sessions(self: &Arc<Self>) -> Option<Value> {
        static CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
        static BUSY: AtomicBool = AtomicBool::new(false);
        let (old, have) = { let g = CACHE.lock().unwrap_or_else(|e| e.into_inner()); (g.as_ref().map(|(t, _)| t.elapsed() >= Duration::from_secs(15)).unwrap_or(true), g.as_ref().map(|(_, v)| v.clone())) };
        if old && !BUSY.swap(true, Ordering::SeqCst) {
            let me = self.clone();
            std::thread::spawn(move || {
                let r = me.hcall("GET", "/sessions", None);
                BUSY.store(false, Ordering::SeqCst);
                if let Ok(v) = r { *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), v)); me.load_sessions(); }
            });
        }
        have
    }
    pub fn hub(&self) -> (String, String) {
        if let Ok(x) = std::fs::read_to_string(self.dir.join("link.json")) { if let Ok(j) = serde_json::from_str::<Value>(&x) { let (u, k) = (s(&j, "url"), s(&j, "token")); if !u.is_empty() && !k.is_empty() { return (u.trim_end_matches('/').to_string(), k); } } }
        if let Some(m) = crate::connect::server(&self.dir) { let port = n(&m, "port") as u16; return (crate::connect::base_url(&s(&m, "host"), if port == 0 { 443 } else { port }, b(&m, "secure")), s(&m, "token")); }
        (self.base.clone(), self.token.clone())
    }
    pub fn hub_gate_reset() { *HUB_GATE.lock().unwrap_or_else(|e| e.into_inner()) = None; }
    pub fn hcall(&self, method: &str, path: &str, body: Option<Value>) -> Result<Value, String> {
        let (base, token) = self.hub(); let mut last = String::new();
        // A key the server refused, or a lock-out (too many wrong keys), is not tried again until it can work: every extra try only
        // makes the server's lock last longer, which is what made the connection look "always down".
        let id = format!("{base}|{}", token.len() + token.bytes().fold(0usize, |a, b| a.wrapping_mul(31).wrapping_add(b as usize)));
        { let g = HUB_GATE.lock().unwrap_or_else(|e| e.into_inner()); if let Some((gid, until, msg)) = g.as_ref() { if *gid == id && Instant::now() < *until { return Err(msg.clone()); } } }
        let gate = |secs: u64, msg: &str| { *HUB_GATE.lock().unwrap_or_else(|e| e.into_inner()) = Some((id.clone(), Instant::now() + Duration::from_secs(secs), msg.to_string())); };
        for attempt in 0..2 {
            let req = Self::agent(20).request(method, &format!("{base}{path}")).set("Authorization", &format!("Bearer {token}"));
            let res = match &body { Some(b) => req.send_json(b.clone()), None => req.call() };
            match res {
                Ok(r) => { HUB_FAILS.store(0, std::sync::atomic::Ordering::Relaxed); *HUB_GATE.lock().unwrap_or_else(|e| e.into_inner()) = None; return r.into_json::<Value>().map_err(|e| e.to_string()); }
                Err(ureq::Error::Status(403, r)) if r.header("content-type").map(|c| c.contains("json")).unwrap_or(false) => return Err(r.into_json::<Value>().ok().map(|j| s(&j, "error")).filter(|e| !e.is_empty()).unwrap_or("The server does not allow this.".into())),   // a wrong key is 401; this is "not for you" and says nothing about the connection
                Err(ureq::Error::Status(401 | 403, _)) => { let m = "The server does not accept this key. Pair again in Settings → Computers and servers."; gate(600, m); return Err(m.into()); }
                Err(ureq::Error::Status(429, r)) => { let wait = r.header("retry-after").and_then(|x| x.parse::<u64>().ok()).unwrap_or(300).clamp(30, 900); let m = "The server has paused this computer for a few minutes because too many wrong keys reached it. Hearth tries again by itself."; gate(wait, m); return Err(m.into()); }
                Err(ureq::Error::Status(c, r)) => return Err(r.into_json::<Value>().ok().map(|j| s(&j, "error")).filter(|e| !e.is_empty()).unwrap_or(format!("The server said {c}"))),
                Err(_) => { last = "Cannot reach the server right now".to_string(); if attempt == 0 { std::thread::sleep(Duration::from_millis(400)); } }
            }
        }
        let n = HUB_FAILS.fetch_add(1, std::sync::atomic::Ordering::Relaxed).min(6) + 1;
        gate((1u64 << n).min(15), &last);
        Err(last)
    }
    /// Loads a value for a card into the shared cache (the hub, not this computer, unless `local`).
    pub fn hfetch(&self, key: &str, path: &str, local: bool) {
        let r = if local { self.call("GET", path, None) } else { self.hcall("GET", path, None) };
        let r = r.map(|mut v| { if matches!(key, "stats" | "stats2" | "report") { trim_days(&mut v); } v });
        let k = key.to_string(); self.set(move |st| { match r { Ok(v) => { st.data.insert(k, Arc::new(v)); } Err(e) => { let had = st.data.get(&k).map(|v| v.get("_error").is_none() && !v.is_null()).unwrap_or(false); if !had { st.data.insert(k, Arc::new(json!({"_error": e}))); } } } });
    }
    /// A change from a card: sends it, tells you if it failed, loads the card again.
    pub fn act(self: &Arc<Self>, path: &str, body: Value, key: &str, get: &str, local: bool) {
        let (me, path, get, key) = (self.clone(), path.to_string(), get.to_string(), key.to_string());
        std::thread::spawn(move || { let r = if local { me.call("POST", &path, Some(body)) } else { me.hcall("POST", &path, Some(body)) }; if let Err(e) = r { me.toast(e); } me.hfetch(&key, &get, local); });
    }
    pub fn put(&self, k: &str, v: Value) { let k = k.to_string(); self.set(move |st| { st.data.insert(k, Arc::new(v)); }); }
    pub fn toast(&self, t: impl Into<String>) { self.st.lock().unwrap_or_else(|e| e.into_inner()).toast = Some((t.into(), Instant::now())); self.ctx.request_repaint(); }
    fn set(&self, f: impl FnOnce(&mut Store)) { f(&mut self.st.lock().unwrap_or_else(|e| e.into_inner())); self.ctx.request_repaint(); }

    // ───────── loading ─────────
    pub fn load_sessions(self: &Arc<Self>) {
        match self.call("GET", "/sessions", None) {
            Ok(v) => {
                let mut tags = self.call("GET", "/chat-tags", None).ok().map(|t| t.get("tags").cloned().unwrap_or(json!({}))).unwrap_or(json!({}));
                // pins and names made on the server (by the phone or another computer) count too
                { let ht = self.st.lock().unwrap_or_else(|e| e.into_inner()).hub_tags.clone(); if let (Some(o), Some(h)) = (tags.as_object_mut(), ht.as_object()) { for (k, v) in h { let e = o.entry(k.clone()).or_insert_with(|| json!({})); if let (Some(eo), Some(vo)) = (e.as_object_mut(), v.as_object()) { for (kk, vv) in vo { eo.entry(kk.clone()).or_insert_with(|| vv.clone()); } } } } }
                let mut l: Vec<Sess> = arr(&v).iter().filter(|x| !s(x, "id").is_empty()).map(|x| {
                    let id = s(x, "id"); let t = tags.get(&id).cloned().unwrap_or(json!({}));
                    Sess { title: { let nm = s(&t, "name"); if nm.is_empty() { s(x, "title") } else { nm } }, cwd: s(x, "cwd"), mtime: n(x, "mtime"), busy: b(x, "running") || b(x, "busy"), talk: s(x, "kind") == "talk", live: b(x, "live"), pinned: b(&t, "pin"), label: s(&t, "label"), model: s(x, "model"), ctx: n(x, "ctx"), ctx_max: n(x, "ctxMax"), bg: arr(x.get("bg").unwrap_or(&Value::Null)).iter().filter_map(|b| b.as_str().map(String::from)).collect(), tokens: n(x, "tokens"), cost: n(x, "cost"), machine: s(x, "machine"), hub: false, id }
                }).collect();
                // chats that only exist on the linked server (run there, outside the projects folder, or on another computer) are listed too
                if self.hub().0 != self.base { if let Some(hv) = self.hub_sessions() {
                    let have: std::collections::HashSet<String> = l.iter().map(|x| x.id.clone()).collect();
                    for x in &arr(&hv) { let id = s(x, "id"); if id.is_empty() || have.contains(&id) { continue; }
                        let mine = s(x, "elsewhere"); let own = !mine.is_empty() && mine == hearth_relay::util::hostname();   // this computer's own chats outside its folders: the files are here, so they are read and continued here
                        let t = tags.get(&id).cloned().unwrap_or(json!({}));
                        l.push(Sess { title: { let nm = s(&t, "name"); if nm.is_empty() { s(x, "title") } else { nm } }, cwd: s(x, "cwd"), mtime: n(x, "mtime"), busy: b(x, "running") || b(x, "busy"), talk: s(x, "kind") == "talk", live: b(x, "live"), pinned: b(&t, "pin"), label: s(&t, "label"), model: s(x, "model"), ctx: n(x, "ctx"), ctx_max: n(x, "ctxMax"), bg: arr(x.get("bg").unwrap_or(&Value::Null)).iter().filter_map(|b| b.as_str().map(String::from)).collect(), tokens: n(x, "tokens"), cost: n(x, "cost"), machine: if own { String::new() } else if mine.is_empty() { "server".into() } else { mine }, hub: !own, id }); } } }
                l.sort_by(|a, c| c.pinned.cmp(&a.pinned).then(c.mtime.partial_cmp(&a.mtime).unwrap_or(std::cmp::Ordering::Equal)));
                sess_cache_save(&l);
                let top: Vec<String> = l.iter().filter(|x| !x.busy).take(6).map(|x| x.id.clone()).collect();
                self.set(|st| { st.sessions = l; st.loaded = true; st.online = true; st.fails = 0; st.fail_since = None; st.err.clear(); });
                if std::env::var_os("HEARTH_PROF").is_some() { static ONCE: std::sync::Once = std::sync::Once::new(); ONCE.call_once(|| eprintln!("first list of chats at {}", chrono::Local::now().format("%T%.3f"))); }
                self.prefetch(top);
            }
            Err(e) => self.set(|st| { st.fails = st.fails.saturating_add(1); let since = *st.fail_since.get_or_insert_with(Instant::now); if std::env::var_os("HEARTH_PROF").is_some() { eprintln!("no answer at {}: {e}", chrono::Local::now().format("%T%.3f")); }
                if st.fails >= 3 && since.elapsed().as_secs() >= 12 { st.online = false; st.loaded = true; } st.err = e; }),
        }
    }
    pub fn load_msgs(&self, id: &str) { self.load_msgs_ex(id, false); }
    /// The last load of a run: the messages come in and the run is closed in the same moment.
    fn load_msgs_end(&self, id: &str) { self.load_msgs_ex(id, true); }
    fn load_msgs_ex(&self, id: &str, end: bool) {
        let tail = self.tails.lock().unwrap_or_else(|e| e.into_inner()).get(id).copied().unwrap_or(120);
        if let Ok(v) = self.scall(id, "GET", &format!("/sessions/{id}/messages?tail={tail}"), None) {
            // the lasting note of a run that ended in an error: beside the messages ({messages, lastError}) or as their last item ({"type": "error"})
            let (list, mut err) = if v.is_object() { (v.get("messages").cloned().unwrap_or(Value::Null), v.get("lastError").cloned().filter(|e| e.is_object())) } else { (v, None) };
            let mut items = arr(&list);
            if items.last().map(|x| s(x, "type") == "error" || s(x, "role") == "error").unwrap_or(false) { err = items.pop(); }
            let l: Vec<Msg> = items.iter().map(step_msg).collect();
            msg_cache_save(id, &l);
            // new messages (maybe an answer from another device): the prefs say again what really answered and whether the error still stands
            let grew = { let st = self.st.lock().unwrap_or_else(|e| e.into_inner()); st.msgs.get(id).map(|o| o.len() != l.len() || o.last().map(|m| (m.ts, m.text.len())) != l.last().map(|m| (m.ts, m.text.len()))).unwrap_or(false) };
            if grew && !end { self.hfetch(&format!("prefs_{id}"), &format!("/sessions/{id}/prefs"), true); }
            { let k = format!("lasterr_{id}"); let e = err.unwrap_or(Value::Null); self.set(move |st| { st.data.insert(k, Arc::new(e)); }); }
            let plan: Option<Vec<Step>> = self.scall(id, "GET", &format!("/sessions/{id}/plan"), None).ok().map(|v| arr(v.get("items").unwrap_or(&Value::Null)).iter().map(|x| Step { text: s(x, "text"), status: s(x, "status") }).collect());
            let id = id.to_string(); self.set(move |st| { if end { if let Some(r) = st.run.as_mut().filter(|r| r.sid == id) { r.done = true; } } if let Some(p) = plan { st.plans.insert(id.clone(), p); } st.msgs.insert(id, l); });
        }
    }
    /// A chat you opened before shows at once from the copy kept on this device; the fresh messages replace it a moment later.
    pub fn seed_from_cache(&self, id: &str) {
        if self.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.contains_key(id) { return; }
        if let Some(l) = msg_cache_load(id) { let id = id.to_string(); self.set(move |st| { st.msgs.entry(id).or_insert(l); }); }
    }
    /// Loads a chat in the background (once per run) so it is ready before you click it.
    pub fn prefetch(self: &Arc<Self>, ids: Vec<String>) {
        let todo: Vec<String> = { let mut g = PREFETCHED.lock().unwrap_or_else(|e| e.into_inner()); let seen = g.get_or_insert_with(Default::default); ids.into_iter().filter(|i| seen.insert(i.clone())).collect() };
        if todo.is_empty() { return; }
        let me = self.clone();
        std::thread::spawn(move || { for id in todo { if me.st.lock().unwrap_or_else(|e| e.into_inner()).msgs.contains_key(&id) { continue; } me.seed_from_cache(&id); me.load_msgs(&id); std::thread::sleep(Duration::from_millis(250)); } });
    }
    /// "Show earlier messages": three times as many.
    pub fn more_msgs(self: &Arc<Self>, id: &str) { { let mut t = self.tails.lock().unwrap_or_else(|e| e.into_inner()); let n = t.entry(id.to_string()).or_insert(120); *n = (*n * 3).min(1000); } let (me, id) = (self.clone(), id.to_string()); std::thread::spawn(move || me.load_msgs(&id)); }
    /// What changed in the version (the notes of every release since `after`), for the "what is new" window.
    pub fn release_notes(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || {
            let r = ureq::get("https://api.github.com/repos/veelvoer/hearth/releases?per_page=20").set("User-Agent", "hearth-native").timeout(Duration::from_secs(15)).call();
            if let Some(j) = r.ok().and_then(|r| r.into_json::<Value>().ok()) { me.put("relnotes", j); }
        });
    }
    pub fn load_asks(&self) {
        let parse = |v: &Value, hub: bool| -> Vec<Ask> {
            arr(v).iter().filter(|x| ["permission", "question"].contains(&s(x, "kind").as_str()) && !s(x, "req").is_empty()).map(|x| Ask { req: s(x, "req"), kind: s(x, "kind"), session: s(x, "session"), title: s(x, "title"), text: s(x, "text"), tool: s(x, "tool"), cwd: s(x, "cwd"), hub,
                detail: ["command", "file_path", "notebook_path", "url", "query", "pattern", "path"].iter().map(|k| s(&x["input"], k)).find(|v| !v.is_empty()).unwrap_or_default(), desc: s(&x["input"], "description"), always: s(&x["suggest"], "label"),
                options: arr(x.get("options").unwrap_or(&Value::Null)).iter().map(|o| o.get("label").and_then(|l| l.as_str()).map(|l| l.to_string()).or_else(|| o.as_str().map(|t| t.to_string())).unwrap_or_default()).collect() }).collect()
        };
        if let Ok(v) = self.call("GET", "/pending", None) { let mine = parse(&v, false); self.set(move |st| { let hub: Vec<Ask> = st.asks.iter().filter(|a| a.hub && !mine.iter().any(|m| m.req == a.req)).cloned().collect(); st.asks = mine; st.asks.extend(hub); }); }
        // a chat that runs on the server asks there: those questions belong in this window too
        if self.hub().0 != self.base { if let Ok(v) = self.hcall("GET", "/pending", None) { let theirs = parse(&v, true); self.set(move |st| { st.asks.retain(|a| !a.hub); for a in theirs { if !st.asks.iter().any(|x| x.req == a.req) { st.asks.push(a); } } }); } }
        else { self.set(|st| st.asks.retain(|a| !a.hub)); }
    }
    /// The limits: what this computer knows, else what the server knows (the account is the same).
    fn usage_any(&self) -> Result<Value, String> {
        let r = self.call("GET", "/usage", None); let has = |v: &Value| v["session"].is_object() || v["week"].is_object();
        if r.as_ref().map(|v| has(v)).unwrap_or(false) || self.hub().0 == self.base { return r; }
        match self.hcall("GET", "/usage", None) { Ok(v) if has(&v) => Ok(v), _ => r }
    }
    pub fn load_usage(&self) {
        if let Ok(u) = self.usage_any() {
            let lim = |k: &str| u.get(k).filter(|x| x.is_object()).map(|x| Limit { pct: n(x, "pct"), resets: n(x, "resetsAt") });
            self.set(|st| { st.session = lim("session"); st.week = lim("week"); });
        }
        if let Ok(r) = self.call("GET", "/usage-report?days=14", None) {
            let days: Vec<Day> = arr(r.get("days").unwrap_or(&Value::Null)).iter().map(|d| Day { date: s(d, "date"), tokens: n(d, "tokens"), cost: n(d, "cost") }).collect();
            let cost = r.get("totals").map(|t| n(t, "cost")).unwrap_or(0.0);
            self.set(|st| { st.days = days; st.total_cost = cost; });
        }
        if let Ok(st) = self.call("GET", "/status", None) { let v = s(&st, "version"); self.set(|x| x.version = v); }
    }
    pub fn load_projects(&self) {
        if let Ok(v) = self.call("GET", "/projects", None) {
            let l: Vec<Proj> = arr(v.get("projects").unwrap_or(&Value::Null)).iter().map(|p| Proj { name: s(p, "name"), path: s(p, "path") }).filter(|p| !p.path.is_empty() && !p.path.contains("/.hearth-worktrees/")).collect();   // the folders of chats on their own branch are not projects
            let root = s(&v, "root"); self.set(|st| { st.projects = l; st.root = root; });
        }
    }
    /// Any page's data, kept as it came: the screens read what they need from it.
    pub fn fetch(&self, key: &str, path: &str) { if let Ok(mut v) = self.call("GET", path, None) { if matches!(key, "stats" | "stats2" | "report") { trim_days(&mut v); } let k = key.to_string(); self.set(move |st| { st.data.insert(k, Arc::new(v)); }); } }
    pub fn load_home(&self) {
        let hr = self.range.load(Ordering::Relaxed); let days = if hr == 0 { 3650 } else { hr };
        self.fetch("stats", &format!("/stats?days={days}"));
        if hr > 0 { self.fetch("stats2", &format!("/stats?days={}", hr * 2)); }
        self.fetch("recap", "/recap?days=7"); if let Ok(u) = self.usage_any() { self.put("usage", u); }
        self.hfetch("weekplan", &format!("/weekplan?tz={}", -chrono::Local::now().offset().local_minus_utc() / 60), false);
        self.hfetch("report", &format!("/usage-report?days={days}"), false);
        if let Ok(t) = std::fs::read_to_string(self.dir.join("state.json")) { if let Ok(j) = serde_json::from_str::<Value>(&t) { self.put("history", j.get("history").cloned().unwrap_or(Value::Null)); } }
    }
    pub fn load_settings_data(&self) { self.fetch("sync", "/sync/status"); self.fetch("status", "/status"); self.fetch("computers", "/computers"); self.fetch("opts", "/admin/options"); self.load_safety(); }
    pub fn load_safety(&self) { if let Ok(v) = self.call("GET", "/admin/safety", None) { self.set(|st| st.safety = v); } }

    // ───────── doing ─────────
    pub fn decide(self: &Arc<Self>, a: Ask, answer: String) {
        let me = self.clone();
        std::thread::spawn(move || {
            let (path, body) = if a.kind == "permission" { ("/decision", json!({"req": a.req, "behavior": answer})) } else { ("/answer", json!({"req": a.req, "answer": answer})) };
            let r = if a.hub { me.hcall("POST", path, Some(body)) } else { me.call("POST", path, Some(body)) };
            if let Err(e) = r { me.toast(e); }
            me.set(|st| st.asks.retain(|x| x.req != a.req));
            me.load_asks();
        });
    }
    pub fn set_opts(self: &Arc<Self>, patch: Value) { let me = self.clone(); std::thread::spawn(move || { if let Err(e) = me.call("POST", "/admin/options", Some(patch)) { me.toast(e); } me.fetch("opts", "/admin/options"); }); }
    /// Looks on GitHub for a newer version of Hearth.
    /// Asks the linked server (else the relay of this computer) to update itself; it restarts a moment later.
    fn keep_service_current(self: &Arc<Self>) {
        static TRIED: AtomicBool = AtomicBool::new(false);
        if TRIED.load(Ordering::Relaxed) { return; }
        let Ok(st) = self.call("GET", "/status", None) else { return };
        let v = |x: &str| { let mut p = x.trim_start_matches('v').split('.').map(|n| n.parse::<u32>().unwrap_or(0)); (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) };
        let (have, app) = (s(&st, "version"), env!("CARGO_PKG_VERSION"));
        if have.is_empty() || !b(&st, "canSelfUpdate") || v(&have) >= v(app) { TRIED.store(true, Ordering::Relaxed); return; }
        if self.st.lock().unwrap_or_else(|e| e.into_inner()).run.is_some() { return; }   // not while this app is sending
        TRIED.store(true, Ordering::Relaxed);
        match self.call("POST", "/admin/update", Some(json!({}))) {   // it refuses while Claude is working, and is tried again at the next start of the app
            Ok(r) if b(&r, "restarting") => self.toast("Updated this computer's background service. It restarts in a moment."),
            _ => {}
        }
        std::thread::sleep(Duration::from_secs(20)); self.hfetch("status", "/status", true);
    }
    /// The always-on relay of this computer (the background service) can be older than the app: it updates itself when asked.
    pub fn update_local(self: &Arc<Self>) {
        let me = self.clone(); me.toast("Asking this computer's background service to update…");
        std::thread::spawn(move || {
            match me.call("POST", "/admin/update", Some(json!({}))) {
                Ok(v) if b(&v, "restarting") => me.toast("It is updating and restarts in a moment. Check again in a minute."),
                Ok(_) => me.toast("It is already up to date."),
                Err(e) => me.toast(e),
            }
            std::thread::sleep(Duration::from_secs(20)); me.hfetch("status", "/status", true);
        });
    }
    pub fn update_server(self: &Arc<Self>) {
        let me = self.clone(); me.toast("Asking the server to update…");
        std::thread::spawn(move || {
            match me.hcall("POST", "/admin/update", Some(json!({}))) {
                Ok(v) if b(&v, "restarting") => me.toast("The server is updating and restarts in a moment. Check again in a minute."),
                Ok(_) => me.toast("The server is already up to date."),
                Err(e) => me.toast(e),
            }
            std::thread::sleep(Duration::from_secs(20)); me.hfetch("hubstatus", "/status", false);
        });
    }
    pub fn check_update(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || {
            let r = ureq::get("https://api.github.com/repos/veelvoer/hearth/releases/latest").set("User-Agent", "hearth-native").timeout(Duration::from_secs(15)).call();
            let v = match r.ok().and_then(|r| r.into_json::<Value>().ok()) { Some(j) => json!({"latest": s(&j, "tag_name").trim_start_matches('v'), "body": s(&j, "body"), "url": s(&j, "html_url"), "at": chrono::Utc::now().timestamp_millis()}), None => json!({"_error": "Could not reach GitHub."}) };
            me.set(move |st| { st.data.insert("update".into(), Arc::new(v)); });
        });
    }
    /// Downloads the new app, puts it in place of this one and starts it.
    /// Checks a downloaded app file against the release's checksum list and, when the release is signed, Hearth's signature on that list.
    /// Releases from before these files existed are taken as they are (only their size is checked, as before).
    fn verify_download(ver: &str, name: &str, file: &std::path::Path) -> Result<(), String> {
        let base = format!("https://github.com/veelvoer/hearth/releases/download/v{ver}/");
        let sums = match ureq::get(&format!("{base}hearth-desktop.sha256")).timeout(Duration::from_secs(60)).call() {
            Ok(r) => r.into_string().map_err(|e| e.to_string())?,
            Err(ureq::Error::Status(404, _)) => return Ok(()),
            Err(e) => return Err(format!("Could not check the download: {e}")),
        };
        match ureq::get(&format!("{base}hearth-desktop.sha256.sig")).timeout(Duration::from_secs(60)).call() {
            Ok(r) => { let mut sig = Vec::new(); std::io::Read::read_to_end(&mut r.into_reader(), &mut sig).map_err(|e| e.to_string())?; if !hearth_relay::selfupdate::signed_by_hearth(sums.as_bytes(), &sig) { return Err("The update is not signed by Hearth, so it was not installed.".into()); } }
            Err(ureq::Error::Status(404, _)) => {}
            Err(e) => return Err(format!("Could not check the download: {e}")),
        }
        let want = sums.lines().find(|l| l.trim_end().ends_with(&format!(" {name}")) || l.trim_end().ends_with(&format!("*{name}"))).and_then(|l| l.split_whitespace().next()).ok_or("This release has no checksum for this file, so it was not installed.")?;
        let got = hearth_relay::util::sha256_hex(&std::fs::read(file).map_err(|e| e.to_string())?);
        if got != want { return Err("The download does not match its checksum, so it was not installed.".into()); }
        Ok(())
    }
    /// An update restarts Hearth, and that would cut Claude off: it waits until the chats of this computer are done.
    fn wait_for_claude(&self) {
        let mut said = false;
        while crate::window::at_work() { if !said { said = true; self.toast("The update is ready. Hearth restarts when Claude is done."); } std::thread::sleep(Duration::from_secs(2)); }
    }
    pub fn install_update(self: &Arc<Self>, ver: String) {
        let me = self.clone();
        std::thread::spawn(move || {
            #[cfg(target_os = "linux")]
            {
                let url = format!("https://github.com/veelvoer/hearth/releases/download/v{ver}/Hearth-{ver}-linux-x86_64.AppImage");
                me.toast("Downloading the new version…");
                let res = (|| -> Result<(), String> {
                    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                    let r = ureq::get(&url).timeout(Duration::from_secs(600)).call().map_err(|e| format!("Download failed: {e}"))?;
                    let tmp = exe.with_extension("new");
                    { let mut f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?; let n = std::io::copy(&mut r.into_reader(), &mut f).map_err(|e| e.to_string())?; if n < 5_000_000 { let _ = std::fs::remove_file(&tmp); return Err("The download is too small. Try again later.".into()); } }
                    if let Err(e) = Self::verify_download(&ver, &format!("Hearth-{ver}-linux-x86_64.AppImage"), &tmp) { let _ = std::fs::remove_file(&tmp); return Err(e); }
                    use std::os::unix::fs::PermissionsExt; std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
                    std::fs::rename(&tmp, &exe).map_err(|e| e.to_string())?;
                    Ok(())
                })();
                match res { Ok(()) => { me.wait_for_claude(); me.toast("Updated. Restarting…"); std::thread::sleep(Duration::from_millis(600)); me.toast(crate::window::start_again()); } Err(e) => me.toast(e) }
            }
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                let res = (|| -> Result<bool, String> {
                    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
                    let dir = exe.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                    let tmp = std::env::temp_dir().join("hearth-update"); let _ = std::fs::create_dir_all(&tmp);
                    let installed = dir.join("uninstall.exe").exists();
                    let name = if installed { format!("Hearth-{ver}-win-x64.exe") } else { format!("Hearth-{ver}-portable.exe") };
                    me.toast("Downloading the new version…");
                    let r = ureq::get(&format!("https://github.com/veelvoer/hearth/releases/download/v{ver}/{name}")).timeout(Duration::from_secs(900)).call().map_err(|e| format!("Download failed: {e}"))?;
                    let file = tmp.join(&name);
                    { let mut f = std::fs::File::create(&file).map_err(|e| e.to_string())?; let n = std::io::copy(&mut r.into_reader(), &mut f).map_err(|e| e.to_string())?; if n < 3_000_000 { return Err("The download is too small. Try again later.".into()); } }
                    if let Err(e) = Self::verify_download(&ver, &name, &file) { let _ = std::fs::remove_file(&file); return Err(e); }
                    me.wait_for_claude();
                    if installed {
                        // the installer runs quietly, then the app starts again
                        std::process::Command::new("cmd").raw_arg(format!("/c start /wait \"\" \"{}\" /S && start \"\" \"{}\"", file.display(), exe.display())).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
                    } else {
                        put_in_place(&file, &exe)?;   // the portable file
                    }
                    Ok(installed)
                })();
                match res { Ok(installed) => { me.toast("Updating. Hearth restarts in a moment…"); std::thread::sleep(Duration::from_millis(600)); if installed { crate::clean_exit(); } me.toast(crate::window::start_again()); } Err(e) => me.toast(e) }
            }
            #[cfg(not(any(target_os = "linux", windows)))]
            { let _ = &ver; me.toast("Open the release page to update."); }
        });
    }
    fn modai(&self, f: impl FnOnce(&mut Value)) { self.maker_state("modai", f) }
    fn maker_state(&self, key: &str, f: impl FnOnce(&mut Value)) { let key = key.to_string(); self.set(move |st| { let e = st.data.entry(key).or_insert_with(|| Arc::new(json!({"sid": "", "log": [], "busy": false, "status": ""}))); f(Arc::make_mut(e)); }); }
    pub fn phone_reset(&self) { self.maker_state("phoneai", |m| { *m = json!({"sid": "", "log": [], "busy": false, "status": ""}); }); }
    pub fn mod_reset(&self) { self.modai(|m| { *m = json!({"sid": "", "log": [], "busy": false, "status": ""}); }); }
    /// The mod maker: a chat that writes mod files for you (its chats stay out of the chat list).
    pub fn mod_send(self: &Arc<Self>, text: String) { self.maker_send("modai", false, NATIVE_NOTE, text); }
    /// The mod maker for the phone app: it works on the server, where the phone reads its mods.
    pub fn phone_send(self: &Arc<Self>, text: String) { self.maker_send("phoneai", true, PHONE_NOTE, text); }
    fn maker_send(self: &Arc<Self>, key: &'static str, on_hub: bool, note: &'static str, text: String) {
        let me = self.clone();
        let sid = me.st.lock().unwrap_or_else(|e| e.into_inner()).data.get(key).map(|m| s(m, "sid")).unwrap_or_default();
        me.maker_state(key, |m| { m["log"].as_array_mut().map(|l| l.push(json!({"role": "user", "text": text.clone()}))); m["busy"] = json!(true); m["status"] = json!("Working…"); });
        std::thread::spawn(move || {
            let mut body = json!({"text": format!("{text}{note}"), "mode": "acceptEdits"}); if sid.is_empty() { body["kind"] = json!("mod"); }
            let (base, token) = if on_hub { me.hub() } else { (me.base.clone(), me.token.clone()) };
            let url = format!("{}/sessions/{}/send", base, if sid.is_empty() { "new" } else { &sid });
            let mut reply = String::new();
            match Self::agent(60 * 30).post(&url).set("Authorization", &format!("Bearer {token}")).send_json(body) {
                Ok(r) => for line in BufReader::new(r.into_reader()).lines() {
                    let Ok(line) = line else { break }; let Ok(ev) = serde_json::from_str::<Value>(&line) else { continue };
                    match s(&ev, "t").as_str() {
                        "session" => { let id = s(&ev, "id"); me.maker_state(key, |m| m["sid"] = json!(id)); }
                        "delta" => { reply.push_str(&s(&ev, "text")); me.maker_state(key, |m| m["status"] = json!("Writing…")); }
                        "tool" => { let w = if regex_like(&s(&ev, "name")) { "Writing the mod…" } else { "Looking at the app…" }; me.maker_state(key, |m| m["status"] = json!(w)); }
                        "done" => if b(&ev, "error") && !s(&ev, "text").is_empty() { reply = s(&ev, "text"); },
                        "fail" => { reply = if s(&ev, "text").is_empty() { "It did not go through.".into() } else { s(&ev, "text") }; break; }
                        "end" => break, _ => {}
                    }
                },
                Err(e) => reply = format!("{e}"),
            }
            let r = reply.trim().to_string();
            me.maker_state(key, |m| { if !r.is_empty() { m["log"].as_array_mut().map(|l| l.push(json!({"role": "assistant", "text": r.clone()}))); } m["busy"] = json!(false); m["status"] = json!(""); });
            if on_hub { me.hfetch("phonemods", "/mods?full=1", false); } else { me.load_mods(); }
        });
    }
    /// The mods of this computer, with what each asks of the native app (read from the file itself, so an older relay works too).
    /// The phone reads its mods from the server, and yours are made on this computer: the ones that change colours, corners, text and the like go there too,
    /// with their switch. Only what changed since the last time is sent, so what you change or delete on the phone stays that way.
    fn share_mods(&self, v: &Value) {
        static NOT_BEFORE: Mutex<Option<Instant>> = Mutex::new(None);
        let (hub, _) = self.hub(); if hub == self.base || !v["mods"].is_array() { return; }
        if NOT_BEFORE.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t > Instant::now()).unwrap_or(false) { return; }
        let file = self.dir.join("mods-shared.json"); let mut all: Value = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| json!({}));
        let mut sent = all.get(&hub).and_then(|x| x.as_object()).cloned().unwrap_or_default();
        let todo = mods_to_share(&arr(&v["mods"]), &sent); if todo.is_empty() { return; }
        let wait = || *NOT_BEFORE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now() + Duration::from_secs(60));
        let Ok(there) = self.hcall("GET", "/mods?full=1", None) else { wait(); return };
        for (id, what) in todo {
            let before = sent.get(&id).cloned();
            let r = match &what {
                Share::Gone => { sent.remove(&id); self.hcall("POST", "/mods", Some(json!({"id": id, "delete": true}))) }
                Share::Switch(on, mark) => { sent.insert(id.clone(), json!(mark)); self.hcall("POST", "/mods", Some(json!({"id": id, "enabled": on}))) }
                Share::Whole(on, mark) => {
                    let known = sent.contains_key(&id); sent.insert(id.clone(), json!(mark));
                    if !known && arr(&there["mods"]).iter().any(|m| s(m, "id") == id) { continue; }   // the server has its own mod of that name: it stays
                    let Ok(t) = self.call("GET", &format!("/mods/{id}"), None) else { continue };
                    self.hcall("POST", "/mods", Some(json!({"import": s(&t, "text")}))).and_then(|_| self.hcall("POST", "/mods", Some(json!({"id": id, "enabled": on}))))
                }
            };
            if r.is_err() { match before { Some(x) => { sent.insert(id, x); } None => { sent.remove(&id); } } wait(); break; }   // tried again later
        }
        all[&hub] = Value::Object(sent); let _ = hearth_relay::util::write_atomic_private(&file, all.to_string().as_bytes());
    }
    pub fn load_mods(&self) {
        let mut v = match self.call("GET", "/mods?full=1", None) { Ok(v) => v, Err(e) => { self.put("mods", json!({"_error": e})); return; } };
        if let Some(list) = v.get_mut("mods").and_then(|l| l.as_array_mut()) { for m in list { let id = s(m, "id");
            if let Ok(t) = self.call("GET", &format!("/mods/{id}"), None) { let nat = parse_native(&s(&t, "text")); m["hasNative"] = json!(!nat.is_null()); m["native"] = nat; m["mark"] = json!(hearth_relay::util::sha256_hex(s(&t, "text").as_bytes())[..16]); m["script"] = json!(crate::script::section(&s(&t, "text"), "script")); } } }
        self.share_mods(&v);
        self.put("mods", v);
    }
    /// The support desk (sign in with an emailed code, requests, answers).
    pub fn support_call(&self, method: &str, path: &str, body: Option<Value>, token: &str) -> Result<Value, String> {
        let url = format!("{}{}", std::env::var("HEARTH_SUPPORT_URL").unwrap_or_else(|_| "https://vpswb.store/support".into()), path);
        let mut req = Self::agent(20).request(method, &url).set("Content-Type", "application/json");
        if !token.is_empty() { req = req.set("Authorization", &format!("Bearer {token}")); }
        let res = match body { Some(b) => req.send_json(b), None => req.call() };
        match res {
            Ok(r) => r.into_json::<Value>().map_err(|e| e.to_string()),
            Err(ureq::Error::Status(401, _)) if !token.is_empty() => Err("Please sign in again.".into()),
            Err(ureq::Error::Status(c, r)) => Err(r.into_json::<Value>().ok().map(|j| s(&j, "error")).filter(|e| !e.is_empty()).unwrap_or(format!("Support said {c}"))),
            Err(_) => Err("Could not reach support. Check your internet connection and try again.".into()),
        }
    }
    /// Asks the desk in the background; the answer lands in the cache under `key` (or {"_error": …}).
    pub fn support(self: &Arc<Self>, method: &str, path: &str, body: Option<Value>, token: &str, key: &str) {
        let (me, m, p, t, k) = (self.clone(), method.to_string(), path.to_string(), token.to_string(), key.to_string());
        std::thread::spawn(move || { let r = me.support_call(&m, &p, body, &t); me.put(&k, match r { Ok(v) => v, Err(e) => json!({"_error": e}) }); });
    }
    /// Deletes a chat, or brings it back: here and in the copy the server keeps, else it would come back by itself.
    pub fn trash(self: &Arc<Self>, id: String, back: bool) {
        let me = self.clone(); let i = id.clone(); if !back { self.set(move |st| st.sessions.retain(|s| s.id != i)); }
        std::thread::spawn(move || {
            let p = format!("/sessions/{id}/{}", if back { "restore" } else { "delete" }); let a = me.call("POST", &p, Some(json!({}))); let b = if me.hub().0 != me.base { me.hcall("POST", &p, Some(json!({}))) } else { Err(String::new()) };
            if let (Err(e), Err(f)) = (&a, &b) { me.toast(if f.is_empty() { e.clone() } else { f.clone() }); } else if !back { me.put("deleted", json!({"id": id, "at": chrono::Utc::now().timestamp_millis()})); }
            me.load_sessions();
        });
    }
    pub fn stop(self: &Arc<Self>, id: String) { let me = self.clone(); let i = id.clone(); self.set(move |st| if let Some(r) = st.run.as_mut().filter(|r| r.sid == i) { r.status = "Stopping…".into(); }); std::thread::spawn(move || { let _ = me.scall(&id, "POST", "/stop", Some(json!({"session": id.clone()}))); me.load_sessions(); }); }
    pub fn pin(self: &Arc<Self>, id: String, on: bool) { let me = self.clone(); std::thread::spawn(move || { let _ = me.call("POST", "/chat-tags", Some(json!({"id": id, "pin": on}))); me.set({ let id = id.clone(); move |st| { if let Some(o) = st.hub_tags.as_object_mut() { if on { o.insert(id, json!({"pin": true})); } else { o.remove(&id); } } } }); if me.hub().0 != me.base { let _ = me.hcall("POST", "/chat-tags", Some(json!({"id": id, "pin": on}))); } me.load_sessions(); }); }
    pub fn set_safety(self: &Arc<Self>, patch: Value) { let me = self.clone(); std::thread::spawn(move || { if let Err(e) = me.call("POST", "/admin/safety", Some(patch)) { me.toast(e); } me.load_safety(); }); }
    pub fn improve(self: &Arc<Self>, text: String) {
        self.set(|st| { st.improving = true; st.improved = None; });
        let me = self.clone();
        std::thread::spawn(move || {
            match me.call("POST", "/improve", Some(json!({"text": text}))) { Ok(v) => me.set(|st| { st.improved = Some(s(&v, "text")); st.improving = false; }), Err(e) => { me.set(|st| st.improving = false); me.toast(e); } }
        });
    }

    /// Sends a message and follows the run live. `id` empty = a new chat in `cwd`.
    pub fn send(self: &Arc<Self>, id: String, text: String, cwd: String, mode: String, model: String, effort: String, more: Value, kind: &str, on_srv: bool, branch: Option<Value>, pc: String, from: String) {
        let mut body = json!({"text": text, "mode": mode, "model": model, "effort": effort});
        if let (Some(b), Some(m)) = (body.as_object_mut(), more.as_object()) { for (k, v) in m { b.insert(k.clone(), v.clone()); } }   // ultra, delegate: only what this server knows
        if id.is_empty() { body["cwd"] = json!(cwd); if kind == "talk" { body["kind"] = json!("talk"); } else if let Some(b) = branch { body["worktree"] = b; } if !from.is_empty() { body["from"] = json!(from); } if !pc.is_empty() { body["run"] = json!(pc); } }   // worktree: its own branch in its own folder
        self.run_and_follow(id, text, on_srv, Some(body));
    }
    /// "Try again" on the lasting error note: a short POST, then the chat is followed like after a send. Only a real failure brings the note back.
    pub fn retry(self: &Arc<Self>, id: &str, prompt: &str) {
        self.put(&format!("lasterr_gone_{id}"), json!(chrono::Utc::now().timestamp_millis()));
        self.run_and_follow(id.to_string(), prompt.to_string(), false, None);
    }
    /// Sends (`body`) or has the server try the failed message again (None), then follows the run live until it ends.
    fn run_and_follow(self: &Arc<Self>, id: String, text: String, on_srv: bool, body: Option<Value>) {
        let key = if id.is_empty() { "new".to_string() } else { id.clone() };
        self.set(|st| { st.failed.remove(&id); st.run = Some(Run { key: key.clone(), sid: id.clone(), sent: text.clone(), at: chrono::Utc::now().timestamp_millis() as f64, ..Default::default() }); });
        let me = self.clone(); let retry = body.is_none();
        std::thread::spawn(move || {
            let (base, token) = if on_srv || (!id.is_empty() && me.is_hub(&id)) { me.hub() } else { (me.base.clone(), me.token.clone()) };
            let url = format!("{}/sessions/{}/{}", base, if id.is_empty() { "new" } else { &id }, if retry { "retry" } else { "send" });
            let mut had_output = false; let mut next = 0u64;   // the number of the next event: after a lost connection the rest is asked from there
            // reads events until the run ends; true when it did
            let mut follow = |r: ureq::Response, had: &mut bool, next: &mut u64| -> bool {
                for line in BufReader::new(r.into_reader()).lines() {
                    let Ok(line) = line else { return false };
                    let Ok(ev) = serde_json::from_str::<Value>(&line) else { continue };
                    if let Some(k) = ev.get("n").and_then(|x| x.as_u64()) { if k < *next { continue; } *next = k + 1; }
                    if matches!(s(&ev, "t").as_str(), "session" | "delta" | "tool") { *had = true; }
                    me.set(|st| {
                        let Some(run) = st.run.as_mut() else { return };
                        match s(&ev, "t").as_str() {
                            "session" => { run.sid = s(&ev, "id"); }
                            "status" => { run.status = s(&ev, "text"); }
                            "user" => { let x = s(&ev, "text"); if let Some(i) = run.waiting.iter().position(|w| w.trim() == x.trim()) { run.waiting.remove(i); } run.parts.push(Msg { during: true, role: "user".into(), text: s(&ev, "text"), ts: n(&ev, "ts"), ..Default::default() }); }
                            "delta" => { run.status.clear(); run.add_text(&s(&ev, "text")); }
                            "tool" => { run.status.clear(); let mut m = step_msg(&ev); m.role = "tool".into(); run.parts.push(m); }
                            "done" => if b(&ev, "error") { run.error = s(&ev, "text"); },
                            "fail" => run.error = s(&ev, "text"),
                            _ => {}
                        }
                    });
                    if s(&ev, "t") == "end" || s(&ev, "t") == "fail" { return true; }
                }
                false
            };
            // not reachable at all means it was not sent: a Hearth that is just restarting gets some seconds
            let t0 = std::time::Instant::now();
            let res = loop {
                let req = Self::agent(if retry { 30 } else { 60 * 60 }).post(&url).set("Authorization", &format!("Bearer {token}"));
                match if let Some(b) = &body { req.send_json(b.clone()) } else { req.send_json(json!({})) } {
                    Err(ureq::Error::Transport(t)) if t.kind() == ureq::ErrorKind::ConnectionFailed && t0.elapsed().as_secs() < 25 => std::thread::sleep(Duration::from_millis(1200)),
                    x => break x,
                }
            };
            // the server answers a retry at once ({"ok": true}); it runs already (409): follow that run all the same. Nothing to try again (404): the note was old.
            let mut gone = false;
            let (res, follow_only) = match res { Ok(_) | Err(ureq::Error::Status(409, _)) if retry => (None, true), Err(ureq::Error::Status(404, _)) if retry => { gone = true; (None, false) }, x => (Some(x), false) };
            if follow_only {
                    let mut ended = false; let mut misses = 0;
                    while !ended {
                        if misses > 40 { break; }
                        std::thread::sleep(Duration::from_millis(if misses == 0 { 300 } else { 1500 }));
                        match Self::agent(60 * 60).get(&format!("{base}/sessions/{id}/stream?from={next}")).set("Authorization", &format!("Bearer {token}")).call() {
                            Ok(r) => { misses = 0; let was = next; ended = follow(r, &mut had_output, &mut next); if !ended && next == was { misses += 1; } }
                            Err(ureq::Error::Status(404, _)) => { if misses > 6 { break; } misses += 1; }   // not started yet, or already over
                            Err(ureq::Error::Status(..)) => break,
                            Err(_) => { misses += 1; if misses == 2 { next = 0; me.set(|st| if let Some(r) = st.run.as_mut() { r.parts.clear(); }); } }
                        }
                    }
            } else if let Some(res) = res { match res {
                Ok(r) => {
                    let mut ended = follow(r, &mut had_output, &mut next); let mut misses = 0;
                    while !ended {   // the connection was lost, Claude goes on: follow it again
                        let sid = me.st.lock().unwrap_or_else(|e| e.into_inner()).run.as_ref().map(|r| r.sid.clone()).unwrap_or_default();
                        if sid.is_empty() || misses > 40 { break; }
                        std::thread::sleep(Duration::from_millis(if misses == 0 { 300 } else { 1500 }));
                        match Self::agent(60 * 60).get(&format!("{base}/sessions/{sid}/stream?from={next}")).set("Authorization", &format!("Bearer {token}")).call() {
                            Ok(r) => { misses = 0; let was = next; ended = follow(r, &mut had_output, &mut next); if !ended && next == was { misses += 1; } }
                            Err(ureq::Error::Status(404, _)) => { if misses > 6 { break; } misses += 1; }   // it is over, or Hearth restarted and picks it up in a moment (then its numbers start again)
                            Err(ureq::Error::Status(..)) => break,
                            Err(_) => { misses += 1; if misses == 2 { next = 0; me.set(|st| if let Some(r) = st.run.as_mut() { r.parts.clear(); }); } }   // Hearth itself was away: what it says from now on starts at the beginning again
                        }
                    }
                }
                Err(ureq::Error::Status(c, r)) => { let e = r.into_json::<Value>().ok().map(|j| s(&j, "error")).filter(|e| !e.is_empty()).unwrap_or(format!("The relay said {c}")); me.set(|st| if let Some(r) = st.run.as_mut() { r.error = e; }); }
                Err(_) => me.set(|st| if let Some(r) = st.run.as_mut() { r.error = if retry { "Hearth does not answer. Try again in a moment.".into() } else if on_srv { "The server does not answer. Your message is back in the box.".into() } else { "Hearth on this computer does not answer. Your message is back in the box; try again in a moment.".into() }; }),
            } }
            let sid = me.st.lock().unwrap_or_else(|e| e.into_inner()).run.as_ref().map(|r| r.sid.clone()).unwrap_or_default();
            // the live answer stays on the screen until the finished chat is here; then the one takes the place of the other in one go
            if !sid.is_empty() { me.load_msgs_end(&sid); me.hfetch(&format!("prefs_{sid}"), &format!("/sessions/{sid}/prefs"), true); }   // the model that really answered, a lasting error
            me.set(|st| if let Some(r) = st.run.as_mut() { r.done = true; });
            me.load_sessions();
            // a failed send says why and gives the text back instead of leaving the screen silent
            let failed = me.st.lock().unwrap_or_else(|e| e.into_inner()).run.as_ref().map(|r| r.error.clone()).filter(|e| !e.is_empty());
            if gone { me.put(&format!("lasterr_gone_{id}"), json!(chrono::Utc::now().timestamp_millis())); }
            if let Some(e) = failed { let fid = sid.clone(); if !fid.is_empty() { me.set(move |st| { st.failed.insert(fid); }); } if retry { me.put(&format!("lasterr_gone_{id}"), json!(0)); } else if !had_output { if id.is_empty() { me.set({ let t = text.clone(); move |st| st.unsent = Some(t) }); } else { me.put(&format!("notsent_{id}"), json!({"text": text})); } } me.toast(e); }
            me.set(|st| { st.run = None; });
        });
    }

    /// You are typing: Claude gets ready for this message (once for each chat, folder and choice of model).
    pub fn ready(self: &Arc<Self>, id: &str, cwd: &str, talk: bool, mode: &str, model: &str, effort: &str, more: &Value, on_srv: bool) {
        static ASKED: Mutex<Option<(String, Instant)>> = Mutex::new(None);
        let key = format!("{id}|{cwd}|{talk}|{model}|{effort}|{more}|{on_srv}");
        { let mut g = ASKED.lock().unwrap_or_else(|e| e.into_inner()); if g.as_ref().map(|(k, t)| *k == key && t.elapsed().as_secs() < 240).unwrap_or(false) { return; } *g = Some((key, Instant::now())); }
        let (me, id, b) = (self.clone(), id.to_string(), json!({"cwd": cwd, "kind": if talk { "talk" } else { "code" }, "mode": mode, "model": model, "effort": effort, "run": if on_srv { "vps" } else { "" }}));
        let mut b = b; if let (Some(o), Some(m)) = (b.as_object_mut(), more.as_object()) { for (k, v) in m { o.insert(k.clone(), v.clone()); } }
        std::thread::spawn(move || { let p = format!("/sessions/{}/ready", if id.is_empty() { "new" } else { &id }); let _ = if id.is_empty() { if on_srv { me.hcall("POST", &p, Some(b)) } else { me.call("POST", &p, Some(b)) } } else { me.scall(&id, "POST", &p, Some(b)) }; });
    }
    /// The agents and workflows of a chat (GET /sessions/:id/agents), kept as "agents_<id>".
    pub fn load_agents(self: &Arc<Self>, id: &str) {
        let (me, id) = (self.clone(), id.to_string());
        std::thread::spawn(move || { let r = me.scall(&id, "GET", &format!("/sessions/{id}/agents"), None); if let Ok(v) = r { me.put(&format!("agents_{id}"), v); } });
    }
    /// Says something to Claude while it works. When that cannot be, the message waits for the end (the app picks it up from "steer_back").
    pub fn steer(self: &Arc<Self>, id: String, text: String) {
        let me = self.clone(); { let (i, x) = (id.clone(), text.clone()); self.set(move |st| if let Some(r) = st.run.as_mut().filter(|r| r.sid == i) { r.waiting.push(x); }); }
        std::thread::spawn(move || { if me.scall(&id, "POST", &format!("/sessions/{id}/steer"), Some(json!({"text": text}))).is_err() { let x = text.clone(); me.set(move |st| if let Some(r) = st.run.as_mut() { r.waiting.retain(|w| *w != x); }); me.put("steer_back", json!({"id": id, "text": text})); } else if me.st.lock().unwrap_or_else(|e| e.into_inner()).run.as_ref().map(|r| r.sid != id).unwrap_or(true) { me.load_msgs(&id); } });
    }
    /// Looks at the relay now and then, but only while the window is in front.
    /// Is the server (the linked one, else this computer) answering? Three misses in a row before it is called unreachable.
    pub fn check_hub(&self) {
        let linked = self.hub().0 != self.base;
        if !linked { self.set(|st| { st.hub_linked = false; st.hub_state = 0; st.hub_err.clear(); }); return; }
        match self.hcall("GET", "/status", None) {
            Ok(hs) => { self.put("hubver", json!({"version": s(&hs, "version"), "can": b(&hs, "canSelfUpdate")})); let tags = self.hcall("GET", "/chat-tags", None).ok().map(|t| t.get("tags").cloned().unwrap_or(json!({}))); self.set(move |st| { st.hub_linked = true; st.hub_state = 0; st.hub_err.clear(); if let Some(t) = tags { st.hub_tags = t; } }); }
            Err(e) => self.set(move |st| { st.hub_linked = true; st.hub_err = e; st.hub_state = if st.hub_state >= 1 { 2 } else { 1 }; }),
        }
    }
    pub fn start_pollers(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || {
            let mut t: u64 = 0; let mut was_front = true;
            me.load_sessions(); me.check_hub(); me.load_usage(); me.load_asks(); me.load_projects(); me.load_safety(); me.load_home();
            loop {
                std::thread::sleep(Duration::from_millis(1000)); t += 1;
                let front = me.focus.load(Ordering::Relaxed);
                let look = || { me.load_sessions(); let w = me.watch.lock().unwrap_or_else(|e| e.into_inner()).clone(); if !w.is_empty() { me.load_msgs(&w); } };
                if front && !was_front { was_front = true; if t > 3 { look(); me.load_asks(); } }   // you come back to the window: it shows how things are now, not how they were
                was_front = front;
                if !front && t % 15 != 0 { if t % 6 == 0 && crate::window::many() { look(); } continue; }   // in the background: once in 15 s, enough for the title and the badge
                let running = me.st.lock().unwrap_or_else(|e| e.into_inner()).run.is_some();
                let watch = me.watch.lock().unwrap_or_else(|e| e.into_inner()).clone();
                if t % 3 == 0 || running { let m = me.clone(); static ASKING: AtomicBool = AtomicBool::new(false); if !ASKING.swap(true, Ordering::SeqCst) { std::thread::spawn(move || { m.load_asks(); ASKING.store(false, Ordering::SeqCst); }); } }   // apart: a slow server must not hold up the rest
                if !watch.is_empty() && (running || t % 5 == 0) { me.load_msgs(&watch); }
                if t % 6 == 0 || (t < 12 && !me.st.lock().unwrap_or_else(|e| e.into_inner()).err.is_empty()) { me.load_sessions(); }   // at the start Hearth itself may still be waking up: ask again soon
                if t % 5 == 1 { if let Ok(v) = me.call("GET", "/pair/requests", None) { me.put("pairreq", v); } }
                if t % 15 == 4 { me.hfetch("sync", "/sync/status", true); }
                // the background service of this computer is often far older than the app (nothing else updates it): bring it up to date once, when Claude is idle
                if t % 20 == 9 { me.keep_service_current(); }
                if t % 8 == 3 { me.check_hub(); }
                if t % 20 == 0 { me.load_usage(); }
                match me.tab.load(Ordering::Relaxed) { 1 if t % 30 == 1 => me.load_home(), 3 if t % 6 == 2 => me.load_settings_data(), _ => {} }
            }
        });
    }
}

/// What has to happen with a mod on the server: all of it, only its switch, or it is gone here.
#[derive(Debug, PartialEq)]
enum Share { Whole(bool, String), Switch(bool, String), Gone }
fn mods_to_share(here: &[Value], sent: &serde_json::Map<String, Value>) -> Vec<(String, Share)> {
    let mut out = vec![];
    for m in here { let (id, on, mark) = (s(m, "id"), b(m, "enabled"), s(m, "mark")); if mark.is_empty() || !(b(m, "hasNative") || b(m, "hasPhone")) { continue; }
        let now = format!("{mark}{}", if on { "+" } else { "-" });
        match sent.get(&id).and_then(|x| x.as_str()) { Some(x) if x == now => {} Some(x) if x.starts_with(&mark) => out.push((id, Share::Switch(on, now))), _ => out.push((id, Share::Whole(on, now))) } }
    for id in sent.keys() { if !here.iter().any(|m| s(m, "id") == *id) { out.push((id.clone(), Share::Gone)); } }
    out
}
/// The new program takes the place of the running one: Windows lets you rename a program that runs, not overwrite it. When anything fails, the old one is back.
#[cfg_attr(not(windows), allow(dead_code))]
fn put_in_place(new: &std::path::Path, exe: &std::path::Path) -> Result<(), String> {
    let old = exe.with_extension("old"); let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(|e| format!("The new version could not be put in place: {e}"))?;
    if let Err(e) = std::fs::copy(new, exe) { let _ = std::fs::remove_file(exe); let _ = std::fs::rename(&old, exe); return Err(format!("The new version could not be put in place: {e}")); }
    let _ = std::fs::remove_file(new); Ok(())
}
fn regex_like(name: &str) -> bool { name.contains("Write") || name.contains("Edit") }

/// The `=== native ===` lines of a mod file, as typed values (on/off, numbers, text). The app knows its own keys and ignores the rest.
pub fn parse_native(text: &str) -> Value {
    let mut out = serde_json::Map::new(); let mut on = false;
    for l in text.replace("\r\n", "\n").lines() {
        let t = l.trim(); if t.starts_with("=== ") && t.ends_with(" ===") { on = t == "=== native ==="; continue; }
        if !on { continue; }
        let Some((k, v)) = l.split_once(':') else { continue }; let (k, v) = (k.trim(), v.trim());
        if k.is_empty() || k.len() > 40 || !k.chars().all(|c| c.is_ascii_lowercase() || c == '-') || v.is_empty() || v.len() > 120 { continue; }
        let val = match v { "on" | "true" => json!(true), "off" | "false" => json!(false), _ => v.parse::<f64>().map(|x| json!(x)).unwrap_or_else(|_| json!(v)) };
        out.insert(k.into(), val);
    }
    if out.is_empty() { Value::Null } else { Value::Object(out) }
}

/// "All time" asks for ten years of days, most of them empty: the days before the first one with any activity are dropped, so every frame has less to go through.
fn trim_days(v: &mut Value) {
    let Some(days) = v.get_mut("days").and_then(|d| d.as_array_mut()) else { return };
    if days.len() < 120 { return; }
    let used = |d: &Value| ["in", "out", "cw", "cr", "msgs", "tokens", "cost"].iter().any(|k| n(d, k) > 0.0);
    if let Some(first) = days.iter().position(used) { let keep_from = first.saturating_sub(1); days.drain(..keep_from); }
}

fn sess_cache_path() -> std::path::PathBuf { hearth_relay::util::home().join(".cache").join("hearth-native").join("chat-list.json") }
/// The chat list of the last visit: the list shows at once when the app opens, the fresh one replaces it.
fn sess_cache_save(l: &[Sess]) {
    let v: Vec<Value> = l.iter().take(300).map(|x| json!({"id": x.id, "title": x.title, "cwd": x.cwd, "mtime": x.mtime, "busy": false, "talk": x.talk, "live": false, "pinned": x.pinned, "label": x.label, "model": x.model, "ctx": x.ctx, "ctxMax": x.ctx_max, "tokens": x.tokens, "cost": x.cost, "machine": x.machine, "hub": x.hub})).collect();
    let p = sess_cache_path(); if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    let tmp = p.with_extension("tmp"); if std::fs::write(&tmp, Value::Array(v).to_string()).is_ok() { let _ = std::fs::rename(&tmp, &p); }
}
fn sess_cache_load() -> Vec<Sess> {
    let Some(v) = std::fs::read_to_string(sess_cache_path()).ok().and_then(|x| serde_json::from_str::<Value>(&x).ok()) else { return vec![] };
    arr(&v).iter().filter(|x| !s(x, "id").is_empty()).map(|x| Sess { id: s(x, "id"), title: s(x, "title"), cwd: s(x, "cwd"), mtime: n(x, "mtime"), busy: false, talk: b(x, "talk"), live: false, pinned: b(x, "pinned"), label: s(x, "label"), model: s(x, "model"), ctx: n(x, "ctx"), ctx_max: n(x, "ctxMax"), bg: arr(x.get("bg").unwrap_or(&Value::Null)).iter().filter_map(|b| b.as_str().map(String::from)).collect(), tokens: n(x, "tokens"), cost: n(x, "cost"), machine: s(x, "machine"), hub: b(x, "hub") }).collect()
}
impl Api {
    /// Shows the list of the last visit before the first answer arrives (not as "offline": nothing was asked yet).
    pub fn seed_sessions(&self) { let l = sess_cache_load(); if l.is_empty() { return; } self.set(move |st| { if !st.loaded { st.sessions = l; st.loaded = true; st.online = true; } }); }
}
static PREFETCHED: Mutex<Option<std::collections::HashSet<String>>> = Mutex::new(None);
static CACHE_SIG: Mutex<Option<std::collections::HashMap<String, (usize, usize, usize)>>> = Mutex::new(None);
fn msg_cache_dir() -> std::path::PathBuf { hearth_relay::util::home().join(".cache").join("hearth-native").join("msgs") }
fn msg_cache_path(id: &str) -> Option<std::path::PathBuf> { if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') || id.len() > 80 { return None; } Some(msg_cache_dir().join(format!("{id}.json"))) }
/// Keeps the last messages of a chat on this device (only when they changed).
fn msg_cache_save(id: &str, l: &[Msg]) {
    let Some(p) = msg_cache_path(id) else { return };
    let sig = (l.len(), l.last().map(|m| m.text.len()).unwrap_or(0), l.last().map(|m| m.result.len()).unwrap_or(0));
    { let mut g = CACHE_SIG.lock().unwrap_or_else(|e| e.into_inner()); let m = g.get_or_insert_with(Default::default); if m.get(id) == Some(&sig) { return; } m.insert(id.to_string(), sig); }
    let keep = &l[l.len().saturating_sub(120)..];
    let v: Vec<Value> = keep.iter().map(|m| json!({"role": m.role, "text": m.text, "name": m.name, "detail": m.detail, "desc": m.desc, "result": m.result.chars().take(2000).collect::<String>(), "error": m.error, "ts": m.ts, "change": m.change})).collect();
    let _ = std::fs::create_dir_all(msg_cache_dir()); let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, Value::Array(v).to_string()).is_ok() { let _ = std::fs::rename(&tmp, &p); }
    // the folder does not grow forever: the 150 newest chats stay
    if let Ok(rd) = std::fs::read_dir(msg_cache_dir()) { let mut f: Vec<(std::time::SystemTime, std::path::PathBuf)> = rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect(); if f.len() > 150 { f.sort_by(|a, b| b.0.cmp(&a.0)); for (_, old) in f.into_iter().skip(150) { let _ = std::fs::remove_file(old); } } }
}
fn msg_cache_load(id: &str) -> Option<Vec<Msg>> {
    let p = msg_cache_path(id)?; let v: Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    let l: Vec<Msg> = arr(&v).iter().map(|m| Msg { role: s(m, "role"), text: s(m, "text"), name: s(m, "name"), detail: s(m, "detail"), desc: s(m, "desc"), result: s(m, "result"), error: b(m, "error"), ts: n(m, "ts"), during: b(m, "during"), change: s(m, "change") }).collect();
    if l.is_empty() { None } else { Some(l) }
}

const NATIVE_NOTE: &str = "\n\n[Note for the mod maker: the user runs Hearth Native, the Rust desktop app. It has no web page, so CSS and JavaScript do nothing there. A mod for it needs a `=== native ===` section of `key: value` lines (a mod file still needs the header). Keys: accent: #rrggbb; background: #rrggbb; text-scale: 0.8-1.4; animations: on|off; chat-width: 500-1600; chat-width-resizable: on (a drag handle on the chat column edge, remembered); chat-list-width: 240-520; chat-list-resizable: on (a draggable divider between the chat list and the chat); chat-list-groups: off; density: compact|cozy|comfortable; corners: sharp|normal|round; message-style: bubbles|flat; timestamps: off; dock-align: left|right (right: a side bar with the places at the right, instead of the glass dock at the bottom left); dock-status: off; home-hide: week,usage,numbers,fun,charts,heatmap,projects,models,tools,sessions; start-page: chats|home|history|settings. Use these keys whenever they fit what is asked (a resizable chat bar or list is possible with the resizable keys). Anything beyond these keys is done with a SCRIPT: a `=== script ===` section holding a Rhai program (Rust-like syntax: `let x = 1; if a { } else { }; for i in 0..5 { }; fn name(a, b) { return a + b; }`, maps `#{a: 1}`, arrays `[1, 2]`, strings with `${x}` inside backticks). A script can add panels, windows and whole pages, change any colour or setting, react to events, read the app's data and (when the user allows it) use the computer. A mod file may hold only a script. Nothing is impossible that these functions can express; combine them. Functions cannot see variables outside themselves: keep values with remember/recall. Avoid Rhai's reserved words as names (go, match, case, exit, sync, async, spawn, thread, goto, public, static, with, yield).
LAYOUT: panel(id, mount, draw_fn_name) or panel(id, mount, draw_fn_name, #{title: \"T\", w: 300, h: 0, x: 40, y: 40, open: true}). mount is top, bottom, left, right (bars around the app), window (floating, draggable, closable), page (a full page: open it with page(id), leave with close_page()), home (a card on Home), chat (a card above the message box), settings (a card in Settings -> Mods). show(id, true/false) opens or closes a panel. The draw function takes no arguments and is called every frame, so keep it light; it draws by calling: label(t), label(t, size), label_c(t, \"#hex\"), muted(t), mono(t), heading(t), strong(t), sep(), space(px), progress(0..1), progress(f, text), image(path_or_url), image(src, height), link(text, url), icon(lucide_name), button(text) -> true on the frame after it was clicked, button_primary(text), icon_button(icon, text), chip(text), chip(text, on), toggle(text, key) -> bool, slider(text, key, min, max) -> number, edit(hint, key) -> text, area(hint, key) -> text (toggle, slider and edit keep their value in remember/recall under that key), and containers row(|| { .. }), col(|| { .. }), card(|| { .. }), wrap(|| { .. }), scroll(height, || { .. }).
LOOK: set(key, value) sets any key listed above (accent, chat-width, density, ...). set_color(name, \"#rrggbb\") sets any theme colour: surface, lowest, low, container, high, highest, on_surface, on_variant, outline, outline_variant, primary, on_primary, primary_container, on_primary_container, secondary_container, on_secondary_container, error, ok. unset(key) takes a setting back.
MEMORY: remember(key, value), recall(key), recall(key, default), forget(key): kept between restarts.
EVENTS (define any of these functions): on_start(), on_tick() once a second, on_tab(name), on_chat_open(id, title), on_key(\"ctrl+j\") for ctrl/alt combinations and F-keys, on_send(text) which returns the text to send instead, or false to stop the message.
DO: toast(t), notify(title, body), open_url(url), copy(t), tab(\"chats\"|\"home\"|\"history\"|\"settings\"), open_chat(id), new_chat(), new_chat(folder), set_composer(t), send(t), pin(id, on), set_setting(key, value), post(path, map), server_post(path, map).
READ: sessions() (array of maps: id, title, cwd, mtime, busy, pinned, machine, tokens, cost, model), chat() (open chat id or \"\"), messages() (the open chat: role, text, name), composer(), current_tab(), dark(), busy(), setting(key), now() (ms), fmt_time(ms, \"%H:%M\"), json_parse(text), json_str(value), fetch(key, path) then data(key) (loads a path of this computer's relay in the background; data(key) is () until it arrives), server_fetch(key, path) for the linked server, app_data(\"stats\"|\"usage\"|\"week\"|\"projects\").
COMPUTER (only works when the user switched on Settings -> Mods -> Let mod scripts use this computer; otherwise the user is asked): shell(key, command) then data(key) gives #{out, err, code}; http_get(key, url) then data(key) gives #{status, body, json}; read_file(path), write_file(path, text), append_file(path, text), list_dir(path) (array of names, folders end with /).
Errors in a script are shown in Settings -> Mods and never crash the app; a script that runs longer than 40 ms per frame is cut off. Example: `panel(\"stats\", \"top\", \"bar\", #{h: 30}); fn bar() { row(|| { label(`${sessions().len()} chats`); if button(\"New\") { new_chat(); } }); }`. Say plainly that a script mod can do nearly everything, and ask the user to switch on computer access when a mod needs it.]\n\nWHEN A SCRIPT IS NOT ENOUGH: scripts can draw, react, run commands, read and write files, use the internet and talk to the relay, so say yes to nearly everything. But some things need the app itself to be built again (a new kind of window or widget the drawing functions cannot make, a new engine feature, a new connection to a service, anything that must run inside the app before scripts start, or changes to the phone app or server code). Then do NOT fake it and do NOT write a mod that pretends. Answer plainly in the first line: `NEEDS APP BUILD:` followed by what is missing in one plain sentence, then offer the closest thing a mod can do today and say the user can ask for the change to be built into the app.";
const PHONE_NOTE: &str = "\n\n[Note for the mod maker: this mod is for the Hearth PHONE app. The phone is changed only by a `=== phone ===` section of `key: value` lines (a mod file still needs the header; CSS and JavaScript do nothing on the phone). Keys: accent: #rrggbb (the accent colour); background: #rrggbb (the page); card: #rrggbb (the cards); text: #rrggbb (the text colour); text-scale: 0.8-1.4; theme: dark|light (whatever the phone says); corners: sharp|normal|round; animations: on|off. Use these whenever they fit what is asked; only say something cannot be done on the phone when no key fits. The phone picks the mod up the next time it is opened.]";

#[cfg(test)]
mod follow_tests {
    use super::*;
    use std::io::{Read, Write};
    /// A pretend Hearth: hangs up in the middle of the answer, is away for a moment, then goes on.
    #[test]
    fn a_lost_connection_in_the_middle_of_an_answer_is_picked_up_again() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap(); let port = l.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(Vec::<String>::new())); let a2 = asked.clone(); let seen = Arc::new(Mutex::new(String::new()));
        std::thread::spawn(move || for c in l.incoming() {
            let Ok(mut c) = c else { continue }; let a = a2.clone();
            std::thread::spawn(move || {
                let mut b = [0u8; 8192]; let n = c.read(&mut b).unwrap_or(0); let first = String::from_utf8_lossy(&b[..n]).lines().next().unwrap_or("").to_string();
                let head = "HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\nTransfer-Encoding: chunked\r\n\r\n";
                let ev = |c: &mut std::net::TcpStream, v: Value| { let s = format!("{v}\n"); let _ = write!(c, "{:x}\r\n{s}\r\n", s.len()); let _ = c.flush(); };
                if first.contains("/send") { a.lock().unwrap().push(first); let _ = c.write_all(head.as_bytes()); ev(&mut c, json!({"t": "session", "id": "s1", "n": 0})); ev(&mut c, json!({"t": "delta", "text": "one ", "n": 1})); ev(&mut c, json!({"t": "delta", "text": "two ", "n": 2})); }   // and hangs up
                else if first.contains("/stream") {
                    a.lock().unwrap().push(first); let _ = c.write_all(head.as_bytes());
                    ev(&mut c, json!({"t": "delta", "text": "three", "n": 3})); std::thread::sleep(Duration::from_millis(400)); ev(&mut c, json!({"t": "done", "error": false, "n": 4})); ev(&mut c, json!({"t": "end", "n": 5})); let _ = c.write_all(b"0\r\n\r\n");
                } else { let _ = c.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n[]"); }
            });
        });
        let st: Shared = Default::default(); let dir = std::env::temp_dir().join(format!("hearth-follow-{port}"));
        let api = Arc::new(Api { base: format!("http://127.0.0.1:{port}"), token: "t".into(), st: st.clone(), ctx: Default::default(), focus: AtomicBool::new(true), watch: Mutex::new(String::new()), tab: std::sync::atomic::AtomicU8::new(0), dir, range: std::sync::atomic::AtomicU32::new(30), tails: Mutex::new(Default::default()) });
        api.send(String::new(), "hi".into(), "/tmp".into(), "auto".into(), String::new(), String::new(), Value::Null, "code", false, None, String::new(), String::new());
        for _ in 0..200 { std::thread::sleep(Duration::from_millis(30)); let g = st.lock().unwrap(); match &g.run { Some(r) => { *seen.lock().unwrap() = r.text(); assert!(r.error.is_empty(), "{}", r.error); } None => break } }
        let a = asked.lock().unwrap().clone();
        assert_eq!(a.len(), 2, "sent once, then followed: {a:?}"); assert!(a[1].contains("/sessions/s1/stream?from=3"), "{a:?}");
        assert_eq!(*seen.lock().unwrap(), "one two three"); assert!(st.lock().unwrap().unsent.is_none(), "the message is not given back as if it failed");
    }
}

#[cfg(test)]
mod tests {
    #[test] fn only_what_changed_goes_to_the_server() {
        use super::{mods_to_share, Share}; use serde_json::json;
        let here = vec![json!({"id": "a", "enabled": true, "mark": "11", "hasNative": true}), json!({"id": "b", "enabled": false, "mark": "22", "hasPhone": true}), json!({"id": "web", "enabled": true, "mark": "33"})];
        let none = serde_json::Map::new(); assert_eq!(mods_to_share(&here, &none), vec![("a".into(), Share::Whole(true, "11+".into())), ("b".into(), Share::Whole(false, "22-".into()))]);
        let sent = json!({"a": "11-", "b": "22-", "old": "9+"}); assert_eq!(mods_to_share(&here, sent.as_object().unwrap()), vec![("a".into(), Share::Switch(true, "11+".into())), ("old".into(), Share::Gone)]);
        let sent = json!({"a": "10+", "b": "22-"}); assert_eq!(mods_to_share(&here, sent.as_object().unwrap()), vec![("a".into(), Share::Whole(true, "11+".into()))]);
    }
    #[test] fn an_update_takes_the_place_or_changes_nothing() {
        let d = std::env::temp_dir().join(format!("hx-José-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap(); let (new, exe) = (d.join("new.exe"), d.join("Hearth.exe"));
        std::fs::write(&exe, "old").unwrap(); std::fs::write(&new, "new").unwrap(); super::put_in_place(&new, &exe).unwrap();
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new"); assert!(!new.exists()); assert_eq!(std::fs::read_to_string(d.join("Hearth.old")).unwrap(), "old");
        assert!(super::put_in_place(&new, &exe).is_err()); assert_eq!(std::fs::read_to_string(&exe).unwrap(), "new");   // the download is gone: what was there stays
        let _ = std::fs::remove_dir_all(&d);
    }
}
