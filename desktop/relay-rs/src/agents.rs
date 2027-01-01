//! The agents of a chat: workflows and background agents that Claude started, what each does now and its plan.
//! Built from the stream of the run (kept here per chat, the newest state wins) and the files Claude Code keeps next to the chat
//! (plans, last step, and agents that finished before a restart). Cheap enough to be asked every 2 seconds: files are read
//! only as far as they grew. Same as relay/agents.js (change both).
use crate::util::*;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const MAX_AGENTS: usize = 50;
const MAX_PLAN: usize = 30;

#[derive(Default)]
struct Mem { wfs: Map<String, Value>, agents: Map<String, Value>, updated: f64 }
static MEM: Mutex<Option<HashMap<String, Mem>>> = Mutex::new(None);
fn mem<R>(f: impl FnOnce(&mut HashMap<String, Mem>) -> R) -> R { f(MEM.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(HashMap::new)) }

/// A state in Claude Code's words -> ours.
pub fn state_of(s: &str) -> &'static str {
    match s.to_lowercase().as_str() {
        "pending" | "queued" | "waiting" => "queued",
        "completed" | "complete" | "done" | "success" | "succeeded" | "finished" => "done",
        "failed" | "error" | "errored" => "failed",
        "killed" | "stopped" | "cancelled" | "canceled" | "aborted" | "interrupted" => "stopped",
        _ => "running",
    }
}
fn live_state(s: &str) -> bool { s == "running" || s == "queued" }
fn upd(m: &mut Map<String, Value>, id: &str, patch: Value) {
    let cur = m.get(id).cloned().unwrap_or_else(|| json!({"id": id}));
    let mut next = merge(&cur, &patch); set(&mut next, "at", json!(now_i()));
    m.insert(id.to_string(), next);
}
/// What a step is, in short: "Bash: npm test".
pub fn describe(tool: &str, inp: &Value) -> String {
    let k = ["command", "file_path", "pattern", "url", "query", "path", "description", "prompt", "subject"].into_iter().find(|k| inp.get(*k).map(|v| v.is_string()).unwrap_or(false));
    let arg = k.map(|k| inp.s(k).split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default();
    clip(&if arg.is_empty() { tool.to_string() } else { format!("{tool}: {arg}") }, 120)
}

/// An event of the run of this chat (only the ones about tasks matter here).
pub fn on_event(sid: &str, o: &Value) {
    if sid.is_empty() || o.s("type") != "system" { return; }
    let sub = o.s("subtype"); let id = o.s("task_id");
    if !sub.starts_with("task_") || id.is_empty() { return; }
    mem(|all| {
        let m = all.entry(sid.to_string()).or_default();
        let is_wf = m.wfs.contains_key(&id); let is_ag = m.agents.contains_key(&id);
        match sub.as_str() {
            "task_started" => {
                let tt = o.s("task_type");
                if tt == "local_workflow" || tt.contains("workflow") {
                    let name = { let n = o.s("workflow_name"); if n.is_empty() { o.s("description") } else { n } };
                    upd(&mut m.wfs, &id, json!({"name": clip(&name, 80), "description": clip(&o.s("description"), 200), "state": "running", "endedAt": null}));
                } else if tt.contains("agent") && !o.t("owned_by_subagent") {
                    let started = m.agents.get(&id).map(|a| a.n("startedAt")).filter(|x| *x > 0.0).unwrap_or_else(now_ms);
                    upd(&mut m.agents, &id, json!({"label": clip(&o.s("description"), 120), "workflow": "", "state": "running", "startedAt": num(started), "endedAt": null}));
                } else { return; }
            }
            "task_progress" if is_wf => {
                let wp = arr(o.g("workflow_progress"));
                let mut phases: Vec<(i64, String)> = wp.iter().filter(|x| x.s("type") == "workflow_phase").map(|x| (x.n("index") as i64, clip(&x.s("title"), 80))).collect();
                phases.sort(); phases.dedup_by(|a, b| a.0 == b.0);
                if !phases.is_empty() { upd(&mut m.wfs, &id, json!({"phases": phases.iter().map(|p| p.1.clone()).collect::<Vec<_>>()})); }
                for a in wp.iter().filter(|x| x.s("type") == "workflow_agent") {
                    let aid = { let x = a.s("agentId"); if x.is_empty() { format!("{id}-{}", a.n("index")) } else { x } };
                    let st = state_of(&a.s("state")); let st = if a.s("state") == "start" { "running" } else { st };
                    let doing = { let (n, s) = (a.s("lastToolName"), a.s("lastToolSummary")); if !n.is_empty() && !s.is_empty() { format!("{n}: {s}") } else if s.is_empty() { n } else { s } };
                    let mut p = json!({"label": clip(&a.s("label"), 120), "workflow": id, "phase": clip(&a.s("phaseTitle"), 80), "model": a.s("model"), "state": st, "doing": doing, "tokens": num(a.n("tokens")), "toolCalls": num(a.n("toolCalls"))});
                    if a.n("startedAt") > 0.0 { set(&mut p, "startedAt", num(a.n("startedAt"))); } else if a.n("queuedAt") > 0.0 { set(&mut p, "startedAt", num(a.n("queuedAt"))); }
                    if !live_state(st) && m.agents.get(&aid).map(|x| x.n("endedAt") == 0.0).unwrap_or(true) { set(&mut p, "endedAt", json!(now_i())); }
                    upd(&mut m.agents, &aid, p);
                }
            }
            "task_progress" if is_ag => {
                let d = o.s("description"); let doing = if d.is_empty() { o.s("last_tool_name") } else { d };
                let u = o.g("usage");
                upd(&mut m.agents, &id, json!({"doing": clip(&doing, 120), "tokens": num(u.n("total_tokens")), "toolCalls": num(u.n("tool_uses")), "state": "running"}));
            }
            "task_updated" | "task_notification" if is_wf || is_ag => {
                let st = if sub == "task_updated" { o.g("patch").s("status") } else { o.s("status") };
                if st.is_empty() { return; }
                let s = state_of(&st);
                let mut p = json!({"state": s});
                if !live_state(s) { let e = o.g("patch").n("end_time"); set(&mut p, "endedAt", num(if e > 0.0 { e } else { now_ms() })); }
                if is_wf {
                    upd(&mut m.wfs, &id, p);
                    if !live_state(s) { for (_, a) in m.agents.iter_mut() { if a.s("workflow") == id && live_state(&a.s("state")) { set(a, "state", json!(if s == "done" { "done" } else { "stopped" })); set(a, "endedAt", json!(now_i())); } } }
                } else { upd(&mut m.agents, &id, p); }
            }
            _ => return,
        }
        m.updated = now_ms();
    });
}
/// The Claude of this chat has ended: what it still ran in the background ended with it.
pub fn gone(sid: &str) {
    mem(|all| { let Some(m) = all.get_mut(sid) else { return }; let mut any = false;
        for (_, x) in m.wfs.iter_mut().chain(m.agents.iter_mut()) { if live_state(&x.s("state")) { set(x, "state", json!("stopped")); set(x, "endedAt", json!(now_i())); any = true; } }
        if any { m.updated = now_ms(); } });
}

// ───────── the files next to the chat ─────────
#[derive(Default, Clone)]
struct FileInfo { len: u64, first: f64, last: f64, model: String, doing: String, calls: u64, tokens: u64, plan: Vec<(String, String, String)>, creating: HashMap<String, String>, broken: bool }
static FILES: Mutex<Option<HashMap<PathBuf, FileInfo>>> = Mutex::new(None);

fn ts(o: &Value) -> f64 { chrono::DateTime::parse_from_rfc3339(&o.s("timestamp")).map(|d| d.timestamp_millis() as f64).unwrap_or(0.0) }
fn plan_status(s: &str) -> String { match s { "completed" | "done" => "completed", "in_progress" | "active" => "in_progress", _ => "pending" }.into() }
/// One line of an agent's transcript.
fn take_line(fi: &mut FileInfo, l: &[u8]) {
    if l.len() < 2 { return; }
    let head = &l[..l.len().min(48)]; if head.windows(11).any(|w| w == b"api-request") { return; }   // the requests themselves: large, nothing for us
    let Ok(o) = serde_json::from_slice::<Value>(l) else { return };
    let t = ts(&o); if t > 0.0 { if fi.first == 0.0 { fi.first = t; } fi.last = t; }
    let msg = o.g("message");
    match o.s("type").as_str() {
        "assistant" => {
            let m = msg.s("model"); if !m.is_empty() && !m.starts_with('<') { fi.model = m; }
            let u = msg.g("usage"); let tot = u.n("input_tokens") + u.n("cache_read_input_tokens") + u.n("cache_creation_input_tokens") + u.n("output_tokens"); if tot > 0.0 { fi.tokens = tot as u64; }
            for b in arr(msg.g("content")).iter().filter(|b| b.s("type") == "tool_use") {
                let (name, inp) = (b.s("name"), b.g("input").clone());
                fi.calls += 1; fi.doing = describe(&name, &inp);
                match name.as_str() {
                    "TaskCreate" => { fi.creating.insert(b.s("id"), clip(&inp.s("subject"), 120)); }
                    "TaskUpdate" => { let id = vstr(inp.g("taskId")); if let Some(p) = fi.plan.iter_mut().find(|p| p.0 == id) { if !inp.s("status").is_empty() { p.2 = plan_status(&inp.s("status")); } if !inp.s("subject").is_empty() { p.1 = clip(&inp.s("subject"), 120); } } if inp.s("status") == "deleted" { fi.plan.retain(|p| p.0 != id); } }
                    "TodoWrite" => { fi.plan = arr(inp.g("todos")).iter().enumerate().map(|(i, t)| ((i + 1).to_string(), clip(&t.s("content"), 120), plan_status(&t.s("status")))).collect(); }
                    _ => {}
                }
            }
        }
        "user" => for b in arr(msg.g("content")).iter().filter(|b| b.s("type") == "tool_result") {
            let Some(subject) = fi.creating.remove(&b.s("tool_use_id")) else { continue };
            let txt = crate::core::result_text(b.get("content"));
            let id = regex::Regex::new(r"#(\d+)").unwrap().captures(&txt).map(|c| c[1].to_string()).unwrap_or_else(|| (fi.plan.len() + 1).to_string());
            if !b.t("is_error") && fi.plan.len() < 200 { fi.plan.push((id, subject, "pending".into())); }
        },
        _ => {}
    }
}
/// What a transcript says so far, reading only what was added since the last look.
fn read_file(p: &Path) -> Option<FileInfo> {
    let len = std::fs::metadata(p).ok()?.len();
    let mut g = FILES.lock().unwrap_or_else(|e| e.into_inner()); let files = g.get_or_insert_with(HashMap::new);
    if files.len() > 3000 { files.clear(); }
    let mut fi = files.get(p).cloned().filter(|f| f.len <= len && !f.broken).unwrap_or_default();
    if fi.len < len {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(p).ok()?;
        f.seek(SeekFrom::Start(fi.len)).ok()?;
        let mut buf = Vec::new(); f.take(64 << 20).read_to_end(&mut buf).ok()?;
        let end = buf.iter().rposition(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);   // a last line that is still being written waits for the next look
        for l in buf[..end].split(|b| *b == b'\n') { take_line(&mut fi, l); }
        fi.len += end as u64;
    }
    files.insert(p.to_path_buf(), fi.clone());
    Some(fi)
}
fn mtime(p: &Path) -> f64 { std::fs::metadata(p).ok().map(|m| mtime_ms(&m)).unwrap_or(0.0) }
/// Agent files in a folder: (id, transcript, meta), newest first.
fn agent_files(d: &Path) -> Vec<(String, PathBuf, Value, f64)> {
    let Ok(rd) = std::fs::read_dir(d) else { return vec![] };
    let mut ids: Vec<String> = rd.flatten().filter_map(|e| { let n = e.file_name().to_string_lossy().to_string(); n.strip_prefix("agent-").and_then(|x| x.strip_suffix(".jsonl").or_else(|| x.strip_suffix(".meta.json"))).map(String::from) }).collect();
    ids.sort(); ids.dedup();
    let mut out: Vec<(String, PathBuf, Value, f64)> = ids.into_iter().map(|id| { let f = d.join(format!("agent-{id}.jsonl")); let meta = read_json(&d.join(format!("agent-{id}.meta.json"))).unwrap_or_else(obj); let t = mtime(&f).max(mtime(&d.join(format!("agent-{id}.meta.json")))); (id, f, meta, t) }).collect();
    out.sort_by(|a, b| b.3.total_cmp(&a.3)); out.truncate(MAX_AGENTS + 10); out
}
fn from_disk(id: &str, f: &Path, meta: &Value, t: f64, wf: &str, finished: bool) -> Value {
    let fi = read_file(f).unwrap_or_default();
    let done = finished || meta.t("finished");
    let state = if done { "done" } else if now_ms() - t < 120_000.0 { "running" } else { "stopped" };
    let model = if !fi.model.is_empty() { fi.model.clone() } else { meta.s("model") };
    json!({"id": id, "label": clip(&meta.s("description"), 120), "workflow": wf, "phase": clip(&meta.s("workflowPhase"), 80), "model": model, "state": state, "doing": fi.doing, "tokens": fi.tokens, "toolCalls": fi.calls,
        "startedAt": if fi.first > 0.0 { num(fi.first) } else { Value::Null }, "endedAt": if state != "running" && fi.last > 0.0 { num(fi.last) } else if state != "running" && t > 0.0 { num(t) } else { Value::Null },
        "plan": fi.plan.iter().take(MAX_PLAN).map(|p| json!({"id": p.0, "subject": p.1, "status": p.2})).collect::<Vec<_>>(), "_t": num(t)})
}

/// GET /sessions/:id/agents. `file`: the chat's file, when it is on this computer.
/// None: nothing is known about this chat. `alive`: a run of this chat (or its Claude with work in the background) is going on.
pub fn view(sid: &str, file: Option<&Path>, alive: bool) -> Option<Value> {
    if file.is_none() && mem(|all| !all.contains_key(sid)) { return None; }
    let (mut wfs, mut agents, updated) = mem(|all| all.get(sid).map(|m| (m.wfs.clone(), m.agents.clone(), m.updated)).unwrap_or_default());
    let mut newest = updated;
    if let Some(dir) = file.map(|f| f.with_extension("").join("subagents")) {
        let mut disk: Vec<Value> = vec![];
        for (id, f, meta, t) in agent_files(&dir) { disk.push(from_disk(&id, &f, &meta, t, "", false)); }
        if let Ok(rd) = std::fs::read_dir(dir.join("workflows")) {
            let mut wdirs: Vec<(PathBuf, f64)> = rd.flatten().filter(|e| e.path().is_dir()).map(|e| { let p = e.path(); let t = mtime(&p.join("journal.jsonl")).max(mtime(&p)); (p, t) }).collect();
            wdirs.sort_by(|a, b| b.1.total_cmp(&a.1)); wdirs.truncate(10);
            for (wd, wt) in wdirs {
                let wname = wd.file_name().map(|x| x.to_string_lossy().to_string()).unwrap_or_default();
                let wj = read_json(&wd.with_extension("json")).or_else(|| read_json(&dir.join("workflows").join(format!("{wname}.json")))).unwrap_or_else(obj);
                let wid = { let t = vstr(wj.g("taskId")); if t.is_empty() { wname.clone() } else { t } };
                let (mut phases, mut finished, mut started): (Vec<String>, Vec<String>, Vec<Value>) = (vec![], vec![], vec![]);
                for l in std::fs::read_to_string(wd.join("journal.jsonl")).unwrap_or_default().lines() {
                    let Ok(o) = serde_json::from_str::<Value>(l) else { continue };
                    let ph = o.s("phase"); if !ph.is_empty() && !phases.contains(&ph) { phases.push(clip(&ph, 80)); }
                    match o.s("type").as_str() { "result" => finished.push(o.s("agentId")), "started" => started.push(o), _ => {} }
                }
                let mut ags: Vec<Value> = agent_files(&wd).into_iter().map(|(id, f, meta, t)| { let fin = finished.contains(&id); from_disk(&id, &f, &meta, t, &wid, fin) }).collect();
                let missing: Vec<&Value> = started.iter().filter(|s| !ags.iter().any(|a| a.s("id") == s.s("agentId"))).collect();
                for s in missing { ags.push(json!({"id": s.s("agentId"), "label": clip(&s.s("label"), 120), "workflow": wid, "phase": s.s("phase"), "model": "", "state": if finished.contains(&s.s("agentId")) { "done" } else { "queued" }, "doing": "", "tokens": 0, "toolCalls": 0, "startedAt": null, "endedAt": null, "plan": [], "_t": num(wt)})); }
                let wstate = if !ags.is_empty() && ags.iter().all(|a| a.s("state") == "done") { "done" } else if ags.iter().any(|a| a.s("state") == "running") || now_ms() - wt < 120_000.0 { "running" } else { "stopped" };
                let name = ["name", "workflowName", "title"].iter().map(|k| wj.s(k)).find(|x| !x.is_empty()).unwrap_or_else(|| "Workflow".into());
                let cur = wfs.get(&wid).cloned();
                let fresh = cur.as_ref().map(|c| c.n("at") + 2000.0 < wt).unwrap_or(true);
                let mut w = json!({"id": wid, "name": name, "description": "", "state": wstate, "phases": phases});
                if let Some(c) = cur { if !c.s("name").is_empty() { set(&mut w, "name", c.g("name").clone()); } set(&mut w, "description", c.g("description").clone()); if arr(c.g("phases")).len() >= arr(w.g("phases")).len() { set(&mut w, "phases", c.g("phases").clone()); } if !fresh { set(&mut w, "state", c.g("state").clone()); } }
                wfs.insert(wid.clone(), w); newest = newest.max(wt);
                disk.extend(ags);
            }
        }
        for d in disk {
            let id = d.s("id"); let t = d.n("_t"); newest = newest.max(t);
            let merged = match agents.get(&id) {
                None => d,
                Some(m) => {
                    let mut x = merge(&d, m);   // the stream knows the state and the counts best while it runs
                    if m.n("at") + 2000.0 < t && !live_state(&d.s("state")) { set(&mut x, "state", d.g("state").clone()); }   // the files are newer (it ended while we were not listening)
                    for k in ["plan", "model", "startedAt"] { if truthy(d.g(k)) && !(k == "plan" && arr(d.g(k)).is_empty()) { set(&mut x, k, d.g(k).clone()); } }
                    if m.s("doing").is_empty() { set(&mut x, "doing", d.g("doing").clone()); }   // what the stream says it does now wins
                    if m.s("label").is_empty() { set(&mut x, "label", d.g("label").clone()); }
                    if m.s("workflow").is_empty() { set(&mut x, "workflow", d.g("workflow").clone()); }
                    if m.s("phase").is_empty() { set(&mut x, "phase", d.g("phase").clone()); }
                    x
                }
            };
            agents.insert(id, merged);
        }
    }
    let mut list: Vec<Value> = agents.into_iter().map(|(_, a)| {
        let st = a.s("state"); let st = if !alive && live_state(&st) { "stopped".to_string() } else { st };   // no run going: nothing runs let st = if ["queued", "running", "done", "failed", "stopped"].contains(&st.as_str()) { st } else { "running".into() };
        json!({"id": a.s("id"), "label": clip(&a.s("label"), 120), "workflow": a.s("workflow"), "phase": clip(&a.s("phase"), 80), "model": a.s("model"), "state": st, "doing": clip(&a.s("doing"), 160),
            "tokens": num(a.n("tokens")), "toolCalls": num(a.n("toolCalls")), "startedAt": if a.n("startedAt") > 0.0 { num(a.n("startedAt")) } else { Value::Null }, "endedAt": if a.n("endedAt") > 0.0 && !live_state(&st) { num(a.n("endedAt")) } else { Value::Null },
            "plan": arr(a.g("plan")).into_iter().take(MAX_PLAN).collect::<Vec<_>>()})
    }).collect();
    list.sort_by(|a, b| b.n("startedAt").total_cmp(&a.n("startedAt"))); list.truncate(MAX_AGENTS); list.reverse();
    let wl: Vec<Value> = wfs.into_iter().map(|(_, w)| { let st = w.s("state"); let st = if !alive && live_state(&st) { "stopped".to_string() } else { st }; json!({"id": w.s("id"), "name": clip(&w.s("name"), 80), "description": clip(&w.s("description"), 200), "state": if ["running", "done", "failed", "stopped"].contains(&st.as_str()) { st } else if st == "queued" { "running".into() } else { "running".into() }, "phases": arr(w.g("phases")).into_iter().take(20).collect::<Vec<_>>()}) }).collect();
    let running = wl.iter().any(|w| w.s("state") == "running") || list.iter().any(|a| live_state(&a.s("state")));
    Some(json!({"running": running, "workflows": wl, "agents": list, "updated": num(if newest > 0.0 { newest } else { now_ms() })}))
}

#[cfg(test)]
mod tests {
    #[test]
    fn states() { assert_eq!(super::state_of("completed"), "done"); assert_eq!(super::state_of("killed"), "stopped"); assert_eq!(super::state_of("pending"), "queued"); assert_eq!(super::state_of("running"), "running"); }
}
