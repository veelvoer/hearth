//! Mod scripts: the `=== script ===` section of a mod is a Rhai program that runs inside Hearth Native.
//! It can add panels, windows and pages, restyle everything, react to events and use the app's data, and (when you allow it) the computer.
//! A script never touches egui directly: it records what it wants drawn (`Cmd`) and what it wants done (`Action`); `modui.rs` draws and `App` does.
use rhai::{Dynamic, Engine, FnPtr, NativeCallContext, Scope, AST};
use serde_json::{json, Map as JMap, Value};
use std::{
    cell::{Cell, RefCell},
    collections::{hash_map::DefaultHasher, HashMap, HashSet},
    hash::{Hash, Hasher},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Row, Col, Card, Wrap, Scroll(f32) }

#[derive(Clone, Debug)]
pub enum Cmd {
    Text { t: String, size: f32, color: Option<String>, muted: bool, mono: bool, strong: bool },
    Button { id: u64, t: String, primary: bool, icon: String },
    Chip { id: u64, t: String, on: bool },
    Toggle { key: String, t: String },
    Slider { key: String, t: String, min: f64, max: f64 },
    Edit { key: String, hint: String, multi: bool },
    Sep,
    Space(f32),
    Progress(f32, String),
    Image(String, f32),
    Link { t: String, url: String },
    Icon(String, f32),
    Begin(Kind),
    End,
}

/// What a script asks the app to do. The app does it after the script call returns.
#[derive(Clone, Debug)]
pub enum Action {
    Toast(String), Tab(String), Chat(String), NewChat(String), Page(String), Composer(String), Send(String), Notify(String, String),
    Url(String), Copy(String), Setting(String, Value), Pin(String, bool),
    Fetch { key: String, path: String, hub: bool },
    Post { path: String, body: Value, hub: bool },
    Shell { key: String, cmd: String },
    Http { key: String, url: String },
    Write { path: String, text: String }, Append { path: String, text: String },
}

#[derive(Clone, Debug)]
pub struct Panel { pub id: String, pub mount: String, pub func: String, pub title: String, pub w: f32, pub h: f32, pub x: f32, pub y: f32, pub open: bool }

pub struct Host {
    pub actions: Vec<Action>,
    pub panels: Vec<Panel>,
    pub overrides: JMap<String, Value>,
    pub state: JMap<String, Value>,
    pub state_dirty: bool,
    pub clicked: HashSet<u64>,
    pub snap: Arc<Value>,
    pub log: Vec<String>,
    pub full: bool,
    pub warned: bool,
    pub page: Option<String>,
}

pub const MOUNTS: &[&str] = &["top", "bottom", "left", "right", "window", "page", "home", "chat", "settings"];

/// What a script draws into, one frame at a time.
#[derive(Clone)]
pub struct UiRec { cmds: Rc<RefCell<Vec<Cmd>>>, host: Rc<RefCell<Host>>, panel: String, seen: Rc<RefCell<HashMap<String, u32>>> }

impl UiRec {
    fn push(&self, c: Cmd) { let mut v = self.cmds.borrow_mut(); if v.len() < 4000 { v.push(c); } }
    fn id_for(&self, t: &str) -> u64 {
        let n = { let mut s = self.seen.borrow_mut(); let e = s.entry(t.to_string()).or_insert(0); *e += 1; *e };
        let mut h = DefaultHasher::new(); (&self.panel, t, n).hash(&mut h); h.finish()
    }
    fn text(&self, t: &str, size: f32, color: Option<String>, muted: bool, mono: bool, strong: bool) { self.push(Cmd::Text { t: t.to_string(), size, color, muted, mono, strong }); }
    fn begin(&self, k: Kind, ctx: &NativeCallContext, f: &FnPtr) -> Result<(), Box<rhai::EvalAltResult>> {
        self.push(Cmd::Begin(k));
        let r = f.call_within_context::<Dynamic>(ctx, ());
        self.push(Cmd::End);
        r.map(|_| ())
    }
}

pub struct ModRt {
    pub id: String,
    pub hash: u64,
    engine: Engine,
    ast: AST,
    scope: Scope<'static>,
    pub host: Rc<RefCell<Host>>,
    pub error: String,
    fns: HashSet<String>,
    budget: Rc<Cell<(Instant, Duration)>>,
    pub fails: u32,
}

