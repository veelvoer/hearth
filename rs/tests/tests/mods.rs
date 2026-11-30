// Mods: single .hearthmod files. The AI's chats are hidden from the chat list, imports start switched off, files can be
// switched on, exported and deleted. Fake "claude" that writes a mod file like the mod AI would.
use hearth_tests::*;
use serde_json::{json, Value};
fn arr(v: &Value) -> Vec<Value> { v.as_array().cloned().unwrap_or_default() }

const CLAUDE: &str = r#"#!/usr/bin/env python3
import sys, os, json, re, datetime
text = sys.stdin.read(); a = sys.argv
def opt(k): return a[a.index(k) + 1] if k in a else ''
log = os.path.join(os.environ['HOME'], 'runs.jsonl')
open(log, 'a').write(json.dumps({'cwd': os.getcwd(), 'sys': opt('--append-system-prompt'), 'adddir': opt('--add-dir'), 'model': opt('--model'), 'mode': opt('--permission-mode'), 'deny': opt('--disallowedTools'), 'allow': opt('--allowedTools')}) + '\n')
mods = opt('--add-dir')
if mods:
    os.makedirs(mods, exist_ok=True)
    open(os.path.join(mods, 'pink-header.hearthmod'), 'w').write('---\nid: pink-header\nname: Pink header\ndescription: A pink top bar\nversion: 1\nauthor: test\n---\n=== css ===\n#nav { background: pink; }\n')
sid = 'fake-mod-1'; cwd = os.getcwd()
pd = os.path.join(os.environ['HOME'], '.claude', 'projects', re.sub('[^A-Za-z0-9]', '-', cwd)); os.makedirs(pd, exist_ok=True)
ts = datetime.datetime.utcnow().isoformat() + 'Z'
with open(os.path.join(pd, sid + '.jsonl'), 'a') as f:
    f.write(json.dumps({'type': 'user', 'cwd': cwd, 'timestamp': ts, 'message': {'content': text.strip()}}) + '\n')
    f.write(json.dumps({'type': 'assistant', 'cwd': cwd, 'timestamp': ts, 'message': {'content': [{'type': 'text', 'text': 'made it'}]}}) + '\n')
def out(o): sys.stdout.write(json.dumps(o) + '\n'); sys.stdout.flush()
out({'type': 'system', 'subtype': 'init', 'session_id': sid, 'model': 'fake'}); out({'type': 'result', 'is_error': False, 'result': 'ok'})
"#;

const SHARED: &str = "---\nid: wide-chat\nname: Wide chat\ndescription: Wider chat column\nversion: 2\nauthor: a friend\n---\n=== css ===\n.col { max-width: 1000px; }\n=== js ===\n(function(){ try { console.log('wide'); } catch (e) {} })();\n";

