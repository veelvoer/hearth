'use strict';
/* Chats on their own branch: each one works in a git worktree under <repo>/.hearth-worktrees/<name>, so several chats can change one
   project at once. Created, listed, merged back into the branch it came from, and removed. The caller checks every folder against the
   projects folder first. The Rust relay (relay-rs/src/worktrees.rs) does the same. */
const fs = require('fs');
const os = require('os');
const path = require('path');
const crypto = require('crypto');
const { spawnSync } = require('child_process');

const DIR = '.hearth-worktrees';
const git = (cwd, args) => {
  const r = spawnSync('git', ['-C', cwd, ...args], { timeout: 30000, maxBuffer: 8 * 1024 * 1024, encoding: 'utf8', env: { ...process.env, GIT_TERMINAL_PROMPT: '0' } });
  return { ok: r.status === 0, out: String(r.stdout || ''), err: String(r.stderr || '') };
};
const fail = (code, error) => ({ code, error });
const last = (r) => (r.err || r.out).trim().split('\n').slice(-2).join(' ');
const real = (p) => { try { return fs.realpathSync(p); } catch { return path.resolve(p); } };

/** The main checkout of the repository [cwd] is in (also when [cwd] is one of its worktrees), or '' when it is not a git repository. */
function repoOf(cwd) {
  const r = git(cwd, ['rev-parse', '--path-format=absolute', '--git-common-dir']);
  if (!r.ok) return '';
  const common = r.out.trim();
  return path.basename(common) === '.git' ? real(path.dirname(common)) : '';
}

/** A branch name as git and a folder name can both take it: a-z, 0-9, '-' and '/'. */
function cleanBranch(s) {
  return String(s || '').toLowerCase().replace(/[^a-z0-9/-]+/g, '-').split('/').map((x) => x.replace(/-+/g, '-').replace(/^-+|-+$/g, '')).filter(Boolean).join('/').slice(0, 80).replace(/[-/]+$/, '');
}
/** The first words of the prompt, for a branch name nobody typed. */
function slugOf(text) {
  const w = String(text || '').toLowerCase().replace(/[^a-z0-9\s]+/g, ' ').split(/\s+/).filter(Boolean).slice(0, 4).join('-').slice(0, 30).replace(/-+$/, '');
  return w || 'chat';
}
const hasBranch = (repo, b) => git(repo, ['rev-parse', '--verify', '--quiet', 'refs/heads/' + b]).ok;
const current = (repo) => { const r = git(repo, ['symbolic-ref', '--short', '-q', 'HEAD']); return r.ok ? r.out.trim() : ''; };

function exclude(repo) {
  const r = git(repo, ['rev-parse', '--path-format=absolute', '--git-common-dir']);
  if (!r.ok) return;
  const f = path.join(r.out.trim(), 'info', 'exclude');
  let t = ''; try { t = fs.readFileSync(f, 'utf8'); } catch { /* none yet */ }
  if (t.split('\n').some((l) => l.trim() === DIR + '/')) return;
  try { fs.mkdirSync(path.dirname(f), { recursive: true }); fs.appendFileSync(f, (t && !t.endsWith('\n') ? '\n' : '') + DIR + '/\n'); } catch { /* git still works, the folder just shows up as new */ }
}

