//! The models you can pick, newest first per family: the same list as relay/models.js (change both).
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};

/// (id, name, note)
pub const ALIASES: [(&str, &str, &str); 5] = [("", "Default", "What Claude Code uses"), ("opus", "Opus (latest)", ""), ("sonnet", "Sonnet (latest)", ""), ("haiku", "Haiku (latest)", ""), ("fable", "Fable (latest)", "")];
/// (family, name, note, [(id, name, note)])
pub const FAMILIES: [(&str, &str, &str, &[(&str, &str, &str)]); 4] = [
    ("fable", "Fable", "Most capable, slowest, most usage", &[("claude-fable-5-2", "Fable 5.2", ""), ("claude-fable-5-1", "Fable 5.1", ""), ("claude-fable-5", "Fable 5", "")]),
    ("opus", "Opus", "Strong all-rounder for hard work", &[("claude-opus-5-6", "Opus 5.6", ""), ("claude-opus-5-5", "Opus 5.5", ""), ("claude-opus-5", "Opus 5", ""), ("claude-opus-4-8", "Opus 4.8", ""), ("claude-opus-4-7", "Opus 4.7", ""), ("claude-opus-4-6", "Opus 4.6", ""), ("claude-opus-4-5", "Opus 4.5", "Retires Jan 2027")]),
    ("sonnet", "Sonnet", "Fast, good for everyday coding", &[("claude-sonnet-5-6", "Sonnet 5.6", ""), ("claude-sonnet-5-5", "Sonnet 5.5", ""), ("claude-sonnet-5", "Sonnet 5", ""), ("claude-sonnet-4-6", "Sonnet 4.6", "")]),
    ("haiku", "Haiku", "Fastest and lightest", &[("claude-haiku-5-5", "Haiku 5.5", ""), ("claude-haiku-4-5", "Haiku 4.5", "")]),
];
pub const EFFORTS: [(&str, &str, &str); 6] = [("", "Default", ""), ("low", "Low", "Quick answers, least usage"), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Extra high", "Best for most coding"), ("max", "Max", "Hardest problems, most usage")];
/// Ultracode is its own switch now (the "ultra" pref); a 1.63.0 device still sends it as an effort level: that means Extra high plus the switch.
pub const OLD_ULTRA: &str = "ultracode";
/// What the "fable" alias means: the CLI does not know it yet.
pub const FABLE_LATEST: &str = "claude-fable-5-2";

fn id_ok(m: &str) -> bool {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"^claude-[a-z0-9-]{3,60}$").unwrap()).is_match(m)
}
/// A model a chat may use: empty (the default), an alias, or an exact model id. Nothing else ever reaches the command line.
pub fn valid_model(m: &str) -> bool { m.is_empty() || ALIASES.iter().any(|a| a.0 == m) || id_ok(m) }
pub fn valid_effort(e: &str) -> bool { EFFORTS.iter().any(|x| x.0 == e) }
/// The value for --model, or None.
pub fn cli_model(m: &str) -> Option<String> {
    if m.is_empty() || !valid_model(m) { return None; }
    if cli_list().map(|l| l.iter().any(|x| x.get("value").and_then(|v| v.as_str()) == Some(m))).unwrap_or(false) { return Some(m.into()); }   // Claude Code knows this name itself
    if m == "fable" { return Some(families().iter().find(|f| f.get("family").and_then(|v| v.as_str()) == Some("fable")).and_then(|f| f.get("models")?.get(0)?.get("id")?.as_str().map(String::from)).unwrap_or_else(|| FABLE_LATEST.into())); }
    Some(m.into())
}

