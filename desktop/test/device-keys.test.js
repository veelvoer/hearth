// Device keys: each paired device gets its own key with the owner's rights, so a lost phone can be cut off alone. Run: node desktop/test/device-keys.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-dk-'));
fs.mkdirSync(path.join(T, 'proj'), { recursive: true }); fs.mkdirSync(path.join(T, 'home'), { recursive: true });
const PORT = 47794;
const args = ['--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')];
const relay = process.env.RELAY === 'rs' ? spawn(process.env.HEARTH_RS, args, { env: { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1' }, stdio: 'ignore' })
  : spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), ...args], { env: { ...process.env, HOME: path.join(T, 'home'), HEARTH_TEST: '1', HEARTH_MEM_CHILD: '1' }, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const req = (m, p, tok, body) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { ...(tok ? { Authorization: 'Bearer ' + tok } : {}), ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* not json */ } res({ code: s.statusCode, j }); }); }); r.on('error', () => res({ code: 0, j: null })); if (d) r.write(d); r.end(); });
const pairWith = async (tok, name) => { const c = await req('POST', '/pair/new', tok, {}); return req('POST', '/pair', null, { code: c.j && c.j.code, name }); };
(async () => {
  const tok = await require('./_wait')(path.join(T, 'd', 'relay.json'));
  const p1 = await pairWith(tok, 'OnePlus Nord');
  const dk = p1.j && p1.j.token;
  ok('1 pairing with the code hands out a device key, not the owner token', p1.code === 200 && /^dk_[0-9a-f]{48}$/.test(dk) && dk !== tok && !!p1.j.name, JSON.stringify(p1.j));
  ok('2 the device key has the owner\'s rights', (await req('GET', '/admin/options', dk)).code === 200 && (await req('GET', '/sessions', dk)).code === 200);
  const l = await req('GET', '/keys', tok), mine = l.j && l.j.keys.find((k) => k.name === 'OnePlus Nord');
  ok('3 it shows in the list with the device name and when it was seen', !!mine && mine.scope === 'device' && mine.lastSeen > 0 && mine.created > 0, JSON.stringify(l.j));
  ok('4 the list never shows a key or hash', !JSON.stringify(l.j).includes(dk) && !JSON.stringify(l.j).includes('hash'));
  const lk = (await req('POST', '/keys', tok, { name: 'Tablet' })).j.key;
  ok('5 a device key can manage keys; a limited key still cannot', (await req('GET', '/keys', dk)).code === 200 && (await req('GET', '/keys', lk)).code === 403 && (await req('POST', '/keys/revoke-all-devices', lk)).code === 403);
  const made = await req('POST', '/keys', tok, { name: 'Laptop', scope: 'device' });
  ok('6 the owner can make a device key by hand', made.code === 200 && /^dk_/.test(made.j.key) && (await req('GET', '/admin/options', made.j.key)).code === 200);
  await req('DELETE', '/keys?id=' + mine.id, tok);
  ok('7 a removed device key stops working', (await req('GET', '/sessions', dk)).code === 401 && (await req('GET', '/admin/options', dk)).code === 401);
  ok('8 a made-up device key is refused', (await req('GET', '/sessions', 'dk_' + '0'.repeat(48))).code === 401);
  const p2 = (await pairWith(tok, 'Pixel')).j.token;
  ok('9 a second device pairs', /^dk_/.test(p2) && (await req('GET', '/sessions', p2)).code === 200);
  const all = await req('POST', '/keys/revoke-all-devices', tok);
  ok('10 "remove all devices" cuts them all off', all.code === 200 && all.j.removed === 2 && (await req('GET', '/sessions', p2)).code === 401 && (await req('GET', '/sessions', made.j.key)).code === 401);
  ok('11 the owner token and limited keys keep working', (await req('GET', '/admin/options', tok)).code === 200 && (await req('GET', '/sessions', lk)).code === 200 && (await req('GET', '/keys', tok)).j.keys.length === 1);
  relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
