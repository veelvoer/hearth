//! A Claude that is still there after its answer. Claude Code reads messages from its input while it works, and stays open while something it
//! started in the background (a dev server, a watch) is alive. So: what you say during the work goes in at once, an answer counts as finished
//! when it is finished, and your next message goes into the same session, next to what still runs.
use crate::jobs::{kill_tree, Job};
use crate::relay::*;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use tokio::io::AsyncWriteExt;
use tokio::sync::mpsc::UnboundedSender;

/// How a turn is run: the mode, the model, the effort and Ultracode.
#[derive(Clone, PartialEq, Default)]
pub struct How { pub mode: String, pub model: String, pub effort: String, pub ultra: bool,
    /// Everything else it was started with (your notes, the tools of this chat, the login): when that changed, a new Claude is needed.
    pub sig: String }
/// After an answer Claude stays ready for this long: your next message then starts seconds sooner. At most two at a time, and only with memory to spare.
const WARM_S: u64 = 300;
const WARM_MAX: usize = 2;
pub fn room() -> bool {
    if std::env::var_os("HEARTH_NO_WARM").is_some() { return false; }
    let Ok(t) = std::fs::read_to_string("/proc/meminfo") else { return cfg!(any(windows, target_os = "macos")) };
    t.lines().find_map(|l| l.strip_prefix("MemAvailable:")).and_then(|v| v.trim().split(' ').next().and_then(|n| n.parse::<u64>().ok())).map(|kb| kb > 2_000_000).unwrap_or(false)
}
fn size_of(sid: &str) -> u64 { crate::core::find_session(sid).and_then(|f| std::fs::metadata(&f.file).ok()).map(|m| m.len()).unwrap_or(0) }

pub struct Live {
    key: String,                                  // the name under which this Claude asks for permission
    pub root: bool,
    cur: Mutex<Arc<Job>>,
    input: Mutex<Option<UnboundedSender<String>>>,   // None: its input is closed, it ends when it is done
    unread: Mutex<HashMap<String, String>>,       // messages it has not read yet: a word during the work, or nothing for the one that starts a turn
    tasks: Mutex<Vec<String>>,                    // what runs in the background, in words
    wakes: AtomicBool,                            // it asked to be woken up later
    turns: AtomicU32,
    how: Mutex<How>,
    text: Mutex<String>,                          // your last message, for a second try
    size: Mutex<Option<u64>>,                     // the chat file as it left it: another size means someone else went on with the chat
    guarded: AtomicBool,                          // the guard found hidden orders; stays while agents it started work on
    model_off: AtomicU32,                         // how often in a row it answered on another model than the chat asked for
}

static LIVES: Mutex<Option<HashMap<String, Arc<Live>>>> = Mutex::new(None);
fn lives<R>(f: impl FnOnce(&mut HashMap<String, Arc<Live>>) -> R) -> R { f(LIVES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new)) }
fn find(sid: &str) -> Option<Arc<Live>> { if sid.is_empty() { return None; } lives(|m| m.get(sid).cloned()) }

/// From this version Claude Code says what runs in the background and confirms what it read.
const SINCE: (u32, u32, u32) = (2, 1, 260);
pub fn new_enough(v: &str) -> bool {
    let mut p = v.trim().split(|c: char| !c.is_ascii_digit()).map(|x| x.parse::<u32>().unwrap_or(0));
    (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0)) >= SINCE
}
/// Can this Claude do it? Asked once per installed version.
pub fn can(claude: &str) -> bool {
    if std::env::var("FLATPAK_ID").is_ok() || std::env::var_os("HEARTH_NO_LIVE").is_some() || (std::env::var_os("HEARTH_TEST").is_some() && std::env::var_os("HEARTH_LIVE").is_none()) { return false; }
    static KNOWN: Mutex<Option<(String, Option<std::time::SystemTime>, bool)>> = Mutex::new(None);
    let at = std::fs::metadata(claude).and_then(|m| m.modified()).ok();
    if let Some((c, t, ok)) = &*KNOWN.lock().unwrap() { if c == claude && *t == at { return *ok; } }
    let mut c = crate::jobs::claude_command(claude, &["--version".to_string()], ".");
    let Ok(mut p) = c.as_std_mut().stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).spawn() else { return false };
    let t0 = std::time::Instant::now();   // one that does not answer must not hold up your message
    let done = loop { match p.try_wait() { Ok(Some(s)) => break s.success(), Ok(None) if t0.elapsed().as_secs() < 5 => std::thread::sleep(std::time::Duration::from_millis(20)), _ => { let _ = p.kill(); let _ = p.wait(); break false; } } };
    let mut said = String::new(); if done { if let Some(mut o) = p.stdout.take() { let _ = std::io::Read::read_to_string(&mut o, &mut said); } }
    let ok = done && new_enough(&said);
    *KNOWN.lock().unwrap() = Some((claude.to_string(), at, ok)); ok
}

