// Reconnecting phones: replay since an id of the same server start, and a "resync" note when the replay is too old. Run: node desktop/test/events-replay.test.js
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-ev-'));
fs.mkdirSync(path.join(T, 'proj'), { recursive: true }); fs.mkdirSync(path.join(T, 'home'), { recursive: true });
const PORT = 47794;
const relay = spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), '--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')], { env: { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1', HEARTH_MEM_CHILD: '1' }, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const req = (m, p, tok, body) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + tok, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* not json */ } res({ code: s.statusCode, j }); }); }); r.on('error', () => res({ code: 0, j: null })); if (d) r.write(d); r.end(); });
/** Opens /events for a moment and returns the data lines. */
const events = (q, tok) => new Promise((res) => { const out = []; const r = http.request({ host: '127.0.0.1', port: PORT, path: '/events' + q, headers: { Authorization: 'Bearer ' + tok } }, (s) => { let buf = ''; s.on('data', (c) => { buf += c; }); setTimeout(() => { for (const l of buf.split('\n')) if (l.startsWith('data: ')) { try { out.push(JSON.parse(l.slice(6))); } catch { /* cut off */ } } r.destroy(); res(out); }, 800); }); r.on('error', () => res(out)); r.end(); });
(async () => {
  const tok = await require('./_wait')(path.join(T, 'd', 'relay.json'));
  const boot = (await req('GET', '/health', tok)).j.boot;
  for (let i = 0; i < 205; i++) await req('POST', '/call', tok, { text: 'event ' + i });
  const got = await events('?since=0', tok); const all = got.filter((e) => e.kind === 'done'); if (!all.length) console.log('debug', got.length, JSON.stringify(got[0] || null).slice(0, 200)); const last = all[all.length - 1].id;
  const near = await events(`?since=${last - 2}&boot=${boot}&resync=1`, tok);
  ok('1 a phone that was away a moment gets just what it missed', near.filter((e) => e.kind === 'done').length === 2 && !near.some((e) => e.kind === 'resync'));
  const far = await events(`?since=1&boot=${boot}&resync=1`, tok);
  ok('2 away too long: it is told so (resync) before the replay', far[0] && far[0].kind === 'resync' && far[0].id === 0);
  const other = await events(`?since=${last - 2}&boot=deadbeef&resync=1`, tok);
  ok('3 ids from an earlier server start are not replayed', !other.some((e) => e.kind === 'done' || e.kind === 'resync'));
  const old = await events(`?since=1`, tok);
  ok('4 old apps (no resync=1) never get the new kind', !old.some((e) => e.kind === 'resync'));
  relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
