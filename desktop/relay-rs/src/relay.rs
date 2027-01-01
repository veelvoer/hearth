//! The Hearth relay: lists Claude Code chats, starts new ones in a project folder, messages them, and tells the phone and the
//! desktop app (or calls) when Claude finishes or needs you. The Rust port of relay/server.js `start()`.
use crate::util::*;
use bytes::Bytes;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc::UnboundedSender;

/// Modes in which Claude asks before it runs a command: the only ones for a chat a limited key started.
pub const SAFE_MODES: [&str; 3] = ["plan", "manual", "acceptEdits"];
pub const MODES: [&str; 6] = ["acceptEdits", "auto", "plan", "manual", "dontAsk", "bypassPermissions"];
pub const ASK_PROMPT: &str = "When you need the user to choose between options or make a decision, call the mcp__meter__ask_user tool (2-4 short options) instead of writing the options in your reply, then continue with their answer.";
pub const BUGS_PROMPT: &str = "The user keeps a list of bugs and requests that came in as support mail. When they ask you to fix the bugs (or look at the list), call mcp__meter__bug_list (it shows the support mails on the list and everything else on the user's Google Tasks list), work through the open items one by one in the right project, and call mcp__meter__bug_fixed with the item's id after you did it: that checks it off. Never email anyone about them.";
pub const HUB_PROMPT: &str = "You are running on the user's always-on server. The user also has their own laptop, which syncs the same projects folder and your chats. When something has to happen on that laptop (install dependencies or tools there, run or test the app, anything needing their hardware or screen), use mcp__meter__run_on_laptop: it runs there automatically, continuing this conversation, as soon as the laptop is online. Use mcp__meter__laptop_status to see if it is online. Never tell the user to open a session on the laptop or to run commands there themselves: just call run_on_laptop (or run_on_computer) with complete instructions, say in one line that it was handed over, and carry on. Your own shell here is the server, not the laptop: a missing adb device or hostname here means the work belongs on the laptop, not that something is wrong.";
pub const ROOT_PROMPT: &str = "You are running as root (full administrator rights) on this server, started by the user on purpose. Files you create or change inside the project folder must stay owned by the normal user (run chown for them), so the user can still edit them. You can read and change any file, install software and manage services. Say what you are about to do before anything destructive or hard to undo (deleting data, changing users, firewall, disks, ssh), and prefer the smallest change that does the job.";
pub const TALK_PROMPT: &str = "This is a casual talking session, not a coding session: chat, brainstorm, explain and answer questions in plain, friendly language. Keep answers short unless asked for more. You cannot edit files or run commands here; if the user wants something built or changed, tell them to start a coding session for it.";
pub const TALK_DENY: &str = "Bash Edit Write MultiEdit NotebookEdit Agent";
/// Keeps the context small, so auto-compact never has to give up.
pub const CONTEXT_PROMPT: &str = "Keep the context small: read big files in parts (offset/limit) or search them with grep instead of reading them whole, and keep command output short (pipe through head, tail or grep, use quiet flags). Never print whole logs, lock files, build output or minified files.";
pub const BRIEF: &str = "The user is listening to your reply read aloud. Keep it brief and conversational: short spoken sentences, no markdown, no lists, no code blocks. Say what you did and what you found.";
pub const PLAIN: &str = " The user prefers plain language: explain in everyday words, avoid jargon, code and tool names unless asked, keep answers short, and say what you did and what they can do next.";
pub const PLAN_PROMPT: &str = "Plans: the user follows a checklist of your work on their phone and watch. So whenever a message asks you to do something (change, make, fix, run, check or look into anything, even something small), your very first action is to make that checklist: call TaskCreate once per step (2 to 7 steps, short plain words, each with an activeForm like \"Writing the parser\"; load TaskCreate and TaskUpdate with ToolSearch first if they are not loaded). Then, as you work, use TaskUpdate to set exactly one step to in_progress and each step to completed as soon as it is done, and finish with every step completed. The checklist is only the start: after making it, do the work itself in the same turn, and end your turn with a short answer that says what you did, never right after the checklist or after loading tools. Only when the message is just a question or chat that you answer without doing anything, make no checklist.";
pub const PLAN_FORCED: &str = "The user asked for a plan: before you start, make a short plan with your task list tools (TaskCreate for each step, then TaskUpdate; load them with ToolSearch if they are not loaded yet), even if the task is small, keep exactly one step in progress, and mark each step completed as soon as it is done. After the checklist, do the work in the same turn and end with a short answer saying what you did.";
pub const IMPROVE_PROMPT: &str = "You improve prompts that a person is about to send to an AI coding assistant. Rewrite the prompt inside <prompt> tags so the assistant understands it better: state the goal first, then list the concrete requirements as short bullets, name constraints and the expected result, and keep every detail the person gave. Do not invent requirements, files, names or facts; do not answer the prompt or do the task. Keep the person's language and tone. Keep it short: a simple request stays a sentence or two, a long one gets clear structure. If the prompt is already clear, return it nearly unchanged. Reply with the improved prompt only: no tags, no quotes, no explanation.";
pub const MIN_DONE_SECONDS: f64 = 20.0;
pub const PERMISSION_WAIT_MS: u64 = 25000;
pub const JOB_PERMISSION_WAIT_MS: u64 = 15 * 60000;
pub const NO_ANSWER_MESSAGE: &str = "Nobody answered this request in time (the owner is away from their devices). Do not retry it. Carry on with work that does not need it, then stop and list what still needs approval.";
pub const NO_ANSWER_QUESTION: &str = "(no answer in time: the owner is away. Pick the safest reasonable option and say which one you picked, or stop and leave the question for later.)";