fn line(v: Value) -> String { format!("{v}\n") }
fn control(r: Value) -> String { line(json!({"type": "control_request", "request_id": uuid4(), "request": r})) }

impl Live {
    pub fn new(job: &Arc<Job>, how: How) -> Arc<Live> {
        Arc::new(Live { key: job.key.clone(), root: job.root_launch, cur: Mutex::new(job.clone()), input: Mutex::new(None), unread: Default::default(), tasks: Default::default(), wakes: AtomicBool::new(false), turns: AtomicU32::new(0), how: Mutex::new(how), text: Default::default(), size: Mutex::new(None), guarded: AtomicBool::new(false), model_off: AtomicU32::new(0) })
    }
    /// The run this Claude works on now (or did last).
    pub fn cur(&self) -> Arc<Job> { self.cur.lock().unwrap().clone() }
    pub fn first_turn(&self) -> bool { self.turns.load(SeqCst) <= 1 }
    fn say(&self, tx: &UnboundedSender<String>, text: &str, during: bool) -> bool {
        let id = uuid4(); self.unread.lock().unwrap().insert(id.clone(), if during { text.to_string() } else { String::new() });
        tx.send(line(json!({"type": "user", "uuid": id, "parent_tool_use_id": null, "message": {"role": "user", "content": text}}))).is_ok()
    }
    /// Claude has just been started: its first message, and a way in for the next ones.
    pub fn begin(self: &Arc<Self>, mut stdin: tokio::process::ChildStdin, text: &str) {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
        self.unread.lock().unwrap().clear(); self.tasks.lock().unwrap().clear(); self.wakes.store(false, SeqCst); self.turns.store(1, SeqCst); self.guarded.store(false, SeqCst);
        self.say(&tx, text, false); *self.input.lock().unwrap() = Some(tx);
        tokio::spawn(async move { while let Some(l) = rx.recv().await { if stdin.write_all(l.as_bytes()).await.is_err() || stdin.flush().await.is_err() { break; } } let _ = stdin.shutdown().await; });
    }
    /// Claude has been started ahead of your message: it waits, for as long as one that has just answered.
    pub fn wait_ready(self: &Arc<Self>, r: &Arc<Relay>, mut stdin: tokio::process::ChildStdin, spot: &str, sid: &str) {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>(); *self.input.lock().unwrap() = Some(tx);
        tokio::spawn(async move { while let Some(l) = rx.recv().await { if stdin.write_all(l.as_bytes()).await.is_err() || stdin.flush().await.is_err() { break; } } let _ = stdin.shutdown().await; });
        let name = if sid.is_empty() { spot } else { sid }; if !sid.is_empty() { *self.size.lock().unwrap() = Some(size_of(sid)); }
        if let Some(old) = lives(|m| m.insert(name.to_string(), self.clone())) { if old.cur().is_done() && !old.busy_behind() { old.close(); } }
        self.make_place(); self.expire(); r.log("Claude is getting ready");
    }
    pub fn words_said(&self) -> u32 { self.turns.load(SeqCst) }
    /// Your last message (when it is started a second time), or this one.
    pub fn last(&self, first: &str) -> String { let t = self.text.lock().unwrap(); if t.is_empty() { first.to_string() } else { t.clone() } }
    /// Not more than a few that only wait: the oldest goes.
    fn make_place(self: &Arc<Self>) {
        let mut l = lives(|m| m.values().filter(|l| !Arc::ptr_eq(l, self) && l.cur().is_done() && !l.busy_behind()).cloned().collect::<Vec<_>>());
        l.sort_by(|a, b| a.cur().started.total_cmp(&b.cur().started));
        for l in l.iter().take((l.len() + 1).saturating_sub(WARM_MAX)) { l.close(); }
    }
    fn expire(self: &Arc<Self>) {
        let (me, n) = (self.clone(), self.turns.load(SeqCst));
        tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_secs(WARM_S)).await; if me.turns.load(SeqCst) == n && !me.busy_behind() { me.close(); } });
    }
    /// No more messages: Claude ends when it has nothing left to do.
    fn close(&self) { self.input.lock().unwrap().take(); }
    fn busy_behind(&self) -> bool { self.wakes.load(SeqCst) || !self.tasks.lock().unwrap().is_empty() }
    fn words(&self) -> Vec<String> { let mut t = self.tasks.lock().unwrap().clone(); if t.is_empty() && self.wakes.load(SeqCst) { t.push("Waiting to go on by itself".into()); } t }

    /// Something came in, before the run hears about it. True: the run need not know.
    pub fn before(self: &Arc<Self>, r: &Arc<Relay>, o: &Value) -> bool {
        let (t, sub) = (o.s("type"), o.s("subtype"));
        if t == "system" && sub == "init" {
            let sid = o.s("session_id"); if !sid.is_empty() { lives(|m| m.insert(sid.clone(), self.clone())); }
            self.wakes.store(false, SeqCst);
            if self.cur().is_done() { self.turn(r, Arc::new(self.cur().again())); }   // it goes on by itself: what ran in the background is ready
        } else if t == "system" && sub == "background_tasks_changed" {
            *self.tasks.lock().unwrap() = arr(o.g("tasks")).iter().map(|x| clip(&x.s("description"), 90)).filter(|x| !x.is_empty()).collect();
            if self.cur().is_done() { r.bump_chats(); if !self.busy_behind() { self.close(); } }   // what it still has to say about it, it says before it ends
        } else if t == "user" && !o.s("uuid").is_empty() {
            // Claude reads it now: this is its place in the chat
            let was = self.unread.lock().unwrap().remove(&o.s("uuid")); if let Some(x) = was.filter(|x| !x.is_empty()) { self.cur().emit(json!({"t": "user", "text": x, "ts": now_i()})); }
        }
        else if t == "assistant" && arr(o.g("message").g("content")).iter().any(|b| b.s("type") == "tool_use" && matches!(b.s("name").as_str(), "ScheduleWakeup" | "CronCreate")) { self.wakes.store(true, SeqCst); }
        // a message came in just as it finished: that is the next part of the same answer
        t == "result" && !o.t("is_error") && !self.unread.lock().unwrap().is_empty() && !self.cur().st.lock().unwrap().stopped
    }
    /// The run has heard it. After an answer: end, or rest next to what still runs.
    pub fn after(self: &Arc<Self>, r: &Arc<Relay>, o: &Value) {
        if o.s("type") != "result" { return; }
        let j = self.cur();
        let again = { let g = j.st.lock().unwrap(); g.retry_in.is_some() || g.cut || g.auth_fail || g.limit_hit };
        if again { self.close(); return; }
        if !self.busy_behind() {
            let sid = j.sid();
            if sid.is_empty() || !room() || !j.st.lock().unwrap().by.is_empty() || !j.st.lock().unwrap().routine.is_empty() { self.close(); return; }
            self.make_place(); *self.size.lock().unwrap() = None; r.finish_job(&j, None, std::path::Path::new(""));
            let (me, n) = (self.clone(), self.turns.load(SeqCst));
            tokio::spawn(async move { tokio::time::sleep(std::time::Duration::from_millis(1500)).await; if me.turns.load(SeqCst) == n { *me.size.lock().unwrap() = Some(size_of(&sid)); } });
            self.expire();
            return;
        }
        r.log(&format!("answered; still running in the background: {}", clip(&self.words().join(", "), 160)));
        r.finish_job(&j, None, std::path::Path::new(""));
    }
    fn turn(&self, r: &Arc<Relay>, job: Arc<Job>) {
        if self.busy_behind() { if self.guarded.load(SeqCst) { job.st.lock().unwrap().guarded = true; } } else { self.guarded.store(false, SeqCst); }   // what the agents read still counts in the next turn
        { let mut m = r.jobs.lock().unwrap(); m.insert(self.key.clone(), job.clone()); let s = job.sid(); if !s.is_empty() { m.insert(s, job.clone()); } }
        *self.cur.lock().unwrap() = job; self.turns.fetch_add(1, SeqCst); r.bump_chats();
    }
    /// The program has ended.
    pub fn gone(self: &Arc<Self>, r: &Arc<Relay>) { self.close(); self.tasks.lock().unwrap().clear(); self.wakes.store(false, SeqCst); lives(|m| m.retain(|_, v| !Arc::ptr_eq(v, self))); r.bump_chats(); }

    /// Your next message to a Claude that rests: it goes into the same session. False when it is just ending.
    pub fn next(self: &Arc<Self>, r: &Arc<Relay>, job: &Arc<Job>, text: &str, how: How) -> bool {
        let g = self.input.lock().unwrap(); let Some(tx) = g.as_ref() else { return false };
        if !self.cur().is_done() { return false; }
        *job.pid.lock().unwrap() = *self.cur().pid.lock().unwrap();
        self.turn(r, job.clone());
        let mut was = self.how.lock().unwrap();
        if was.mode != how.mode { let _ = tx.send(control(json!({"subtype": "set_permission_mode", "mode": how.mode}))); }
        if was.model != how.model { let _ = tx.send(control(json!({"subtype": "set_model", "model": if how.model.is_empty() { "default" } else { &how.model }}))); }
        // effort and Ultracode always go together: an effort level on its own turns Ultracode off
        if was.effort != how.effort || was.ultra != how.ultra { let _ = tx.send(control(json!({"subtype": "apply_flag_settings", "settings": {"effortLevel": if how.effort.is_empty() { Value::Null } else { json!(how.effort) }, "ultracode": how.ultra}}))); }
        *was = how; *self.size.lock().unwrap() = None; *self.text.lock().unwrap() = text.to_string(); lives(|m| m.retain(|k, v| !(k.starts_with(SPOT) && Arc::ptr_eq(v, self)))); self.say(tx, text, false)
    }
}