// New models show up by themselves: Anthropic's public models page is read twice a day (no sign-in, nothing of yours is sent).
// The list above is only used until that worked once, or when it can't be reached. Same as relay/models.js.
const DOCS_URL: &str = "https://platform.claude.com/docs/en/about-claude/models/overview.md";
fn live() -> &'static Mutex<(f64, Option<Vec<Value>>)> { static L: OnceLock<Mutex<(f64, Option<Vec<Value>>)>> = OnceLock::new(); L.get_or_init(|| Mutex::new((0.0, None))) }
fn builtin() -> Vec<Value> { FAMILIES.iter().map(|f| json!({"family": f.0, "name": f.1, "note": f.2, "models": f.3.iter().map(|m| item(m.0, m.1, m.2)).collect::<Vec<_>>()})).collect() }
fn families() -> Vec<Value> { live().lock().unwrap().1.clone().unwrap_or_else(builtin) }
fn ver(id: &str) -> (u32, u32) {
    let parts: Vec<&str> = id.rsplit('-').take(2).collect();   // "claude-opus-5-6" -> ["6", "5"]; "claude-opus-5" -> ["5", "opus"]
    match (parts.first().and_then(|x| x.parse().ok()), parts.get(1).and_then(|x| x.parse().ok())) { (Some(b), Some(a)) => (a, b), (Some(a), None) => (a, 0), _ => (0, 0) }
}
/// The models table of the docs page -> families (only models anyone can use: retired and limited ones are left out), or None.
pub fn parse_docs(md: &str) -> Option<Vec<Value>> {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    let re = RE.get_or_init(|| regex::Regex::new(r"^\|\s*\[Claude (Fable|Opus|Sonnet|Haiku) ([0-9.]+)\]\(https://platform\.claude\.com/docs/en/models/([a-z0-9-]+)/overview\)([^|]*)\|").unwrap());
    let mut found: Vec<(String, String, String)> = vec![];
    for l in md.lines() {
        let Some(c) = re.captures(l) else { continue };
        let rest = c[4].to_lowercase(); if rest.contains("limited") || rest.contains("retired") { continue; }
        let fam = c[1].to_lowercase(); let id = format!("claude-{}", &c[3]);
        if !id_ok(&id) || !id.starts_with(&format!("claude-{fam}-")) || found.iter().any(|x| x.0 == id) { continue; }
        found.push((id, format!("{} {}", &c[1], &c[2]), fam));
    }
    if found.len() < 4 { return None; }   // the page changed shape: keep what we have
    let note_of = |id: &str| FAMILIES.iter().flat_map(|f| f.3.iter()).find(|m| m.0 == id).map(|m| m.2).unwrap_or("");
    Some(FAMILIES.iter().filter_map(|f| {
        let mut ms: Vec<&(String, String, String)> = found.iter().filter(|x| x.2 == f.0).collect();
        if ms.is_empty() { return None; }
        ms.sort_by(|a, b| ver(&b.0).cmp(&ver(&a.0)));
        Some(json!({"family": f.0, "name": f.1, "note": f.2, "models": ms.iter().map(|m| item(&m.0, &m.1, note_of(&m.0))).collect::<Vec<_>>()}))
    }).collect())
}
fn set_live(at: f64, fams: Vec<Value>) { *live().lock().unwrap() = (at, Some(fams)); }
/// Starts the twice-a-day look at the docs page; [dir] keeps the last good list so a restart without internet still has it.
pub fn start_updates(dir: std::path::PathBuf) {
    let file = dir.join("models-cache.json");
    if let Ok(t) = std::fs::read_to_string(&file) { if let Ok(v) = serde_json::from_str::<Value>(&t) { if let Some(f) = v.get("families").and_then(|x| x.as_array()).filter(|a| !a.is_empty()) { set_live(v.get("at").and_then(|x| x.as_f64()).unwrap_or(0.0), f.clone()); } } }
    if std::env::var("HEARTH_NO_MODEL_UPDATES").is_ok() { return; }
    let url = std::env::var("HEARTH_MODELS_URL").unwrap_or_else(|_| DOCS_URL.into());
    let first = std::env::var("HEARTH_MODELS_DELAY_MS").ok().and_then(|x| x.parse::<u64>().ok()).unwrap_or(5000);
    tokio::spawn(async move {
        let http = reqwest::Client::new();
        tokio::time::sleep(std::time::Duration::from_millis(first)).await;
        loop {
            if let Ok(r) = http.get(&url).header("User-Agent", "Hearth").timeout(std::time::Duration::from_secs(15)).send().await {
                if r.status().is_success() { if let Ok(t) = r.text().await { if let Some(f) = parse_docs(&t) {
                    let at = crate::util::now_ms(); set_live(at, f.clone());
                    crate::util::write_json_private(&file, &json!({"at": at, "families": f}));
                } } }
            }
            tokio::time::sleep(std::time::Duration::from_secs(12 * 3600)).await;
        }
    });
}