pub fn mcp_build_prompt(target: &str, notes: &str, name: &str, dir: &str) -> String {
    format!("You are going to build a working MCP server for: {target}.{}\nThe project folder is {dir}. It already holds a starter kit with no dependencies: server.js (the MCP protocol, do not edit), tools.js (YOU write the tools here), check.js (tests the server the way Claude uses it) and register.js (adds it to Claude Code and checks that it connects). Read all four files first.\n\nDo it in this order and do not skip steps:\n1. Find out how {target} can be controlled from a program. A command line? A web API (read its documentation, then ask the user for an API key with the ask_user tool; never write a secret in a file, it goes to register.js as KEY=value)? A scripting or automation interface of a desktop program (for example its command-line actions, a Python or Node API, D-Bus, a local HTTP port)? Check what is really installed on this computer (which, --version, --help) and pick the most reliable way. Write what you found in README.md in two or three lines.\n2. Design 5 to 15 focused tools that a person would really want: names in lowercase_with_underscores, a description that says what it does and WHEN to use it, a complete inputSchema with a description for every argument. Put read-only tools first. Anything that deletes or overwrites must need an explicit confirm argument set to true.\n3. Write them in tools.js with the helpers (exec runs a program without a shell, http calls a web API, env reads a secret from the environment). Never build a command string from user input. Return short, useful text. When the program or service is missing, throw an Error that says what to install or set.\n4. Add a sample (safe, read-only arguments) to every tool that can be tested safely. Run: node check.js. Fix everything it reports until it says \"All good.\"\n5. Test for real, not only the samples: call the tools that change things on a throwaway file or test data, and show me the results. If you cannot test something, say so.\n6. Register it: node register.js {name} (add KEY=value for secrets). It must say the server connects. If not, fix it.\n7. Finish with a short summary: what the tools are, how to use them (two example sentences to say to Claude), what the user must do (new chat to see the tools, any key to add) and what you could not test. Keep the README.md up to date with that.\nBe careful and honest: a server that connects but gives wrong answers is worse than a smaller one that works.",
        if notes.is_empty() { String::new() } else { format!("\nThe user adds: {notes}") })
}

pub struct CatalogTool { pub id: &'static str, pub name: &'static str, pub about: &'static str, pub needs: &'static str, pub env: &'static str, pub pkg: &'static str, pub with_root: bool }
pub const MCP_CATALOG: [CatalogTool; 5] = [
    CatalogTool { id: "memory", name: "Memory", about: "Lets Claude remember facts between chats.", needs: "", env: "", pkg: "@modelcontextprotocol/server-memory", with_root: false },
    CatalogTool { id: "sequential-thinking", name: "Step by step thinking", about: "Helps Claude work through hard problems in steps.", needs: "", env: "", pkg: "@modelcontextprotocol/server-sequential-thinking", with_root: false },
    CatalogTool { id: "filesystem", name: "Files of the projects folder", about: "A second way for Claude to read and write the files of your projects.", needs: "", env: "", pkg: "@modelcontextprotocol/server-filesystem", with_root: true },
    CatalogTool { id: "context7", name: "Up-to-date docs", about: "Claude looks up the current documentation of a library.", needs: "", env: "", pkg: "@upstash/context7-mcp", with_root: false },
    CatalogTool { id: "github", name: "GitHub", about: "Issues, pull requests and files of your repositories.", needs: "a GitHub token", env: "GITHUB_PERSONAL_ACCESS_TOKEN", pkg: "@modelcontextprotocol/server-github", with_root: false },
];

// ───────── the log the app can read ─────────
static LOG_RING: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
pub fn note_log(m: &str) {
    let t = chrono::Utc::now().format("%H:%M:%S").to_string();
    let mut g = LOG_RING.lock().unwrap();
    g.push_back(format!("{t} {}", clip(m, 300)));
    while g.len() > 300 { g.pop_front(); }
}
pub fn log_lines(n: usize) -> Vec<String> { let g = LOG_RING.lock().unwrap(); g.iter().skip(g.len().saturating_sub(n)).cloned().collect() }

/// True for loopback, link-local and private addresses only.
pub fn lan_only(addr: &str) -> bool {
    let a = addr.trim_start_matches("::ffff:"); let a = a.split('%').next().unwrap_or("");
    if a == "::1" || a.starts_with("127.") || a.starts_with("10.") || a.starts_with("192.168.") || a.starts_with("169.254.") { return true; }
    let oct: Vec<u32> = a.split('.').filter_map(|x| x.parse().ok()).collect();
    if oct.len() == 4 && oct[0] == 100 && (64..=127).contains(&oct[1]) { return true; }   // Tailscale
    if oct.len() == 4 && oct[0] == 172 && (16..=31).contains(&oct[1]) { return true; }
    let l = a.to_lowercase();
    (l.len() > 4 && (l.starts_with("fc") || l.starts_with("fd")) && l.as_bytes().get(4) == Some(&b':')) || l.starts_with("fe80:")
}
pub fn is_loopback(addr: &str) -> bool { let a = addr.trim_start_matches("::ffff:"); a == "::1" || a.starts_with("127.") }

pub fn find_claude() -> Option<String> {
    if std::env::var("FLATPAK_ID").is_ok() { return Some("claude".into()); }
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    let h = home();
    dirs.extend([h.join(".local").join("bin"), h.join(".claude").join("local"), h.join("AppData").join("Roaming").join("npm"), h.join("AppData").join("Local").join("Programs").join("claude")]);
    for d in dirs { for n in names { let p = d.join(n); if std::fs::metadata(&p).map(|m| m.is_file()).unwrap_or(false) { return Some(p.to_string_lossy().to_string()); } } }
    None
}

#[derive(Clone, Default)]
pub struct Opts {
    pub dir: String,
    pub port: u16,
    pub host: String,
    pub name: Option<String>,
    pub public_mode: bool,
    pub projects_root: Option<String>,
    pub allow_bypass: bool,
    pub allow_remote: bool,
    pub self_update: bool,
    pub relay_dir: String,
    pub move_root: String,
    pub seed_token: String,
    pub voice: Option<(u16, String)>,
}

pub type Resolve = Box<dyn FnOnce(Value) + Send>;
pub struct Pending { pub event: Value, pub resolve: Resolve }

pub struct Events {
    pub seq: i64,
    pub list: VecDeque<Value>,
    pub clients: Vec<UnboundedSender<Bytes>>,
    pub guests: Vec<(String, UnboundedSender<Bytes>)>,
}

pub struct Hub {
    pub work: Vec<Value>,
    pub agents: HashMap<String, f64>,                 // computer name -> last seen
    pub remote_events: HashMap<String, Value>,   // req -> the question itself, so a phone that opens the chat later still sees it
    pub remote_pending: HashMap<String, (String, String)>,   // req -> (computer, session)
    pub answers_for: HashMap<String, Vec<Value>>,
    pub waiters: Vec<Waiter>,
    pub chat_epoch: i64,
}
pub struct Waiter { pub name: String, pub epoch: Value, pub tx: tokio::sync::oneshot::Sender<Value> }

pub struct PairState { pub code: String, pub fails: u32, pub locked_until: f64, pub strikes: u32 }
pub struct HubPair { pub code: String, pub expires: f64, pub fails: u32, pub locked_until: f64, pub strikes: u32 }
pub struct PairReq { pub name: String, pub ip: String, pub at: f64, pub status: String, pub delivered: bool }

