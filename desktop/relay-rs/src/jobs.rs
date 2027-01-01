//! Claude runs that outlive the connection that started them: startJob, the stream of events, Stop, "done" notices,
//! the plan limit, routines and workflows. Port of the job part of server.js.
use crate::relay::*;
use crate::util::*;
use bytes::Bytes;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::UnboundedSender;

pub type OnDone = Box<dyn FnOnce(&JobView) + Send>;
/// What a finished run looked like, for the ones waiting on it.
#[derive(Clone)]
pub struct JobView { pub sid: String, pub key: String, pub error: bool, pub result_text: String, pub limit_hit: bool }

#[derive(Default)]
pub struct JobState {
    pub sid: String,
    pub events: Vec<Value>,
    pub dropped: usize,   // events cut from the front of a very long run: numbers keep counting, so a phone that rejoins with from=n still lines up
    pub listeners: Vec<UnboundedSender<Bytes>>,
    pub done: bool,
    pub text: String,
    pub error: bool,
    pub result_text: String,
    pub limit_hit: bool,
    pub limit_reset: f64,
    pub auth_fail: bool,
    pub compacted: bool,            // it only made the chat smaller: there are no words, and that is right
    pub stopped: bool,              // you pressed Stop: never start again by itself
    pub tries: u32,
    pub cut: bool,                  // the connection to Claude broke off in the middle of the work: carry on by itself
    pub retry_in: Option<u64>,      // this try came to nothing: once more, after so many ms
    pub want_call: String,
    pub want_kind: String,
    pub want_root: bool,
    pub want_run: Value,   // a new chat's mode, model and effort, kept for it once it has its id
    pub want_auto: bool,
    pub routine: String,
    pub by: String,
    pub by_req: String,
    pub by_member: String,
    pub on_done: Vec<OnDone>,
    pub prompt: String,             // the message of this run, for "Try again"
    pub want_model: String,         // the model the chat asked for (as given to --model)
    pub real_model: String,         // the model that really answered
    pub auto_retry: u32,            // this is the n-th try again by itself after an error
    pub guarded: bool,              // a tool result tried to give orders: until this run ends, commands need your yes
    pub fail_text: String,          // why it ended without an answer (the process died, ...)
    pub retry_plan: Option<(u32, u64, String, String)>,   // it is tried again by itself: (n, wait, reason, text)
}
pub struct Job {
    pub key: String,
    pub cwd: String,
    pub started: f64,
    pub root_launch: bool,
    pub bugs: bool,
    pub resume_body: Value,
    pub pid: Mutex<Option<u32>>,
    pub st: Mutex<JobState>,
}
impl Job {
    /// The next turn of the same Claude, started by itself.
    pub fn again(&self) -> Job {
        let g = self.st.lock().unwrap();
        Job { key: self.key.clone(), cwd: self.cwd.clone(), started: now_ms(), root_launch: self.root_launch, bugs: self.bugs, resume_body: self.resume_body.clone(), pid: Mutex::new(*self.pid.lock().unwrap()), st: Mutex::new(JobState { sid: g.sid.clone(), by: g.by.clone(), by_req: g.by_req.clone(), by_member: g.by_member.clone(), want_model: g.want_model.clone(), ..Default::default() }) }
    }
    pub fn is_done(&self) -> bool { self.st.lock().unwrap().done }
    pub fn sid(&self) -> String { self.st.lock().unwrap().sid.clone() }
    /// The chat id, or the temporary key until Claude said which chat it is.
    pub fn id(&self) -> String { let s = self.sid(); if s.is_empty() { self.key.clone() } else { s } }
    pub fn on_done(&self, f: OnDone) { self.st.lock().unwrap().on_done.push(f); }
    pub fn emit(&self, mut o: Value) {
        let mut g = self.st.lock().unwrap();
        set(&mut o, "n", json!(g.dropped + g.events.len()));
        let line = Bytes::from(format!("{}\n", o));
        if g.events.len() >= 20000 { g.events.drain(..1000); g.dropped += 1000; }   // keep the newest: the end of a run (its answer) matters most
        g.events.push(o);
        g.listeners.retain(|l| l.send(line.clone()).is_ok());
    }
}

/// The Claude program started the right way on this system (inside Flatpak through the host; .cmd files through a shell on Windows).
pub fn claude_command(claude: &str, args: &[String], cwd: &str) -> tokio::process::Command {
    let mut c = if std::env::var("FLATPAK_ID").is_ok() {
        let mut c = crate::util::tcmd("flatpak-spawn");
        c.arg("--host").arg(format!("--directory={cwd}")).args(["bash", "-lc", "exec claude \"$@\"", "claude"]).args(args);
        c
    } else if cfg!(windows) && (claude.to_lowercase().ends_with(".cmd") || claude.to_lowercase().ends_with(".bat")) {
        let mut c = crate::util::tcmd("cmd");
        c.arg("/C").arg(claude).args(args);
        c
    } else { let mut c = crate::util::tcmd(claude); c.args(args); c };
    for (k, _) in std::env::vars() { if crate::login::leftover(&k) { c.env_remove(&k); } }
    if crate::login::skip_key() {   // the same login as in your terminal, see login.rs
        c.env("ANTHROPIC_API_KEY", "");
        if !args.iter().any(|a| a == "--settings") { c.args(["--settings", &json!({"env": crate::login::settings()}).to_string()]); }
    }
    c.current_dir(cwd);
    #[cfg(windows)] { c.creation_flags(0x08000000); }
    c.kill_on_drop(false);
    c
}

/// The last words Claude wrote to its error channel, kept while it runs.
fn tail_of(stderr: Option<tokio::process::ChildStderr>) -> Arc<Mutex<String>> {
    let tail = Arc::new(Mutex::new(String::new()));
    if let Some(mut se) = stderr { let et = tail.clone(); tokio::spawn(async move { let mut b = [0u8; 4096]; while let Ok(n) = se.read(&mut b).await { if n == 0 { break; } let mut t = et.lock().unwrap(); t.push_str(&String::from_utf8_lossy(&b[..n])); let l = t.chars().count(); if l > 600 { *t = t.chars().skip(l - 600).collect(); } } }); }
    tail
}
/// Is this process Claude (and not something else that got its number since)?
fn is_claude(pid: u32) -> bool {
    if cfg!(windows) { return false; }
    std::process::Command::new("ps").args(["-o", "command=", "-p", &pid.to_string()]).output().map(|o| { let t = String::from_utf8_lossy(&o.stdout).to_string(); t.contains("claude") && t.contains("--output-format") }).unwrap_or(false)
}
/// Did this run already say or do something? Then it must not simply be done again.
fn started_work(g: &JobState) -> bool { !g.text.trim().is_empty() || g.events.iter().any(|x| ["tool", "delta", "result"].contains(&x.s("t").as_str())) }
fn passing_re() -> &'static regex::Regex { static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new(); R.get_or_init(|| regex::Regex::new(r"(?i)overloaded|API Error: (5\d\d|529|Connection)|\b(502|503|504|529)\b|connection (error|refused|reset|closed)|ECONN|ETIMEDOUT|ENOTFOUND|EAI_AGAIN|fetch failed|network|timed? ?out|internal server error").unwrap()) }

fn died_re() -> &'static regex::Regex { static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new(); R.get_or_init(|| regex::Regex::new(r"(?i)stopped without answering|exit(ed)? (code )?-?\d+|killed|SIGKILL|SIGSEGV|crash").unwrap()) }
/// Why a run failed, in plain words. Same as plainReason in server.js.
fn plain_reason(raw: &str, auth: bool) -> String {
    if auth { return "Claude is logged out on this computer.".into(); }
    let m = |p: &str| regex::Regex::new(p).unwrap().is_match(raw);
    if m(r"(?i)overloaded|\b529\b") { return "Claude's servers are busy right now.".into(); }
    if m(r"(?i)API Error: 5\d\d|\b(500|502|503|504)\b|internal server error") { return "Claude's servers had a problem.".into(); }
    if m(r"(?i)timed? ?out|ETIMEDOUT") { return "Claude took too long to answer.".into(); }
    if m(r"(?i)connection|ECONN|ENOTFOUND|EAI_AGAIN|fetch failed|network") { return "The connection to Claude broke.".into(); }
    if died_re().is_match(raw) { return "Claude stopped unexpectedly.".into(); }
    if limit_re().is_match(raw) { return "Your usage limit is reached.".into(); }
    // an API error with a message of its own ("API Error: 400 {...\"message\":\"...\"}"): that message, in short; the raw text goes in the details
    let msg = regex::Regex::new(r#""message"\s*:\s*"((?:[^"\\]|\\.)*)""#).unwrap().captures(raw).map(|c| c[1].replace("\\\"", "\"")).filter(|m| !m.trim().is_empty());
    let code = regex::Regex::new(r"API Error:\s*(\d{3})").unwrap().captures(raw).map(|c| c[1].to_string());
    let one = |t: &str| clip(&t.split_whitespace().collect::<Vec<_>>().join(" "), 160);
    match (code, msg) {
        (Some(c), Some(m)) => format!("Claude refused the request ({c}): {}", one(&m)),
        (Some(c), None) if c.starts_with('4') => format!("Claude refused the request ({c})."),
        (None, Some(m)) => one(&m),
        _ => { let first = raw.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or(""); if first.is_empty() { "Something went wrong.".into() } else { one(first) } }
    }
}

pub fn detect_call(text: &str) -> Option<&'static str> {
    let re = regex::Regex::new(r"(?i)\b(call|ring|phone) me\b").unwrap();
    if !re.is_match(text) { return None; }
    let att = regex::Regex::new(r"(?i)permission|need me|stuck|question|attention|input|approve|asks?\b").unwrap();
    Some(if att.is_match(text) { "attention" } else { "done" })
}
fn thrash_re() -> regex::Regex { regex::Regex::new(r"(?i)autocompact is thrashing|context refilled to the limit").unwrap() }
/// While a run of a chat is being started, no second one can start.
struct OneAtATime(String);
static STARTING: Mutex<Vec<String>> = Mutex::new(Vec::new());
impl OneAtATime { fn take(sid: &str) -> Option<Self> { let mut g = STARTING.lock().unwrap_or_else(|e| e.into_inner()); if g.iter().any(|x| x == sid) { return None; } g.push(sid.to_string()); Some(OneAtATime(sid.to_string())) } }
impl Drop for OneAtATime { fn drop(&mut self) { STARTING.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| *x != self.0); } }
/// The beginning of an answer for a notification: one line, no headings, stars, ticks or code.
pub fn in_short(s: &str, max: usize) -> String {
    let mut code = false; let mut out: Vec<String> = vec![];
    for l in s.lines() { let t = l.trim(); if t.starts_with("```") { code = !code; continue; } if code || t.is_empty() || t.chars().all(|c| "|-: *_".contains(c)) { continue; } out.push(t.trim_start_matches('#').trim_start_matches("- ").trim_start_matches("> ").replace("**", "").replace('`', "").trim().to_string()); }
    let one = out.iter().map(|l| if l.ends_with(['.', '!', '?', ':', ',']) { l.clone() } else { format!("{l}.") }).collect::<Vec<_>>().join(" ");
    if one.chars().count() <= max { one } else { let c: String = one.chars().take(max).collect(); format!("{}…", c.rsplit_once(' ').map(|x| x.0).unwrap_or(&c)) }
}
fn auth_re() -> regex::Regex { regex::Regex::new(r"(?i)OAuth (session|token)|Failed to authenticate|authentication_error|not logged in|please run /?login|invalid[_ ]api[_ ]key").unwrap() }
pub fn limit_re() -> regex::Regex { regex::Regex::new(r"(?i)(usage|rate)\s+limit\s+(reached|hit)|hit your (usage |session |weekly )?limit|reached your (usage |session |weekly )?limit|limit reached").unwrap() }

