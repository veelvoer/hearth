//! Which login Claude Code uses when Hearth starts it. In a terminal Claude Code asks before it uses an ANTHROPIC_API_KEY it finds
//! in the environment, and otherwise uses your Claude login. Without a terminal it takes that key without asking, so an old or wrong
//! key made every message fail ("Invalid API key") although you were logged in. Here the rule is the terminal's, and when one way is
//! refused the other is tried. The same as relay/login.js.
use crate::util::*;
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

static CHOICE: AtomicU8 = AtomicU8::new(0);   // 0: by the rule below, 1: leave the key out, 2: use the key

fn claude_json() -> Value { read_json(&home().join(".claude.json")).unwrap_or(Value::Null) }
/// Is there a Claude login on this computer (a subscription or Console login, not a key)?
pub fn logged_in() -> bool {
    let o = read_json(&home().join(".claude").join(".credentials.json")).unwrap_or(Value::Null);
    !o.g("claudeAiOauth").s("accessToken").is_empty() || claude_json().g("oauthAccount").is_object() || std::env::var("CLAUDE_CODE_OAUTH_TOKEN").map(|v| !v.is_empty()).unwrap_or(false)
}
fn env_key() -> Option<String> { std::env::var("ANTHROPIC_API_KEY").ok().map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) }
/// You said yes to this key in the terminal: Claude Code remembers its last 20 characters.
fn approved(k: &str) -> bool { let c: Vec<char> = k.chars().collect(); let end: String = c[c.len().saturating_sub(20)..].iter().collect(); arr(claude_json().g("customApiKeyResponses").g("approved")).iter().any(|x| x.as_str() == Some(end.as_str())) }
/// Claude through a company gateway, Bedrock or Vertex: the key belongs to that, leave it alone.
fn gateway() -> bool { ["ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX", "CLAUDE_CODE_USE_FOUNDRY"].iter().any(|k| std::env::var(k).map(|v| !v.is_empty() && v != "0").unwrap_or(false)) }

/// Is there any way in: a login, a key, or a company gateway?
pub fn any() -> bool { logged_in() || env_key().is_some() || gateway() || claude_json().g("primaryApiKey").is_string() }
/// A new login: begin with the rule again.
pub fn fresh() { CHOICE.store(0, Ordering::Relaxed); }

/// Should a key from outside Hearth be left out?
pub fn skip_key() -> bool { match CHOICE.load(Ordering::Relaxed) { 1 => true, 2 => false, _ => !gateway() && env_key().map(|k| !approved(&k)).unwrap_or(false) && logged_in() } }
/// Claude refused how it was logged in: is there another way to try? Remembers it for the next runs.
pub fn other_way(message: &str) -> bool {
    let bad_key = message.to_lowercase().contains("api key") || message.to_lowercase().contains("x-api-key");
    let c = CHOICE.load(Ordering::Relaxed);
    if bad_key && !skip_key() && c != 1 && logged_in() { CHOICE.store(1, Ordering::Relaxed); return true; }
    if !bad_key && skip_key() && c == 0 && env_key().is_some() { CHOICE.store(2, Ordering::Relaxed); return true; }
    false
}
/// Left over from the Claude session Hearth itself was started from: a new chat is not part of that.
pub fn leftover(k: &str) -> bool {
    let k = k.to_uppercase();
    k == "CLAUDECODE" || ["ENTRYPOINT", "SSE_PORT", "EXECPATH", "SESSION", "MESSAGING", "PARENT", "CHILD", "REMOTE"].iter().any(|x| k.strip_prefix("CLAUDE_CODE_").map(|r| r.starts_with(x)).unwrap_or(false)) || ["SESSION", "AGENT", "PID"].iter().any(|x| k.strip_prefix("CLAUDE_").map(|r| r.starts_with(x)).unwrap_or(false))
}
/// Goes into --settings: it also wins from a key in Claude's own settings file or in a shell profile.
pub fn settings() -> Value { json!({"ANTHROPIC_API_KEY": ""}) }

/// The settings files for a chat: with and without the line that leaves the key out. Written in one go, so a chat that starts at the same moment never reads half a file.
pub fn write_settings(dir: &Path, base: &Value) { write_settings_as(dir, base, "run-settings"); }
/// The same under another name (a chat with Ultracode on gets its own pair, so the others keep theirs).
pub fn write_settings_as(dir: &Path, base: &Value, stem: &str) {
    let mut out = base.clone(); set(&mut out, "env", settings());
    let (a, b) = (format!("{stem}.json"), format!("{stem}-login.json"));
    for (name, v) in [(a.as_str(), base), (b.as_str(), &out)] {
        let t = v.to_string(); let p = dir.join(name);
        if std::fs::read_to_string(&p).map(|x| x == t).unwrap_or(false) { continue; }
        write_json_private(&p, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_refused_key_is_left_out_only_with_a_login() { let had = logged_in(); let r = other_way("Invalid API key · Fix external API key"); assert_eq!(r, had); if had { assert!(skip_key()); assert!(!other_way("Invalid API key"), "never twice"); } CHOICE.store(0, Ordering::Relaxed); }
}