pub fn hash_text(s: &str) -> u64 { let mut h = DefaultHasher::new(); s.hash(&mut h); h.finish() }

/// The text of one `=== name ===` section of a mod file.
pub fn section(text: &str, name: &str) -> String {
    let (mut on, mut out) = (false, String::new());
    for l in text.replace("\r\n", "\n").lines() {
        let t = l.trim();
        if t.starts_with("=== ") && t.ends_with(" ===") && t.len() > 8 { on = t == format!("=== {name} ==="); continue; }
        if on { out.push_str(l); out.push('\n'); }
    }
    out.trim().to_string()
}

fn dynamic(v: &Value) -> Dynamic { rhai::serde::to_dynamic(v).unwrap_or(Dynamic::UNIT) }
fn json_of(d: &Dynamic) -> Value { rhai::serde::from_dynamic::<Value>(d).unwrap_or(Value::Null) }
fn s_of(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() } }

impl ModRt {
    pub fn load(id: &str, src: &str, state: JMap<String, Value>, full: bool, snap: Arc<Value>) -> Result<ModRt, String> {
        let host = Rc::new(RefCell::new(Host { actions: vec![], panels: vec![], overrides: JMap::new(), state, state_dirty: false, clicked: HashSet::new(), snap, log: vec![], full, warned: false, page: None }));
        let budget = Rc::new(Cell::new((Instant::now(), Duration::from_millis(250))));
        let mut e = Engine::new();
        e.set_max_operations(2_000_000); e.set_max_call_levels(40); e.set_max_expr_depths(80, 40);
        e.set_max_string_size(2_000_000); e.set_max_array_size(50_000); e.set_max_map_size(50_000);
        e.disable_symbol("eval");
        { let b = budget.clone(); e.on_progress(move |_| { let (t, d) = b.get(); if t.elapsed() > d { Some(Dynamic::from("the script took too long")) } else { None } }); }
        { let h = host.clone(); e.on_print(move |s| { let mut h = h.borrow_mut(); if h.log.len() < 200 { h.log.push(s.to_string()); } }); }
        { let h = host.clone(); e.on_debug(move |s, _, _| { let mut h = h.borrow_mut(); if h.log.len() < 200 { h.log.push(s.to_string()); } }); }
        register(&mut e, &host);
        let ast = e.compile(src).map_err(|er| format!("{er}"))?;
        let fns: HashSet<String> = ast.iter_functions().map(|f| f.name.to_string()).collect();
        let mut rt = ModRt { id: id.to_string(), hash: hash_text(src), engine: e, ast, scope: Scope::new(), host, error: String::new(), fns, budget, fails: 0 };
        rt.budget.set((Instant::now(), Duration::from_millis(500)));
        rt.engine.run_ast_with_scope(&mut rt.scope, &rt.ast).map_err(|er| format!("{er}"))?;
        Ok(rt)
    }

    pub fn has(&self, f: &str) -> bool { self.fns.contains(f) }

    /// Calls a function of the script when it has one. Errors are kept (shown in Settings → Mods) and never reach the app.
    pub fn call(&mut self, name: &str, mut args: Vec<Dynamic>, ms: u64) -> Option<Dynamic> {
        if !self.has(name) || self.fails > 20 { return None; }
        self.budget.set((Instant::now(), Duration::from_millis(ms)));
        match self.engine.call_fn_raw(&mut self.scope, &self.ast, false, false, name, None, &mut args) {
            Ok(v) => { self.fails = 0; Some(v) }
            Err(er) => { self.fails += 1; self.error = format!("{name}: {er}"); if self.fails > 20 { self.error.push_str(" (stopped after too many errors; switch the mod off and on to try again)"); } None }
        }
    }

    pub fn event(&mut self, name: &str, args: Vec<Dynamic>) -> Option<Dynamic> { self.call(name, args, 300) }

    pub fn draw(&mut self, func: &str, panel: &str) -> Vec<Cmd> {
        let ui = UiRec { cmds: Rc::new(RefCell::new(vec![])), host: self.host.clone(), panel: panel.to_string(), seen: Rc::new(RefCell::new(HashMap::new())) };
        let cmds = ui.cmds.clone();
        CUR.with(|c| *c.borrow_mut() = Some(ui));
        self.call(func, vec![], 40);
        CUR.with(|c| *c.borrow_mut() = None);
        let v = cmds.borrow().clone(); v
    }

