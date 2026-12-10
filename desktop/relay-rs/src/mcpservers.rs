//! Your own MCP servers (for example a second brain), chosen per chat. They are kept in the relay's private config file (the keys never
//! leave it: the apps only see "has a key"), and the ones a chat uses are handed to Claude Code when it starts.
use crate::util::*;
use serde_json::{json, Value};

/// A name Claude Code accepts for a server (it becomes the start of the tool names): letters, digits, dash and underscore.
pub fn clean_name(s: &str) -> String { s.trim().chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect::<String>().trim_matches('_').chars().take(30).collect() }

/// Only web addresses: a command to run is not accepted here (a key and a link are all a normal server needs).
pub fn clean_url(s: &str) -> Option<String> {
    let u = url::Url::parse(s.trim()).ok()?;
    if u.scheme() != "https" && u.scheme() != "http" { return None; }
    u.host_str()?;
    if !u.username().is_empty() || u.password().is_some() { return None; }
    Some(u.to_string())
}

/// What the apps may see: no key.
pub fn public(list: &[Value]) -> Value {
    Value::Array(list.iter().map(|x| json!({"id": x.s("id"), "name": x.s("name"), "url": x.s("url"), "hasKey": !x.s("token").is_empty(), "default": x.t("default"), "allow": x.t("allow")})).collect())
}

/// The servers a chat uses: the ones picked for it, or (nothing picked yet) the ones marked "use in every chat".
pub fn for_chat(all: &[Value], picked: &Value) -> Vec<Value> {
    match picked.as_array() {
        Some(ids) => all.iter().filter(|x| ids.iter().any(|i| i.as_str() == Some(x.s("id").as_str()))).cloned().collect(),
        None => all.iter().filter(|x| x.t("default")).cloned().collect(),
    }
}

/// One entry of Claude Code's `--mcp-config`.
pub fn entry(x: &Value) -> Value {
    let mut e = json!({"type": "http", "url": x.s("url")});
    if !x.s("token").is_empty() { e["headers"] = json!({"Authorization": format!("Bearer {}", x.s("token"))}); }
    e
}

/// Adds, changes or removes a server. Returns the new list, or what is wrong.
pub fn apply(list: &mut Vec<Value>, b: &Value) -> Result<(), String> {
    if b.g("add").is_object() {
        let a = b.g("add");
        let name = clean_name(&a.s("name"));
        if name.is_empty() { return Err("Give the server a name.".into()); }
        if name == "meter" { return Err("That name is used by Hearth itself. Pick another.".into()); }
        let Some(url) = clean_url(&a.s("url")) else { return Err("The address must start with https:// (or http://) and have no user name or password in it.".into()) };
        if list.len() >= 20 { return Err("That is a lot of servers. Remove one first.".into()); }
        let old = list.iter().find(|x| x.s("name") == name).cloned();
        list.retain(|x| x.s("name") != name);
        // an empty key on an existing server keeps the key it has
        let token = if a.s("token").trim().is_empty() { old.as_ref().map(|o| o.s("token")).unwrap_or_default() } else { a.s("token").trim().to_string() };
        list.push(json!({"id": old.map(|o| o.s("id")).unwrap_or_else(|| rand_hex(4)), "name": name, "url": url, "token": token, "default": a.t("default"), "allow": a.t("allow")}));
    }
    if b.g("update").is_object() {
        let u = b.g("update"); let id = u.s("id");
        for x in list.iter_mut().filter(|x| x.s("id") == id) { if let Some(o) = x.as_object_mut() { for k in ["default", "allow"] { if u.get(k).is_some() { o.insert(k.into(), json!(u.t(k))); } } } }
    }
    if b.t("remove") { let id = vstr(b.g("remove")); list.retain(|x| x.s("id") != id); }
    Ok(())
}