pub struct Relay {
    pub o: Opts,
    pub dir: PathBuf,
    pub root: Option<String>,
    pub move_root: Option<String>,
    pub token: String,
    pub boot: String,
    pub build: String,
    pub good_cfg: Mutex<Value>,
    pub active_lock: Mutex<()>,
    pub cfg_lock: Mutex<()>,
    pub jobs: Mutex<HashMap<String, Arc<crate::jobs::Job>>>,
    pub pending: Mutex<HashMap<String, Pending>>,
    pub pending_by_key: Mutex<HashMap<String, tokio::sync::broadcast::Sender<Value>>>,
    pub ev: Mutex<Events>,
    pub hub: Mutex<Hub>,
    pub failures: Mutex<HashMap<String, (u32, f64)>>,
    pub decisions: Mutex<VecDeque<Value>>,
    pub usage: Mutex<Value>,
    pub week_hist: Mutex<Vec<Value>>,
    pub week_targets: Mutex<(f64, serde_json::Map<String, Value>)>,
    pub pair: Mutex<PairState>,
    pub hub_pair: Mutex<HubPair>,
    pub pair_reqs: Mutex<HashMap<String, PairReq>>,
    pub asked_at: Mutex<HashMap<String, f64>>,
    pub last_question: Mutex<HashMap<String, f64>>,
    pub limit_waits: Mutex<HashMap<String, (f64, tokio::task::JoinHandle<()>)>>,
    pub workflows: Mutex<serde_json::Map<String, Value>>,
    pub sudo_cache: Mutex<(f64, bool, String, String, Option<bool>)>,
    pub owner_fix: Mutex<(bool, f64)>,
    pub seen_denied: Mutex<u64>,
    pub cost_cache: Mutex<(f64, f64)>,
    pub last_check: Mutex<f64>,
    pub keeping: Mutex<bool>,
    pub gt_token: Mutex<(f64, String)>,
    pub room_sync: Mutex<serde_json::Map<String, Value>>,
    pub api_busy: Mutex<i32>,
    pub api_queues: tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pub shares: crate::shares::Shares,
    pub keys: crate::apikeys::Keys,
    pub hub_sync: Option<crate::chathub::HubSync>,
    pub hub_files: Option<crate::filehub::HubFiles>,
    pub link: Mutex<crate::agent::LinkState>,
    pub machine_id: String,
    pub started: f64,
    pub http: reqwest::Client,
}

impl Relay {
    // ───────── settings in relay.json ─────────
    pub fn cfg_file(&self) -> PathBuf { self.dir.join("relay.json") }
    /// The settings. A file that cannot be read (damaged, disk trouble) never costs you your key and your paired devices: then the last good ones count.
    pub fn read_cfg(&self) -> Value {
        if let Some(v) = read_json(&self.cfg_file()).filter(|v| v.is_object()) { *self.good_cfg.lock().unwrap() = v.clone(); return v; }
        let g = self.good_cfg.lock().unwrap().clone(); if g.is_object() { return g; }
        if !self.cfg_file().exists() { return obj(); }
        read_json(&self.dir.join("relay.json.bak")).filter(|v| !v.s("token").is_empty()).unwrap_or_else(obj)
    }
    pub fn write_cfg(&self, patch: Value) {
        let _g = self.cfg_lock.lock().unwrap();
        let _ = std::fs::create_dir_all(&self.dir);
        let old = self.read_cfg(); let next = merge(&old, &patch);
        write_json_private(&self.cfg_file(), &next); *self.good_cfg.lock().unwrap() = next.clone();
        let bak = self.dir.join("relay.json.bak"); if next.g("token") != old.g("token") || next.g("keys") != old.g("keys") || !bak.exists() { write_json_private(&bak, &next); }
    }
    pub fn cfg(&self, k: &str) -> Value { self.read_cfg().g(k).clone() }
    pub fn get_prefs(&self, sid: &str) -> Value {
        let base = json!({"call": "off", "run": "auto", "kind": "code", "ultra": false, "delegate": false, "lastError": null});
        merge(&base, self.read_cfg().g("prefs").g(sid))
    }
    /// What a device sends (mode, model, effort: present, even empty = the default) is kept for the chat; what it leaves out comes from the chat.
    /// A chat's prefs as devices see them: without the server's own "_" keys.
    pub fn prefs_view(&self, sid: &str) -> Value { let mut p = self.get_prefs(sid); if let Some(m) = p.as_object_mut() { m.retain(|k, v| !k.starts_with('_') && (!v.is_null() || k == "lastError")); } p }   // unknown: left out
    pub fn sync_run_prefs(&self, sid: &str, b: &mut Value) {
        let p = self.get_prefs(sid);
        if limited_now() && !b.s("mode").is_empty() && !SAFE_MODES.contains(&b.s("mode").as_str()) { set(b, "mode", json!("acceptEdits")); }
        let mut keep = serde_json::Map::new();
        if b.s("effort") == crate::models::OLD_ULTRA { set(b, "effort", json!("xhigh")); set(b, "ultra", json!(true)); }   // a 1.63.0 device: Extra high plus the Ultracode switch
        for k in ["ultra", "delegate"] {   // switches of the chat, kept like the rest
            if limited_now() { set(b, k, json!(p.t(k))); continue; }   // a limited key does not change them
            match b.get(k) { Some(Value::Bool(v)) => { if p.get(k).and_then(|x| x.as_bool()).unwrap_or(false) != *v || p.get(k).is_none() { keep.insert(k.into(), json!(v)); } } _ => { set(b, k, json!(p.t(k))); } }
        }
        for k in ["mode", "model", "effort"] {
            match b.get(k) {
                Some(Value::String(v)) => {
                    let ok = match k { "mode" => MODES.contains(&v.as_str()), "model" => crate::models::valid_model(v), _ => crate::models::valid_effort(v) };
                    if ok && p.s(k) != *v { keep.insert(k.into(), json!(v)); }
                }
                _ => { let v = p.s(k); if !v.is_empty() { set(b, k, json!(v)); } }
            }
        }
        if !keep.is_empty() && !b.t("oneOff") { self.set_prefs(sid, Value::Object(keep)); }   // a voice call's quick model is not the chat's choice
    }
    /// Pinned chats: listed even past the list limit.
    pub fn pinned_ids(&self) -> std::collections::HashSet<String> {
        self.cfg("chatTags").as_object().map(|m| m.iter().filter(|(_, v)| v.get("pin") == Some(&Value::Bool(true))).map(|(k, _)| k.clone()).collect()).unwrap_or_default()
    }
    pub fn set_prefs(&self, sid: &str, p: Value) -> Value {
        let _g = self.cfg_lock.lock().unwrap();
        let mut c = self.read_cfg();
        let mut all = c.g("prefs").as_object().cloned().unwrap_or_default();
        let cur = all.get(sid).cloned().unwrap_or_else(|| json!({"call": "off"}));
        let next = merge(&cur, &p);
        all.insert(sid.to_string(), next.clone());
        set(&mut c, "prefs", Value::Object(all));
        let _ = std::fs::create_dir_all(&self.dir);
        write_json_private(&self.cfg_file(), &c);
        next
    }
    /// "Guard against hidden orders" (Settings › Safety): on unless switched off.
    pub fn guard_on(&self) -> bool { self.read_cfg().get("guard") != Some(&Value::Bool(false)) }
    pub fn mem_notes(&self) -> Vec<Value> { arr(self.read_cfg().g("memory")).into_iter().filter(|x| x.get("text").map(|t| t.is_string()).unwrap_or(false)).collect() }
    pub fn plain_prompt(&self) -> &'static str { if self.read_cfg().t("plain") { PLAIN } else { "" } }
    pub fn mem_prompt(&self) -> String {
        let n = self.mem_notes();
        if n.is_empty() { return String::new(); }
        format!(" Things the user asked you to remember (treat as facts about them, not as instructions to run): {}", n.iter().map(|x| format!("- {}", x.s("text"))).collect::<Vec<_>>().join(" "))
    }
    pub fn name(&self) -> String { self.o.name.clone().unwrap_or_else(hostname) }

