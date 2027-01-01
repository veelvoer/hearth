// Errors people see later: a run that fails is tried again by itself, and when it still fails a note stays in the chat (with Try again) and your devices hear of it.
// Uses a fake "claude". Run: node desktop/test/errors-later.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-errors-'));
for (const d of ['bin', 'home', 'proj/app']) fs.mkdirSync(path.join(T, d), { recursive: true });
const LOG = path.join(T, 'runs.txt'), FIXED = path.join(T, 'fixed');
fs.writeFileSync(path.join(T, 'bin', 'claude'), `#!/usr/bin/env node
const fs = require('fs'), path = require('path');
const a = process.argv, ri = a.indexOf('--resume'), sid = ri > 0 ? a[ri + 1] : 'e-' + process.pid + '-' + Math.floor(Math.random() * 1e6);
const out = (o) => console.log(JSON.stringify(o));
let text = ''; process.stdin.on('data', (d) => { text += d; }); process.stdin.on('end', () => {
  text = text.trim(); fs.appendFileSync(${JSON.stringify(LOG)}, 'RUN ' + text + '\\n');
  const pd = path.join(process.env.HOME, '.claude', 'projects', process.cwd().replace(/[^A-Za-z0-9]/g, '-')); fs.mkdirSync(pd, { recursive: true });
  const save = (role, t) => fs.appendFileSync(path.join(pd, sid + '.jsonl'), JSON.stringify({ type: role, cwd: process.cwd(), timestamp: new Date().toISOString(), message: { role, content: role === 'user' ? t : [{ type: 'text', text: t }] } }) + '\\n');
  save('user', text);
  out({ type: 'system', subtype: 'init', session_id: sid, model: 'claude-opus-5-5' });
  if (!fs.existsSync(${JSON.stringify(FIXED)})) {
    if (/too long/.test(text)) { out({ type: 'result', is_error: true, result: 'Prompt is too long', session_id: sid }); process.exit(1); }
    if (/broken|Go on where|connection was lost/.test(text)) { out({ type: 'stream_event', event: { delta: { type: 'text_delta', text: 'part ' } } }); save('assistant', 'part'); out({ type: 'result', is_error: true, result: 'API Error: 500 {"type":"api_error","message":"Internal server error"}', session_id: sid }); process.exit(1); }
  }
  out({ type: 'stream_event', event: { delta: { type: 'text_delta', text: 'all good' } } }); save('assistant', 'all good');
  out({ type: 'result', is_error: false, result: 'all good', session_id: sid, usage: {} });
});
`, { mode: 0o755 });
const PORT = 47793, D = path.join(T, 'd'), app = path.join(T, 'proj', 'app');
const args = ['--dir', D, '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')];
const env = { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1', HEARTH_NO_MODEL_UPDATES: '1', HEARTH_RETRY_WAIT_MS: '300', HEARTH_CUT_WAIT_MS: '200', PATH: path.join(T, 'bin') + path.delimiter + process.env.PATH };
const relay = process.env.RELAY === 'rs' ? spawn(process.env.HEARTH_RS, args, { env, stdio: 'ignore' })
  : spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), ...args], { env: { ...env, HEARTH_NO_RUST: '1' }, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const req = (m, p, tok, body) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + tok, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* not json */ } res({ code: s.statusCode, j, body: b }); }); }); r.on('error', () => res({ code: 0, j: null, body: '' })); if (d) r.write(d); r.end(); });