/// The name of a Claude that is ready for a new chat in a folder.
const SPOT: &str = "ready:";
pub fn spot(cwd: &str, kind: &str) -> String { format!("{SPOT}{kind}:{cwd}") }
/// Is there a Claude here already that can take the next message as it is?
pub fn there(name: &str, how: &How) -> bool { find(name).map(|l| !l.cur().is_done() || (l.input.lock().unwrap().is_some() && l.how.lock().unwrap().sig == how.sig)).unwrap_or(false) }
/// The Claude of this chat that rests next to something in the background.
pub fn resting(sid: &str) -> Option<Arc<Live>> { find(sid).filter(|l| l.cur().is_done() && l.input.lock().unwrap().is_some()) }
impl Live {
    /// May this Claude take the next message? Not when the chat went on elsewhere or something else about it changed. Then it ends, unless it holds something you started: that stays.
    pub fn fits(&self, how: &How, limited: bool) -> bool {
        if self.busy_behind() { return true; }
        let sid = self.cur().sid(); let sid = sid.as_str();
        let same = self.size.lock().unwrap().map(|n| n == size_of(sid)).unwrap_or(true) && self.how.lock().unwrap().sig == how.sig && !limited && self.model_off.load(SeqCst) < 2;
        if !same { self.close(); kill_tree(*self.cur().pid.lock().unwrap(), self.root); std::thread::sleep(std::time::Duration::from_millis(300)); }
        same
    }
}
/// The chat asked for another model than the one that answered: ask for it again, and when that did not help, a new Claude starts with --model.
pub fn fix_model(r: &Arc<Relay>, sid: &str, want: &str, real: &str) -> bool {
    let Some(l) = find(sid) else { return false };
    if l.model_off.fetch_add(1, SeqCst) >= 1 { r.log(&format!("model: asked for {want}, {real} answered again; the next message starts a new Claude")); return true; }   // fits() says no: a new one starts
    let sent = l.input.lock().unwrap().as_ref().map(|tx| tx.send(control(json!({"subtype": "set_model", "model": want}))).is_ok()).unwrap_or(false);
    r.log(&format!("model: asked for {want}, but {real} answered; {}", if sent { "asked for it again" } else { "the next message starts with it" }));
    true
}
/// It answered on the model the chat asked for.
pub fn model_ok(sid: &str) { if let Some(l) = find(sid) { l.model_off.store(0, SeqCst); } }
/// The run whose tools the guard looks at: the current one, or the last one of a Claude that rests next to agents still at work
/// (their tool calls come after the answer). With: is it guarded?
pub fn guard_ctx(r: &Arc<Relay>, sid: &str) -> Option<(Arc<Job>, bool)> {
    if let Some(j) = r.job(sid).filter(|j| !j.is_done()) { let g = j.st.lock().unwrap().guarded || find(sid).map(|l| Arc::ptr_eq(&l.cur(), &j) && l.guarded.load(SeqCst)).unwrap_or(false); return Some((j, g)); }
    let l = find(sid).filter(|l| l.busy_behind() || !l.tasks.lock().unwrap().is_empty())?;
    let j = l.cur(); let g = j.st.lock().unwrap().guarded || l.guarded.load(SeqCst); Some((j, g))
}
/// The guard found hidden orders in this chat: that stays while its Claude and its agents go on.
pub fn set_guarded(sid: &str) { if let Some(l) = find(sid) { l.guarded.store(true, SeqCst); } }
/// What runs in the background of every chat, in words.
pub fn behind() -> HashMap<String, Vec<String>> { lives(|m| m.iter().map(|(k, l)| (k.clone(), l.words())).filter(|(_, w)| !w.is_empty()).collect()) }
/// Ends a resting Claude and what it started.
pub fn stop(sid: &str) -> bool { let Some(l) = find(sid) else { return false }; let j = l.cur(); if !j.is_done() { return false; } l.close(); kill_tree(*j.pid.lock().unwrap(), l.root); true }
pub fn stop_all() { for l in lives(|m| m.values().cloned().collect::<Vec<_>>()) { let j = l.cur(); if j.is_done() { kill_tree(*j.pid.lock().unwrap(), l.root); } } }