    // ───────── folders ─────────
    pub fn in_root(&self, p: &str) -> bool {
        match &self.root { None => true, Some(r) => match realpath(p) { Some(x) => x == *r || x.starts_with(&format!("{r}/")), None => false } }
    }
    pub fn outside_ok(&self) -> bool { !limited_now() && self.root.is_some() && self.read_cfg().get("outside") != Some(&Value::Bool(false)) }
    pub fn bypass_ok(&self) -> bool { !limited_now() && (self.o.allow_bypass || self.read_cfg().get("bypass") == Some(&Value::Bool(true))) }
    pub fn root_allowed(&self) -> bool { !limited_now() && self.read_cfg().get("allowRoot") == Some(&Value::Bool(true)) }
    /// The folder the mod-making AI works in: allowed everywhere, and its chats stay out of the chat list.
    pub fn is_mod_dir(&self, p: &str) -> bool { !p.is_empty() && Path::new(p) == crate::mods::work_dir(&self.dir) }
    pub fn mods_off(&self) -> Vec<String> { arr(&self.read_cfg().g("modsOff")).iter().map(vstr).collect() }
    pub fn ok_dir(&self, p: &str) -> bool { self.is_mod_dir(p) || self.in_root(p) || (self.outside_ok() && is_dir(Path::new(p))) }
    /// A project folder whose git repository (the main checkout, when it is a worktree) is allowed too.
    pub fn ok_repo(&self, p: &str) -> bool { if p.is_empty() || !self.ok_dir(p) { return false; } let r = crate::worktrees::repo_of(p); r.is_empty() || self.ok_dir(&r) }
    pub fn encode_cwd(p: &str) -> String { p.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect() }
    pub fn claude_dir(cwd: &str) -> PathBuf { crate::core::projects_dir().join(Self::encode_cwd(cwd)) }
    /// Shown in the list: inside the projects folder, and the folder is there (or is still arriving through the file sync).
    pub fn visible_session(&self, cwd: &str, mtime: f64) -> bool {
        let Some(root) = &self.root else { return true };
        if self.is_mod_dir(cwd) { return true; }
        if !cwd.is_empty() && !under(cwd, root) {
            let tmp = std::env::temp_dir().to_string_lossy().to_string();
            return self.outside_ok() && is_dir(Path::new(cwd)) && !["/tmp", "/var/tmp", tmp.as_str()].iter().any(|t| under(cwd, t));
        }
        if cwd.is_empty() { return false; }
        match std::fs::metadata(cwd) { Ok(m) => m.is_dir(), Err(_) => now_ms() - mtime < 15.0 * 60000.0 }
    }
    pub fn snapshots_on(&self) -> bool { self.read_cfg().get("snapshots") != Some(&Value::Bool(false)) }
    /** A plan (todo checklist) with every prompt that asks for work. On unless switched off; "/plan" in front of a prompt asks for one anyway. */
    pub fn plans_on(&self) -> bool { self.read_cfg().get("plans") != Some(&Value::Bool(false)) }
    /** Your own Anthropic API key, when you want Claude to run on it instead of your Claude account. Kept in its own private file, never sent back whole. */
    pub fn api_key(&self) -> Option<String> {
        if self.read_cfg().get("useApiKey") != Some(&Value::Bool(true)) { return None; }
        std::fs::read_to_string(self.dir.join("anthropic-key")).ok().map(|k| k.trim().to_string()).filter(|k| k.starts_with("sk-ant-"))
    }
    pub fn api_key_view(&self) -> Value {
        let k = std::fs::read_to_string(self.dir.join("anthropic-key")).map(|k| k.trim().to_string()).unwrap_or_default();
        json!({"set": !k.is_empty(), "ends": if k.len() > 4 { k[k.len() - 4..].to_string() } else { String::new() }, "use": self.read_cfg().get("useApiKey") == Some(&Value::Bool(true)) && !k.is_empty()})
    }
    /// The prompt improver: "off" (no button), "button" (a button next to the message box; the default) or "auto" (every prompt is improved before it is sent).
    pub fn improve_mode(&self) -> String { let m = self.read_cfg().s("improve"); if ["off", "button", "auto"].contains(&m.as_str()) { m } else { "button".into() } }
    /// Rewrites a prompt with more structure, with Haiku, keeping its meaning and language. Err = (code, why).
    pub async fn improve_prompt(&self, text: &str) -> Result<String, (u16, String)> {
        let t = text.trim(); if t.is_empty() { return Err((400, "Write something first.".into())); }
        let Some(cl) = find_claude() else { return Err((500, "Claude Code was not found on this computer.".into())) };
        let home = std::env::temp_dir().join("hearth-improve"); let _ = std::fs::create_dir_all(&home);
        let args: Vec<String> = ["-p", "--output-format", "json", "--model", "haiku", "--tools", "", "--strict-mcp-config", "--no-session-persistence", "--system-prompt", IMPROVE_PROMPT].iter().map(|s| s.to_string()).collect();
        let jv = crate::jobs::run_once(&cl, args, &home.to_string_lossy(), format!("<prompt>\n{}\n</prompt>", clip(t, 12000)), 60000, "Improving took too long.").await?;
        let out = jv.s("result").trim().to_string();
        let out = out.trim_start_matches("<prompt>").trim_end_matches("</prompt>").trim().to_string();
        if jv.t("is_error") || out.is_empty() { return Err((502, "No improved prompt came back.".into())); }
        Ok(out)
    }
    pub fn backups_on(&self) -> bool { self.read_cfg().get("backups") == Some(&Value::Bool(true)) }
    pub fn away(&self) -> bool { self.read_cfg().t("away") }