/** A new branch from [base] (default: the branch the project is on) checked out in its own folder. */
function create(cwd, opts = {}) {
  const repo = repoOf(cwd);
  if (!repo) return fail(400, 'This project is not a git repository, so it cannot get its own branch.');
  let base = String(opts.base || '').trim();
  if (base) { if (/^-/.test(base) || !git(repo, ['rev-parse', '--verify', '--quiet', base + '^{commit}']).ok) return fail(400, `There is no branch "${base}" to start from.`); }
  else base = current(repo) || 'HEAD';
  if (!git(repo, ['rev-parse', '--verify', '--quiet', 'HEAD']).ok) return fail(400, 'This repository has no commits yet. Make a first commit, then try again.');
  let branch = cleanBranch(opts.branch);
  if (opts.branch && !branch) return fail(400, 'That branch name has no usable letters. Use a-z, 0-9, - and /.');
  if (!branch) branch = 'hearth/' + slugOf(opts.text) + '-' + crypto.randomBytes(2).toString('hex');
  if (!git(repo, ['check-ref-format', '--branch', branch]).ok) return fail(400, `"${branch}" is not a valid branch name.`);
  if (hasBranch(repo, branch)) return fail(400, `A branch named "${branch}" already exists. Pick another name.`);
  const dest = path.join(repo, DIR, branch.replace(/\//g, '-'));
  if (fs.existsSync(dest)) return fail(400, `The folder for "${branch}" already exists. Pick another name.`);
  exclude(repo);
  fs.mkdirSync(path.join(repo, DIR), { recursive: true });
  const r = git(repo, ['worktree', 'add', '-b', branch, dest, base]);
  if (!r.ok) return fail(400, 'Could not make the branch: ' + last(r));
  git(repo, ['config', 'branch.' + branch + '.hearthBase', base === 'HEAD' ? '' : base]);
  return { ok: true, path: dest, branch, base, repo };
}

function entries(repo) {
  const r = git(repo, ['worktree', 'list', '--porcelain']);
  const out = []; let cur = null;
  for (const l of r.out.split('\n')) {
    if (l.startsWith('worktree ')) { cur = { path: l.slice(9), branch: '' }; out.push(cur); }
    else if (cur && l.startsWith('branch ')) cur.branch = l.slice(7).replace(/^refs\/heads\//, '');
  }
  return out;
}
const ours = (repo) => entries(repo).filter((e) => real(e.path).startsWith(path.join(repo, DIR) + path.sep));
const dirty = (p) => { const r = git(p, ['status', '--porcelain']); return !r.ok || r.out.trim() !== ''; };
const baseOf = (repo, b) => git(repo, ['config', '--get', 'branch.' + b + '.hearthBase']).out.trim();
function counts(repo, base, b) {
  if (!base || !b) return { ahead: 0, behind: 0 };
  const r = git(repo, ['rev-list', '--left-right', '--count', base + '...' + b]);
  const [behind, ahead] = r.out.trim().split(/\s+/).map(Number);
  return { ahead: ahead || 0, behind: behind || 0 };
}

/** The chats' branches of this project. [chatOf](paths) gives the newest chat id per folder, when known. */
function list(cwd, chatOf) {
  const repo = repoOf(cwd);
  if (!repo) return { repo: false, worktrees: [] };
  const ws = ours(repo).map((e) => { const base = baseOf(repo, e.branch); return { path: e.path, branch: e.branch, base, ...counts(repo, base, e.branch), dirty: dirty(e.path) }; });
  const chats = chatOf ? chatOf(ws.map((w) => w.path)) : {};
  return { repo: true, root: repo, worktrees: ws.map((w) => ({ ...w, chat: chats[w.path] || '' })) };
}

function find(cwd, p) {
  const repo = repoOf(cwd);
  if (!repo) return { err: fail(400, 'This project is not a git repository.') };
  const want = real(String(p || ''));
  const w = ours(repo).find((e) => real(e.path) === want);
  if (!w) return { err: fail(404, 'That branch folder is not one of this project\'s chat branches.') };
  return { repo, w };
}
const who = (repo) => (git(repo, ['config', 'user.email']).ok ? [] : ['-c', 'user.name=' + (process.env.GIT_AUTHOR_NAME || os.userInfo().username), '-c', 'user.email=' + (process.env.GIT_AUTHOR_EMAIL || os.userInfo().username + '@' + os.hostname())]);

/** Merges the chat's branch into its base with a merge commit: only when its folder is clean and git finds no conflicts. */
function merge(cwd, p) {
  const { repo, w, err } = find(cwd, p);
  if (err) return err;
  if (!w.branch) return fail(409, 'That folder is not on a branch.');
  const base = baseOf(repo, w.branch);
  if (!base || !hasBranch(repo, base)) return fail(409, 'The branch this one started from is not known or no longer exists, so there is nothing to merge into.');
  if (dirty(w.path)) return fail(409, `"${w.branch}" has changes that are not committed yet. Ask Claude to commit them (or commit them yourself), then merge.`);
  const { ahead } = counts(repo, base, w.branch);
  if (!ahead) return fail(409, `"${w.branch}" has no commits that are not in ${base} yet.`);
  const at = entries(repo).find((e) => e.branch === base);   // the base is checked out somewhere (usually the project itself): merge there
  let place = at ? at.path : '', temp = '';
  if (place && dirty(place)) return fail(409, `${base} has changes that are not committed (in ${place}). Commit or set them aside first.`);
  if (!place) {   // not checked out anywhere: merge in a short-lived folder of its own
    temp = path.join(repo, DIR, '.merge-' + crypto.randomBytes(3).toString('hex'));
    const t = git(repo, ['worktree', 'add', temp, base]);
    if (!t.ok) return fail(500, 'Could not prepare the merge: ' + last(t));
    place = temp;
  }
  try {
    const m = git(place, [...who(repo), 'merge', '--no-ff', '--no-edit', '-m', `Merge ${w.branch} into ${base}`, w.branch]);
    if (!m.ok) {
      const conflicts = git(place, ['diff', '--name-only', '--diff-filter=U']).out.split('\n').filter(Boolean);
      git(place, ['merge', '--abort']);
      return fail(409, conflicts.length ? `Not merged: ${w.branch} and ${base} both changed ${conflicts.slice(0, 5).join(', ')}${conflicts.length > 5 ? ' and more' : ''}. Nothing was changed. Ask Claude to merge ${base} into its branch and fix the conflicts first.` : 'Not merged: ' + last(m));
    }
    return { ok: true, branch: w.branch, base, commits: ahead };
  } finally { if (temp) git(repo, ['worktree', 'remove', '--force', temp]); }
}

/** Removes the chat's folder, and its branch when asked. A folder with uncommitted changes only with force. */
function remove(cwd, p, deleteBranch, force) {
  const { repo, w, err } = find(cwd, p);
  if (err) return err;
  if (!force && dirty(w.path)) return fail(409, `"${w.branch || path.basename(w.path)}" has changes that are not committed. Remove it anyway to throw them away.`);
  const r = git(repo, ['worktree', 'remove', ...(force ? ['--force'] : []), w.path]);
  if (!r.ok) return fail(400, 'Could not remove it: ' + last(r));
  let branchDeleted = false;
  if (deleteBranch && w.branch) { branchDeleted = git(repo, ['branch', '-D', w.branch]).ok; if (branchDeleted) git(repo, ['config', '--remove-section', 'branch.' + w.branch]); }
  return { ok: true, branch: w.branch, branchDeleted };
}

/** The local branches and the one checked out, for the "start from" picker. */
function branches(cwd) {
  const repo = repoOf(cwd);
  if (!repo) return { repo: false, branches: [], current: '' };
  const r = git(repo, ['for-each-ref', '--sort=-committerdate', '--format=%(refname:short)', 'refs/heads']);
  return { repo: true, branches: r.out.split('\n').filter(Boolean), current: current(repo) };
}

module.exports = { create, list, merge, remove, branches, cleanBranch, slugOf, repoOf, DIR };
