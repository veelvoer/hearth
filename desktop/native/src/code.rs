//! Colours for code and the lines an edit changed: the same as Code.kt on the phone.
use eframe::egui::{text::LayoutJob, Color32, FontFamily, FontId, TextFormat};
use serde_json::Value;

const WORDS: &str = " abstract and as async await break case catch class const continue def default defer del do elif else enum export extends false final finally fn for from fun func function if impl implements import in interface is let match mod module mut new nil none null None not object of or override package pass private protected pub public raise return self static struct super switch this throw trait True False true try type undefined use val var void when where while with yield int string bool boolean float double long char echo then fi done esac select insert update delete create table ";
const HASH: [&str; 18] = ["py", "python", "sh", "bash", "zsh", "shell", "yaml", "yml", "toml", "rb", "ruby", "dockerfile", "makefile", "ini", "conf", "r", "perl", "nix"];
const PLAIN: [&str; 9] = ["text", "txt", "plain", "output", "log", "console", "md", "markdown", "diff"];
pub const INK: Color32 = Color32::from_rgb(0xED, 0xE8, 0xE2);
pub const BACK: Color32 = Color32::from_rgb(0x1A, 0x18, 0x16);
const WORD: Color32 = Color32::from_rgb(0xFF, 0xA9, 0x8C); const STR: Color32 = Color32::from_rgb(0xB9, 0xD8, 0xA0);
const NUM: Color32 = Color32::from_rgb(0xE3, 0xC6, 0x7A); pub const NOTE: Color32 = Color32::from_rgb(0xA3, 0x9B, 0x94);
pub const PLUS: Color32 = Color32::from_rgb(0xA9, 0xDC, 0xA0); pub const MINUS: Color32 = Color32::from_rgb(0xFF, 0xB4, 0xAB);

/// The code cut into pieces with their colour. One pass, the same for every language.
pub fn pieces(code: &str, lang: &str) -> Vec<(String, Color32)> {
    let l = lang.trim().to_lowercase();
    if PLAIN.contains(&l.as_str()) || code.len() > 20_000 { return vec![(code.to_string(), INK)]; }
    let hash = HASH.contains(&l.as_str()); let c: Vec<char> = code.chars().collect(); let n = c.len();
    let mut out: Vec<(String, Color32)> = vec![]; let mut i = 0;
    let mut push = |s: String, col: Color32| { if let Some(last) = out.last_mut() { if last.1 == col { last.0.push_str(&s); return; } } out.push((s, col)); };
    while i < n {
        let st = i; let ch = c[i];
        if (!hash && ch == '/' && c.get(i + 1) == Some(&'/')) || (hash && ch == '#' && (i == 0 || c[i - 1].is_whitespace())) { while i < n && c[i] != '\n' { i += 1; } push(c[st..i].iter().collect(), NOTE); }
        else if !hash && ch == '/' && c.get(i + 1) == Some(&'*') { i += 2; while i < n && !(c[i] == '/' && c[i - 1] == '*') { i += 1; } i = (i + 1).min(n); push(c[st..i].iter().collect(), NOTE); }
        else if ch == '"' || ch == '\'' || (ch == '`' && !hash) {
            let mut j = i + 1; while j < n && c[j] != ch && (ch == '`' || c[j] != '\n') { j += if c[j] == '\\' { 2 } else { 1 }; }
            if j < n && c[j] == ch { i = j + 1; push(c[st..i].iter().collect(), STR); } else { i += 1; push(ch.to_string(), INK); }   // an apostrophe in a sentence is not a text
        }
        else if ch.is_alphabetic() || ch == '_' { while i < n && (c[i].is_alphanumeric() || c[i] == '_') { i += 1; } let w: String = c[st..i].iter().collect(); let k = WORDS.contains(&format!(" {w} ")); push(w, if k { WORD } else { INK }); }
        else if ch.is_ascii_digit() { while i < n && (c[i].is_alphanumeric() || c[i] == '.' || c[i] == '_') { i += 1; } push(c[st..i].iter().collect(), NUM); }
        else { i += 1; push(ch.to_string(), INK); }
    }
    out
}
pub fn paint(code: &str, lang: &str, size: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    for (s, c) in pieces(code, lang) { job.append(&s, 0.0, TextFormat { font_id: FontId::new(size, FontFamily::Monospace), color: c, line_height: Some(size * 1.5), ..Default::default() }); }
    job
}

/// What an Edit or Write changed, as lines that start with "-", "+" or a space.
pub fn change(name: &str, input: &Value) -> String {
    let g = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let one = |old: String, new: String| -> String {
        let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
        let mut s = 0; while s < a.len() && s < b.len() && a[s] == b[s] { s += 1; }
        let mut e = 0; while e < a.len() - s && e < b.len() - s && a[a.len() - 1 - e] == b[b.len() - 1 - e] { e += 1; }
        let mut o: Vec<String> = vec![]; if s > 0 { o.push(format!(" {}", a[s - 1])); }
        for x in &a[s..a.len() - e] { o.push(format!("-{x}")); } for x in &b[s..b.len() - e] { o.push(format!("+{x}")); }
        if e > 0 { o.push(format!(" {}", a[a.len() - e])); } o.join("\n")
    };
    match name {
        "Edit" | "NotebookEdit" => one(g(input, "old_string"), g(input, "new_string")),
        "MultiEdit" => input.get("edits").and_then(|x| x.as_array()).map(|l| l.iter().map(|x| one(g(x, "old_string"), g(x, "new_string"))).collect::<Vec<_>>().join("\n")).unwrap_or_default(),
        "Write" => g(input, "content").lines().map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}
/// "+3 −1" for a change.
pub fn counts(c: &str) -> String {
    let (p, m) = (c.lines().filter(|l| l.starts_with('+')).count(), c.lines().filter(|l| l.starts_with('-')).count());
    [if p > 0 { format!("+{p}") } else { String::new() }, if m > 0 { format!("−{m}") } else { String::new() }].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn nothing_of_the_code_gets_lost() { for (l, c) in [("js", "const a = \"x // y\"; // note\nreturn 12.5;"), ("py", "def f(x): # it's\n  return 'a'"), ("", "it's 5 o'clock /* open"), ("rs", "é \"\\")] { assert_eq!(pieces(c, l).iter().map(|x| x.0.clone()).collect::<String>(), c); } }
    #[test]
    fn words_and_notes_have_their_colour() { let p = pieces("return x // y", "js"); assert_eq!(p[0], ("return".into(), WORD)); assert_eq!(p.last().unwrap().1, NOTE); }
    #[test]
    fn only_the_changed_lines_show() { let c = change("Edit", &json!({"old_string": "a\nb\nc\nd", "new_string": "a\nb\nX\nd"})); assert_eq!(c, " b\n-c\n+X\n d"); assert_eq!(counts(&c), "+1 −1"); assert_eq!(change("Write", &json!({"content": "a\nb"})), "+a\n+b"); assert_eq!(change("Bash", &json!({"command": "ls"})), ""); }
}