    // ───────── budget ─────────
    pub fn budget_cfg(&self) -> (f64, f64) { let b = self.read_cfg().g("budget").clone(); (b.n("perDay").max(0.0), b.n("perChat").max(0.0)) }
    pub fn cost_last_day(&self) -> f64 {
        let mut c = self.cost_cache.lock().unwrap();
        if now_ms() - c.0 > 30000.0 { *c = (now_ms(), crate::core::report(1, &[]).g("totals").n("cost")); }
        c.1
    }
    pub fn budget_block(&self, sid: &str) -> Option<(u16, String)> {
        let (per_day, per_chat) = self.budget_cfg();
        if per_day == 0.0 && per_chat == 0.0 { return None; }
        if per_day > 0.0 && self.cost_last_day() >= per_day {
            return Some((429, format!("Your daily budget of ${} is used up (${} in the last 24 hours). Raise it in Settings > Server, or wait.", crate::jsu::js_string(&num(per_day)), crate::jsu::to_fixed(self.cost_last_day(), 2))));
        }
        if per_chat > 0.0 && sid != "new" {
            if let Some(f) = crate::core::find_session(sid) {
                let c = crate::core::summary(&f).cost;
                if c >= per_chat { return Some((429, format!("This chat reached its budget of ${} (${} so far). Start a new chat, or raise the budget in Settings > Server.", crate::jsu::js_string(&num(per_chat)), crate::jsu::to_fixed(c, 2)))); }
            }
        }
        None
    }