fn item(id: &str, name: &str, note: &str) -> Value { if note.is_empty() { json!({"id": id, "name": name}) } else { json!({"id": id, "name": name, "note": note}) } }

/// The catalog, plus the models this machine's own chats used that are not in it (looked up at most once a minute).
pub fn catalog() -> Value {
    static EXTRA: OnceLock<Mutex<(f64, Vec<Value>)>> = OnceLock::new();
    let cell = EXTRA.get_or_init(|| Mutex::new((0.0, Vec::new())));
    let now = crate::util::now_ms();
    let extra = {
        let mut g = cell.lock().unwrap();
        if now - g.0 > 60000.0 {
            let fams = families(); let known: std::collections::HashSet<String> = fams.iter().flat_map(|f| f.get("models").and_then(|m| m.as_array()).cloned().unwrap_or_default()).filter_map(|m| m.get("id").and_then(|x| x.as_str()).map(String::from)).collect();
            let mut seen: Vec<String> = crate::core::sessions(&Default::default(), None, 300, &Default::default()).iter()
                .filter_map(|s| s.get("model").and_then(|v| v.as_str()).map(String::from)).filter(|m| id_ok(m) && !known.contains(m)).collect();
            seen.sort(); seen.dedup(); seen.reverse(); seen.truncate(30);
            *g = (now, seen.iter().map(|id| json!({"id": id, "name": crate::pricing::label_of(id)})).collect());
        }
        g.1.clone()
    };
    let updated = { let at = live().lock().unwrap().0; if at > 0.0 { json!(at) } else { Value::Null } };
    let cli = cli_list();
    // the "latest" of each name is what Claude Code itself uses, when it told us (not the newest id on the docs page)
    let aliases: Vec<Value> = ALIASES.iter().map(|a| {
        let mut it = item(a.0, a.1, a.2);
        if let Some(c) = cli.as_ref().and_then(|l| l.iter().find(|x| x.get("value").and_then(|v| v.as_str()) == Some(if a.0.is_empty() { "default" } else { a.0 })).cloned()) {
            let r = c.get("resolvedModel").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if !r.is_empty() { it["resolved"] = json!(r); if !a.0.is_empty() { it["name"] = json!(format!("{} ({})", a.1.trim_end_matches(" (latest)"), crate::pricing::label_of(&r))); } }
            if let Some(d) = c.get("description").and_then(|v| v.as_str()) { it["note"] = json!(d); }
        }
        it
    }).collect();
    let mut fams = families();
    if let Some(l) = &cli { for f in fams.iter_mut() { let fam = f.get("family").and_then(|v| v.as_str()).unwrap_or("").to_string(); if let Some(r) = l.iter().find(|x| x.get("value").and_then(|v| v.as_str()) == Some(fam.as_str())).and_then(|x| x.get("resolvedModel").and_then(|v| v.as_str())) { f["latest"] = json!(r); } } }
    let mut out = json!({
        "aliases": aliases,
        "families": fams,
        "updated": updated,
        "efforts": EFFORTS.iter().map(|e| item(e.0, e.1, e.2)).collect::<Vec<_>>(),
        "extra": extra,
        "ultra": true, "agents": true, "guard": true, "delegate": true,
    });
    if let Some(l) = cli { out["cli"] = Value::Array(l); if let Some(v) = cli_version() { out["cliVersion"] = json!(v); } }
    out
}