/// Stop: Claude is asked to stop, as with Esc in the terminal. It keeps what it knows and what it started, and is there for your next message. One that does not listen is ended.
pub fn interrupt(job: &Arc<Job>, sid: &str) -> bool {
    let Some(l) = find(sid).filter(|l| Arc::ptr_eq(&l.cur(), job)) else { return false };
    let sent = l.input.lock().unwrap().as_ref().map(|tx| tx.send(control(json!({"subtype": "interrupt"}))).is_ok()).unwrap_or(false); if !sent { return false; }
    l.unread.lock().unwrap().clear(); let j = job.clone();
    std::thread::spawn(move || { let t0 = std::time::Instant::now(); while t0.elapsed().as_secs() < 4 { if j.is_done() { return; } std::thread::sleep(std::time::Duration::from_millis(100)); } kill_tree(*j.pid.lock().unwrap(), j.root_launch); });
    true
}
/// Says something to Claude while it works. Err: it cannot be told now, so the message waits for the end like before.
pub fn steer(r: &Arc<Relay>, sid: &str, text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() { return Err("The message is empty."); }
    let l = find(sid).ok_or("Claude cannot be told anything during this work.")?;
    let j = l.cur(); let g = l.input.lock().unwrap(); let tx = g.as_ref().ok_or("Claude is just finishing.")?;
    { let st = j.st.lock().unwrap(); if st.done || st.stopped { return Err("Claude is just finishing."); } if !st.by.is_empty() || j.resume_body.t("limited") { return Err("Claude is working for someone else here. Wait until that is done."); } }
    if !l.say(tx, text, true) { return Err("Claude is just finishing."); }
    r.log("a message went in during the work"); Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions() { for v in ["2.1.260 (Claude Code)", "2.1.340", "2.2.0", "3.0.0"] { assert!(super::new_enough(v), "{v}"); } for v in ["2.1.259", "1.0.300", "", "fake"] { assert!(!super::new_enough(v), "{v}"); } }
}
