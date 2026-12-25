// Logging in to Claude and installing Claude Code from Hearth. A pretend "claude" and a pretend "curl". Only the Rust server. Run: HEARTH_RS=<hearth-relay> node desktop/test/signin.test.js
const { spawn } = require('child_process'); const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32' || !process.env.HEARTH_RS) { console.log('skipped: needs HEARTH_RS, the Rust server'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-si-')), HOME = path.join(T, 'home'), BIN = path.join(T, 'bin'), PORT = 47780;
for (const d of [HOME, BIN, path.join(T, 'proj', 'app')]) fs.mkdirSync(d, { recursive: true });
const CLAUDE = `#!${process.execPath}
const fs = require('fs'), a = process.argv.slice(2), dir = process.env.HOME + '/.claude';
if (a[0] === '--version') { console.log('2.1.340 (Claude Code)'); process.exit(0); }
if (a[0] === 'auth') { if (process.env.ANTHROPIC_API_KEY) { console.error('a key got through'); process.exit(1); }
  console.log('Opening browser to sign in\\nIf the browser did not open, visit:\\nhttps://claude.ai/oauth/authorize?state=1'); process.stdout.write('Paste code here if prompted > ');
  process.stdin.once('data', (d) => { if (String(d).trim() === 'good#code1') { fs.mkdirSync(dir, { recursive: true }); fs.writeFileSync(dir + '/.credentials.json', JSON.stringify({ claudeAiOauth: { accessToken: 'x', refreshToken: 'y', expiresAt: Date.now() + 9e8 } })); process.exit(0); } console.error("Couldn't log in: That code wasn't accepted."); process.exit(1); }); return; }
let t = ''; process.stdin.on('data', (d) => { t += d; }); process.stdin.on('end', () => { const sid = require('crypto').randomUUID(); console.log(JSON.stringify({ type: 'system', subtype: 'init', session_id: sid })); console.log(JSON.stringify({ type: 'result', is_error: true, result: 'OAuth token has expired. Please run /login', session_id: sid, usage: {} })); });
`;
fs.writeFileSync(path.join(T, 'claude.js'), CLAUDE, { mode: 0o755 });
fs.writeFileSync(path.join(BIN, 'curl'), `#!/bin/sh\necho 'mkdir -p "$HOME/.local/bin" && cp ${T}/claude.js "$HOME/.local/bin/claude" && chmod +x "$HOME/.local/bin/claude"'\n`, { mode: 0o755 });
const env = { HOME, PATH: BIN + ':/usr/bin:/bin', HEARTH_TEST: '1', HEARTH_NO_MODEL_UPDATES: '1' };
if (fs.existsSync('/usr/bin/claude') || fs.existsSync('/bin/claude')) { for (const x of ['bash', 'sh', 'cp', 'mkdir', 'chmod', 'cat', 'ps', 'git', 'true']) { const f = ['/usr/bin/', '/bin/'].map((d) => d + x).find((p) => fs.existsSync(p)); if (f) fs.symlinkSync(f, path.join(BIN, x)); } env.PATH = BIN; }   // the real one on this computer stays out of it
const relay = spawn(process.env.HEARTH_RS, ['--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')], { env, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let pass = 0, fail = 0, tok = '';
const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x && !c ? '  ' + x : '')); };
const req = (m, p, body, key = tok) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + key, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* lines */ } res({ code: s.statusCode, j, b }); }); }); r.on('error', () => res({ code: 0, b: '' })); if (d) r.write(d); r.end(); });
const state = async () => (await req('GET', '/claude/login')).j; const J = JSON.stringify;
(async () => {
  tok = await require('./_wait')(path.join(T, 'd', 'relay.json')); let s = await state();
  ok('1 without Claude Code it says so', s.need === 'install', J(s)); ok('2 and a login cannot start', (await req('POST', '/claude/login', {})).code === 409);
  await req('POST', '/claude/install', {}); for (let i = 0; i < 40 && (s = await state()).state === 'busy'; i++) await sleep(200);
  ok('3 one press installs it, and the login comes next', s.state === 'done' && s.need === 'login', J(s));
  let r = await req('POST', '/claude/login', {}); ok('4 a login gives the page to open', r.j.state === 'waiting' && r.j.url.startsWith('https://claude.ai/oauth/'), J(r.j));
  const lk = (await req('POST', '/keys', { name: 'x' })).j.key; ok('5 a limited key sees and does nothing here', (await req('GET', '/claude/login', null, lk)).code === 403 && (await req('POST', '/claude/login', { code: 'good#code1' }, lk)).code === 403);
  ok('6 something that is not a code is not passed on', (await req('POST', '/claude/login', { code: 'x; rm -rf' })).code === 409 && (await state()).state === 'waiting');
  r = await req('POST', '/claude/login', { code: 'wrong#code' }); ok('7 a wrong code says what is wrong', r.j.state === 'failed' && /wasn't accepted/.test(r.j.error), J(r.j));
  await req('POST', '/claude/login', {}); r = await req('POST', '/claude/login', { code: ' good#code1\n' }); ok('8 the right code logs in', r.j.state === 'done' && r.j.need === '', J(r.j));
  r = await req('POST', '/sessions/new/send', { text: 'hi', cwd: path.join(T, 'proj', 'app') }); ok('9 an expired login says it in the chat, with a mark for the button', /"login":true/.test(r.b) && !/terminal/.test(r.b), r.b.slice(-300)); ok('10 and is asked for again', (await state()).need === 'login');
  await req('POST', '/claude/login', {}); await req('POST', '/claude/login', { cancel: true }); s = await state(); ok('11 a login can be called off', s.state === '' && !s.url, J(s));
  relay.kill(); await sleep(400); fs.rmSync(T, { recursive: true, force: true }); console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