    pub fn take_actions(&self) -> Vec<Action> { std::mem::take(&mut self.host.borrow_mut().actions) }
}

fn need_full(h: &Rc<RefCell<Host>>, what: &str) -> bool {
    let mut h = h.borrow_mut();
    if h.full { return true; }
    if !h.warned { h.warned = true; h.actions.push(Action::Toast(format!("A mod wants to {what}. Allow mods to use the computer in Settings → Mods."))); }
    false
}

fn register(e: &mut Engine, host: &Rc<RefCell<Host>>) {
    // ── layout: panels, windows, pages ──
    { let h = host.clone(); e.register_fn("panel", move |id: &str, mount: &str, func: &str| { add_panel(&h, id, mount, func, None); }); }
    { let h = host.clone(); e.register_fn("panel", move |id: &str, mount: &str, func: &str, o: rhai::Map| { add_panel(&h, id, mount, func, Some(o)); }); }
    { let h = host.clone(); e.register_fn("show", move |id: &str, on: bool| { for p in h.borrow_mut().panels.iter_mut() { if p.id == id { p.open = on; } } }); }
    { let h = host.clone(); e.register_fn("page", move |id: &str| { h.borrow_mut().actions.push(Action::Page(id.to_string())); }); }
    { let h = host.clone(); e.register_fn("close_page", move || { h.borrow_mut().actions.push(Action::Page(String::new())); }); }
    // ── look: any key of the app's mod settings, and any colour of the theme ──
    { let h = host.clone(); e.register_fn("set", move |k: &str, v: Dynamic| { h.borrow_mut().overrides.insert(k.to_string(), json_of(&v)); }); }
    { let h = host.clone(); e.register_fn("set_color", move |k: &str, c: &str| { h.borrow_mut().overrides.insert(format!("color-{}", k.replace('_', "-")), json!(c)); }); }
    { let h = host.clone(); e.register_fn("unset", move |k: &str| { h.borrow_mut().overrides.remove(k); }); }
    // ── memory that survives a restart ──
    { let h = host.clone(); e.register_fn("recall", move |k: &str| -> Dynamic { h.borrow().state.get(k).map(dynamic).unwrap_or(Dynamic::UNIT) }); }
    { let h = host.clone(); e.register_fn("recall", move |k: &str, d: Dynamic| -> Dynamic { h.borrow().state.get(k).map(dynamic).unwrap_or(d) }); }
    { let h = host.clone(); e.register_fn("remember", move |k: &str, v: Dynamic| { let mut h = h.borrow_mut(); h.state.insert(k.to_string(), json_of(&v)); h.state_dirty = true; }); }
    { let h = host.clone(); e.register_fn("forget", move |k: &str| { let mut h = h.borrow_mut(); h.state.remove(k); h.state_dirty = true; }); }
    // ── doing things in the app ──
    { let h = host.clone(); e.register_fn("toast", move |t: &str| { h.borrow_mut().actions.push(Action::Toast(t.to_string())); }); }
    { let h = host.clone(); e.register_fn("notify", move |t: &str, b: &str| { h.borrow_mut().actions.push(Action::Notify(t.to_string(), b.to_string())); }); }
    { let h = host.clone(); e.register_fn("open_url", move |u: &str| { h.borrow_mut().actions.push(Action::Url(u.to_string())); }); }
    { let h = host.clone(); e.register_fn("copy", move |t: &str| { h.borrow_mut().actions.push(Action::Copy(t.to_string())); }); }
    { let h = host.clone(); e.register_fn("tab", move |t: &str| { h.borrow_mut().actions.push(Action::Tab(t.to_string())); }); }
    { let h = host.clone(); e.register_fn("open_chat", move |id: &str| { h.borrow_mut().actions.push(Action::Chat(id.to_string())); }); }
    { let h = host.clone(); e.register_fn("new_chat", move || { h.borrow_mut().actions.push(Action::NewChat(String::new())); }); }
    { let h = host.clone(); e.register_fn("new_chat", move |cwd: &str| { h.borrow_mut().actions.push(Action::NewChat(cwd.to_string())); }); }
    { let h = host.clone(); e.register_fn("set_composer", move |t: &str| { h.borrow_mut().actions.push(Action::Composer(t.to_string())); }); }
    { let h = host.clone(); e.register_fn("send", move |t: &str| { h.borrow_mut().actions.push(Action::Send(t.to_string())); }); }
    { let h = host.clone(); e.register_fn("pin", move |id: &str, on: bool| { h.borrow_mut().actions.push(Action::Pin(id.to_string(), on)); }); }
    { let h = host.clone(); e.register_fn("set_setting", move |k: &str, v: Dynamic| { h.borrow_mut().actions.push(Action::Setting(k.to_string(), json_of(&v))); }); }
    // ── reading the app ──
    { let h = host.clone(); e.register_fn("sessions", move || -> Dynamic { dynamic(&h.borrow().snap["sessions"]) }); }
    { let h = host.clone(); e.register_fn("chat", move || -> String { s_of(&h.borrow().snap["chat"]) }); }
    { let h = host.clone(); e.register_fn("messages", move || -> Dynamic { dynamic(&h.borrow().snap["messages"]) }); }
    { let h = host.clone(); e.register_fn("composer", move || -> String { s_of(&h.borrow().snap["composer"]) }); }
    { let h = host.clone(); e.register_fn("current_tab", move || -> String { s_of(&h.borrow().snap["tab"]) }); }
    { let h = host.clone(); e.register_fn("dark", move || -> bool { h.borrow().snap["dark"].as_bool().unwrap_or(true) }); }
    { let h = host.clone(); e.register_fn("busy", move || -> bool { h.borrow().snap["busy"].as_bool().unwrap_or(false) }); }
    { let h = host.clone(); e.register_fn("setting", move |k: &str| -> Dynamic { dynamic(&h.borrow().snap["settings"][k]) }); }
    { let h = host.clone(); e.register_fn("data", move |k: &str| -> Dynamic { dynamic(&h.borrow().snap["data"][format!("mod_{k}")]) }); }
    { let h = host.clone(); e.register_fn("app_data", move |k: &str| -> Dynamic { dynamic(&h.borrow().snap["data"][k]) }); }
    { let h = host.clone(); e.register_fn("fetch", move |k: &str, p: &str| { h.borrow_mut().actions.push(Action::Fetch { key: k.to_string(), path: p.to_string(), hub: false }); }); }
    { let h = host.clone(); e.register_fn("server_fetch", move |k: &str, p: &str| { h.borrow_mut().actions.push(Action::Fetch { key: k.to_string(), path: p.to_string(), hub: true }); }); }
    { let h = host.clone(); e.register_fn("post", move |p: &str, b: Dynamic| { h.borrow_mut().actions.push(Action::Post { path: p.to_string(), body: json_of(&b), hub: false }); }); }
    { let h = host.clone(); e.register_fn("server_post", move |p: &str, b: Dynamic| { h.borrow_mut().actions.push(Action::Post { path: p.to_string(), body: json_of(&b), hub: true }); }); }
    { let h = host.clone(); e.register_fn("now", move || -> f64 { let _ = &h; std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0) }); }
    e.register_fn("fmt_time", |ms: f64, f: &str| -> String {
        use chrono::TimeZone;
        chrono::Local.timestamp_millis_opt(ms as i64).single().map(|d| d.format(f).to_string()).unwrap_or_default()
    });
    e.register_fn("json_parse", |s: &str| -> Dynamic { serde_json::from_str::<Value>(s).map(|v| dynamic(&v)).unwrap_or(Dynamic::UNIT) });
    e.register_fn("json_str", |v: Dynamic| -> String { json_of(&v).to_string() });
    // ── the computer itself (only when you allowed it) ──
    { let h = host.clone(); e.register_fn("shell", move |k: &str, c: &str| { if need_full(&h, "run a command") { h.borrow_mut().actions.push(Action::Shell { key: k.to_string(), cmd: c.to_string() }); } }); }
    { let h = host.clone(); e.register_fn("http_get", move |k: &str, u: &str| { if need_full(&h, "use the internet") { h.borrow_mut().actions.push(Action::Http { key: k.to_string(), url: u.to_string() }); } }); }
    { let h = host.clone(); e.register_fn("write_file", move |p: &str, t: &str| { if need_full(&h, "write a file") { h.borrow_mut().actions.push(Action::Write { path: p.to_string(), text: t.to_string() }); } }); }
    { let h = host.clone(); e.register_fn("read_file", move |p: &str| -> String {
        if !need_full(&h, "read a file") { return String::new(); }
        let p = if let Some(r) = p.strip_prefix("~/") { hearth_relay::util::home().join(r) } else { std::path::PathBuf::from(p) };
        match std::fs::metadata(&p) { Ok(m) if m.len() <= 2_000_000 => std::fs::read_to_string(&p).unwrap_or_default(), _ => String::new() }
    }); }
    { let h = host.clone(); e.register_fn("append_file", move |p: &str, t: &str| { if need_full(&h, "write a file") { h.borrow_mut().actions.push(Action::Append { path: p.to_string(), text: t.to_string() }); } }); }
    { let h = host.clone(); e.register_fn("list_dir", move |p: &str| -> rhai::Array {
        if !need_full(&h, "read a folder") { return rhai::Array::new(); }
        let p = if let Some(r) = p.strip_prefix("~/") { hearth_relay::util::home().join(r) } else { std::path::PathBuf::from(p) };
        let mut v: Vec<String> = std::fs::read_dir(&p).map(|d| d.flatten().take(500).map(|e| { let n = e.file_name().to_string_lossy().to_string(); if e.path().is_dir() { format!("{n}/") } else { n } }).collect()).unwrap_or_default(); v.sort();
        v.into_iter().map(Dynamic::from).collect()
    }); }
    // ── drawing: plain functions that draw into the panel being drawn right now ──
    e.register_fn("label", |t: &str| with_ui(|u| u.text(t, 13.0, None, false, false, false)));
    e.register_fn("label", |t: &str, size: f64| with_ui(|u| u.text(t, size as f32, None, false, false, false)));
    e.register_fn("label_c", |t: &str, c: &str| with_ui(|u| u.text(t, 13.0, Some(c.to_string()), false, false, false)));
    e.register_fn("label_c", |t: &str, c: &str, size: f64| with_ui(|u| u.text(t, size as f32, Some(c.to_string()), false, false, false)));
    e.register_fn("muted", |t: &str| with_ui(|u| u.text(t, 12.0, None, true, false, false)));
    e.register_fn("mono", |t: &str| with_ui(|u| u.text(t, 12.0, None, false, true, false)));
    e.register_fn("heading", |t: &str| with_ui(|u| u.text(t, 18.0, None, false, false, true)));
    e.register_fn("strong", |t: &str| with_ui(|u| u.text(t, 13.0, None, false, false, true)));
    e.register_fn("sep", || with_ui(|u| u.push(Cmd::Sep)));
    e.register_fn("space", |px: f64| with_ui(|u| u.push(Cmd::Space(px as f32))));
    e.register_fn("progress", |f: f64| with_ui(|u| u.push(Cmd::Progress(f as f32, String::new()))));
    e.register_fn("progress", |f: f64, t: &str| with_ui(|u| u.push(Cmd::Progress(f as f32, t.to_string()))));
    e.register_fn("image", |src: &str| with_ui(|u| u.push(Cmd::Image(src.to_string(), 0.0))));
    e.register_fn("image", |src: &str, h: f64| with_ui(|u| u.push(Cmd::Image(src.to_string(), h as f32))));
    e.register_fn("link", |t: &str, url: &str| with_ui(|u| u.push(Cmd::Link { t: t.to_string(), url: url.to_string() })));
    e.register_fn("icon", |n: &str| with_ui(|u| u.push(Cmd::Icon(n.to_string(), 18.0))));
    e.register_fn("icon", |n: &str, size: f64| with_ui(|u| u.push(Cmd::Icon(n.to_string(), size as f32))));
    e.register_fn("button", |t: &str| -> bool { with_ui(|u| { let id = u.id_for(t); u.push(Cmd::Button { id, t: t.to_string(), primary: false, icon: String::new() }); u.host.borrow_mut().clicked.remove(&id) }) });
    e.register_fn("button_primary", |t: &str| -> bool { with_ui(|u| { let id = u.id_for(t); u.push(Cmd::Button { id, t: t.to_string(), primary: true, icon: String::new() }); u.host.borrow_mut().clicked.remove(&id) }) });
    e.register_fn("icon_button", |icon: &str, t: &str| -> bool { with_ui(|u| { let id = u.id_for(t); u.push(Cmd::Button { id, t: t.to_string(), primary: false, icon: icon.to_string() }); u.host.borrow_mut().clicked.remove(&id) }) });
    e.register_fn("chip", |t: &str| -> bool { with_ui(|u| { let id = u.id_for(t); u.push(Cmd::Chip { id, t: t.to_string(), on: false }); u.host.borrow_mut().clicked.remove(&id) }) });
    e.register_fn("chip", |t: &str, on: bool| -> bool { with_ui(|u| { let id = u.id_for(t); u.push(Cmd::Chip { id, t: t.to_string(), on }); u.host.borrow_mut().clicked.remove(&id) }) });
    e.register_fn("toggle", |t: &str, key: &str| -> bool { with_ui(|u| { u.push(Cmd::Toggle { key: key.to_string(), t: t.to_string() }); u.host.borrow().state.get(key).and_then(|v| v.as_bool()).unwrap_or(false) }) });
    e.register_fn("slider", |t: &str, key: &str, min: f64, max: f64| -> f64 { with_ui(|u| { u.push(Cmd::Slider { key: key.to_string(), t: t.to_string(), min, max }); u.host.borrow().state.get(key).and_then(|v| v.as_f64()).unwrap_or(min) }) });
    e.register_fn("edit", |hint: &str, key: &str| -> String { with_ui(|u| { u.push(Cmd::Edit { key: key.to_string(), hint: hint.to_string(), multi: false }); u.host.borrow().state.get(key).map(s_of).unwrap_or_default() }) });
    e.register_fn("area", |hint: &str, key: &str| -> String { with_ui(|u| { u.push(Cmd::Edit { key: key.to_string(), hint: hint.to_string(), multi: true }); u.host.borrow().state.get(key).map(s_of).unwrap_or_default() }) });
    e.register_fn("row", |c: NativeCallContext, f: FnPtr| block(Kind::Row, &c, &f));
    e.register_fn("col", |c: NativeCallContext, f: FnPtr| block(Kind::Col, &c, &f));
    e.register_fn("card", |c: NativeCallContext, f: FnPtr| block(Kind::Card, &c, &f));
    e.register_fn("wrap", |c: NativeCallContext, f: FnPtr| block(Kind::Wrap, &c, &f));
    e.register_fn("scroll", |c: NativeCallContext, h: f64, f: FnPtr| block(Kind::Scroll(h as f32), &c, &f));
}