/// Asks the server which tools it offers (MCP over HTTP: initialize, then tools/list). The answer may be plain JSON or an event stream.
pub async fn test(url: &str, token: &str) -> Result<Vec<String>, String> {
    let c = reqwest::Client::builder().timeout(std::time::Duration::from_secs(12)).build().map_err(|e| e.to_string())?;
    let post = |body: Value, sid: Option<String>| {
        let mut r = c.post(url).header("Content-Type", "application/json").header("Accept", "application/json, text/event-stream").json(&body);
        if !token.is_empty() { r = r.header("Authorization", format!("Bearer {token}")); }
        if let Some(s) = sid { r = r.header("Mcp-Session-Id", s); }
        r.send()
    };
    let r = post(json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "hearth", "version": "1"}}}), None).await.map_err(|e| format!("Cannot reach it: {e}"))?;
    if r.status().as_u16() == 401 || r.status().as_u16() == 403 { return Err("The server did not accept the key.".into()); }
    if !r.status().is_success() { return Err(format!("The server answered {}.", r.status().as_u16())); }
    let sid = r.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()).map(|s| s.to_string());
    let _ = r.text().await;
    let _ = post(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}), sid.clone()).await;
    let r = post(json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}), sid).await.map_err(|e| format!("Cannot reach it: {e}"))?;
    if !r.status().is_success() { return Err(format!("The server answered {}.", r.status().as_u16())); }
    let text = r.text().await.map_err(|e| e.to_string())?;
    tools_in(&text).ok_or_else(|| "The server did not list any tools. Is this an MCP address?".to_string())
}

/// The tool names in an answer to tools/list (plain JSON, or a stream with `data:` lines).
pub fn tools_in(text: &str) -> Option<Vec<String>> {
    let parse = |t: &str| serde_json::from_str::<Value>(t).ok();
    let v = parse(text.trim()).or_else(|| text.lines().filter_map(|l| l.strip_prefix("data:")).find_map(|d| parse(d.trim())))?;
    let list = v.get("result")?.get("tools")?.as_array()?;
    Some(list.iter().filter_map(|t| t.get("name").and_then(|n| n.as_str()).map(|s| s.to_string())).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_addresses_are_cleaned() {
        assert_eq!(clean_name(" My brain! "), "My_brain");
        assert_eq!(clean_url("https://brain.example.com/mcp").as_deref(), Some("https://brain.example.com/mcp"));
        assert!(clean_url("npx evil").is_none() && clean_url("file:///etc/passwd").is_none() && clean_url("https://u:p@x.com/").is_none());
    }
    #[test]
    fn add_keeps_the_key_when_none_is_given_and_hides_it() {
        let mut l = vec![];
        apply(&mut l, &json!({"add": {"name": "brain", "url": "https://b.example.com/mcp", "token": "secret", "default": true}})).unwrap();
        apply(&mut l, &json!({"add": {"name": "brain", "url": "https://b.example.com/mcp", "token": ""}})).unwrap();
        assert_eq!(l.len(), 1); assert_eq!(l[0].s("token"), "secret");
        assert!(!public(&l).to_string().contains("secret") && public(&l)[0]["hasKey"] == json!(true));
        assert!(apply(&mut l, &json!({"add": {"name": "meter", "url": "https://x.com"}})).is_err());
        let id = l[0].s("id"); apply(&mut l, &json!({"remove": id})).unwrap(); assert!(l.is_empty());
    }
    #[test]
    fn a_chat_uses_what_was_picked_or_the_defaults() {
        let l = vec![json!({"id": "a", "name": "one", "default": true}), json!({"id": "b", "name": "two"})];
        assert_eq!(for_chat(&l, &Value::Null).len(), 1);
        assert_eq!(for_chat(&l, &json!(["b"]))[0].s("name"), "two");
        assert!(for_chat(&l, &json!([])).is_empty());
        assert_eq!(entry(&json!({"url": "https://x/mcp", "token": "k"}))["headers"]["Authorization"], json!("Bearer k"));
    }
    #[test]
    fn tool_lists_are_read_from_json_and_from_streams() {
        let j = r#"{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"read_note"},{"name":"search_notes"}]}}"#;
        assert_eq!(tools_in(j).unwrap(), vec!["read_note", "search_notes"]);
        assert_eq!(tools_in(&format!("event: message\ndata: {j}\n\n")).unwrap().len(), 2);
        assert!(tools_in("not json").is_none());
    }
}