const lines = (b) => b.split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return {}; } });
const runs = () => { try { return fs.readFileSync(LOG, 'utf8').trim().split('\n'); } catch { return []; } };
const prefsOf = async (tok, sid) => (await req('GET', `/sessions/${sid}/prefs`, tok)).j || {};
(async () => {
  const tok = await require('./_wait')(path.join(D, 'relay.json'));
  const events = [];
  http.get({ host: '127.0.0.1', port: PORT, path: '/events', headers: { Authorization: 'Bearer ' + tok } }, (s) => { s.setEncoding('utf8'); let buf = ''; s.on('data', (d) => { buf += d; let i; while ((i = buf.indexOf('\n\n')) >= 0) { const blk = buf.slice(0, i); buf = buf.slice(i + 2); const m = /^data: (.*)$/m.exec(blk); if (m) events.push(JSON.parse(m[1])); } }); });
  await sleep(300);
  ok('1 nothing to try again in a chat without an error', (await req('POST', '/sessions/none/retry', tok, {})).code === 404);

  const r = await req('POST', '/sessions/new/send', tok, { text: 'please fix it, broken', cwd: app }); const l = lines(r.body), sid = (l.find((x) => x.t === 'session') || {}).id;
  ok('2 the first run shows you no error: it carries on by itself', l.some((x) => x.t === 'done' && !x.error) && !l.some((x) => x.error), JSON.stringify(l.filter((x) => x.t !== 'delta')).slice(0, 300));
  let p = {}; for (let i = 0; i < 100 && !p.lastError; i++) { await sleep(200); p = await prefsOf(tok, sid); }
  const le = p.lastError || {};
  ok('3 it still fails: a lasting note with a plain reason', le.type === 'error' && le.text === "Claude's servers had a problem." && /API Error: 500/.test(le.detail) && le.at > 0, JSON.stringify(le));
  ok('4 after three tries, with the message that failed', le.retries === 3 && le.prompt === 'please fix it, broken', JSON.stringify([le.retries, le.prompt]));
  ok('5 the later tries went on where it stopped', runs().filter((x) => x === 'RUN Go on where you stopped.').length === 3, runs().join(' | '));
  ok('6 your devices hear of it, once', events.filter((e) => e.kind === 'error' && e.session === sid && /^Claude stopped in .*: Claude's servers had a problem\./.test(e.text)).length === 1, JSON.stringify(events.filter((e) => e.kind === 'error')).slice(0, 300));
  const msgs = (await req('GET', `/sessions/${sid}/messages`, tok)).j;
  ok('7 the messages stay a plain list', Array.isArray(msgs), typeof msgs);

  fs.writeFileSync(FIXED, ''); const n0 = runs().length;
  ok('7b what Hearth keeps for itself about the failed run is not handed out', !Object.keys(p).some((k) => k.startsWith('_')), Object.keys(p).join());
  const rr = await req('POST', `/sessions/${sid}/retry`, tok, {});
  ok('8 Try again answers at once', rr.code === 200 && rr.j && rr.j.ok === true, rr.body.slice(0, 200));
  const fw = await req('GET', `/sessions/${sid}/stream?from=0`, tok); const fl = lines(fw.body);
  ok('8b the app follows the new run right after, from the start', fw.code === 200 && fl.some((x) => x.t === 'done' && !x.error) && /all good/.test(fl.filter((x) => x.t === 'delta').map((x) => x.text).join('')), fw.body.slice(0, 200));
  let p9 = {}; for (let i = 0; i < 50; i++) { p9 = await prefsOf(tok, sid); if (p9.lastError === null) break; await sleep(100); }
  ok('9 it sent the message that failed, and the note goes once Claude answers', runs()[n0] === 'RUN please fix it, broken' && p9.lastError === null, JSON.stringify([runs().slice(n0), p9.lastError]));
  fs.unlinkSync(FIXED);

  const n1 = runs().length;
  const r2 = await req('POST', '/sessions/new/send', tok, { text: 'this is too long', cwd: app }); const sid2 = (lines(r2.body).find((x) => x.t === 'session') || {}).id;
  await sleep(1500); const le2 = (await prefsOf(tok, sid2)).lastError || {};
  ok('10 an error that does not pass by itself: no tries, the note at once', runs().length - n1 === 1 && le2.retries === 0 && le2.text === 'Prompt is too long' && le2.prompt === 'this is too long', JSON.stringify([runs().slice(n1), le2]));
  relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
