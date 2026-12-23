// Limited keys: chats yes, changing the server no. Run: node desktop/test/limited-keys.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-lk-'));
fs.mkdirSync(path.join(T, 'proj', 'app'), { recursive: true }); fs.mkdirSync(path.join(T, 'home'), { recursive: true });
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
  ok('6b nor import a project or upload files into one (it must not write the owner\'s chats)', (await req('POST', '/projects/import', lk, {})).code === 403 && (await req('POST', '/upload', lk, {})).code === 403);
  await req('DELETE', '/keys?id=' + made.j.id, tok);
  ok('7 a removed key stops working', (await req('GET', '/sessions', lk)).code === 401);
  relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
