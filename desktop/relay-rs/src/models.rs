//! The models you can pick, newest first per family: the same list as relay/models.js (change both).
use serde_json::{json, Value};
use std::sync::{Mutex, OnceLock};

/// (id, name, note)
pub const ALIASES: [(&str, &str, &str); 5] = [("", "Default", "What Claude Code uses"), ("opus", "Opus (latest)", ""), ("sonnet", "Sonnet (latest)", ""), ("haiku", "Haiku (latest)", ""), ("fable", "Fable (latest)", "")];
/// (family, name, note, [(id, name, note)])
pub const FAMILIES: [(&str, &str, &str, &[(&str, &str, &str)]); 4] = [
    ("fable", "Fable", "Most capable, slowest, most usage", &[("claude-fable-5-2", "Fable 5.2", ""), ("claude-fable-5-1", "Fable 5.1", ""), ("claude-fable-5", "Fable 5", "")]),
    ("opus", "Opus", "Strong all-rounder for hard work", &[("claude-opus-5-5", "Opus 5.5", ""), ("claude-opus-5", "Opus 5", ""), ("claude-opus-4-8", "Opus 4.8", ""), ("claude-opus-4-7", "Opus 4.7", ""), ("claude-opus-4-6", "Opus 4.6", ""), ("claude-opus-4-5", "Opus 4.5", "Retires Jan 2027")]),
    ("sonnet", "Sonnet", "Fast, good for everyday coding", &[("claude-sonnet-5-5", "Sonnet 5.5", ""), ("claude-sonnet-5", "Sonnet 5", ""), ("claude-sonnet-4-6", "Sonnet 4.6", "")]),
    ("haiku", "Haiku", "Fastest and lightest", &[("claude-haiku-5-5", "Haiku 5.5", ""), ("claude-haiku-4-5", "Haiku 4.5", "")]),
];
pub const EFFORTS: [(&str, &str, &str); 6] = [("", "Default", ""), ("low", "Low", "Quick answers, least usage"), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Extra high", "Best for most coding"), ("max", "Max", "Hardest problems, most usage")];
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
pub fn cli_model(m: &str) -> Option<String> { if m.is_empty() || !valid_model(m) { None } else if m == "fable" { Some(FABLE_LATEST.into()) } else { Some(m.into()) } }

fn item(id: &str, name: &str, note: &str) -> Value { if note.is_empty() { json!({"id": id, "name": name}) } else { json!({"id": id, "name": name, "note": note}) } }

/// The catalog, plus the models this machine's own chats used that are not in it (looked up at most once a minute).
pub fn catalog() -> Value {
    static EXTRA: OnceLock<Mutex<(f64, Vec<Value>)>> = OnceLock::new();
    let cell = EXTRA.get_or_init(|| Mutex::new((0.0, Vec::new())));
    let now = crate::util::now_ms();
    let extra = {
        let mut g = cell.lock().unwrap();
        if now - g.0 > 60000.0 {
            let known: std::collections::HashSet<&str> = FAMILIES.iter().flat_map(|f| f.3.iter().map(|m| m.0)).collect();
            let mut seen: Vec<String> = crate::core::sessions(&Default::default(), None, 300, &Default::default()).iter()
                .filter_map(|s| s.get("model").and_then(|v| v.as_str()).map(String::from)).filter(|m| id_ok(m) && !known.contains(m.as_str())).collect();
            seen.sort(); seen.dedup(); seen.reverse(); seen.truncate(30);
            *g = (now, seen.iter().map(|id| json!({"id": id, "name": crate::pricing::label_of(id)})).collect());
        }
        g.1.clone()
    };
    json!({
        "aliases": ALIASES.iter().map(|a| item(a.0, a.1, a.2)).collect::<Vec<_>>(),
        "families": FAMILIES.iter().map(|f| json!({"family": f.0, "name": f.1, "note": f.2, "models": f.3.iter().map(|m| item(m.0, m.1, m.2)).collect::<Vec<_>>()})).collect::<Vec<_>>(),
        "efforts": EFFORTS.iter().map(|e| item(e.0, e.1, e.2)).collect::<Vec<_>>(),
        "extra": extra,
    })
}
