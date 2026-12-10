// The server installer in a dry run (it writes only into a temp folder): where it listens, and what it prints. Run: node server/test/installer.test.js
const { spawnSync } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path');
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const installer = path.join(__dirname, '..', 'hearth-server.js');
const run = (extra) => { const t = fs.mkdtempSync(path.join(os.tmpdir(), 'hearth-inst-')); const r = spawnSync('node', [installer, 'install', '--dry-run', '--prefix', t, '--address', 'none', '--name', 'Test', '--yes', ...extra], { encoding: 'utf8', input: '', timeout: 90000 }); fs.rmSync(t, { recursive: true, force: true }); return (r.stdout || '') + (r.stderr || ''); };

const a = run([]);
ok('1 it finishes and shows an address and a code', /Your server is ready/.test(a) && /Code:\s+\d{3} \d{3}/.test(a));
ok('2 without a domain it listens on a home network or the server itself, never everywhere', /Address:\s+http:\/\/(127\.|10\.|192\.168\.|172\.(1[6-9]|2\d|3[01])\.)/.test(a) && !/0\.0\.0\.0/.test(a), (a.match(/Address:\s+(\S+)/) || [])[1]);
ok('3 the link that holds the server key is not printed by default', !/hearth:\/\/pair/.test(a));
const b = run(['--show-link']);
ok('4 --show-link prints it', /hearth:\/\/pair\?/.test(b));
ok('5 a bad --instance is refused', (() => { const r = spawnSync('node', [installer, 'install', '--dry-run', '--prefix', os.tmpdir() + '/hearth-inst-bad', '--instance', "x'; id #", '--address', 'none', '--yes'], { encoding: 'utf8', input: '', timeout: 30000 }); return r.status !== 0 && /not allowed/.test((r.stdout || '') + (r.stderr || '')); })());

// Docker: the container listens on every address of its own network, but the port it publishes is never open to the internet
const src = fs.readFileSync(installer, 'utf8'); const PORT = 47601;
const compose = eval('(() => {' + src.slice(src.indexOf('const composeText'), src.indexOf('`;', src.indexOf('const composeText')) + 2) + '; return composeText; })()');
const lan = compose({ url: 'http://192.168.1.5:47601', name: 'n', withCaddy: false, bind: '192.168.1.5' }), pad = compose({ url: 'https://x.example.com', name: 'n', withCaddy: true });
ok('6 docker without a domain publishes the port only on the chosen address', /- "192\.168\.1\.5:47601:47601"/.test(lan) && !/- "47601:47601"/.test(lan));
ok('7 docker with a domain publishes only 80 and 443 (through Caddy)', /- "80:80"/.test(pad) && /- "443:443"/.test(pad) && !/47601:47601/.test(pad));
console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
