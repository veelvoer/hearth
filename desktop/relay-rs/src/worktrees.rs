//! Chats on their own branch: each one works in a git worktree under <repo>/.hearth-worktrees/<name>, so several chats can change one
//! project at once. Port of relay/worktrees.js: the same names, checks and messages. The caller checks every folder against the projects folder.
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const DIR: &str = ".hearth-worktrees";
pub type Res = Result<Value, (u16, String)>;

struct G { ok: bool, out: String, err: String }
fn git(cwd: &str, args: &[&str]) -> G {
    match crate::util::cmd("git").arg("-C").arg(cwd).args(args).env("GIT_TERMINAL_PROMPT", "0").stdin(std::process::Stdio::null()).output() {
        Ok(o) => G { ok: o.status.success(), out: String::from_utf8_lossy(&o.stdout).to_string(), err: String::from_utf8_lossy(&o.stderr).to_string() },
        Err(e) => G { ok: false, out: String::new(), err: e.to_string() },
    }
}
fn last(r: &G) -> String { let t = if r.err.is_empty() { &r.out } else { &r.err }; let l: Vec<&str> = t.trim().lines().collect(); l[l.len().saturating_sub(2)..].join(" ") }
fn real(p: &str) -> PathBuf { std::fs::canonicalize(p).unwrap_or_else(|_| PathBuf::from(p)) }
fn ps(p: &Path) -> String { p.to_string_lossy().to_string() }
fn fail(code: u16, m: impl Into<String>) -> Res { Err((code, m.into())) }
fn rand4() -> String { crate::util::rand_hex(2) }

/// The main checkout of the repository [cwd] is in (also when [cwd] is one of its worktrees), or "" when it is not a git repository.
pub fn repo_of(cwd: &str) -> String {
    let r = git(cwd, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    if !r.ok { return String::new(); }
    let common = PathBuf::from(r.out.trim());
    if common.file_name().map(|n| n == ".git").unwrap_or(false) { common.parent().map(|p| ps(&real(&ps(p)))).unwrap_or_default() } else { String::new() }
}

/// A branch name as git and a folder name can both take it: a-z, 0-9, '-' and '/'.
pub fn clean_branch(s: &str) -> String {
    let low = s.to_lowercase();
    let mut dashed = String::new(); let mut bad = false;
    for c in low.chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '/' || c == '-' { dashed.push(c); bad = false; } else if !bad { dashed.push('-'); bad = true; } }
    let segs: Vec<String> = dashed.split('/').map(|x| { let mut o = String::new(); for c in x.chars() { if c == '-' && o.ends_with('-') { continue; } o.push(c); } o.trim_matches('-').to_string() }).filter(|x| !x.is_empty()).collect();
    let mut j = segs.join("/"); j.truncate(80);
    j.trim_end_matches(['-', '/']).to_string()
}
/// The first words of the prompt, for a branch name nobody typed.
pub fn slug_of(text: &str) -> String {
    let t: String = text.to_lowercase().chars().map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || crate::jsu::is_js_ws(c) { c } else { ' ' }).collect();
    let mut w = t.split(crate::jsu::is_js_ws).filter(|x| !x.is_empty()).take(4).collect::<Vec<_>>().join("-"); w.truncate(30);
    let w = w.trim_end_matches('-').to_string();
    if w.is_empty() { "chat".into() } else { w }
}
fn has_branch(repo: &str, b: &str) -> bool { git(repo, &["rev-parse", "--verify", "--quiet", &format!("refs/heads/{b}")]).ok }
fn current(repo: &str) -> String { let r = git(repo, &["symbolic-ref", "--short", "-q", "HEAD"]); if r.ok { r.out.trim().to_string() } else { String::new() } }

