// Chats on their own branch (git worktrees): make, list, merge back, refuse when not clean, remove. Run: node desktop/test/worktrees.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn, spawnSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.realpathSync(fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-wt-')));
const proj = path.join(T, 'proj', 'app'); fs.mkdirSync(proj, { recursive: true });
const g = (cwd, ...a) => spawnSync('git', ['-C', cwd, '-c', 'user.name=t', '-c', 'user.email=t@t', ...a], { encoding: 'utf8' });
g(proj, 'init', '-q', '-b', 'main'); fs.writeFileSync(path.join(proj, 'a.txt'), 'one\n'); g(proj, 'add', '.'); g(proj, 'commit', '-qm', 'first');
fs.mkdirSync(path.join(T, 'home', '.claude', 'projects'), { recursive: true });
const PORT = 47811;
const args = ['--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')];
const env = { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1', HEARTH_MEM_CHILD: '1', GIT_AUTHOR_NAME: 't', GIT_AUTHOR_EMAIL: 't@t', GIT_COMMITTER_NAME: 't', GIT_COMMITTER_EMAIL: 't@t' };
const relay = process.env.RELAY === 'rs' ? spawn(process.env.HEARTH_RS, args, { env, stdio: 'ignore' }) : spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), ...args], { env, stdio: process.env.DEBUG ? 'inherit' : 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const req = (m, p, tok, body) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + tok, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (rs) => { let b = ''; rs.on('data', (x) => { b += x; }); rs.on('end', () => { let j = {}; try { j = JSON.parse(b); } catch { /* */ } res({ code: rs.statusCode, j }); }); }); r.on('error', () => res({ code: 0, j: {} })); if (d) r.write(d); r.end(); });
const q = (c) => encodeURIComponent(c);
(async () => {
  const tok = await require('./_wait')(path.join(T, 'd', 'relay.json'));
  const br = (await req('GET', '/branches?cwd=' + q(proj), tok)).j;
  ok('1 the branches and the current one', br.repo === true && br.current === 'main' && br.branches.includes('main'), JSON.stringify(br));
  const a = await req('POST', '/worktrees', tok, { cwd: proj, text: 'Fix the Login page, please!' });
  ok('2 a branch named from the prompt, in its own folder', a.code === 200 && /^hearth\/fix-the-login-page-[0-9a-f]{4}$/.test(a.j.branch) && a.j.base === 'main' && fs.existsSync(path.join(a.j.path, 'a.txt')) && a.j.path.startsWith(path.join(proj, '.hearth-worktrees') + path.sep), JSON.stringify(a.j));
  ok('3 the folder is ignored by git', /\.hearth-worktrees\//.test(fs.readFileSync(path.join(proj, '.git', 'info', 'exclude'), 'utf8')) && g(proj, 'status', '--porcelain').stdout.trim() === '');
  const b = await req('POST', '/worktrees', tok, { cwd: proj, branch: 'Feature/Dark Mode!', base: 'main' });
  ok('4 a chosen name is cleaned up', b.code === 200 && b.j.branch === 'feature/dark-mode', JSON.stringify(b.j));
  const dup = await req('POST', '/worktrees', tok, { cwd: proj, branch: 'feature/dark-mode' });
  ok('5 an existing branch name is refused', dup.code === 400 && /already exists/.test(dup.j.error), JSON.stringify(dup.j));
  { const r6 = await req('POST', '/worktrees', tok, { cwd: proj, base: 'nope' }); ok('6 an unknown base is refused', r6.code === 400, JSON.stringify(r6)); }
  fs.writeFileSync(path.join(a.j.path, 'b.txt'), 'two\n'); g(a.j.path, 'add', '.'); g(a.j.path, 'commit', '-qm', 'add b');
  fs.writeFileSync(path.join(b.j.path, 'a.txt'), 'changed\n');   // uncommitted
  const ls = (await req('GET', '/worktrees?cwd=' + q(proj), tok)).j;
  const la = ls.worktrees && ls.worktrees.find((w) => w.branch === a.j.branch), lb = ls.worktrees && ls.worktrees.find((w) => w.branch === 'feature/dark-mode');
  ok('7 the list: base, ahead/behind, dirty', ls.worktrees.length === 2 && la && la.base === 'main' && la.ahead === 1 && la.behind === 0 && la.dirty === false && lb && lb.dirty === true && 'chat' in la, JSON.stringify(ls));
  ok('8 the list from inside a worktree finds the same project', (await req('GET', '/worktrees?cwd=' + q(a.j.path), tok)).j.worktrees.length === 2);
  const md = await req('POST', '/worktrees/merge', tok, { cwd: proj, path: b.j.path });
  ok('9 merging a branch with uncommitted changes is refused', md.code === 409 && /not committed/.test(md.j.error), JSON.stringify(md.j));
  const m = await req('POST', '/worktrees/merge', tok, { cwd: proj, path: a.j.path });
  ok('10 a clean branch merges into its base with a merge commit', m.code === 200 && fs.existsSync(path.join(proj, 'b.txt')) && g(proj, 'log', '-1', '--format=%P').stdout.trim().split(' ').length === 2, JSON.stringify(m.j));
  g(b.j.path, 'commit', '-qam', 'change a'); fs.writeFileSync(path.join(proj, 'a.txt'), 'main side\n'); g(proj, 'commit', '-qam', 'main changes a');
  const mc = await req('POST', '/worktrees/merge', tok, { cwd: proj, path: b.j.path });
  ok('11 a conflicting merge is undone and says which files', mc.code === 409 && /a\.txt/.test(mc.j.error) && g(proj, 'status', '--porcelain').stdout.trim() === '' && fs.readFileSync(path.join(proj, 'a.txt'), 'utf8') === 'main side\n', JSON.stringify(mc.j));
  fs.writeFileSync(path.join(b.j.path, 'c.txt'), 'x');
  const rd = await req('POST', '/worktrees/remove', tok, { cwd: proj, path: b.j.path, deleteBranch: true });
  ok('12 removing a folder with changes is refused', rd.code === 409 && fs.existsSync(b.j.path), JSON.stringify(rd.j));
  const rf = await req('POST', '/worktrees/remove', tok, { cwd: proj, path: b.j.path, deleteBranch: true, force: true });
  ok('13 unless forced; the branch goes too', rf.code === 200 && rf.j.branchDeleted === true && !fs.existsSync(b.j.path) && g(proj, 'rev-parse', '--verify', '--quiet', 'refs/heads/feature/dark-mode').status !== 0, JSON.stringify(rf.j));
  const ra = await req('POST', '/worktrees/remove', tok, { cwd: proj, path: a.j.path });
  ok('14 a clean one is removed, its branch kept when not asked', ra.code === 200 && !fs.existsSync(a.j.path) && g(proj, 'rev-parse', '--verify', '--quiet', 'refs/heads/' + a.j.branch).status === 0);
  { const r15 = await req('POST', '/worktrees/remove', tok, { cwd: proj, path: proj }); ok('15 a folder that is not a chat branch is refused', r15.code === 404, JSON.stringify(r15)); }
  await req('POST', '/admin/options', tok, { outside: false });
  ok('16 a project outside the projects folder is refused', (await req('GET', '/worktrees?cwd=/etc', tok)).code === 403 && (await req('POST', '/worktrees', tok, { cwd: '/etc' })).code === 403);
  const lk = (await req('POST', '/keys', tok, { name: 'friend' })).j.key;
  ok('17 a limited key may use chat branches', !!lk && (await req('GET', '/worktrees?cwd=' + q(proj), lk)).code === 200 && (await req('POST', '/worktrees', lk, { cwd: proj, branch: 'lk-one' })).code === 200, String(lk).slice(0, 3));
  ok('18 guests cannot', (await req('GET', '/worktrees?cwd=' + q(proj), 'share.abcd.abcdefghijklmnop')).code === 401);
  relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