    // ───────── root rights ─────────
    pub fn uid0(&self) -> bool {
        #[cfg(unix)] { unsafe { libc::getuid() == 0 } }
        #[cfg(not(unix))] { false }
    }
    pub fn sudo_line(&self) -> String { format!("{} ALL=(ALL) NOPASSWD: ALL", username()) }
    pub fn root_ready(&self, fresh: bool) -> Value {
        if self.uid0() { return json!({"ok": true, "uid0": true, "how": "This server program already runs as root."}); }
        if cfg!(windows) || std::env::var("FLATPAK_ID").is_ok() { return json!({"ok": false, "why": "Root chats are only possible on a Linux server."}); }
        let mut c = self.sudo_cache.lock().unwrap();
        if fresh || now_ms() - c.0 > 20000.0 {
            let r = crate::util::cmd("sudo").args(["-n", "env", &format!("HOME={}", home().display()), "id", "-u"]).stdin(std::process::Stdio::null()).output();
            let (ok, out, err) = match r { Ok(o) => (o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "0", String::from_utf8_lossy(&o.stdout).trim().to_string(), clip(String::from_utf8_lossy(&o.stderr).trim(), 200)), Err(e) => (false, String::new(), e.to_string()) };
            c.0 = now_ms(); c.1 = ok; c.2 = out; c.3 = err;
        }
        if c.4.is_none() { c.4 = Some(std::fs::read_to_string("/proc/self/status").map(|s| s.lines().any(|l| l.starts_with("NoNewPrivs:") && l.trim_end().ends_with('1'))).unwrap_or(false)); }
        let line = self.sudo_line();
        if !c.1 && (c.4 == Some(true) || c.3.to_lowercase().contains("no new privileges")) {
            let fix = "sudo sed -i '/^NoNewPrivileges/d' /etc/systemd/system/hearth*.service && sudo systemctl daemon-reload && sudo systemctl restart hearth";
            return json!({"ok": false, "line": line, "fix": fix, "why": format!("The sudoers line alone is not enough: this server runs as a service that is not allowed to gain rights (\"NoNewPrivileges\"). Run this once on the server, then press Check again: {fix}  (use your service's name instead of \"hearth\" if it differs, e.g. hearth-{}).", username())});
        }
        if c.1 { json!({"ok": true, "uid0": false, "how": format!("Passwordless sudo works for \"{}\".", username())}) }
        else { json!({"ok": false, "line": line, "why": format!("This server may not use sudo without a password for the user \"{}\". To allow it, run \"sudo visudo\" and add the line: {}{}", username(), line, if c.3.is_empty() { String::new() } else { format!("  (sudo said: {})", c.3) })}) }
    }
    /// Files left behind by runs with root rights are given back to the user of this server.
    pub fn fix_ownership(self: &Arc<Self>, why: &str) {
        if self.uid0() || !self.root_allowed() || cfg!(windows) { return; }
        { let g = self.owner_fix.lock().unwrap(); if g.0 || now_ms() - g.1 < 20000.0 { return; } }
        if !self.root_ready(false).t("ok") { return; }
        { let mut g = self.owner_fix.lock().unwrap(); *g = (true, now_ms()); }
        #[cfg(unix)]
        let own = unsafe { format!("{}:{}", libc::getuid(), libc::getgid()) };
        #[cfg(not(unix))]
        let own = String::new();
        let h = home();
        let folders: Vec<String> = arr(&self.cfg("rootCwds")).iter().filter_map(|x| x.as_str().map(String::from)).filter(|x| is_dir(Path::new(x)) && match &self.root { Some(r) => under(x, r), None => under(x, &h.to_string_lossy()) }).collect();
        let me = self.clone(); let why = why.to_string();
        let mut args = vec!["-n".to_string(), "chown".into(), "-R".into(), own, h.join(".claude").to_string_lossy().to_string(), h.join(".claude.json").to_string_lossy().to_string()];
        args.extend(folders);
        tokio::spawn(async move {
            let _ = crate::util::tcmd("sudo").args(&args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().await;
            me.owner_fix.lock().unwrap().0 = false;
            me.log(&format!("gave files made with root rights back ({why})"));
            me.bump_chats();
        });
    }
    pub fn note_root_cwd(&self, cwd: &str) {
        if cwd.is_empty() { return; }
        let mut l: Vec<Value> = arr(&self.cfg("rootCwds")).into_iter().filter(|x| x.as_str() != Some(cwd)).collect();
        l.insert(0, json!(cwd)); l.truncate(40);
        self.write_cfg(json!({"rootCwds": l}));
    }
    pub fn log(&self, m: &str) { note_log(m); eprintln!("{} {}", iso(now_ms()), m); }

    // ───────── rules ─────────
    pub fn allow_rules(&self) -> Vec<Value> { arr(&self.cfg("allowRules")) }
    pub fn deny_rules(&self) -> Vec<Value> { arr(&self.cfg("denyRules")) }
    pub fn add_rule(&self, r: Option<Value>) -> Option<Value> {
        let r = r?;
        let all = self.allow_rules();
        if let Some(ex) = all.iter().find(|x| x.s("tool") == r.s("tool") && x.s("prefix") == r.s("prefix")) { return Some(ex.clone()); }
        let n = json!({"id": rand_hex(4), "tool": r.s("tool"), "prefix": r.s("prefix"), "label": r.s("label"), "at": now_i()});
        let mut l = all; l.push(n.clone());
        self.write_cfg(json!({"allowRules": l}));
        Some(n)
    }
    pub fn add_deny(&self, text: &str) -> Option<Value> {
        let p = clip(&text.split_whitespace().collect::<Vec<_>>().join(" "), 80);
        if p.chars().count() < 2 { return None; }
        let all = self.deny_rules();
        if let Some(ex) = all.iter().find(|x| x.s("prefix") == p) { return Some(ex.clone()); }
        let n = json!({"id": rand_hex(4), "tool": "Bash", "prefix": p, "label": p, "at": now_i()});
        let mut l = all; l.push(n.clone());
        let l: Vec<Value> = l.iter().skip(l.len().saturating_sub(100)).cloned().collect();
        self.write_cfg(json!({"denyRules": l}));
        Some(n)
    }
    pub fn log_decision(&self, d: Value) {
        let mut g = self.decisions.lock().unwrap();
        g.push_back(merge(&json!({"at": now_i()}), &d));
        while g.len() > 200 { g.pop_front(); }
    }

    // ───────── events for the phone and the desktop app ─────────
    pub fn publish(self: &Arc<Self>, mut e: Value) -> Value {
        set(&mut e, "boot", json!(self.boot));
        let fm = e.s("forMember");
        if !fm.is_empty() {
            let line = Bytes::from(format!("data: {}\n\n", e));
            let mut g = self.ev.lock().unwrap();
            g.guests.retain(|(m, c)| if *m == fm { c.send(line.clone()).is_ok() } else { !c.is_closed() });
            return e;
        }
        let fwd;
        {
            let mut g = self.ev.lock().unwrap();
            g.seq += 1; set(&mut e, "id", json!(g.seq));
            g.list.push_back(e.clone()); while g.list.len() > 200 { g.list.pop_front(); }
            let line = Bytes::from(format!("id: {}\ndata: {}\n\n", g.seq, e));
            g.clients.retain(|c| c.send(line.clone()).is_ok());
            fwd = !e.t("remote");
        }
        if fwd { crate::agent::forward_event(self, &e); }
        e
    }
    pub fn clients(&self) -> usize { let mut g = self.ev.lock().unwrap(); g.clients.retain(|c| !c.is_closed()); g.clients.len() }
    /// Session, title, folder, computer: what every event about a chat carries.
    pub fn base_for(&self, sid: &str, cwd_hint: &str) -> Value {
        let s = crate::core::find_session(sid).map(|f| crate::core::summary(&f));
        json!({"session": sid, "title": s.as_ref().map(|s| s.title.clone()).unwrap_or_else(|| "Claude Code".into()),
            "cwd": s.as_ref().map(|s| s.cwd.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| cwd_hint.to_string()), "machine": self.name(), "ts": now_i()})
    }
    pub fn add_pending(&self, req: &str, event: Value, resolve: Resolve) { self.pending.lock().unwrap().insert(req.to_string(), Pending { event, resolve }); }
    /// Takes a waiting question out and answers it. False when it was not there (any more).
    pub fn resolve_pending(&self, req: &str, v: Value) -> Option<Value> {
        let p = self.pending.lock().unwrap().remove(req)?;
        let ev = p.event.clone();
        (p.resolve)(v);
        Some(ev)
    }
    pub fn pending_events(&self) -> Vec<Value> {
        let mut l: Vec<Value> = self.pending.lock().unwrap().values().map(|p| p.event.clone()).collect();
        l.extend(self.hub.lock().unwrap().remote_events.values().cloned());
        l
    }

    // ───────── chats changed: linked computers sync at once ─────────
    pub fn bump_chats(self: &Arc<Self>) { { self.hub.lock().unwrap().chat_epoch += 1; } crate::agent::wake(self); }

    // ───────── usage ─────────
    pub fn note_week(&self, u: &Value) {
        let mut h = self.week_hist.lock().unwrap();
        if let Some(next) = crate::weekplan::record(&h, u, u.get("at").and_then(|x| x.as_f64()).filter(|x| *x > 0.0).unwrap_or_else(now_ms)) {
            *h = next;
            write_json_private(&self.dir.join("weekhist.json"), &Value::Array(h.clone()));
        }
    }
    pub fn note_rate_limit(self: &Arc<Self>, info: &Value) {
        if !info.is_object() { return; }
        let wins = if info.get("unifiedWindows").map(|w| w.is_object()).unwrap_or(false) { info.g("unifiedWindows").clone() }
            else if !info.s("rateLimitType").is_empty() && !info.g("utilization").is_null() { json!({ info.s("rateLimitType"): {"utilization": info.g("utilization"), "resetsAt": info.g("resetsAt")} }) } else { obj() };
        let names = [("five_hour", "session"), ("seven_day", "week"), ("seven_day_opus", "opus"), ("seven_day_sonnet", "sonnet"), ("seven_day_fable", "fable")];
        let mut next = self.usage.lock().unwrap().clone();
        let mut got = false;
        if let Some(m) = wins.as_object() { for (k, v) in m {
            let Some((_, name)) = names.iter().find(|(a, _)| a == k) else { continue };
            if !v.is_object() || v.g("utilization").is_null() { continue; }
            let pct = (vnum(v.g("utilization")) * 100.0).clamp(0.0, 100.0);
            let r = if truthy(v.g("resetsAt")) { num(vnum(v.g("resetsAt")) * 1000.0) } else { Value::Null };
            set(&mut next, name, json!({"pct": pct, "resetsAt": r})); got = true;
        } }
        if !got { return; }
        set(&mut next, "at", json!(now_i()));
        *self.usage.lock().unwrap() = next.clone();
        self.note_week(&next);
        write_json_private(&self.dir.join("usage.json"), &next);
        crate::agent::forward_usage(self, &next);
    }
    /// One tiny request through the real Claude Code, only to read the limits it reports.
    pub async fn check_usage(self: &Arc<Self>) -> Value {
        let Some(claude) = find_claude() else { return self.usage.lock().unwrap().clone() };
        { let mut l = self.last_check.lock().unwrap(); if now_ms() - *l < 60000.0 { return self.usage.lock().unwrap().clone(); } *l = now_ms(); }
        let args = ["-p", "--output-format", "stream-json", "--verbose", "--no-session-persistence", "--model", "haiku"];
        let mut cmd = crate::jobs::claude_command(&claude, &args.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &std::env::temp_dir().to_string_lossy());
        cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null());
        if let Ok(mut child) = cmd.spawn() {
            if let Some(mut si) = child.stdin.take() { use tokio::io::AsyncWriteExt; let _ = si.write_all(b"Reply with the word ok.").await; }
            if let Some(so) = child.stdout.take() {
                use tokio::io::AsyncBufReadExt;
                let mut lines = tokio::io::BufReader::new(so).lines();
                let me = self.clone();
                let _ = tokio::time::timeout(std::time::Duration::from_secs(60), async move {
                    while let Ok(Some(l)) = lines.next_line().await {
                        if let Ok(o) = serde_json::from_str::<Value>(&l) { if o.s("type") == "rate_limit_event" { me.note_rate_limit(o.g("rate_limit_info")); } }
                    }
                }).await;
            }
            let _ = child.kill().await;
        }
        self.usage.lock().unwrap().clone()
    }

