//! Reading an answer aloud, with the voice the computer already has: espeak or speech-dispatcher on Linux, `say` on a Mac, SAPI on Windows.
//! The text goes in through stdin; only spd-say cannot do that and gets it as one argument (no shell is involved anywhere).
use std::io::Write;
use std::process::{Child, Command, Stdio};
use std::sync::{Mutex, OnceLock};

static NOW: Mutex<Option<(u64, Child)>> = Mutex::new(None);

/// What a voice should say: no code, no signs of the markup, a link by its name.
pub fn words(md: &str) -> String {
    let mut out: Vec<String> = vec![]; let mut code = false;
    for l in md.lines() {
        let s = l.trim();
        if s.starts_with("```") || s.starts_with("~~~") { if !code { out.push("There is code here, see the screen.".into()); } code = !code; continue; }
        if code || s.is_empty() || s.chars().all(|c| "-|:=*_ ".contains(c)) { continue; }
        let s = s.trim_start_matches(|c| c == '#' || c == '>' || c == ' '); let s = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")).unwrap_or(s);
        let mut line = String::new(); let cs: Vec<char> = s.chars().collect(); let mut i = 0;
        while i < cs.len() {
            if cs[i] == '[' { if let Some(e) = (i..cs.len()).find(|&j| cs[j] == ']') { if cs.get(e + 1) == Some(&'(') { if let Some(z) = (e..cs.len()).find(|&j| cs[j] == ')') { line.extend(&cs[i + 1..e]); i = z + 1; continue; } } } }
            match cs[i] { '*' | '`' => {} '|' => line.push(','), c => line.push(c) }
            i += 1;
        }
        let line = line.trim().trim_matches(',').trim().to_string(); if line.is_empty() { continue; }
        out.push(if line.ends_with(|c: char| ".!?:;,".contains(c)) { line } else { line + "." });
    }
    out.join("\n")
}

/// The language of a text, by its small words: espeak reads everything as English when nobody tells it. Unsure means English.
fn language(text: &str) -> &'static str {
    const L: [(&str, &[&str]); 5] = [
        ("en", &["the", "and", "is", "of", "to", "it", "you", "that", "with", "for"]), ("nl", &["de", "het", "een", "en", "van", "ik", "je", "niet", "dat", "met", "is", "voor"]),
        ("de", &["der", "die", "das", "und", "ist", "nicht", "ich", "ein", "mit", "für", "zu"]), ("fr", &["le", "la", "les", "et", "est", "une", "des", "pas", "pour", "que", "dans"]),
        ("es", &["el", "los", "y", "es", "una", "para", "que", "con", "del", "por", "las"])];
    let low = text.to_lowercase(); let mut n = [0usize; 5];
    for w in low.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).take(600) { for (i, (_, l)) in L.iter().enumerate() { if l.contains(&w) { n[i] += 1; } } }
    let best = (1..5).max_by_key(|&i| n[i]).unwrap_or(0); if n[best] >= 3 && n[best] * 2 > n[0] * 3 { L[best].0 } else { "en" }
}

fn on_path(p: &str) -> bool { std::env::var_os("PATH").map(|x| std::env::split_paths(&x).any(|d| d.join(p).is_file())).unwrap_or(false) }
fn voice() -> Option<(&'static str, Vec<&'static str>)> {
    if cfg!(target_os = "macos") { return Some(("say", vec!["-f", "-"])); }
    if cfg!(windows) { return Some(("powershell", vec!["-NoProfile", "-WindowStyle", "Hidden", "-Command", "[Console]::InputEncoding=[Text.Encoding]::UTF8; $t=[Console]::In.ReadToEnd(); Add-Type -AssemblyName System.Speech; (New-Object System.Speech.Synthesis.SpeechSynthesizer).Speak($t)"])); }
    [("espeak-ng", vec!["--stdin"]), ("espeak", vec!["--stdin"]), ("spd-say", vec!["-w"])].into_iter().find(|(p, _)| on_path(p))
}
/// Whether this computer can speak at all: without a voice there is no button.
pub fn can() -> bool { static C: OnceLock<bool> = OnceLock::new(); *C.get_or_init(|| voice().is_some()) }
pub fn key(s: &str) -> u64 { use std::hash::{Hash, Hasher}; let mut h = std::collections::hash_map::DefaultHasher::new(); s.hash(&mut h); h.finish() }

/// Is this answer being read now?
pub fn reading(k: u64) -> bool {
    let mut n = NOW.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, c)) = n.as_mut() { if !matches!(c.try_wait(), Ok(None)) { *n = None; } }
    n.as_ref().map(|(x, _)| *x == k).unwrap_or(false)
}
pub fn stop() { if let Some((_, mut c)) = NOW.lock().unwrap_or_else(|e| e.into_inner()).take() { let _ = c.kill(); let _ = c.wait(); if voice().map(|v| v.0) == Some("spd-say") { let _ = Command::new("spd-say").arg("-S").spawn().map(|mut c| c.wait()); } } }
/// Starts reading, or stops when this answer is being read already.
pub fn toggle(md: &str) -> Result<(), String> {
    let k = key(md); if reading(k) { stop(); return Ok(()); }
    stop(); let (p, args) = voice().ok_or("This computer has no voice.")?;
    let mut cmd = Command::new(p); cmd.args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
    if p.starts_with("espeak") { cmd.args(["-v", language(&words(md))]); }
    if p == "spd-say" { cmd.args(["-l", language(&words(md))]); cmd.arg("--").arg(words(md).chars().take(20_000).collect::<String>()); }
    #[cfg(windows)] { use std::os::windows::process::CommandExt; cmd.creation_flags(0x0800_0000); }
    let mut c = cmd.spawn().map_err(|e| format!("Could not read aloud: {e}"))?;
    let (text, pipe) = (words(md), c.stdin.take());
    std::thread::spawn(move || { if let Some(mut i) = pipe { let _ = i.write_all(text.as_bytes()); } });
    *NOW.lock().unwrap_or_else(|e| e.into_inner()) = Some((k, c)); Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn the_voice_speaks_the_language_of_the_answer() {
        assert_eq!(language("I added 6 tests and all of them pass. The parser is ready for you."), "en"); assert_eq!(language("Klaar. Ik heb het zoekvak boven de lijst gezet, en de tests van de parser slagen."), "nl");
        assert_eq!(language("Das ist fertig. Die Suche filtert und zeigt nicht mehr alles, ich habe ein Feld für dich."), "de"); assert_eq!(language("C'est fait. La recherche est dans la barre et les tests passent, pas de souci pour toi."), "fr"); assert_eq!(language("npm run build"), "en");
    }
    #[test] fn a_voice_gets_words_not_markup() {
        assert_eq!(words("## Done\n\nAll **48** tests pass, see [the log](http://x/y).\n\n```sh\nrm -rf x\n```\n- one\n- two!"), "Done.\nAll 48 tests pass, see the log.\nThere is code here, see the screen.\none.\ntwo!");
        assert_eq!(words("| a | b |\n|---|---|\n| 1 | 2 |"), "a , b.\n1 , 2.");
        assert_eq!(words("a [b c"), "a [b c.");
    }
}