// ───────── Claude Code's own list of models: asked with "initialize" (no message, nothing used) at the start and every 6 hours ─────────
fn cli_cell() -> &'static Mutex<Option<(Vec<Value>, String)>> { static C: OnceLock<Mutex<Option<(Vec<Value>, String)>>> = OnceLock::new(); C.get_or_init(|| Mutex::new(None)) }
/// [{value, resolvedModel, displayName, description, efforts}] as Claude Code says it, or None (not asked yet, or it failed).
pub fn cli_list() -> Option<Vec<Value>> { cli_cell().lock().unwrap().as_ref().map(|x| x.0.clone()) }
pub fn cli_version() -> Option<String> { cli_cell().lock().unwrap().as_ref().map(|x| x.1.clone()).filter(|v| !v.is_empty()) }
/// What a model the chat asked for really is: an alias through Claude Code's list, an exact id as it is. None: the default, or unknown.
pub fn resolve(m: &str) -> Option<String> {
    if m.is_empty() { return None; }
    if id_ok(m) { return Some(m.to_string()); }
    cli_list()?.iter().find(|x| x.get("value").and_then(|v| v.as_str()) == Some(m)).and_then(|x| x.get("resolvedModel").and_then(|v| v.as_str()).map(String::from))
}
/// The same model? Ids may carry a date or a context size at the end ("claude-opus-4-5-20251101", "claude-opus-5-5[1m]").
pub fn same_model(a: &str, b: &str) -> bool {
    let c = |s: &str| s.split('[').next().unwrap_or("").trim().to_lowercase();
    let (a, b) = (c(a), c(b)); !a.is_empty() && !b.is_empty() && (a == b || a.starts_with(&format!("{b}-")) || b.starts_with(&format!("{a}-")))
}
/// The initialize answer -> the short list (and the version).
pub fn parse_init(r: &Value) -> Option<(Vec<Value>, String)> {
    let l: Vec<Value> = r.get("models")?.as_array()?.iter().filter_map(|m| {
        let v = m.get("value")?.as_str()?;
        let s = |k: &str| m.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        Some(json!({"value": v, "resolvedModel": s("resolvedModel"), "displayName": s("displayName"), "description": s("description"), "efforts": m.get("supportedEffortLevels").cloned().filter(|x| x.is_array()).unwrap_or(json!([]))}))
    }).take(30).collect();
    if l.is_empty() { return None; }
    Some((l, r.get("claude_code_version").and_then(|x| x.as_str()).unwrap_or("").to_string()))
}
async fn ask_cli(claude: &str) -> Option<(Vec<Value>, String)> {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let args: Vec<String> = ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--no-session-persistence"].iter().map(|s| s.to_string()).collect();
    let mut c = crate::jobs::claude_command(claude, &args, &crate::util::home().to_string_lossy());
    c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).kill_on_drop(true);
    let mut p = c.spawn().ok()?;
    let mut si = p.stdin.take()?; let so = p.stdout.take()?;
    let id = format!("hearth-init-{}", crate::util::rand_hex(4));
    si.write_all(format!("{}\n", json!({"type": "control_request", "request_id": id, "request": {"subtype": "initialize"}})).as_bytes()).await.ok()?; si.flush().await.ok()?;
    let found = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        let mut rd = tokio::io::BufReader::new(so).lines();
        while let Ok(Some(l)) = rd.next_line().await {
            let Ok(o) = serde_json::from_str::<Value>(&l) else { continue };
            if o.get("type").and_then(|x| x.as_str()) == Some("control_response") && o.pointer("/response/request_id").and_then(|x| x.as_str()) == Some(id.as_str()) { return o.pointer("/response/response").cloned(); }
        }
        None
    }).await.ok().flatten();
    drop(si); let _ = p.start_kill(); let _ = p.wait().await;
    parse_init(&found?)
}
/// Starts asking Claude Code for its list (at the start, then every 6 hours). Not in tests with a stand-in Claude, unless asked for.
pub fn start_cli_updates() {
    if std::env::var_os("HEARTH_TEST").is_some() && std::env::var_os("HEARTH_CLI_MODELS").is_none() { return; }
    let first = std::env::var("HEARTH_CLI_DELAY_MS").ok().and_then(|x| x.parse::<u64>().ok()).unwrap_or(3000);
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(first)).await;
        loop {
            if let Some(cl) = crate::relay::find_claude() { if let Some(x) = ask_cli(&cl).await { *cli_cell().lock().unwrap() = Some(x); } }
            tokio::time::sleep(std::time::Duration::from_secs(6 * 3600)).await;
        }
    });
}