#[test]
fn mods() {
    let env = Env::new("mods");
    env.stub("claude", CLAUDE);
    let relay = Relay::start(&env, Opts::new());
    let a = relay.api(); let tok = relay.token.clone();
    let mut c = Checks::new();
    let runs = || env.read("home/runs.jsonl").lines().filter_map(|l| serde_json::from_str::<serde_json::Value>(l).ok()).collect::<Vec<_>>();

    a.t("POST", "/sessions/new/send", &tok, Some(json!({"text": "make the header pink", "kind": "mod", "model": "opus", "mode": "plan"})));
    wait_for(8000, || !runs().is_empty()); sleep(1500);
    let r = &runs()[0];
    c.ok_x("1 the mod AI runs in its own work folder with the mod instructions", jstr(&r["cwd"]).ends_with("mods-work") && jstr(&r["sys"]).contains("hearthmod") && jstr(&r["adddir"]).ends_with("mods"), r.to_string());
    c.ok_x("1b it runs on Haiku, never asks (files pre-allowed, no commands)", r["model"] == "haiku" && r["mode"] == "acceptEdits" && jstr(&r["allow"]).contains("Write") && jstr(&r["deny"]).contains("Bash"), r.to_string());
    let l = a.t("GET", "/mods", &tok, None).j;
    c.ok_x("2 the file it wrote is a mod, switched on", arr(&l["mods"]).len() == 1 && l["mods"][0]["id"] == "pink-header" && l["mods"][0]["enabled"] == true && l["mods"][0]["hasCss"] == true, l.to_string());
    let sess = a.t("GET", "/sessions", &tok, None).j;
    c.ok("3 its chat is not in the normal chat list", !arr(&sess).iter().any(|s| s["id"] == "fake-mod-1"));
    let mc = a.t("GET", "/mods/chats", &tok, None).j;
    c.ok_x("4 but it is in the mod chats", arr(&mc).iter().any(|s| s["id"] == "fake-mod-1"), mc.to_string());

    let bad = a.t("POST", "/mods", &tok, Some(json!({"import": "not a mod"})));
    c.ok("5 a file that is no mod is refused with a reason", bad.code == 400 && !jstr(&bad.j["error"]).is_empty());
    let imp = a.t("POST", "/mods", &tok, Some(json!({"import": SHARED})));
    let l = a.t("GET", "/mods?full=1", &tok, None).j;
    let wide = arr(&l["mods"]).into_iter().find(|m| m["id"] == "wide-chat").unwrap_or_default();
    c.ok_x("6 an imported mod arrives switched OFF, with its code", imp.code == 200 && wide["enabled"] == false && jstr(&wide["js"]).contains("wide") && jstr(&wide["css"]).contains("1000px"), l.to_string());
    a.t("POST", "/mods", &tok, Some(json!({"id": "wide-chat", "enabled": true})));
    let l = a.t("GET", "/mods", &tok, None).j;
    c.ok("7 it can be switched on", arr(&l["mods"]).iter().any(|m| m["id"] == "wide-chat" && m["enabled"] == true));
    let ex = a.t("GET", "/mods/wide-chat", &tok, None).j;
    c.ok_x("8 export gives back the file as it was", jstr(&ex["text"]) == SHARED, ex.to_string());
    let edited = SHARED.replace("1000px", "1200px").replace("version: 2", "version: 3");
    let sv = a.t("POST", "/mods", &tok, Some(json!({"id": "wide-chat", "save": edited})));
    let l = a.t("GET", "/mods?full=1", &tok, None).j;
    let w = arr(&l["mods"]).into_iter().find(|m| m["id"] == "wide-chat").unwrap_or_default();
    c.ok_x("8b an edited mod is saved, still switched on", sv.code == 200 && jstr(&w["css"]).contains("1200px") && w["version"] == "3" && w["enabled"] == true, w.to_string());
    c.ok("8c a save with another id is refused", a.t("POST", "/mods", &tok, Some(json!({"id": "wide-chat", "save": SHARED.replace("id: wide-chat", "id: other")}))).code == 400);
    c.ok("8d a broken edit is refused", a.t("POST", "/mods", &tok, Some(json!({"id": "wide-chat", "save": "nope"}))).code == 400);
    a.t("POST", "/mods", &tok, Some(json!({"id": "wide-chat", "delete": true})));
    c.ok("9 delete removes it", a.t("GET", "/mods/wide-chat", &tok, None).code == 404);
    let ph = a.t("POST", "/mods", &tok, Some(json!({"import": "---\nid: warm\nname: Warm\ndescription: x\nversion: 1\n---\n=== phone ===\naccent: #d97757\ntext-scale: 3\nbogus: 1\n"})));
    let l = a.t("GET", "/mods", &tok, None).j;
    let warm = arr(&l["mods"]).into_iter().find(|m| m["id"] == "warm").unwrap_or_default();
    c.ok_x("9b a phone-only mod: accent kept, text scale limited, unknown lines ignored", ph.code == 200 && warm["phone"]["accent"] == "#d97757" && warm["phone"]["text-scale"] == 1.4 && warm["phone"].get("bogus").is_none() && warm["hasPhone"] == true, warm.to_string());
    c.ok("10 a path as id is refused", a.t("GET", "/mods/..%2Fcfg", &tok, None).code == 404);
    c.finish();
}