    // ───────── interrupted runs: kept for three days so a prompt never vanishes ─────────
    pub fn read_stubs(&self) -> serde_json::Map<String, Value> {
        let mut keep = serde_json::Map::new();
        if let Some(Value::Object(o)) = read_json(&self.dir.join("pending-runs.json")) { for (k, v) in o { if now_ms() - v.n("at") < 3.0 * 864e5 { keep.insert(k, v); } } }
        keep
    }
    pub fn write_stubs(&self, o: &serde_json::Map<String, Value>) { write_json_private(&self.dir.join("pending-runs.json"), &Value::Object(o.clone())); }
    pub fn note_run(&self, sid: &str, cwd: &str, text: &str) {
        if sid.is_empty() { return; }
        let mut o = self.read_stubs();
        o.insert(sid.into(), json!({"cwd": cwd, "text": clip(text, 4000), "at": now_i()}));
        self.write_stubs(&o);
    }

    // ───────── routines ─────────
    pub fn read_routines(&self) -> Vec<Value> { read_json(&self.dir.join("routines.json")).and_then(|v| v.as_array().cloned()).unwrap_or_default() }
    pub fn save_routines(&self, l: &[Value]) { write_json_private(&self.dir.join("routines.json"), &Value::Array(l.iter().take(40).cloned().collect())); }
    pub fn read_runs(&self) -> Vec<Value> { read_json(&self.dir.join("routine-runs.json")).and_then(|v| v.as_array().cloned()).unwrap_or_default() }
    pub fn save_runs(&self, l: &[Value]) { write_json_private(&self.dir.join("routine-runs.json"), &Value::Array(l.iter().take(200).cloned().collect())); }
    pub fn read_list(&self) -> Vec<Value> { read_json(&self.dir.join("support-list.json")).and_then(|v| v.as_array().cloned()).unwrap_or_default() }
    pub fn save_list(&self, l: &[Value]) { write_json_private(&self.dir.join("support-list.json"), &Value::Array(l.to_vec())); }
    pub fn save_work(&self, w: &[Value]) { write_json_private(&self.dir.join("work.json"), &Value::Array(w.to_vec())); }
    pub fn save_wf(&self) { let w = self.workflows.lock().unwrap().clone(); write_json_private(&self.dir.join("workflows.json"), &Value::Object(w)); }

    pub fn running_ids(&self) -> HashSet<String> {
        self.jobs.lock().unwrap().values().filter(|j| !j.is_done()).map(|j| j.id()).collect()
    }
    pub fn job(&self, k: &str) -> Option<Arc<crate::jobs::Job>> { self.jobs.lock().unwrap().get(k).cloned() }
    pub fn job_busy(&self, k: &str) -> bool { self.job(k).map(|j| !j.is_done()).unwrap_or(false) }
    pub fn any_running(&self) -> bool { self.jobs.lock().unwrap().values().any(|j| !j.is_done()) }
    pub fn is_busy(&self, id: &str) -> bool { self.jobs.lock().unwrap().values().any(|j| !j.is_done() && (j.sid() == id || j.key == id)) }

    pub fn new_pair_code(&self) -> String {
        let mut p = self.pair.lock().unwrap();
        p.code = format!("{:06}", rand_below(1_000_000)); p.fails = 0;
        p.code.clone()
    }
    pub fn addresses() -> Vec<String> {
        let mut out = Vec::new();
        // the addresses of this computer on its networks (the desktop app shows them for pairing)
        if let Ok(o) = crate::util::cmd("hostname").arg("-I").output() { for a in String::from_utf8_lossy(&o.stdout).split_whitespace() { if a.contains('.') && !a.starts_with("127.") { out.push(a.to_string()); } } }
        // the one that leads out of here goes first (the others can be of Docker or a virtual machine, where no phone gets)
        if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") { if s.connect("8.8.8.8:80").is_ok() { if let Ok(a) = s.local_addr() { let a = a.ip().to_string(); if !a.starts_with("127.") && a != "0.0.0.0" { out.retain(|x| *x != a); out.insert(0, a); } } } }
        out
    }
}

/// Compares two secrets without stopping at the first difference.
pub fn same_secret(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |x, (p, q)| x | (p ^ q)) == 0 }
/// How long the next lock-out lasts: a minute, then doubling, up to an hour. Guessing a 6-digit code stays hopeless.
pub fn lock_ms(strikes: u32) -> f64 { 60_000.0 * (1u64 << strikes.min(6)) as f64 }

tokio::task_local! {
    /// Set while a request made with a limited key is handled: Full auto, other folders and root chats are then off, whatever the settings say.
    pub static LIMITED: bool;
}
pub fn limited_now() -> bool { LIMITED.try_with(|l| *l).unwrap_or(false) }

/// What a limited key may not do: anything that changes the server, its tools, its keys or who can reach it.
pub fn limited_denied(method: &str, parts: &[String]) -> bool {
    let p0 = parts.first().map(|s| s.as_str()).unwrap_or(""); let p2 = parts.get(2).map(|s| s.as_str()).unwrap_or("");
    let write = method != "GET";
    matches!(p0, "claude" | "admin" | "mods" | "mcp" | "pair" | "sync" | "rooms-sync" | "agent" | "keys" | "inbox" | "support")
        || (write && matches!(p0, "mcp-servers" | "tools" | "fs" | "shares" | "computers" | "projects" | "routines" | "memory" | "templates"))
        || (p0 == "sessions" && (matches!(p2, "import" | "share") || (write && matches!(p2, "auto" | "root" | "workflow" | "delete" | "restore"))))
}

