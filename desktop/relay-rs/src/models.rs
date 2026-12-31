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
pub const EFFORTS: [(&str, &str, &str); 7] = [("", "Default", ""), ("low", "Low", "Quick answers, least usage"), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Extra high", "Best for most coding"), ("max", "Max", "Hardest problems, most usage"), ("ultracode", "Ultracode", "Extra high, and several Claudes work together on big tasks. Uses much more")];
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
    json!({
        "aliases": ALIASES.iter().map(|a| item(a.0, a.1, a.2)).collect::<Vec<_>>(),
        "families": families(),
        "updated": updated,
        "efforts": EFFORTS.iter().map(|e| item(e.0, e.1, e.2)).collect::<Vec<_>>(),
        "extra": extra,
    })
}