fn exclude(repo: &str) {
    let r = git(repo, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    if !r.ok { return; }
    let f = Path::new(r.out.trim()).join("info").join("exclude");
    let t = std::fs::read_to_string(&f).unwrap_or_default();
    let line = format!("{DIR}/");
    if t.split('\n').any(|l| l.trim() == line) { return; }
    if let Some(d) = f.parent() { let _ = std::fs::create_dir_all(d); }
    use std::io::Write;
    if let Ok(mut h) = std::fs::OpenOptions::new().create(true).append(true).open(&f) { let _ = write!(h, "{}{line}\n", if !t.is_empty() && !t.ends_with('\n') { "\n" } else { "" }); }
}

/// A new branch from [base] (default: the branch the project is on) checked out in its own folder.
pub fn create(cwd: &str, branch: &str, base: &str, text: &str) -> Res {
    let repo = repo_of(cwd);
    if repo.is_empty() { return fail(400, "This project is not a git repository, so it cannot get its own branch."); }
    let mut base = base.trim().to_string();
    if !base.is_empty() { if base.starts_with('-') || !git(&repo, &["rev-parse", "--verify", "--quiet", &format!("{base}^{{commit}}")]).ok { return fail(400, format!("There is no branch \"{base}\" to start from.")); } }
    else { base = current(&repo); if base.is_empty() { base = "HEAD".into(); } }
    if !git(&repo, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok { return fail(400, "This repository has no commits yet. Make a first commit, then try again."); }
    let mut b = clean_branch(branch);
    if !branch.is_empty() && b.is_empty() { return fail(400, "That branch name has no usable letters. Use a-z, 0-9, - and /."); }
    if b.is_empty() { b = format!("hearth/{}-{}", slug_of(text), rand4()); }
    if !git(&repo, &["check-ref-format", "--branch", &b]).ok { return fail(400, format!("\"{b}\" is not a valid branch name.")); }
    if has_branch(&repo, &b) { return fail(400, format!("A branch named \"{b}\" already exists. Pick another name.")); }
    let dest = Path::new(&repo).join(DIR).join(b.replace('/', "-"));
    if dest.exists() { return fail(400, format!("The folder for \"{b}\" already exists. Pick another name.")); }
    exclude(&repo);
    let _ = std::fs::create_dir_all(Path::new(&repo).join(DIR));
    let r = git(&repo, &["worktree", "add", "-b", &b, &ps(&dest), &base]);
    if !r.ok { return fail(400, format!("Could not make the branch: {}", last(&r))); }
    git(&repo, &["config", &format!("branch.{b}.hearthBase"), if base == "HEAD" { "" } else { &base }]);
    Ok(json!({"ok": true, "path": ps(&dest), "branch": b, "base": base, "repo": repo}))
}

struct E { path: String, branch: String }
fn entries(repo: &str) -> Vec<E> {
    let r = git(repo, &["worktree", "list", "--porcelain"]);
    let mut out: Vec<E> = vec![];
    for l in r.out.split('\n') {
        if let Some(p) = l.strip_prefix("worktree ") { out.push(E { path: p.into(), branch: String::new() }); }
        else if let (Some(b), Some(cur)) = (l.strip_prefix("branch "), out.last_mut()) { cur.branch = b.strip_prefix("refs/heads/").unwrap_or(b).into(); }
    }
    out
}
fn ours(repo: &str) -> Vec<E> { let pre = Path::new(repo).join(DIR); entries(repo).into_iter().filter(|e| { let r = real(&e.path); r != pre && r.starts_with(&pre) }).collect() }
fn dirty(p: &str) -> bool { let r = git(p, &["status", "--porcelain"]); !r.ok || !r.out.trim().is_empty() }
fn base_of(repo: &str, b: &str) -> String { git(repo, &["config", "--get", &format!("branch.{b}.hearthBase")]).out.trim().to_string() }
fn counts(repo: &str, base: &str, b: &str) -> (i64, i64) {
    if base.is_empty() || b.is_empty() { return (0, 0); }
    let r = git(repo, &["rev-list", "--left-right", "--count", &format!("{base}...{b}")]);
    let n: Vec<i64> = r.out.split_whitespace().map(|x| x.parse().unwrap_or(0)).collect();
    (n.get(1).copied().unwrap_or(0), n.first().copied().unwrap_or(0))   // (ahead, behind)
}

/// The chats' branches of this project. [chat_of](paths) gives the newest chat id per folder, when known.
pub fn list(cwd: &str, chat_of: &dyn Fn(&[String]) -> std::collections::HashMap<String, String>) -> Value {
    let repo = repo_of(cwd);
    if repo.is_empty() { return json!({"repo": false, "worktrees": []}); }
    let ws = ours(&repo);
    let chats = chat_of(&ws.iter().map(|e| e.path.clone()).collect::<Vec<_>>());
    let out: Vec<Value> = ws.iter().map(|e| { let base = base_of(&repo, &e.branch); let (ahead, behind) = counts(&repo, &base, &e.branch);
        json!({"path": e.path, "branch": e.branch, "base": base, "ahead": ahead, "behind": behind, "dirty": dirty(&e.path), "chat": chats.get(&e.path).cloned().unwrap_or_default()}) }).collect();
    json!({"repo": true, "root": repo, "worktrees": out})
}

fn find(cwd: &str, p: &str) -> Result<(String, E), (u16, String)> {
    let repo = repo_of(cwd);
    if repo.is_empty() { return Err((400, "This project is not a git repository.".into())); }
    let want = real(p);
    match ours(&repo).into_iter().find(|e| real(&e.path) == want) { Some(w) if !p.is_empty() => Ok((repo, w)), _ => Err((404, "That branch folder is not one of this project's chat branches.".into())) }
}
fn who(repo: &str) -> Vec<String> {
    if git(repo, &["config", "user.email"]).ok { return vec![]; }
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_else(|_| "hearth".into());
    let host = crate::util::cmd("hostname").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    vec!["-c".into(), format!("user.name={}", std::env::var("GIT_AUTHOR_NAME").unwrap_or_else(|_| user.clone())), "-c".into(), format!("user.email={}", std::env::var("GIT_AUTHOR_EMAIL").unwrap_or_else(|_| format!("{user}@{host}")))]
}

/// Merges the chat's branch into its base with a merge commit: only when its folder is clean and git finds no conflicts.
pub fn merge(cwd: &str, p: &str) -> Res {
    let (repo, w) = find(cwd, p)?;
    if w.branch.is_empty() { return fail(409, "That folder is not on a branch."); }
    let base = base_of(&repo, &w.branch);
    if base.is_empty() || !has_branch(&repo, &base) { return fail(409, "The branch this one started from is not known or no longer exists, so there is nothing to merge into."); }
    if dirty(&w.path) { return fail(409, format!("\"{}\" has changes that are not committed yet. Ask Claude to commit them (or commit them yourself), then merge.", w.branch)); }
    let (ahead, _) = counts(&repo, &base, &w.branch);
    if ahead == 0 { return fail(409, format!("\"{}\" has no commits that are not in {base} yet.", w.branch)); }
    let at = entries(&repo).into_iter().find(|e| e.branch == base);   // the base is checked out somewhere (usually the project itself): merge there
    let mut place = at.map(|e| e.path).unwrap_or_default(); let mut temp = String::new();
    if !place.is_empty() && dirty(&place) { return fail(409, format!("{base} has changes that are not committed (in {place}). Commit or set them aside first.")); }
    if place.is_empty() {   // not checked out anywhere: merge in a short-lived folder of its own
        temp = ps(&Path::new(&repo).join(DIR).join(format!(".merge-{}", crate::util::rand_hex(3))));
        let t = git(&repo, &["worktree", "add", &temp, &base]);
        if !t.ok { return fail(500, format!("Could not prepare the merge: {}", last(&t))); }
        place = temp.clone();
    }
    let msg = format!("Merge {} into {base}", w.branch);
    let mut a: Vec<String> = who(&repo); a.extend(["merge", "--no-ff", "--no-edit", "-m", &msg, &w.branch].iter().map(|s| s.to_string()));
    let m = git(&place, &a.iter().map(|s| s.as_str()).collect::<Vec<_>>());
    let out = if !m.ok {
        let conflicts: Vec<String> = git(&place, &["diff", "--name-only", "--diff-filter=U"]).out.split('\n').filter(|x| !x.is_empty()).map(String::from).collect();
        git(&place, &["merge", "--abort"]);
        if conflicts.is_empty() { fail(409, format!("Not merged: {}", last(&m))) }
        else { fail(409, format!("Not merged: {} and {base} both changed {}{}. Nothing was changed. Ask Claude to merge {base} into its branch and fix the conflicts first.", w.branch, conflicts.iter().take(5).cloned().collect::<Vec<_>>().join(", "), if conflicts.len() > 5 { " and more" } else { "" })) }
    } else { Ok(json!({"ok": true, "branch": w.branch, "base": base, "commits": ahead})) };
    if !temp.is_empty() { git(&repo, &["worktree", "remove", "--force", &temp]); }
    out
}

/// Removes the chat's folder, and its branch when asked. A folder with uncommitted changes only with force.
pub fn remove(cwd: &str, p: &str, delete_branch: bool, force: bool) -> Res {
    let (repo, w) = find(cwd, p)?;
    let name = if w.branch.is_empty() { crate::util::basename(&w.path) } else { w.branch.clone() };
    if !force && dirty(&w.path) { return fail(409, format!("\"{name}\" has changes that are not committed. Remove it anyway to throw them away.")); }
    let mut a = vec!["worktree", "remove"]; if force { a.push("--force"); } a.push(&w.path);
    let r = git(&repo, &a);
    if !r.ok { return fail(400, format!("Could not remove it: {}", last(&r))); }
    let mut deleted = false;
    if delete_branch && !w.branch.is_empty() { deleted = git(&repo, &["branch", "-D", &w.branch]).ok; if deleted { git(&repo, &["config", "--remove-section", &format!("branch.{}", w.branch)]); } }
    Ok(json!({"ok": true, "branch": w.branch, "branchDeleted": deleted}))
}

/// The local branches and the one checked out, for the "start from" picker.
pub fn branches(cwd: &str) -> Value {
    let repo = repo_of(cwd);
    if repo.is_empty() { return json!({"repo": false, "branches": [], "current": ""}); }
    let r = git(&repo, &["for-each-ref", "--sort=-committerdate", "--format=%(refname:short)", "refs/heads"]);
    json!({"repo": true, "branches": r.out.split('\n').filter(|x| !x.is_empty()).collect::<Vec<_>>(), "current": current(&repo)})
}

#[cfg(test)]
mod t {
    use super::*;
    #[test] fn names() {
        assert_eq!(clean_branch("Feature/Dark Mode!"), "feature/dark-mode");
        assert_eq!(clean_branch("--a//b--"), "a/b");
        assert_eq!(clean_branch("!!!"), "");
        assert_eq!(slug_of("Fix the Login page, please!"), "fix-the-login-page");
        assert_eq!(slug_of("..."), "chat");
    }
}