thread_local! { static CUR: RefCell<Option<UiRec>> = const { RefCell::new(None) }; }
fn with_ui<R: Default>(f: impl FnOnce(&UiRec) -> R) -> R { let u = CUR.with(|c| c.borrow().clone()); match u { Some(u) => f(&u), None => R::default() } }
fn block(k: Kind, ctx: &NativeCallContext, f: &FnPtr) -> Result<(), Box<rhai::EvalAltResult>> {
    let u = CUR.with(|c| c.borrow().clone());
    match u { Some(u) => u.begin(k, ctx, f), None => Ok(()) }
}

fn add_panel(h: &Rc<RefCell<Host>>, id: &str, mount: &str, func: &str, o: Option<rhai::Map>) {
    let mount = if MOUNTS.contains(&mount) { mount } else { "window" };
    let num = |o: &Option<rhai::Map>, k: &str, d: f32| -> f32 { o.as_ref().and_then(|m| m.get(k)).and_then(|v| v.as_float().ok().map(|x| x as f32).or_else(|| v.as_int().ok().map(|x| x as f32))).unwrap_or(d) };
    let title = o.as_ref().and_then(|m| m.get("title")).and_then(|v| v.clone().into_string().ok()).unwrap_or_else(|| id.to_string());
    let open = o.as_ref().and_then(|m| m.get("open")).and_then(|v| v.as_bool().ok()).unwrap_or(true);
    let p = Panel { id: id.to_string(), mount: mount.to_string(), func: func.to_string(), title, w: num(&o, "w", 320.0), h: num(&o, "h", 0.0), x: num(&o, "x", -1.0), y: num(&o, "y", -1.0), open };
    let mut h = h.borrow_mut();
    if let Some(old) = h.panels.iter_mut().find(|x| x.id == id) { *old = p; } else { h.panels.push(p); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn load(src: &str) -> Result<ModRt, String> { ModRt::load("t", src, JMap::new(), false, Arc::new(json!({"sessions": [{"id": "a", "title": "Hi"}], "chat": "a", "settings": {}, "data": {}}))) }

    #[test]
    fn a_script_registers_panels_and_draws() {
        let mut rt = load(r##"
            panel("clock", "top", "draw_clock", #{ title: "Clock", h: 30 });
            set("accent", "#ff8800");
            set_color("primary", "#112233");
            fn draw_clock() {
                heading("Hello " + chat());
                row(|| { label("a"); if button("Go") { toast("clicked"); } });
                let n = sessions().len();
                muted(`${n} chats`);
            }
        "##).unwrap();
        assert_eq!(rt.host.borrow().panels.len(), 1);
        assert_eq!(rt.host.borrow().overrides["accent"], json!("#ff8800"));
        assert_eq!(rt.host.borrow().overrides["color-primary"], json!("#112233"));
        let cmds = rt.draw("draw_clock", "clock");
        assert!(rt.error.is_empty(), "{}", rt.error);
        assert!(matches!(&cmds[0], Cmd::Text { t, .. } if t == "Hello a"));
        assert!(cmds.iter().any(|c| matches!(c, Cmd::Begin(Kind::Row))) && cmds.iter().any(|c| matches!(c, Cmd::End)));
        assert!(cmds.iter().any(|c| matches!(c, Cmd::Text { t, .. } if t == "1 chats")));
    }

    #[test]
    fn clicks_come_back_on_the_next_frame() {
        let mut rt = load(r#"panel("p", "window", "d"); fn d() { if button("Go") { toast("clicked"); } }"#).unwrap();
        let cmds = rt.draw("d", "p");
        let id = match &cmds[0] { Cmd::Button { id, .. } => *id, _ => panic!() };
        assert!(rt.take_actions().is_empty());
        rt.host.borrow_mut().clicked.insert(id);
        rt.draw("d", "p");
        assert!(matches!(rt.take_actions().first(), Some(Action::Toast(t)) if t == "clicked"));
    }

    #[test]
    fn state_events_and_the_gate() {
        let mut rt = load(r#"
            fn on_send(text) { remember("n", recall("n", 0) + 1); text.to_upper() }
            fn try_it() { shell("k", "echo hi"); read_file("/etc/hostname") }
        "#).unwrap();
        let r = rt.event("on_send", vec![Dynamic::from("hi".to_string())]); assert!(r.is_some(), "{}", rt.error); let r = r.unwrap();
        assert_eq!(r.into_string().unwrap(), "HI");
        assert_eq!(rt.host.borrow().state["n"], json!(1));
        // without permission the command is not queued and the user is told
        let r = rt.event("try_it", vec![]).unwrap();
        assert_eq!(r.into_string().unwrap(), "");
        let acts = rt.take_actions();
        assert!(acts.iter().all(|a| !matches!(a, Action::Shell { .. })) && acts.iter().any(|a| matches!(a, Action::Toast(_))));
    }

    #[test]
    fn a_runaway_script_is_stopped_and_errors_are_kept() {
        let mut rt = load("fn spin() { loop { } } fn bad() { let x = 1 / 0; }").unwrap();
        let t = Instant::now();
        assert!(rt.event("spin", vec![]).is_none());
        assert!(t.elapsed() < Duration::from_secs(3));
        assert!(rt.error.contains("spin"));
        assert!(rt.event("bad", vec![]).is_none() && rt.error.contains("bad"));
        assert!(load("fn broken( {").is_err());
    }

    #[test]
    fn the_example_in_the_mod_makers_note_works() {
        let mut rt = load("panel(\"stats\", \"top\", \"bar\", #{h: 30}); fn bar() { row(|| { label(`${sessions().len()} chats`); if button(\"New\") { new_chat(); } }); }").unwrap();
        let cmds = rt.draw("bar", "stats");
        assert!(rt.error.is_empty(), "{}", rt.error);
        assert!(cmds.iter().any(|c| matches!(c, Cmd::Text { t, .. } if t == "1 chats")));
        let id = cmds.iter().find_map(|c| if let Cmd::Button { id, .. } = c { Some(*id) } else { None }).unwrap();
        rt.host.borrow_mut().clicked.insert(id);
        rt.draw("bar", "stats");
        assert!(matches!(rt.take_actions().first(), Some(Action::NewChat(_))));
    }

    #[test]
    fn sections_are_found() {
        let t = "id: x\n=== native ===\naccent: #fff\n=== script ===\nlet a = 1;\n=== css ===\nbody{}";
        assert_eq!(section(t, "script"), "let a = 1;");
        assert_eq!(section(t, "none"), "");
    }
}