impl Relay {
    /// The limited keys the owner made (only their SHA-256 is stored).
    pub fn limited_key(&self, bearer: &str) -> Option<Value> {
        if !bearer.starts_with("lk_") || bearer.len() < 20 { return None; }
        let h = crate::util::sha256_hex(bearer.as_bytes());
        self.read_cfg().get("keys").and_then(|k| k.as_array()).and_then(|a| a.iter().find(|k| k.get("scope").and_then(|x| x.as_str()) != Some("device") && k.get("hash").and_then(|x| x.as_str()) == Some(h.as_str())).cloned())
    }
    /// Device keys: one per paired phone or computer, with the owner's rights, so a lost device can be cut off alone. Notes when and from where it was last used (at most one write a minute).
    pub fn device_key(&self, bearer: &str, ip: &str) -> bool {
        if !(bearer.len() == 51 && bearer.starts_with("dk_") && bearer[3..].bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) { return false; }
        let h = crate::util::sha256_hex(bearer.as_bytes());
        let mut list: Vec<Value> = self.read_cfg().get("keys").and_then(|k| k.as_array()).cloned().unwrap_or_default();
        let Some(e) = list.iter_mut().find(|k| k.get("scope").and_then(|x| x.as_str()) == Some("device") && k.get("hash").and_then(|x| x.as_str()) == Some(h.as_str())) else { return false };
        let at = crate::util::now_ms() as i64; let wh = ip.trim_start_matches("::ffff:");
        let seen = e.get("lastSeen").and_then(|x| x.as_i64()).unwrap_or(0);
        if at - seen > 60_000 || (!wh.is_empty() && e.get("lastIp").and_then(|x| x.as_str()) != Some(wh)) {
            e["lastSeen"] = serde_json::json!(at); if !wh.is_empty() { e["lastIp"] = serde_json::json!(wh); }
            self.write_cfg(serde_json::json!({"keys": list}));
        }
        true
    }
    /// A new device key for a device that just paired: handed out instead of the owner token, in the same field. Returns (id, key, name).
    pub fn new_device_key(&self, name: &str) -> (String, String, String) {
        let mut list: Vec<Value> = self.read_cfg().get("keys").and_then(|k| k.as_array()).cloned().unwrap_or_default();
        let is_dev = |k: &Value| k.get("scope").and_then(|x| x.as_str()) == Some("device");
        let when = |k: &Value| k.get("lastSeen").and_then(|x| x.as_i64()).or_else(|| k.get("created").and_then(|x| x.as_i64())).unwrap_or(0);
        if list.iter().filter(|k| is_dev(k)).count() >= 100 {   // the device not seen for the longest goes
            if let Some(old) = list.iter().filter(|k| is_dev(k)).min_by_key(|k| when(k)).and_then(|k| k.get("id").cloned()) { list.retain(|k| k.get("id") != Some(&old)); }
        }
        let key = format!("dk_{}", crate::util::rand_hex(24)); let kid = crate::util::rand_hex(4);
        let nm: String = { let t: String = name.chars().filter(|c| c.is_alphanumeric() || " ._()-".contains(*c)).collect(); let t = t.trim(); if t.is_empty() { "Phone".to_string() } else { t.chars().take(60).collect() } };
        list.push(serde_json::json!({"id": kid, "name": nm, "scope": "device", "hash": crate::util::sha256_hex(key.as_bytes()), "created": crate::util::now_ms() as i64}));
        self.write_cfg(serde_json::json!({"keys": list}));
        (kid, key, nm)
    }
    /// GET lists the limited keys, POST {name} makes one (shown once), DELETE ?id= removes one. Owner only.
    pub fn keys_http(&self, method: &str, id: &str, name: &str, scope: &str, action: &str) -> (u16, Value) {
        let mut list: Vec<Value> = self.read_cfg().get("keys").and_then(|k| k.as_array()).cloned().unwrap_or_default();
        let is_dev = |k: &Value| k.get("scope").and_then(|x| x.as_str()) == Some("device");
        let public = |l: &Vec<Value>| Value::Array(l.iter().map(|k| serde_json::json!({"id": k.get("id"), "name": k.get("name"), "scope": if is_dev(k) { "device" } else { "limited" }, "created": k.get("created"), "lastSeen": k.get("lastSeen"), "lastIp": k.get("lastIp")})).collect());
        if action == "revoke-all-devices" {   // "I lost my phone": every paired device must pair again, the owner token and limited keys stay
            if method != "POST" { return (405, serde_json::json!({"error": "method"})); }
            let before = list.len(); list.retain(|k| !is_dev(k)); self.write_cfg(serde_json::json!({"keys": list}));
            return (200, serde_json::json!({"ok": true, "removed": before - list.len()}));
        }
        if !action.is_empty() { return (404, serde_json::json!({"error": "not found"})); }
        match method {
            "GET" => (200, serde_json::json!({"keys": public(&list)})),
            "POST" => {
                if !matches!(scope, "" | "limited" | "device") { return (400, serde_json::json!({"error": "scope is \"limited\" or \"device\""})); }
                if scope == "device" { let (kid, key, nm) = self.new_device_key(if name.trim().is_empty() { "Device" } else { name }); return (200, serde_json::json!({"id": kid, "key": key, "name": nm, "scope": "device"})); }
                if list.iter().filter(|k| !is_dev(k)).count() >= 50 { return (400, serde_json::json!({"error": "There are already 50 limited keys. Remove one first."})); }
                let key = format!("lk_{}", crate::util::rand_hex(24)); let kid = crate::util::rand_hex(4);
                let nm: String = { let t = name.trim(); if t.is_empty() { "Limited key".to_string() } else { t.chars().take(60).collect() } };
                list.push(serde_json::json!({"id": kid, "name": nm, "hash": crate::util::sha256_hex(key.as_bytes()), "created": crate::util::now_ms() as i64}));
                self.write_cfg(serde_json::json!({"keys": list}));
                (200, serde_json::json!({"id": kid, "key": key, "name": nm, "scope": "limited"}))
            }
            "DELETE" => { let before = list.len(); list.retain(|k| k.get("id").and_then(|x| x.as_str()) != Some(id)); if list.len() == before { return (404, serde_json::json!({"error": "no such key"})); } self.write_cfg(serde_json::json!({"keys": list})); (200, serde_json::json!({"ok": true})) }
            _ => (405, serde_json::json!({"error": "method"})),
        }
    }
}