pub struct Started { pub job: Arc<Job> }
/// A chat that waits to try again by itself after an error.
/// (the wait, the run that failed, how many tries it had)
type RetryWait = (tokio::task::JoinHandle<()>, Arc<Job>, u32);
static RETRY_WAITS: Mutex<Option<std::collections::HashMap<String, RetryWait>>> = Mutex::new(None);
fn retry_take(sid: &str) -> Option<RetryWait> { RETRY_WAITS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).remove(sid) }
fn retry_put(sid: &str, w: RetryWait) { if let Some(o) = RETRY_WAITS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Default::default).insert(sid.to_string(), w) { o.0.abort(); } }
/// "Agents do the work": the lead Claude hands the work to background agents and stays free for you.
pub const DELEGATE_PROMPT: &str = "You lead. For every request, start background agents (Agent tool with run_in_background: true, or a workflow when ultracode is on) to do the work, with clear briefs; do not do the work yourself unless it is a one-line answer. Stay free: when the user writes again while agents run, decide which agent it concerns and pass it on at once (SendMessage to that agent, or stop it and start a new one), then say in one line what you did. When agents finish, report their results in short.";
pub type StartResult = Result<Started, (u16, String)>;

impl Relay {
    /// Starts a turn: a new chat (sid "new") or a message in an existing chat. Port of startJob.
    pub fn start_job(self: &Arc<Self>, body: &Value, sid_param: &str) -> StartResult {
        if let Some((_, h)) = self.limit_waits.lock().unwrap().remove(sid_param) { h.abort(); }   // you wrote again yourself: no need to wait for the reset
        if !body.t("ready") { if let Some(w) = retry_take(sid_param) { w.0.abort(); } }   // the same for a try again after an error (not for "get ready": nothing is sent yet)
        let body = &{ let mut b = body.clone(); if sid_param != "new" { let p = self.get_prefs(sid_param); for k in ["ultra", "delegate"] { if !b.get(k).map(|v| v.is_boolean()).unwrap_or(false) { set(&mut b, k, json!(p.t(k))); } } } b };   // a run Hearth starts by itself (after a limit, a restart) keeps the chat's switches
        let Some(claude) = find_claude() else { return Err((500, "Claude Code was not found on this computer. Install it first: https://claude.com/claude-code".into())) };
        let bmode = body.s("mode");
        let mut mode = if MODES.contains(&bmode.as_str()) { bmode.clone() } else if self.o.public_mode { "auto".into() } else { "acceptEdits".into() };
        if sid_param != "new" && self.get_prefs(sid_param).get("auto") == Some(&Value::Bool(true)) && self.bypass_ok() { mode = "bypassPermissions".into(); }
        if mode == "bypassPermissions" && !self.bypass_ok() { mode = "auto".into(); }
        let limited = limited_now() || body.t("limited");   // with a limited key every command waits for the owner's yes
        if limited && !SAFE_MODES.contains(&mode.as_str()) { mode = "acceptEdits".into(); }
        let settings_file = self.dir.join("run-settings.json");
        let wait_s = JOB_PERMISSION_WAIT_MS / 1000;
        let hook_cmd = format!("curl -s -m {wait_s} -X POST -H \"Content-Type: application/json\" --data-binary @- http://127.0.0.1:{}/hook", self.o.port);
        let _ = std::fs::create_dir_all(&self.dir);
        let guard = self.guard_on();
        let mut hooks = json!({"PermissionRequest": [{"matcher": "", "hooks": [{"type": "command", "command": hook_cmd, "timeout": wait_s}]}]});
        if guard {   // the guard against hidden orders: tool output is looked at, and while a run is "guarded" commands need your yes
            let quick = format!("curl -s -m 20 -X POST -H \"Content-Type: application/json\" --data-binary @- http://127.0.0.1:{}/hook", self.o.port);
            hooks["PostToolUse"] = json!([{"matcher": crate::guard::POST_MATCHER, "hooks": [{"type": "command", "command": quick, "timeout": 25}]}]);
            hooks["PreToolUse"] = json!([{"matcher": crate::guard::PRE_MATCHER, "hooks": [{"type": "command", "command": hook_cmd, "timeout": wait_s}]}]);   // it may wait for your yes
        }
        let plain_settings = json!({"hooks": {"PermissionRequest": hooks["PermissionRequest"].clone()}});   // talk chats: no guard
        let run_settings = json!({"hooks": hooks});
        crate::login::write_settings(&self.dir, &run_settings);
        let mut args: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages", "--permission-mode", &mode, "--settings", &settings_file.to_string_lossy()].iter().map(|s| s.to_string()).collect();
        let is_mod = body.s("kind") == "mod" || (sid_param != "new" && self.get_prefs(sid_param).s("kind") == "mod");
        if is_mod { mode = "acceptEdits".into(); if let Some(i) = args.iter().position(|a| a == "--permission-mode") { args[i + 1] = "acceptEdits".into(); } }   // files only (see below): nothing to ask about
        let kind = if is_mod { "code" } else if body.s("kind") == "talk" || (sid_param != "new" && self.get_prefs(sid_param).s("kind") == "talk") { "talk" } else { "code" };
        let model = if is_mod { "haiku".to_string() } else { body.s("model") };   // the mod maker always runs on Haiku
        if kind == "talk" { args.extend(["--model".into(), "haiku".into(), "--disallowedTools".into(), TALK_DENY.into()]); }
        else if let Some(m) = crate::models::cli_model(&model) { args.extend(["--model".into(), m]); }   // an alias or an exact model id, checked: nothing else reaches the command line
        let mut effort = body.s("effort"); let mut ultra = body.t("ultra");
        if effort == crate::models::OLD_ULTRA { effort = "xhigh".into(); ultra = true; }   // a 1.63.0 device
        if kind != "talk" && !effort.is_empty() && crate::models::valid_effort(&effort) { args.extend(["--effort".into(), effort]); }
        let guard = guard && kind != "talk";   // a talk chat gets neither the guard nor its line
        if kind == "talk" {
            crate::login::write_settings_as(&self.dir, &plain_settings, "run-settings-talk");
            if let Some(i) = args.iter().position(|a| a == "--settings") { args[i + 1] = self.dir.join("run-settings-talk.json").to_string_lossy().to_string(); }
        }
        // Ultracode is its own switch: through the settings of this run only (talk, the mod maker and limited keys never get it)
        let ultra = ultra && kind != "talk" && !is_mod && !limited;
        if ultra {
            crate::login::write_settings_as(&self.dir, &merge(&run_settings, &json!({"ultracode": true})), "run-settings-ultra");
            if let Some(i) = args.iter().position(|a| a == "--settings") { args[i + 1] = self.dir.join("run-settings-ultra.json").to_string_lossy().to_string(); }
        }
        // agents do the work: new code chats start with it on (a device can say no), other chats as they were set
        let delegate = kind == "code" && !is_mod && (if sid_param == "new" { body.get("delegate") != Some(&Value::Bool(false)) } else { body.t("delegate") });
        let text_for_retry = { let t = body.s("text"); if t.trim_start() == "/plan" || t.trim_start().starts_with("/plan ") { t.trim_start().trim_start_matches("/plan").trim_start().to_string() } else { t } };
        let mut _one: Option<OneAtATime> = None; let (mut cwd, key);
        if sid_param == "new" {
            cwd = if is_mod { let w = crate::mods::work_dir(&self.dir); let _ = std::fs::create_dir_all(&w); let _ = std::fs::create_dir_all(crate::mods::dir(&self.dir)); w.to_string_lossy().to_string() } else if kind == "talk" { std::path::Path::new(self.root.as_deref().or(self.move_root.as_deref()).map(String::from).unwrap_or_else(|| home().to_string_lossy().to_string()).as_str()).join("Talks").to_string_lossy().to_string() } else { body.s("cwd") };
            if kind == "talk" { let _ = std::fs::create_dir_all(&cwd); }
            if !is_dir(std::path::Path::new(&cwd)) { return Err((400, "that folder doesn't exist on this computer".into())); }
            if !self.ok_dir(&cwd) { return Err((403, if self.outside_ok() { "that folder doesn't exist on this server".into() } else { "new chats must be inside the projects folder (you can allow other folders in Settings)".into() })); }
            if kind != "talk" && !is_mod && body.g("worktree").is_object() {   // its own branch in its own folder, so other chats on this project are not in the way
                if !self.ok_repo(&cwd) { return Err((403, "that repository is outside the projects folder".into())); }
                let w = body.g("worktree");
                match crate::worktrees::create(&cwd, &w.s("branch"), &w.s("base"), &body.s("text")) {
                    Ok(r) => { self.log(&format!("chat branch {} from {}", r.s("branch"), r.s("base"))); cwd = r.s("path"); }
                    Err((c, m)) => return Err((c, m)),
                }
            }
            key = format!("new-{}", rand_hex(4));
        } else {
            let Some(f) = crate::core::find_session(sid_param) else { return Err((404, "no such session".into())) };
            let s = crate::core::summary(&f);
            if !self.visible_session(&s.cwd, f.mtime) { return Err((403, "that chat is outside the projects folder".into())); }
            let Some(o) = OneAtATime::take(sid_param) else { return Err((409, "Claude is still working on this chat".into())) }; _one = Some(o);   // two messages at the very same moment: one of them starts
            if self.job_busy(sid_param) { return Err((409, "Claude is still working on this chat".into())); }
            cwd = if s.cwd.is_empty() { home().to_string_lossy().to_string() } else { s.cwd.clone() };
            if !std::path::Path::new(&cwd).exists() { return Err((409, "The project's files haven't reached this computer yet (still syncing). Try again in a moment.".into())); }
            if self.root.is_some() && !self.ok_dir(&cwd) { return Err((403, "that chat is outside the projects folder".into())); }
            args.extend(["--resume".into(), sid_param.into()]);
            key = sid_param.to_string();
        }
        let no_root = body.t("noRoot");
        let bugs_on = !no_root && kind != "talk";
        let mcp_file = self.dir.join(format!("ask-{key}.json"));
        let exe = std::env::current_exe().unwrap_or_default().to_string_lossy().to_string();
        let env = json!({"CM_RELAY_PORT": self.o.port.to_string(), "CM_JOB": key, "CM_HUB": if self.o.public_mode { "1" } else { "" }, "CM_BUGS": if bugs_on { "1" } else { "" }});
        // your own MCP servers (a second brain, ...): the ones picked for this chat, or the ones marked for every chat. Not for the mod maker, which only touches files.
        let own: Vec<Value> = if is_mod { vec![] } else { crate::mcpservers::for_chat(&arr(&self.cfg("mcpServers")), &if sid_param != "new" { self.get_prefs(sid_param).g("mcp").clone() } else { body.g("mcp").clone() }) };
        let mut servers = json!({"meter": {"command": exe, "args": ["mcp-ask"], "env": env}});
        for x in &own { servers[x.s("name")] = crate::mcpservers::entry(x); }
        write_json_private(&mcp_file, &json!({"mcpServers": servers}));   // it can hold keys: private to this user
        let mut allowed = format!("{}{}", if self.o.public_mode { "mcp__meter__ask_user mcp__meter__laptop_status mcp__meter__run_on_laptop" } else { "mcp__meter__ask_user" }, if bugs_on { " mcp__meter__bug_list mcp__meter__bug_fixed" } else { "" });
        for x in own.iter().filter(|x| x.t("allow")) { allowed.push_str(&format!(" mcp__{}", x.s("name"))); }   // "allow without asking": every tool of that server
        if is_mod { allowed.push_str(" Read Write Edit MultiEdit Glob Grep"); }   // allowed up front: the mod maker never stops to ask
        let mut sys = format!("{}{}{}{}{}{}{}", ASK_PROMPT, self.plain_prompt(), if kind != "talk" { self.mem_prompt() } else { String::new() },
            if self.o.public_mode && kind != "talk" { format!(" {HUB_PROMPT}") } else { String::new() }, if bugs_on { format!(" {BUGS_PROMPT}") } else { String::new() },
            if kind == "talk" { format!(" {TALK_PROMPT}") } else { String::new() }, if body.t("brief") { format!(" {BRIEF}") } else { String::new() });
        if kind != "talk" { sys.push(' '); sys.push_str(CONTEXT_PROMPT); }
        if guard { sys.push(' '); sys.push_str(crate::guard::PROMPT); }
        if delegate { sys.push(' '); sys.push_str(DELEGATE_PROMPT); }
        if is_mod { args.extend(["--disallowedTools".into(), "Bash WebFetch WebSearch Agent NotebookEdit".into()]); }   // only files: no commands, no internet
        if is_mod { sys.push(' '); sys.push_str(crate::mods::MOD_PROMPT); args.extend(["--add-dir".into(), crate::mods::dir(&self.dir).to_string_lossy().to_string()]); }   // the AI writes the mod files there
        // a plan with every prompt that asks for work (switchable); "/plan" in front of a prompt asks for one anyway
        let raw_text = body.s("text");
        let plan_cmd = { let t = raw_text.trim_start(); t == "/plan" || t.starts_with("/plan ") || t.starts_with("/plan\n") };
        let want_plan = kind != "talk" && (plan_cmd || self.plans_on());
        if want_plan { sys.push(' '); sys.push_str(if plan_cmd { PLAN_FORCED } else { PLAN_PROMPT }); }

        args.extend(["--mcp-config".into(), mcp_file.to_string_lossy().to_string(), "--allowedTools".into(), allowed]);
        // a chat with root rights: only when the owner switched it on, and only through passwordless sudo (or when this program already is root)
        let was_root = sid_param != "new" && self.get_prefs(sid_param).get("root") == Some(&Value::Bool(true));
        let body_root = body.get("root") == Some(&Value::Bool(true));
        let mut as_root = !no_root && kind != "talk" && (body_root || was_root);
        let mut root_launch = false;
        if as_root && !body_root && (!self.root_allowed() || !self.root_ready(false).t("ok")) { as_root = false; sys.push_str(" This chat was started with root rights, but it now runs WITHOUT root rights. Say so if a command fails because of permissions."); }
        if as_root {
            if !self.root_allowed() { return Err((403, "Chats with root rights are off on this server. Switch them on in Settings → Server permissions first.".into())); }
            let rr = self.root_ready(false); if !rr.t("ok") { return Err((403, rr.s("why"))); }
            root_launch = !rr.t("uid0"); if root_launch { self.note_root_cwd(&cwd); }
            if mode == "bypassPermissions" { if let Some(i) = args.iter().position(|a| a == "--permission-mode") { args[i + 1] = "acceptEdits".into(); } }
            sys.push(' '); sys.push_str(ROOT_PROMPT);
        }
        args.extend(["--append-system-prompt".into(), sys]);
        let live_on = !is_mod && crate::live::can(&claude);
        if live_on { args.extend(["--input-format".into(), "stream-json".into(), "--replay-user-messages".into()]); }
        let how = { let of = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1).cloned()).unwrap_or_default(); crate::live::How { mode: of("--permission-mode"), model: of("--model"), effort: of("--effort"), ultra, sig: sha256_hex(format!("{}|{}|{}|{}|{}", of("--append-system-prompt"), of("--allowedTools"), json!(own), self.api_key().is_some(), crate::login::skip_key()).as_bytes()) } };
        if let Some(b) = self.budget_block(sid_param) { return Err(b); }
        // "get ready": Claude is started while you type, without a message, so it has connected its tools by the time you send
        let ready = body.t("ready"); let spot = crate::live::spot(&cwd, kind);
        if ready && (!live_on || limited || as_root || !crate::live::room() || crate::live::there(if sid_param == "new" { &spot } else { sid_param }, &how)) { return Err((204, String::new())); }
        if !ready && self.snapshots_on() && !cwd.is_empty() && self.ok_dir(&cwd) {
            let sn = crate::safety::take_snapshot(&self.dir, &cwd, "before a run", if sid_param == "new" { "" } else { sid_param }, &body.s("text"), 4000);
            if sn.t("skipped") { self.log(&format!("no snapshot: {}", sn.s("skipped"))); } else { self.log(&format!("snapshot {}", sn.s("id"))); }
        }
        let was_len = if sid_param == "new" { None } else { crate::core::find_session(sid_param).and_then(|f| std::fs::metadata(&f.file).ok().map(|m| (f.file.clone(), m.len()))) };   // a try that failed at once leaves no trace in the chat
        // the Claude of this chat is still there, next to something it started (a dev server): it gets the message, and what it started keeps running
        let mut rests = if ready || body.g("worktree").is_object() { None } else { crate::live::resting(if sid_param == "new" { &spot } else { sid_param }) };
        if let Some(l) = &rests { if !l.fits(&how, limited) { rests = None; } }
        if rests.is_some() && limited { return Err((409, "Something in this chat still runs in the background. Only the owner can go on with it.".into())); }
        if let Some(l) = &rests { if l.root != root_launch { crate::live::stop(sid_param); std::thread::sleep(std::time::Duration::from_millis(400)); rests = None; } }
        let mk = |pid: Option<u32>| Arc::new(Job { key: key.clone(), cwd: cwd.clone(), started: now_ms(), root_launch, bugs: bugs_on, resume_body: json!({"mode": body.g("mode"), "model": body.g("model"), "fresh": body.t("fresh"), "limited": limited, "noRoot": body.t("noRoot"), "cont": body.n("cont")}), pid: Mutex::new(pid), st: Mutex::new(JobState {
            sid: if sid_param == "new" { String::new() } else { sid_param.into() }, want_kind: if is_mod && sid_param == "new" { "mod".into() } else if kind == "talk" && sid_param == "new" { "talk".into() } else { String::new() },
            want_root: as_root, want_auto: as_root && bmode == "bypassPermissions" && self.bypass_ok(),
            want_run: if sid_param == "new" { let mut w = serde_json::Map::new(); for k in ["mode", "model", "effort"] { if let Some(Value::String(v)) = body.get(k) { if !v.is_empty() { w.insert(k.into(), json!(if k == "effort" && v == crate::models::OLD_ULTRA { "xhigh" } else { v })); } } } if body.g("mcp").is_array() { w.insert("mcp".into(), body.g("mcp").clone()); } if ultra { w.insert("ultra".into(), json!(true)); } if kind == "code" && !is_mod { w.insert("delegate".into(), json!(delegate)); } Value::Object(w) } else { Value::Null },
            prompt: if body.s("prompt").is_empty() { text_for_retry.clone() } else { clip(&body.s("prompt"), 20000) }, want_model: crate::models::cli_model(&model).filter(|_| kind != "talk").unwrap_or_else(|| if kind == "talk" { "haiku".into() } else { String::new() }), auto_retry: body.n("autoRetry") as u32, ..Default::default() }) });
        let mut child = None; let mut job = mk(None);
        if rests.is_none() {
            let mut cmd = self.chat_command(&claude, &args, &cwd, root_launch, want_plan);
            let c = match cmd.spawn() { Ok(c) => c, Err(e) => return Err((500, format!("Could not start Claude: {e}"))) };
            job = mk(c.id()); child = Some(c);
        }
        if ready { job.st.lock().unwrap().done = true; } else { self.jobs.lock().unwrap().insert(key.clone(), job.clone()); }
        if sid_param != "new" && !ready { self.note_active(&job, true); }
        crate::agent::kick(self, "job-start");
        // "call me when it's done" typed into the chat sets the call preference for this chat
        let text = if plan_cmd { raw_text.trim_start().trim_start_matches("/plan").trim_start().to_string() } else { raw_text };
        if let Some(det) = detect_call(&text) {
            let sid = job.sid(); if !sid.is_empty() { self.set_prefs(&sid, json!({"call": det})); } else { job.st.lock().unwrap().want_call = det.into(); }
            job.emit(json!({"t": "prefs", "call": det}));
        }
        if let Some(l) = rests {
            if l.next(self, &job, &text, how.clone()) { let _ = std::fs::remove_file(&mcp_file); return Ok(Started { job }); }
            // it ended at that very moment: a new one goes on
            let mut cmd = self.chat_command(&claude, &args, &cwd, root_launch, want_plan);
            match cmd.spawn() { Ok(c) => { *job.pid.lock().unwrap() = c.id(); child = Some(c); } Err(e) => { self.finish_job(&job, Some(format!("Could not start Claude: {e}")), &mcp_file); return Ok(Started { job }); } }
        }
        let mut child = child.expect("started above");
        let live = if live_on { let l = crate::live::Live::new(&job, how); Some(l) } else { None };
        let mut stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let err_tail = tail_of(stderr);
        let me = self.clone(); let j = job.clone(); let text2 = text.clone(); let mcp2 = mcp_file.clone(); let (claude2, args2, cwd2) = (claude.clone(), args.clone(), cwd.clone());
        let (spot2, sid2) = (if sid_param == "new" { spot.clone() } else { String::new() }, if sid_param == "new" { String::new() } else { sid_param.to_string() });
        tokio::spawn(async move { let (mut child, mut stdin, mut stdout, mut err_tail) = (child, stdin, stdout, err_tail); loop {
            if let (Some(l), true) = (&live, stdin.is_some()) { if let Some(si) = stdin.take() { if ready && l.words_said() == 0 { l.wait_ready(&me, si, &spot2, &sid2); } else { l.begin(si, &l.last(&text2)); } } }
            if let Some(mut si) = stdin.take() { let _ = si.write_all(text2.as_bytes()).await; let _ = si.shutdown().await; drop(si); }   // the prompt goes in on stdin, never on the command line
            if let Some(so) = stdout.take() {
                let mut rd = tokio::io::BufReader::new(so);
                let mut line = Vec::new();
                loop {
                    line.clear();
                    match rd.read_until(b'\n', &mut line).await { Ok(0) | Err(_) => break, Ok(_) => {} }
                    let Ok(o) = serde_json::from_slice::<Value>(&line) else { continue };
                    if let Some(l) = &live { if l.before(&me, &o) { continue; } let now = l.cur(); me.on_stream_event(&now, &o, &text2); l.after(&me, &o); }
                    else { me.on_stream_event(&j, &o, &text2); }
                }
            }
            let code = child.wait().await.ok().and_then(|s| s.code());
            { let s = live.as_ref().map(|l| l.cur().sid()).unwrap_or_else(|| j.sid()); if !s.is_empty() { crate::agents::gone(&s); } }   // what ran in its background ended with it
            let first = live.as_ref().map(|l| l.first_turn()).unwrap_or(true); let j = live.as_ref().map(|l| l.cur()).unwrap_or_else(|| j.clone());
            if let Some(l) = &live { l.gone(&me); if j.is_done() { let _ = std::fs::remove_file(&mcp2); break; } }   // it had answered; what ran in the background has ended too
            let has_done = j.st.lock().unwrap().events.iter().any(|x| x.s("t") == "done");
            // nothing came of it yet (no word, no step): try again by itself instead of handing you an error
            let again = { let mut g = j.st.lock().unwrap(); if g.stopped || has_done || !first { None } else if let Some(w) = g.retry_in.take() { Some(w) } else if g.tries == 0 && !started_work(&g) { g.tries += 1; Some(1500) } else { None } };
            if let Some(wait) = again {
                me.log(&format!("run did not start well (exit {}), trying again in {} s", code.map(|c| c.to_string()).unwrap_or("null".into()), wait / 1000));
                me.forget_try(&j, &was_len);
                *j.pid.lock().unwrap() = None;
                let until = std::time::Instant::now() + std::time::Duration::from_millis(wait);
                while std::time::Instant::now() < until && !j.st.lock().unwrap().stopped { tokio::time::sleep(std::time::Duration::from_millis(200)).await; }
                if j.st.lock().unwrap().stopped { me.finish_job(&j, Some("Stopped.".into()), &mcp2); break; }
                let mut cmd = me.chat_command(&claude2, &args2, &cwd2, j.root_launch, want_plan);
                match cmd.spawn() {
                    Ok(mut c) => {
                        *j.pid.lock().unwrap() = c.id(); if !j.sid().is_empty() { me.note_active(&j, true); } stdin = c.stdin.take(); stdout = c.stdout.take(); err_tail = tail_of(c.stderr.take()); child = c;
                        if j.st.lock().unwrap().stopped { kill_tree(*j.pid.lock().unwrap(), j.root_launch); }
                        continue;
                    }
                    Err(e) => { me.finish_job(&j, Some(format!("Could not start Claude: {e}")), &mcp2); break; }
                }
            }
            if !has_done && j.st.lock().unwrap().stopped { j.emit(json!({"t": "done", "error": false, "stopped": true})); me.finish_job(&j, None, &mcp2); break; }
            if !has_done {   // Claude ended without an answer: say why instead of showing nothing
                let why = { let t = err_tail.lock().unwrap(); let w = t.split_whitespace().collect::<Vec<_>>().join(" "); let n = w.chars().count(); w.chars().skip(n.saturating_sub(300)).collect::<String>() };
                me.log(&format!("run ended without an answer (exit {}){}", code.map(|c| c.to_string()).unwrap_or("null".into()), if why.is_empty() { String::new() } else { format!(": {why}") }));
                me.finish_job(&j, Some(format!("Claude stopped without answering{}. Send it again.", if why.is_empty() { format!(" (exit {})", code.map(|c| c.to_string()).unwrap_or("null".into())) } else { format!(": {why}") })), &mcp2);
            } else { me.finish_job(&j, None, &mcp2); }
            break;
        } });
        Ok(Started { job })
    }

    fn on_stream_event(self: &Arc<Self>, job: &Arc<Job>, o: &Value, text: &str) {
        let t = o.s("type");
        if t == "system" && o.s("subtype").starts_with("task_") { crate::agents::on_event(&{ let s = job.sid(); if s.is_empty() { o.s("session_id") } else { s } }, o); }
        // the model that really answers (not the one of an agent it started)
        if (t == "system" && o.s("subtype") == "init") || (t == "assistant" && o.g("parent_tool_use_id").is_null()) {
            let m = if t == "assistant" { o.g("message").s("model") } else { o.s("model") };
            if !m.is_empty() && !m.starts_with('<') { self.note_model(job, &{ let s = job.sid(); if s.is_empty() { o.s("session_id") } else { s } }, &m); }
        }
        if t == "system" && o.s("subtype") == "init" {
            let sid = o.s("session_id");
            let need = !sid.is_empty() && job.sid().is_empty();
            if need {
                let (wc, wk, wr, wa, wrun) = { let mut g = job.st.lock().unwrap(); g.sid = sid.clone(); (g.want_call.clone(), g.want_kind.clone(), g.want_root, g.want_auto, g.want_run.clone()) };
                if wrun.as_object().map(|o| !o.is_empty()).unwrap_or(false) { self.set_prefs(&sid, wrun); }
                self.jobs.lock().unwrap().insert(sid.clone(), job.clone());
                self.note_run(&sid, &job.cwd, text); self.note_active(job, true);
                if !wc.is_empty() { self.set_prefs(&sid, json!({"call": wc})); }
                if !wk.is_empty() { self.set_prefs(&sid, json!({"kind": wk})); }
                if wr { self.set_prefs(&sid, json!({"root": true})); }
                if wa { self.set_prefs(&sid, json!({"auto": true})); }
            }
            job.emit(json!({"t": "session", "id": sid, "model": o.s("model")}));
        } else if t == "system" && o.s("subtype") == "api_retry" {   // say why it takes long, instead of looking stuck
            let why = match o.s("error").as_str() { "overloaded" => "Claude is very busy", "rate_limit" => "Claude asks to slow down", "server_error" => "Claude has a hiccup", _ => "No answer from Claude yet" };
            job.emit(json!({"t": "status", "text": format!("{why}, trying again ({} of {})…", o.n("attempt"), o.n("max_retries"))}));
        } else if t == "system" && o.s("subtype") == "compact_boundary" { job.st.lock().unwrap().compacted = true;
        } else if t == "system" && o.s("subtype") == "status" { if o.s("status") == "compacting" { job.emit(json!({"t": "status", "text": "Making the chat smaller…"})); }
        } else if t == "stream_event" {
            let dl = o.g("event").g("delta");
            if dl.s("type") == "text_delta" { let tx = dl.s("text"); job.st.lock().unwrap().text.push_str(&tx); job.emit(json!({"t": "delta", "text": tx})); }
        } else if t == "assistant" {
            // a tool that changes files: a moment later the other devices are told, so the files follow while Claude is still working
            if arr(o.g("message").g("content")).iter().any(|b| b.s("type") == "tool_use" && ["Edit", "Write", "MultiEdit", "NotebookEdit", "Bash"].contains(&b.s("name").as_str())) {
                static LAST: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
                let now = now_ms() as i64;
                if now - LAST.load(std::sync::atomic::Ordering::Relaxed) > 3000 { LAST.store(now, std::sync::atomic::Ordering::Relaxed); let me2 = self.clone(); tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(2500)).await; me2.bump_chats(); crate::agent::kick(&me2, "files-changed"); }); }
            }
            for b in arr(o.g("message").g("content")) { if b.s("type") == "tool_use" { job.emit(json!({"t": "tool", "id": b.s("id"), "name": b.s("name"), "input": crate::core::tool_input(&b.s("name"), b.get("input")), "text": crate::core::tool_line(&b)})); } }
        } else if t == "user" {
            for b in arr(o.g("message").g("content")) { if b.s("type") == "tool_result" { job.emit(json!({"t": "result", "id": b.s("tool_use_id"), "text": crate::core::result_text(b.get("content")), "error": b.t("is_error")})); } }
        } else if t == "rate_limit_event" {
            self.note_rate_limit(o.g("rate_limit_info"));
            let ri = o.g("rate_limit_info");
            if ri.s("status") == "rejected" { let mut g = job.st.lock().unwrap(); g.limit_hit = true; if truthy(ri.g("resetsAt")) { g.limit_reset = vnum(ri.g("resetsAt")) * 1000.0; } }
        } else if t == "result" && job.st.lock().unwrap().stopped {   // you stopped it: that is not an error
            job.st.lock().unwrap().error = false; job.emit(json!({"t": "done", "error": false, "stopped": true}));
        } else if t == "result" {
            let (err, txt) = {
                let mut g = job.st.lock().unwrap();
                g.error = o.t("is_error"); g.result_text = o.get("result").and_then(|r| r.as_str()).unwrap_or("").to_string();
                if g.error && !g.stopped && !started_work(&g) && !limit_re().is_match(&g.result_text) {
                    let said = g.result_text.clone();
                    let own_key = self.api_key().is_some();
                    if auth_re().is_match(&said) && g.tries < 2 && (if own_key { crate::login::logged_in() } else { crate::login::other_way(&said) }) {
                        if own_key { self.write_cfg(json!({"useApiKey": false})); self.publish(json!({"kind": "note", "call": false, "session": g.sid, "title": "API key refused", "text": "The API key you saved in Hearth was refused, so Hearth uses your Claude login again."})); }
                        self.log("the login was refused, trying the other one"); g.tries += 1; g.retry_in = Some(0); g.error = false; g.result_text.clear(); return;
                    }
                    if passing_re().is_match(&said) && g.tries < 3 && g.auto_retry == 0 { g.retry_in = Some([5_000, 20_000, 60_000][g.tries as usize]); g.tries += 1; g.error = false; g.result_text.clear(); return; }
                }
                if g.error && auth_re().is_match(&g.result_text) {
                    g.auth_fail = true; crate::signin::note(false);
                    g.result_text = format!("Claude is logged out on {}: its login expired and could not be renewed. Log in again, then send your message again.", self.name());
                    let me = self.clone(); tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_secs(2)).await; me.keep_login(true).await; });
                }
                if g.error && limit_re().is_match(&g.result_text) {
                    g.limit_hit = true;
                    if let Some(c) = regex::Regex::new(r"\|(\d{9,13})\b").unwrap().captures(&g.result_text.clone()) { if g.limit_reset == 0.0 { let n: f64 = c[1].parse().unwrap_or(0.0); g.limit_reset = if n < 1e12 { n * 1000.0 } else { n }; } }
                }
                (g.error, g.result_text.clone())
            };
            let (err, txt) = { let mut g = job.st.lock().unwrap();
                if err && !g.stopped && !g.limit_hit && !g.auth_fail && started_work(&g) && passing_re().is_match(&txt) && job.resume_body.n("cont") < 3.0 && g.by.is_empty() { g.cut = true; g.error = false; (false, String::new()) } else { (err, txt) } };
            let cut = job.st.lock().unwrap().cut;
            if let Some(m) = o.g("modelUsage").as_object() { for (k, v) in m { crate::core::note_window(k, v.n("contextWindow")); } }
            let us = o.g("usage");
            let mut d = json!({"t": "done", "error": err, "ms": o.g("duration_ms"), "cost": o.g("total_cost_usd"), "usage": {"in": num(us.n("input_tokens")), "out": num(us.n("output_tokens")), "cr": num(us.n("cache_read_input_tokens")), "cw": num(us.n("cache_creation_input_tokens"))}});
            if !err { crate::signin::note(true); } else if job.st.lock().unwrap().auth_fail { set(&mut d, "login", json!(true)); }
            if err { set(&mut d, "text", json!(clip(&txt, 400))); }
            else if cut { set(&mut d, "cut", json!(true)); }
            else if txt.trim().is_empty() && { let g = job.st.lock().unwrap(); g.text.trim().is_empty() && !g.compacted } {
                // Claude ended its turn without a word (it only thought, or only made its checklist): say so instead of looking finished
                set(&mut d, "error", json!(true)); set(&mut d, "text", json!("Claude stopped without answering. Send \"continue\" and it carries on."));
                job.st.lock().unwrap().error = true;
            }
            job.emit(d);
        }
    }

    /// The model that really answered: kept for the chat, and when the chat asked for another one, that is put right.
    fn note_model(self: &Arc<Self>, job: &Arc<Job>, sid: &str, real: &str) {
        let (want, was) = { let mut g = job.st.lock().unwrap(); let was = std::mem::replace(&mut g.real_model, real.to_string()); (g.want_model.clone(), was) };
        if was == real || sid.is_empty() { return; }
        if self.get_prefs(sid).s("realModel") != real { self.set_prefs(sid, json!({"realModel": real})); }
        let Some(w) = crate::models::resolve(&want) else { return };
        if crate::models::same_model(&w, real) { crate::live::model_ok(sid); return; }
        if !crate::live::fix_model(self, sid, &want, real) { self.log(&format!("model: asked for {want} ({w}), but {real} answered")); }
    }

    /// Runs that are going on now, kept in a file: what is still in there when Hearth starts was cut off (a crash, a reboot, an update).
    fn note_active(self: &Arc<Self>, job: &Arc<Job>, on: bool) {
        let (sid, by, routine) = { let g = job.st.lock().unwrap(); (g.sid.clone(), g.by.clone(), g.routine.clone()) };
        if sid.is_empty() { return; }
        let _g = self.active_lock.lock().unwrap(); let f = self.dir.join("active-runs.json");
        let mut o = read_json(&f).filter(|v| v.is_object()).unwrap_or_else(obj);
        if on { let again = o.g(&sid).n("again"); o[&sid] = json!({"at": now_ms(), "cwd": job.cwd, "body": job.resume_body, "pid": *job.pid.lock().unwrap(), "root": job.root_launch, "mine": by.is_empty() && routine.is_empty() && !job.resume_body.t("noRoot"), "again": again}); }
        else { let Some(m) = o.as_object_mut() else { return }; if m.remove(&sid).is_none() { return; } }
        write_json_private(&f, &o);
    }
    /// Carries on with what was cut off. At most twice for one run, and never next to a Claude that is still alive.
    /// `was` is the list as it stood before this Hearth took its first message: what you sent since then is not cut off.
    pub fn resume_cut_off(self: &Arc<Self>, was: Value) {
        let f = self.dir.join("active-runs.json");
        let Value::Object(was) = was else { return };
        let same: Vec<String> = { let _g = self.active_lock.lock().unwrap(); let mut o = read_json(&f).filter(|v| v.is_object()).unwrap_or_else(obj);
            let l: Vec<String> = was.iter().filter(|(k, x)| o.g(k) == *x).map(|(k, _)| k.clone()).collect();
            if let Some(m) = o.as_object_mut() { for k in &l { m.remove(k); } } write_json_private(&f, &o); l };
        for (sid, x) in was {
            if now_ms() - x.n("at") > 6.0 * 3600e3 || !x.t("mine") || x.n("again") >= 2.0 || self.workflows.lock().unwrap().get(&sid).map(|w| w.s("state") == "running").unwrap_or(false) { continue; }
            let pid = x.n("pid") as u32; if pid > 0 && is_claude(pid) { kill_tree(Some(pid), x.t("root")); std::thread::sleep(std::time::Duration::from_millis(300)); }
            if !same.contains(&sid) || self.job_busy(&sid) { continue; }   // you already wrote in this chat again
            if crate::core::find_session(&sid).is_none() { continue; }
            let mut b = x.g("body").clone(); self.sync_run_prefs(&sid, &mut b);
            set(&mut b, "text", json!("Hearth was restarted while you were working on this. Continue where you left off."));
            match self.start_job(&b, &sid) {
                Ok(_) => { self.log(&format!("carried on with a chat that was cut off ({sid})")); let _g = self.active_lock.lock().unwrap(); if let Some(mut o) = read_json(&f).filter(|v| v.is_object()) { if o.g(&sid).is_object() { o[&sid]["again"] = json!(x.n("again") + 1.0); write_json_private(&f, &o); } } }
                Err((_, m)) => self.log(&format!("could not carry on with a chat that was cut off: {m}")),
            }
        }
    }

    /// The command for a chat, with the login of your terminal (or your own key when you switched that on).
    fn chat_command(self: &Arc<Self>, claude: &str, args: &[String], cwd: &str, root_launch: bool, want_plan: bool) -> tokio::process::Command {
        let own_key = self.api_key(); let skip = own_key.is_none() && crate::login::skip_key();
        let mut args = args.to_vec();
        if skip { if let Some(i) = args.iter().position(|a| a == "--settings") { if let Some(x) = args[i + 1].strip_suffix(".json").filter(|x| !x.ends_with("-login")).map(|x| format!("{x}-login.json")) { args[i + 1] = x; } } }
        let mut cmd = if root_launch {
            let mut c = crate::util::tcmd("sudo");
            // keys and tokens go through the environment, never on the command line where others on this computer could read them
            let ours: Vec<(String, String)> = std::env::vars().filter(|(k, _)| { let ku = k.to_uppercase(); (ku.starts_with("ANTHROPIC_") || ku.starts_with("CLAUDE_") || ku.starts_with("HTTP_PROXY") || ku.starts_with("HTTPS_PROXY") || ku.starts_with("NO_PROXY")) && !(skip && ku == "ANTHROPIC_API_KEY") && !crate::login::leftover(k) }).collect();
            let secret = |k: &str| { let ku = k.to_uppercase(); ["KEY", "TOKEN", "SECRET"].iter().any(|x| ku.contains(x)) };
            let mut keep: Vec<String> = ours.iter().filter(|(k, _)| secret(k)).map(|(k, _)| k.clone()).collect();
            if own_key.is_some() && !keep.iter().any(|k| k == "ANTHROPIC_API_KEY") { keep.push("ANTHROPIC_API_KEY".into()); }
            c.arg("-n"); if !keep.is_empty() { c.arg(format!("--preserve-env={}", keep.join(","))); }
            c.args(["env", &format!("HOME={}", home().display()), &format!("PATH={}", std::env::var("PATH").unwrap_or_default())]);
            if want_plan { c.arg("CLAUDE_CODE_ENABLE_TODO_TOOLS=1"); }
            for (k, v) in ours.iter().filter(|(k, _)| !secret(k)) { c.arg(format!("{k}={v}")); }
            c.arg(claude).args(&args); c.current_dir(cwd); c
        } else { claude_command(claude, &args, cwd) };
        // big tool output is what fills the context and makes auto-compact thrash: cap it (unless the owner set their own limits)
        for (k, v) in [("BASH_MAX_OUTPUT_LENGTH", "30000"), ("MAX_MCP_OUTPUT_TOKENS", "20000")] { if std::env::var_os(k).is_none() { cmd.env(k, v); } }
        // Claude Code leaves its task list tools (TaskCreate, TaskUpdate) out when it runs without a terminal: the plan needs them
        if want_plan { cmd.env("CLAUDE_CODE_ENABLE_TODO_TOOLS", "1"); }
        if skip { cmd.env("ANTHROPIC_API_KEY", ""); }
        // your own Anthropic API key instead of your Claude account, when you set one and switched it on
        if let Some(k) = own_key { cmd.env("ANTHROPIC_API_KEY", k); }
        cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
        cmd
    }
    /// A try that came to nothing: take what it left behind out of the chat, so the next try does not say everything twice.
    fn forget_try(self: &Arc<Self>, job: &Arc<Job>, was: &Option<(std::path::PathBuf, u64)>) {
        match was {
            Some((f, len)) => { if std::fs::metadata(f).map(|m| m.len() > *len).unwrap_or(false) { if let Ok(h) = std::fs::OpenOptions::new().write(true).open(f) { let _ = h.set_len(*len); } } }
            None => {
                let sid = job.sid(); if sid.is_empty() { return; }
                if let Some(f) = crate::core::find_session(&sid) { let _ = std::fs::remove_file(&f.file); }
                self.jobs.lock().unwrap().remove(&sid); job.st.lock().unwrap().sid.clear();
                let mut st = self.read_stubs(); if st.remove(&sid).is_some() { self.write_stubs(&st); }
            }
        }
    }

    pub fn finish_job(self: &Arc<Self>, job: &Arc<Job>, err: Option<String>, mcp_file: &std::path::Path) {
        if job.st.lock().unwrap().done { return; }
        if let Some(e) = &err { { let mut g = job.st.lock().unwrap(); g.error = true; g.fail_text = e.clone(); } job.emit(json!({"t": "done", "error": true, "text": e})); }
        let plan = { let g = job.st.lock().unwrap(); g.error && !g.stopped && !g.limit_hit && !g.cut && !g.sid.is_empty() }.then(|| self.retry_plan(job)).flatten();
        if let Some(p) = &plan { job.emit(json!({"t": "status", "retryIn": p.1, "text": format!("{} Trying again in {} s ({} of 3)…", p.2, (p.1 as f64 / 1000.0).round(), p.0)})); }
        job.st.lock().unwrap().retry_plan = plan;
        job.emit(json!({"t": "end"}));
        let (cbs, view) = {
            let mut g = job.st.lock().unwrap();
            g.done = true;
            g.listeners.clear();
            drop(g); self.note_active(job, false); let mut g = job.st.lock().unwrap();
            (std::mem::take(&mut g.on_done), JobView { sid: g.sid.clone(), key: job.key.clone(), error: g.error, result_text: g.result_text.clone(), limit_hit: g.limit_hit })
        };
        self.announce_done(job);
        for f in cbs { f(&view); }
        crate::shares::job_done(self, &job.id());
        if job.root_launch { self.owner_fix.lock().unwrap().1 = 0.0; self.fix_ownership("run ended"); }
        self.bump_chats(); crate::agent::kick(self, "job-done");
        let _ = std::fs::remove_file(mcp_file);
        let me = self.clone(); let j = job.clone();
        tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_secs(120)).await; me.jobs.lock().unwrap().retain(|_, v| !Arc::ptr_eq(v, &j)); });
    }

    /// The Stop button: end the run of this chat here, and withdraw an approval it was waiting for.
    pub fn stop_job(self: &Arc<Self>, sid: &str) -> bool {
        if let Some((h, j, n)) = retry_take(sid) { h.abort(); let raw = { let g = j.st.lock().unwrap(); if g.result_text.trim().is_empty() { g.fail_text.clone() } else { g.result_text.clone() } }; self.failed_for_good(&j, &raw, n); }   // Stop: no more tries by itself, the note stays
        let Some(j) = (if sid.is_empty() { None } else { self.job(sid) }) else { return crate::live::stop(sid) };
        if j.is_done() { return crate::live::stop(sid); }
        let jsid = j.sid();
        let reqs: Vec<(String, String)> = self.pending.lock().unwrap().iter().filter(|(_, p)| { let s = p.event.s("session"); s == sid || (!jsid.is_empty() && s == jsid) }).map(|(k, p)| (k.clone(), p.event.s("session"))).collect();
        for (req, s) in reqs { if self.resolve_pending(&req, Value::Null).is_some() { self.publish(json!({"kind": "resolved", "req": req, "session": s})); } }
        j.st.lock().unwrap().stopped = true;
        if crate::live::interrupt(&j, &jsid) { return true; }
        kill_tree(*j.pid.lock().unwrap(), j.root_launch);
        true
    }

    /// The milestone message: always sent; the phone rings only if you asked for a call.
    fn announce_done(self: &Arc<Self>, job: &Arc<Job>) {
        let (sid, limit, err, text, result) = { let g = job.st.lock().unwrap(); (g.sid.clone(), g.limit_hit, g.error, g.text.clone(), g.result_text.clone()) };
        if sid.is_empty() || job.st.lock().unwrap().stopped { return; }   // you stopped it yourself: nothing to tell
        if limit { self.on_limit(job); return; }
        if job.st.lock().unwrap().cut {   // no message to you: it goes on in a moment
            let n = job.resume_body.n("cont"); let me = self.clone(); let b = merge(&job.resume_body, &json!({"cont": n + 1.0, "text": "The connection was lost for a moment. Continue where you left off.", "prompt": job.st.lock().unwrap().prompt, "autoRetry": job.st.lock().unwrap().auto_retry}));
            self.log("the connection to Claude broke off, carrying on in a moment");
            let wait = std::env::var("HEARTH_CUT_WAIT_MS").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or([4_000, 20_000, 60_000][(n as usize).min(2)]);
            tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(wait)).await; if me.job_busy(&sid) { return; } let r = tokio::task::block_in_place(|| me.start_job(&b, &sid)); if let Err((_, m)) = r { me.log(&format!("carrying on: {m}")); } });
            return;
        }
        if thrash_re().is_match(&format!("{text}\n{result}")) && self.fresh_start(job, &sid) { return; }
        let prefs = self.get_prefs(&sid);
        let base = self.base_for(&sid, &job.cwd);
        let plan = job.st.lock().unwrap().retry_plan.take();
        if let Some(p) = plan { self.schedule_retry(job, &sid, p); return; }   // no message to you: it is tried again in a moment
        if err { let (raw, n) = { let g = job.st.lock().unwrap(); (if g.result_text.trim().is_empty() { g.fail_text.clone() } else { g.result_text.clone() }, g.auto_retry) }; self.failed_for_good(job, &raw, n); return; }
        if !prefs.g("lastError").is_null() { self.set_prefs(&sid, json!({"lastError": null})); }   // an answer came: the note of the last error goes
        let seconds = ((now_ms() - job.started) / 1000.0).round();
        // the answer itself (not every word on the way to it), from its beginning, without the marks of its layout
        let body = if result.trim().is_empty() { text.trim().to_string() } else { result };
        let txt = format!("{}{}", if err { "Something went wrong. " } else { "" }, in_short(&body, 220));
        let call = prefs.s("call");
        self.publish(merge(&base, &json!({"kind": if err { "error" } else { "done" }, "call": if call != "off" && !err { true } else { call == "attention" }, "text": txt.trim(), "seconds": seconds})));
        if call == "done" { self.set_prefs(&sid, json!({"call": "off"})); }
    }

    /// A run that ended in an error: should it be tried again by itself (a passing error: overloaded, 5xx, the connection, Claude died), and when?
    /// (n, wait ms, plain reason, the text to send). Up to 3 tries, after 15 s, 1 min, 3 min.
    fn retry_plan(&self, job: &Arc<Job>) -> Option<(u32, u64, String, String)> {
        let g = job.st.lock().unwrap();
        let raw = if g.result_text.trim().is_empty() { g.fail_text.clone() } else { g.result_text.clone() };
        let n = g.auto_retry;
        if g.auth_fail || !g.by.is_empty() || n >= 3 || !(passing_re().is_match(&raw) || died_re().is_match(&raw)) { return None; }
        let wait = std::env::var("HEARTH_RETRY_WAIT_MS").ok().and_then(|v| v.parse::<u64>().ok()).unwrap_or([15_000, 60_000, 180_000][n as usize]);
        let text = if started_work(&g) || g.prompt.trim().is_empty() { "Go on where you stopped.".to_string() } else { g.prompt.clone() };
        Some((n + 1, wait, plain_reason(&raw, g.auth_fail), text))
    }
    fn schedule_retry(self: &Arc<Self>, job: &Arc<Job>, sid: &str, plan: (u32, u64, String, String)) {
        let (n, wait, reason, text) = plan;
        self.log(&format!("run ended with an error ({reason}), trying again in {} s ({n} of 3)", wait / 1000));
        let me = self.clone(); let sid2 = sid.to_string(); let b0 = job.resume_body.clone(); let prompt = job.st.lock().unwrap().prompt.clone(); let j = job.clone();
        let h = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(wait)).await;
            retry_take(&sid2);
            if me.job_busy(&sid2) { return; }   // you already wrote again
            let mut b = merge(&b0, &json!({"autoRetry": n, "text": text, "prompt": prompt, "oneOff": true}));   // (cont stays: what carried on by itself does not start over)
            me.sync_run_prefs(&sid2, &mut b);
            if let Err((_, m)) = tokio::task::block_in_place(|| me.start_job(&b, &sid2)) { me.log(&format!("trying again: {m}")); me.failed_for_good(&j, &m, n); }
        });
        retry_put(sid, (h, job.clone(), n - 1));
    }
    /// It still fails, or it is not an error that passes: a note that stays at the end of the chat, and a message to you.
    fn failed_for_good(self: &Arc<Self>, job: &Arc<Job>, raw: &str, retries: u32) {
        let sid = job.sid(); if sid.is_empty() { return; }
        let (auth, prompt, run) = { let g = job.st.lock().unwrap(); (g.auth_fail, g.prompt.clone(), json!({"noRoot": job.resume_body.t("noRoot"), "limited": job.resume_body.t("limited"), "by": g.by, "byReq": g.by_req, "byMember": g.by_member})) };
        let detail = clip(raw, 2000); let text = plain_reason(&detail, auth);
        // "run": who it ran for and how, so Try again runs it the same way (a member of a shared chat, a limited key)
        self.set_prefs(&sid, json!({"lastError": {"type": "error", "text": text, "detail": detail, "at": now_i(), "retries": retries, "prompt": prompt}, "_lastErrorRun": run}));   // (keys with "_" stay on the server)
        let base = self.base_for(&sid, &job.cwd); let call = self.get_prefs(&sid).s("call");
        self.publish(merge(&base, &json!({"kind": "error", "call": call == "attention", "text": clip(&format!("Claude stopped in {}: {text}", base.s("title")), 240), "seconds": ((now_ms() - job.started) / 1000.0).round()})));
    }
    /// POST /sessions/:id/retry: the message that failed, once more. Err: (code, why).
    pub fn retry_failed(self: &Arc<Self>, sid: &str, b: &Value) -> Result<Arc<Job>, (u16, String)> {
        let le = self.get_prefs(sid).g("lastError").clone();
        if !le.is_object() || le.s("prompt").is_empty() { return Err((404, "There is nothing to try again in this chat.".into())); }
        if self.job_busy(sid) { return Err((409, "Claude is still working on this chat".into())); }
        if let Some(w) = retry_take(sid) { w.0.abort(); }
        let run = self.get_prefs(sid).g("_lastErrorRun").clone();
        let mut b2 = json!({"text": le.s("prompt"), "noRoot": run.t("noRoot"), "limited": run.t("limited")});
        for k in ["mode", "model", "effort", "ultra", "delegate"] { if let Some(v) = b.get(k) { set(&mut b2, k, v.clone()); } }
        self.sync_run_prefs(sid, &mut b2);
        let job = self.start_job(&b2, sid).map(|s| s.job)?;
        if !run.s("by").is_empty() { let mut g = job.st.lock().unwrap(); g.by = run.s("by"); g.by_req = run.s("byReq"); g.by_member = run.s("byMember"); }
        Ok(job)
    }

    /// Auto-compact gave up (the chat fills its context again right after every compact): the chat cannot go on.
    /// Start a fresh chat in the same folder with a short hand-over (what was asked, where it got to), and say so.
    /// Not for a chat that is itself such a fresh start, so this can never loop.
    fn fresh_start(self: &Arc<Self>, job: &Arc<Job>, sid: &str) -> bool {
        if job.resume_body.t("fresh") || self.get_prefs(sid).t("freshFrom") { return false; }
        let msgs = arr(&crate::core::messages_sid(sid, 60));
        let asked: Vec<String> = msgs.iter().filter(|m| m.s("role") == "user" && !m.s("text").trim().is_empty()).map(|m| m.s("text")).collect();
        let first = asked.first().cloned().unwrap_or_default(); let last = asked.last().cloned().unwrap_or_default();
        let said = msgs.iter().rev().find(|m| m.s("role") == "assistant" && !m.s("text").trim().is_empty()).map(|m| m.s("text")).unwrap_or_default();
        let cut = |s: &str, n: usize| -> String { let c: Vec<char> = s.chars().collect(); if c.len() <= n { s.to_string() } else { format!("{}…", c[..n].iter().collect::<String>()) } };
        let mut text = format!("Continue the work of an earlier chat in this folder. That chat had to stop: its context kept filling up right after every compact, almost always because a file or a command output was far too large.\n\nWhat was asked at the start:\n{}\n", cut(&first, 2500));
        if last != first && !last.is_empty() { text.push_str(&format!("\nThe last request:\n{}\n", cut(&last, 2500))); }
        if !said.is_empty() { text.push_str(&format!("\nThe last thing Claude said there:\n{}\n", cut(&said, 2000))); }
        text.push_str("\nFirst check what is already done (git status / git diff, the files involved), then finish the rest. Never read a large file or log whole: use offset/limit, grep, head or tail, and keep command output short.");
        let body = merge(&job.resume_body, &json!({"text": text, "cwd": job.cwd, "fresh": true}));
        match self.start_job(&body, "new") {
            Ok(_) => {
                let key = self.jobs.lock().unwrap().iter().filter(|(k, j)| k.starts_with("new-") && j.cwd == job.cwd && !j.is_done()).max_by(|a, b| a.1.started.partial_cmp(&b.1.started).unwrap()).map(|(k, _)| k.clone());
                if let Some(k) = key { if let Some(j) = self.job(&k) { let me = self.clone(); j.on_done(Box::new(move |v: &JobView| { if !v.sid.is_empty() { me.set_prefs(&v.sid, json!({"freshFrom": true})); } })); } }
                let base = self.base_for(sid, &job.cwd);
                self.publish(merge(&base, &json!({"kind": "done", "call": false, "text": "The chat's context was full and could not be compacted any more. Hearth started a fresh chat in the same folder that picks up the work."})));
                self.log("auto-compact thrashed: started a fresh chat to continue"); true
            }
            Err((_, m)) => { self.log(&format!("fresh start after auto-compact failed: {m}")); false }
        }
    }

    fn limit_reset_at(&self, job: &Arc<Job>) -> f64 {
        let now = now_ms();
        let lr = job.st.lock().unwrap().limit_reset; if lr > 0.0 { return lr; }
        let u = self.usage.lock().unwrap().clone();
        let full: Vec<f64> = ["session", "week"].iter().map(|k| u.g(k).clone()).filter(|w| w.n("pct") >= 99.0 && w.n("resetsAt") > now).map(|w| w.n("resetsAt")).collect();
        if full.is_empty() { now + 10.0 * 60000.0 } else { full.into_iter().fold(0.0, f64::max) }
    }
    pub fn resume_after_limit(self: &Arc<Self>, sid: &str, body: Value, at: f64) {
        if let Some((_, h)) = self.limit_waits.lock().unwrap().remove(sid) { h.abort(); }
        let buf = std::env::var("HEARTH_LIMIT_BUFFER_MS").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(20000.0);
        let wait = (if buf > 1000.0 { 5000.0f64 } else { 200.0 }).max(at - now_ms() + buf).min(2147000000.0);
        let me = self.clone(); let sid2 = sid.to_string();
        let h = tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(wait as u64)).await;
            me.limit_waits.lock().unwrap().remove(&sid2);
            if me.job_busy(&sid2) { return; }
            let u = me.usage.lock().unwrap().clone();
            let w: Vec<f64> = [u.g("session").clone(), u.g("week").clone()].iter().filter(|x| x.n("pct") >= 99.0 && x.n("resetsAt") > now_ms()).map(|x| x.n("resetsAt")).collect();
            if !w.is_empty() { me.resume_after_limit(&sid2, body, w.into_iter().fold(0.0, f64::max)); return; }   // still full: wait for the next reset
            let b = merge(&body, &json!({"text": "Your usage limit has reset. Please continue where you left off."}));
            if let Err((_, m)) = me.start_job(&b, &sid2) { me.log(&format!("resume after limit: {m}")); }
        });
        self.limit_waits.lock().unwrap().insert(sid.to_string(), (at, h));
    }
    fn on_limit(self: &Arc<Self>, job: &Arc<Job>) {
        let sid = job.sid(); let base = self.base_for(&sid, &job.cwd); let at = self.limit_reset_at(job);
        let when = { use chrono::TimeZone; let d0 = chrono::Local.timestamp_millis_opt(at as i64).single().unwrap_or_else(chrono::Local::now); let today = chrono::Local::now().date_naive() == d0.date_naive(); format!("{}{}", d0.format("%H:%M"), if today { String::new() } else { format!(" {}", d0.format("%a")) }) };
        let body = job.resume_body.clone();
        {
            let mut wfs = self.workflows.lock().unwrap();
            if let Some(w) = wfs.get_mut(&sid) { if w.s("state") == "running" { set(w, "waitUntil", num(at + 20000.0)); drop(wfs); self.save_wf(); self.wf_event(&sid, &format!("Usage limit reached. The workflow carries on by itself when usage is back ({when}).")); return; } }
        }
        if self.read_cfg().get("autoContinue") == Some(&Value::Bool(true)) {
            self.resume_after_limit(&sid, body, at);
            self.publish(merge(&base, &json!({"kind": "limit", "auto": true, "resetsAt": num(at), "call": false, "text": format!("Hearth continues by itself when your usage is back ({when}).")})));
            return;
        }
        let req = rand_hex(4);
        let ev = merge(&base, &json!({"kind": "limit", "req": req, "resetsAt": num(at), "call": false, "text": format!("Continue when your usage is back ({when})?")}));
        let me = self.clone(); let sid2 = sid.clone();
        self.add_pending(&req, ev.clone(), Box::new(move |b: Value| { if b.as_str() == Some("continue") { me.resume_after_limit(&sid2, body, at); } }));
        self.publish(ev);
    }

    // ───────── Claude's login is renewed early, one run at a time ─────────
    pub async fn keep_login(self: &Arc<Self>, force: bool) {
        let cred = home().join(".claude").join(".credentials.json");
        let Some(o) = read_json(&cred) else { return };
        let exp = o.g("claudeAiOauth").n("expiresAt");
        { let mut k = self.keeping.lock().unwrap(); if *k { return; } if !force && exp - now_ms() > 40.0 * 60000.0 { return; } *k = true; }
        *self.last_check.lock().unwrap() = 0.0;
        let _ = self.check_usage().await;
        *self.keeping.lock().unwrap() = false;
    }

    // ───────── routines ─────────
    pub fn run_routine(self: &Arc<Self>, r: &Value, why: &str) -> Result<Value, String> {
        let rid = r.s("id");
        if self.jobs.lock().unwrap().values().any(|j| !j.is_done() && j.st.lock().unwrap().routine == rid) { return Err("It is still running.".into()); }
        let text = format!("{}\n\n(This is the routine \"{}\", started {}. Work on your own, do not ask questions, and finish with a short summary of what you found or did.)", r.s("goal"), r.s("name"), why);
        let mut b = json!({"text": text, "mode": r.g("mode"), "kind": "code"}); if !r.s("cwd").is_empty() { set(&mut b, "cwd", json!(r.s("cwd"))); }
        let res = self.start_job(&b, "new");
        let run_id = rand_hex(4);
        let run = json!({"id": run_id, "routine": rid, "name": r.s("name"), "at": now_i(), "why": why, "status": if res.is_err() { "failed" } else { "running" }, "summary": match &res { Err((_, m)) => if m.is_empty() { "Could not start".into() } else { m.clone() }, Ok(_) => String::new() }, "session": ""});
        let mut runs = self.read_runs(); runs.insert(0, run.clone()); self.save_runs(&runs);
        let mut all = self.read_routines(); if let Some(m) = all.iter_mut().find(|x| x.s("id") == rid) { set(m, "lastRun", json!(now_i())); self.save_routines(&all); }
        let started = res.map_err(|(_, m)| if m.is_empty() { "Could not start".to_string() } else { m })?;
        started.job.st.lock().unwrap().routine = rid;
        let me = self.clone(); let rid2 = run_id.clone();
        started.job.on_done(Box::new(move |j: &JobView| {
            let mut l = me.read_runs();
            if let Some(x) = l.iter_mut().find(|x| x.s("id") == rid2) {
                set(x, "status", json!(if j.error { "failed" } else { "done" })); set(x, "session", json!(j.sid));
                set(x, "summary", json!(clip(&j.result_text.split_whitespace().collect::<Vec<_>>().join(" "), 600))); set(x, "doneAt", json!(now_i()));
                me.save_runs(&l);
            }
        }));
        Ok(run)
    }
    pub fn clean_routine(&self, x: &Value, old: &Value) -> Result<Value, String> {
        let pick = |k: &str| if x.get(k).is_some() && !x.g(k).is_null() { vstr(x.g(k)) } else { old.s(k) };
        let name = clip(pick("name").trim(), 60); let goal = clip(pick("goal").trim(), 4000);
        if name.is_empty() || goal.is_empty() { return Err("A routine needs a name and a goal.".into()); }
        let sch = if x.g("schedule").is_object() { x.g("schedule").clone() } else if old.g("schedule").is_object() { old.g("schedule").clone() } else { json!({"type": "daily", "at": "09:00"}) };
        let min: f64 = if std::env::var("HEARTH_TEST").is_ok() { 0.005 } else { 15.0 };
        let schedule = if sch.s("type") == "interval" { let m = sch.n("minutes"); json!({"type": "interval", "minutes": num(min.max((7.0 * 1440.0f64).min(if m == 0.0 { 60.0 } else { m })))}) }
            else { let at = vstr(sch.g("at")); let ok = regex::Regex::new(r"^\d{1,2}:\d{2}$").unwrap().is_match(&at); json!({"type": "daily", "at": if ok { at } else { "09:00".into() }}) };
        let cwd = if x.get("cwd").is_some() { vstr(x.g("cwd")) } else if !old.s("cwd").is_empty() { old.s("cwd") } else { self.root.clone().unwrap_or_default() };
        if !cwd.is_empty() && !self.ok_dir(&cwd) { return Err("That folder is outside the projects folder.".into()); }
        let mode = if ["plan", "acceptEdits", "auto"].contains(&x.s("mode").as_str()) { x.s("mode") } else if !old.s("mode").is_empty() { old.s("mode") } else { "plan".into() };
        Ok(json!({"id": if old.s("id").is_empty() { rand_hex(4) } else { old.s("id") }, "name": name, "goal": goal, "cwd": cwd, "schedule": schedule, "mode": mode,
            "enabled": if x.get("enabled").is_some() { x.t("enabled") } else { old.get("enabled") != Some(&Value::Bool(false)) }, "lastRun": num(old.n("lastRun")), "createdAt": if old.n("createdAt") > 0.0 { num(old.n("createdAt")) } else { json!(now_i()) }}))
    }
    pub fn routine_due(r: &Value, now: f64) -> bool {
        if !r.t("enabled") { return false; }
        let s = r.g("schedule");
        if s.s("type") == "interval" { return now - r.n("lastRun") >= s.n("minutes") * 60000.0; }
        let at = s.s("at"); let mut hm = at.split(':').map(|x| x.parse::<u32>().unwrap_or(0));
        let (h, m) = (hm.next().unwrap_or(9), hm.next().unwrap_or(0));
        use chrono::TimeZone;
        let d = chrono::Local.timestamp_millis_opt(now as i64).single().unwrap_or_else(chrono::Local::now);
        let due = d.date_naive().and_hms_opt(h.min(23), m.min(59), 0).and_then(|x| chrono::Local.from_local_datetime(&x).earliest()).map(|x| x.timestamp_millis() as f64).unwrap_or(f64::MAX);
        now >= due && r.n("lastRun") < due
    }

    // ───────── workflows: a chat that keeps working through steps ─────────
    pub fn wf_min() -> f64 { std::env::var("HEARTH_WF_MINUTE_MS").ok().and_then(|v| v.parse().ok()).unwrap_or(60000.0) }
    pub fn wf_view(&self, sid: &str) -> Value {
        let wfs = self.workflows.lock().unwrap();
        let Some(w) = wfs.get(sid) else { return json!({"state": "none", "steps": []}) };
        let idx = w.n("idx") as usize; let steps = arr(w.g("steps")); let step = steps.get(idx).cloned();
        let left = step.as_ref().filter(|s| s.n("minutes") > 0.0).map(|s| ((w.n("stepStart") + s.n("minutes") * Self::wf_min() - now_ms()) / Self::wf_min()).round().max(0.0));
        json!({"state": w.s("state"), "steps": steps, "idx": idx, "auto": w.t("auto"), "step": step.as_ref().map(|s| json!(s.s("name"))).unwrap_or(Value::Null),
            "minutesLeft": if w.s("state") == "running" { left.map(num).unwrap_or(Value::Null) } else { Value::Null }, "stepStart": w.g("stepStart"), "note": w.s("note"), "waitUntil": num(w.n("waitUntil"))})
    }
    pub fn wf_event(self: &Arc<Self>, sid: &str, text: &str) { let b = self.base_for(sid, ""); self.publish(merge(&b, &json!({"kind": "done", "call": false, "text": text, "seconds": 0}))); }
    fn wf_prompt(w: &Value, first: bool) -> String {
        let steps = arr(w.g("steps")); let idx = w.n("idx") as usize; let step = &steps[idx];
        let (n, total) = (idx + 1, steps.len());
        let left = if step.n("minutes") > 0.0 { ((w.n("stepStart") + step.n("minutes") * Self::wf_min() - now_ms()) / Self::wf_min()).round().max(1.0) } else { 0.0 };
        let head = format!("Workflow, step {n} of {total}: \"{}\".{}", step.s("name"), if first && n > 1 { format!(" The step before it (\"{}\") is done; build on what you found.", steps[n - 2].s("name")) } else { String::new() });
        let time = if step.n("minutes") > 0.0 { format!("{} Keep working the whole time: do not stop early, do not ask me questions unless you are really stuck, and when you run out of obvious things, look deeper.", if first { format!(" You have {} minutes for this step.", step.n("minutes")) } else { format!(" About {} minutes of this step are left.", left) }) } else { " Work until it is done.".into() };
        format!("{head}{time}\n\n{}{}", if first { "" } else { "Carry on where you left off. " }, step.s("prompt"))
    }
    fn wf_advance(self: &Arc<Self>, sid: &str) {
        let msg = {
            let mut wfs = self.workflows.lock().unwrap();
            let Some(w) = wfs.get_mut(sid) else { return };
            let n = arr(w.g("steps")).len();
            let idx = w.n("idx") as usize + 1;
            set(w, "stepStart", json!(now_i())); set(w, "ranOnce", json!(false)); set(w, "fails", json!(0));
            if idx >= n { set(w, "state", json!("done")); set(w, "idx", json!(n - 1)); format!("Workflow finished: all {n} step(s) done.") }
            else { set(w, "idx", json!(idx)); format!("Workflow: next step {} of {}, \"{}\".", idx + 1, n, arr(w.g("steps"))[idx].s("name")) }
        };
        self.wf_event(sid, &msg); self.save_wf();
    }
    pub fn wf_tick(self: &Arc<Self>, sid: &str) {
        let Some(w) = self.workflows.lock().unwrap().get(sid).cloned() else { return };
        if w.s("state") != "running" || self.job_busy(sid) { return; }
        if self.limit_waits.lock().unwrap().contains_key(sid) || now_ms() < w.n("waitUntil") { return; }
        let step = arr(w.g("steps"))[w.n("idx") as usize].clone();
        let over = if step.n("minutes") > 0.0 { now_ms() - w.n("stepStart") >= step.n("minutes") * Self::wf_min() } else { w.t("ranOnce") };
        if over { self.wf_advance(sid); if self.workflows.lock().unwrap().get(sid).map(|w| w.s("state") != "running").unwrap_or(true) { return; } }
        let w = self.workflows.lock().unwrap().get(sid).cloned().unwrap_or_default();
        let first = !w.t("ranOnce");
        let auto = if w.t("auto") && self.bypass_ok() { "bypassPermissions" } else { "acceptEdits" };
        let r = self.start_job(&json!({"text": Self::wf_prompt(&w, first), "mode": auto}), sid);
        match r {
            Err((_, m)) => {
                let paused = { let mut wfs = self.workflows.lock().unwrap(); let Some(w) = wfs.get_mut(sid) else { return }; let f = w.n("fails") + 1.0; set(w, "fails", num(f)); set(w, "note", json!(m)); if f >= 3.0 { set(w, "state", json!("paused")); true } else { false } };
                if paused { self.wf_event(sid, &format!("Workflow paused: {m}")); }
                self.save_wf();
            }
            Ok(s) => {
                { let mut wfs = self.workflows.lock().unwrap(); if let Some(w) = wfs.get_mut(sid) { set(w, "ranOnce", json!(true)); set(w, "note", json!("")); } }
                self.save_wf();
                let me = self.clone(); let sid2 = sid.to_string();
                s.job.on_done(Box::new(move |j: &JobView| {
                    let mut ev = None;
                    { let mut wfs = me.workflows.lock().unwrap(); if let Some(w) = wfs.get_mut(&sid2) {
                        if j.error && !j.limit_hit { let f = w.n("fails") + 1.0; set(w, "fails", num(f)); let note = clip(if j.result_text.is_empty() { "The run stopped with an error." } else { &j.result_text }, 200); set(w, "note", json!(note)); if f >= 3.0 { set(w, "state", json!("paused")); ev = Some(format!("Workflow paused after 3 failed runs: {note}")); } }
                        else if !j.error { set(w, "fails", json!(0)); }
                    } }
                    if let Some(e) = ev { me.wf_event(&sid2, &e); }
                    me.save_wf();
                    let me2 = me.clone(); tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_secs(3)).await; me2.wf_tick(&sid2); });
                }));
            }
        }
    }
    pub fn wf_set(self: &Arc<Self>, sid: &str, b: &Value) -> (u16, Value) {
        let action = b.s("action");
        if !action.is_empty() {
            let Some(w) = self.workflows.lock().unwrap().get(sid).cloned() else { return (404, json!({"error": "No workflow in this chat."})) };
            let state = w.s("state");
            let later = |me: &Arc<Self>, sid: &str| { let me = me.clone(); let s = sid.to_string(); tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(200)).await; me.wf_tick(&s); }); };
            if action == "pause" && state == "running" { self.workflows.lock().unwrap().get_mut(sid).map(|w| set(w, "state", json!("paused"))); self.wf_event(sid, "Workflow paused."); }
            else if action == "resume" && state == "paused" { self.workflows.lock().unwrap().get_mut(sid).map(|w| { set(w, "state", json!("running")); set(w, "fails", json!(0)); set(w, "waitUntil", json!(0)); }); later(self, sid); }
            else if action == "stop" { self.workflows.lock().unwrap().remove(sid); if self.job_busy(sid) { self.stop_job(sid); } }
            else if action == "skip" && state != "done" { self.wf_advance(sid); if self.workflows.lock().unwrap().get(sid).map(|w| w.s("state") == "running").unwrap_or(false) { later(self, sid); } }
            else { return (409, json!({"error": format!("That does not fit the workflow state ({state}).")})); }
            self.save_wf(); return (200, self.wf_view(sid));
        }
        let steps: Vec<Value> = arr(b.g("steps")).iter().take(10).enumerate().map(|(i, x)| {
            let nm = clip(vstr(x.g("name")).trim(), 60);
            json!({"name": if nm.is_empty() { format!("Step {}", i + 1) } else { nm }, "prompt": clip(vstr(x.g("prompt")).trim(), 4000), "minutes": num(x.n("minutes").round().clamp(0.0, 1440.0))})
        }).filter(|x| !x.s("prompt").is_empty()).collect();
        if steps.is_empty() { return (400, json!({"error": "Add at least one step with something to do."})); }
        if crate::core::find_session(sid).is_none() { return (404, json!({"error": "Send a first message in the chat before starting a workflow."})); }
        if self.job_busy(sid) { return (409, json!({"error": "Claude is working on this chat right now. Start the workflow when it has finished, or stop it first."})); }
        let n = steps.len();
        self.workflows.lock().unwrap().insert(sid.into(), json!({"steps": steps, "idx": 0, "state": "running", "stepStart": now_i(), "ranOnce": false, "auto": b.get("auto") == Some(&Value::Bool(true)) && self.bypass_ok(), "fails": 0, "note": ""}));
        self.save_wf(); self.wf_event(sid, &format!("Workflow started: {n} step(s)."));
        let me = self.clone(); let s = sid.to_string(); tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(200)).await; me.wf_tick(&s); });
        (200, merge(&self.wf_view(sid), &json!({"autoBlocked": b.get("auto") == Some(&Value::Bool(true)) && !self.bypass_ok()})))
    }
}

