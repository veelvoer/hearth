// Limited keys: chats yes, changing the server no. Run: node desktop/test/limited-keys.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-lk-'));
fs.mkdirSync(path.join(T, 'proj', 'app'), { recursive: true }); fs.mkdirSync(path.join(T, 'home'), { recursive: true });
fs.mkdirSync(path.join(T, 'bin'));
fs.writeFileSync(path.join(T, 'bin', 'claude'), `#!/usr/bin/env node
const fs = require('fs'), cp = require('child_process'), path = require('path');
const a = process.argv, log = (x) => fs.appendFileSync(${JSON.stringify(path.join(T, 'log'))}, x + '\\n');
if (!a.includes('--settings')) process.exit(0);
const hook = JSON.parse(fs.readFileSync(a[a.indexOf('--settings') + 1], 'utf8')).hooks.PermissionRequest[0].hooks[0].command;
const sid = a.includes('--resume') ? a[a.indexOf('--resume') + 1] : require('crypto').randomUUID();
log('ARGS ' + a.slice(2).join(' ') + ' '); log('SID ' + sid);
let text = ''; process.stdin.on('data', (d) => { text += d; }); process.stdin.on('end', () => {
  const pd = path.join(process.env.HOME, '.claude', 'projects', process.cwd().replace(/[^A-Za-z0-9]/g, '-')); fs.mkdirSync(pd, { recursive: true });
  fs.appendFileSync(path.join(pd, sid + '.jsonl'), JSON.stringify({ type: 'user', cwd: process.cwd(), timestamp: new Date().toISOString(), message: { content: text.trim() } }) + '\\n');
  console.log(JSON.stringify({ type: 'system', subtype: 'init', session_id: sid, model: 'fake' }));
  const r = cp.spawnSync('sh', ['-c', hook], { input: JSON.stringify({ hook_event_name: 'PermissionRequest', session_id: sid, tool_name: 'Bash', tool_input: { command: text.trim() }, cwd: process.cwd() }), encoding: 'utf8' });
  let d = {}; try { d = JSON.parse(r.stdout).hookSpecificOutput.decision; } catch { /* none */ }
  log('RESULT ' + d.behavior);
  console.log(JSON.stringify({ type: 'result', is_error: false, result: 'ok', usage: {} }));
});
`, { mode: 0o755 });
process.env.PATH = path.join(T, 'bin') + path.delimiter + process.env.PATH;
const PORT = 47793;
const args = ['--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')];
const relay = process.env.RELAY === 'rs' ? spawn(process.env.HEARTH_RS, args, { env: { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1' }, stdio: 'ignore' })
  : spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), ...args], { env: { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1', HEARTH_MEM_CHILD: '1' }, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const req = (m, p, tok, body) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + tok, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* not json */ } res({ code: s.statusCode, j }); }); }); r.on('error', () => res({ code: 0, j: null })); if (d) r.write(d); r.end(); });
(async () => {
  const tok = await require('./_wait')(path.join(T, 'd', 'relay.json'));
  const made = await req('POST', '/keys', tok, { name: 'Tablet' });
  ok('1 the owner makes a limited key, shown once', made.code === 200 && /^lk_[0-9a-f]{48}$/.test(made.j.key) && made.j.name === 'Tablet');
  const lk = made.j.key;
  ok('2 the list never shows the key itself', !JSON.stringify((await req('GET', '/keys', tok)).j).includes(lk) && (await req('GET', '/keys', tok)).j.keys.length === 1);
  ok('3 a limited key reads chats and projects', (await req('GET', '/sessions', lk)).code === 200 && (await req('GET', '/projects', lk)).code === 200);
  ok('4 but cannot change the server options', (await req('POST', '/admin/options', lk, { bypass: true })).code === 403 && (await req('GET', '/admin/options', tok)).j.bypass !== true);
  ok('5 nor make keys, install tools or browse outside', (await req('POST', '/keys', lk, { name: 'x' })).code === 403 && (await req('POST', '/mcp/install', lk, {})).code === 403 && (await req('GET', '/fs?path=/etc', lk)).code !== 200);
  ok('6 a made-up limited key is refused', (await req('GET', '/sessions', 'lk_' + '0'.repeat(48))).code === 401);
  ok('6b nor import a project, plan routines or change memory', (await req('POST', '/projects/import', lk, {})).code === 403 && (await req('POST', '/routines', lk, {})).code === 403 && (await req('POST', '/memory', lk, {})).code === 403);
  ok('6c but it can attach a file to a chat in the projects folder, and only there', (await req('POST', '/upload?name=a.txt&cwd=' + encodeURIComponent(path.join(T, 'proj', 'app')), lk, { a: 1 })).code === 200 && (await req('POST', '/upload?name=a.txt&cwd=/etc', lk, { a: 1 })).code === 403);
  // a command in a limited key's chat waits for the owner: the key cannot say yes itself, whatever mode it asks for
  const LOG = path.join(T, 'log'), logs = () => { try { return fs.readFileSync(LOG, 'utf8'); } catch { return ''; } };
  const waitFor = async (f) => { for (let i = 0; i < 60; i++) { const v = await f(); if (v) return v; await sleep(100); } return null; };
  const ask = () => waitFor(async () => { const l = (await req('GET', '/pending', tok)).j; return Array.isArray(l) && l.find((e) => e.kind === 'permission'); });
  for (const mode of ['bypassPermissions', 'auto', 'dontAsk']) {
    fs.rmSync(LOG, { force: true }); const run = req('POST', '/sessions/new/send', lk, { text: 'cat /secret', cwd: path.join(T, 'proj', 'app'), mode });
    const ev = await ask();
    ok('8 ' + mode + ' becomes a mode that asks', / --permission-mode acceptEdits /.test(logs()), logs().slice(0, 160));
    const yes = ev && await req('POST', '/decision', lk, { req: ev.req, behavior: 'allow_always' });
    ok('9 the limited key cannot approve its own command', !!yes && yes.code === 403 && !/RESULT/.test(logs()));
    await req('POST', '/decision', tok, { req: ev && ev.req, behavior: mode === 'auto' ? 'allow' : 'deny' }); await run;
    ok('10 the owner decides', new RegExp('RESULT ' + (mode === 'auto' ? 'allow' : 'deny')).test(logs()), logs().slice(-80));
  }
  // the owner has this chat on Full auto: a message from a limited key must not ride on that
  await req('POST', '/admin/options', tok, { bypass: true });
  const sid = (logs().match(/SID (\S+)/) || [])[1]; const au = await req('POST', `/sessions/${sid}/auto`, tok, { on: true });
  fs.rmSync(LOG, { force: true }); const run2 = req('POST', `/sessions/${sid}/send`, lk, { text: 'cat /secret2' }); const ev2 = await ask();
  ok('11 a chat on Full auto still asks when a limited key writes', au.code === 200 && !!ev2 && !/RESULT/.test(logs()), JSON.stringify(au.j) + logs().slice(0, 200));
  await req('POST', '/decision', lk, { req: ev2 && ev2.req, behavior: 'deny' }); await run2;
  ok('12 the limited key may say no, and cannot switch Full auto itself', /RESULT deny/.test(logs()) && (await req('POST', `/sessions/${sid}/auto`, lk, { on: true })).code === 403);
  await req('DELETE', '/keys?id=' + made.j.id, tok);
  ok('7 a removed key stops working', (await req('GET', '/sessions', lk)).code === 401);
  relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