/// Ends a process (and force-ends it after 4 seconds if it does not go).
pub fn kill_tree(pid: Option<u32>, via_sudo: bool) {
    let Some(pid) = pid else { return };
    #[cfg(unix)]
    unsafe { libc::kill(pid as i32, libc::SIGTERM); }
    #[cfg(windows)]
    { let _ = crate::util::cmd("taskkill").args(["/pid", &pid.to_string(), "/T", "/F"]).output(); }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        #[cfg(unix)]
        {
            if via_sudo { let _ = crate::util::cmd("sudo").args(["-n", "pkill", "-KILL", "-P", &pid.to_string()]).output(); }
            unsafe { if libc::kill(pid as i32, 0) == 0 { libc::kill(pid as i32, libc::SIGKILL); } }
        }
    });
}

/// Runs Claude once without a session or with a copy of one (side questions, API calls). Returns (text, inTok, outTok) or (code, error).
pub async fn run_once(claude: &str, args: Vec<String>, cwd: &str, stdin: String, timeout_ms: u64, too_long: &str) -> Result<Value, (u16, String)> {
    let mut cmd = claude_command(claude, &args, cwd);
    cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| (500, format!("Could not start Claude: {e}")))?;
    if let Some(mut si) = child.stdin.take() { tokio::spawn(async move { let _ = si.write_all(stdin.as_bytes()).await; let _ = si.shutdown().await; }); }
    match tokio::time::timeout(std::time::Duration::from_millis(timeout_ms), child.wait_with_output()).await {
        Err(_) => Err((504, too_long.to_string())),
        Ok(Err(e)) => Err((500, format!("Could not start Claude: {e}"))),
        Ok(Ok(o)) => {
            let out = String::from_utf8_lossy(&o.stdout).to_string();
            match serde_json::from_str::<Value>(&out) {
                Ok(j) => Ok(j),
                Err(_) => Err((502, clip(&{ let e = String::from_utf8_lossy(&o.stderr).to_string(); if !e.is_empty() { e } else if !out.is_empty() { out } else { "Claude gave no answer.".into() } }, 300))),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn errors_in_plain_words() {
        assert_eq!(super::plain_reason(r#"API Error: 400 {"type":"error","error":{"type":"invalid_request_error","message":"prompt is too long: 210000 tokens > 200000 maximum"}}"#, false), "Claude refused the request (400): prompt is too long: 210000 tokens > 200000 maximum");
        assert_eq!(super::plain_reason("API Error: 500 {\"type\":\"api_error\",\"message\":\"Internal server error\"}", false), "Claude's servers had a problem.");
        assert_eq!(super::plain_reason("Prompt is too long", false), "Prompt is too long");
        assert_eq!(super::plain_reason("API Error: 413", false), "Claude refused the request (413).");
    }
    #[test]
    fn a_notification_is_the_answer_in_plain_words() {
        assert_eq!(super::in_short("## Done\n\nI added **the box** in `a.js`.\n\n```js\nlet a = 1;\n```\n- it works", 220), "Done. I added the box in a.js. it works.");
        let long = super::in_short(&"word ".repeat(100), 40); assert!(long.ends_with('…') && long.chars().count() <= 41, "{long}");
    }
}
