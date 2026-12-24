// Breaks things on purpose: a wrong API key next to a good login, Claude that dies or is overloaded, a phone that drops off, a server that is killed, a damaged settings file. Nothing of it may reach you as a problem.
// Run: node desktop/test/reliable.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-rel-'));
const HOME = path.join(T, 'home'), app = path.join(T, 'proj', 'app'), LOG = path.join(T, 'log'), D = path.join(T, 'd');
for (const d of ['bin', 'home/.claude', 'proj/app']) fs.mkdirSync(path.join(T, d), { recursive: true });
fs.writeFileSync(path.join(T, 'bin', 'claude'), `#!/usr/bin/env node
const fs = require('fs'), path = require('path'), T = ${JSON.stringify(T)}, a = process.argv, arg = (n) => { const i = a.indexOf(n); return i < 0 ? '' : a[i + 1]; };
if (!a.includes('-p')) process.exit(0);
let st = {}; try { const s = arg('--settings'); st = JSON.parse(s.trim().startsWith('{') ? s : fs.readFileSync(s, 'utf8')); } catch (e) { fs.appendFileSync(T + '/log', 'BADSETTINGS\\n'); }
const own = (() => { try { return JSON.parse(fs.readFileSync(path.join(process.env.HOME, '.claude', 'settings.json'), 'utf8')).env || {}; } catch { return {}; } })();
const key = { ...process.env, ...own, ...(st.env || {}) }.ANTHROPIC_API_KEY || '';
let text = ''; process.stdin.on('data', (d) => { text += d; }); process.stdin.on('end', async () => {
  text = text.trim(); const sid = arg('--resume') || require('crypto').randomUUID(), keep = !a.includes('--no-session-persistence');
  if (keep) fs.appendFileSync(T + '/log', 'RUN ' + text + ' key=' + (key || 'none') + ' nested=' + (process.env.CLAUDECODE || 'no') + '\\n');
  const n = (() => { try { return fs.readFileSync(T + '/log', 'utf8').split('RUN ' + text + ' ').length - 1; } catch { return 1; } })();
  const dir = path.join(process.env.HOME, '.claude', 'projects', process.cwd().replace(/[^A-Za-z0-9]/g, '-')), file = path.join(dir, sid + '.jsonl');
  const save = (role, t) => { if (!keep) return; fs.mkdirSync(dir, { recursive: true }); fs.appendFileSync(file, JSON.stringify({ type: role, uuid: Math.random().toString(16).slice(2), sessionId: sid, cwd: process.cwd(), timestamp: new Date().toISOString(), message: { role, content: role === 'user' ? t : [{ type: 'text', text: t }] } }) + '\\n'); };
  const out = (o) => process.stdout.write(JSON.stringify(o) + '\\n'), wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const bad = (t) => { save('assistant', t); out({ type: 'result', is_error: true, result: t, session_id: sid }); process.exit(1); };
  if (/dies/.test(text) && n === 1) process.exit(139);
  out({ type: 'system', subtype: 'init', session_id: sid, model: 'fake' }); save('user', text);
  if (/wrong/.test(key)) return bad('Invalid API key \\u00b7 Fix external API key');
  if (/overloaded/.test(text) && n === 1) return bad('API Error: 529 {"type":"overloaded_error","message":"Overloaded"}');
  if (/halfway/.test(text)) { out({ type: 'stream_event', event: { delta: { type: 'text_delta', text: 'working on it ' } } }); save('assistant', 'working on it'); return bad('API Error: Connection error.'); }
  if (/always down/.test(text)) return bad('API Error: Connection error.');
  const words = /long/.test(text) ? 60 : 3;
  for (let i = 0; i < words; i++) { out({ type: 'stream_event', event: { delta: { type: 'text_delta', text: 'w' + i + ' ' } } }); await wait(/long/.test(text) ? 100 : 5); }
  const answer = Array.from({ length: words }, (_, i) => 'w' + i).join(' ');
  save('assistant', answer); out({ type: 'result', is_error: false, result: answer, session_id: sid, usage: {} });
});
`, { mode: 0o755 });
const PORT = 47783, base = Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(ANTHROPIC|CLAUDE|HEARTH)/.test(k)));
let relay = null;
const boot = async (env = {}) => {
  const e = { ...base, HOME, HEARTH_TEST: '1', HEARTH_NO_MODEL_UPDATES: '1', HEARTH_CUT_WAIT_MS: '500', PATH: path.join(T, 'bin') + path.delimiter + process.env.PATH, ...env }, args = ['--dir', D, '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')];
  relay = process.env.RELAY === 'rs' ? spawn(process.env.HEARTH_RS, args, { env: e, stdio: 'ignore' }) : spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), ...args], { env: { ...e, HEARTH_NO_RUST: '1' }, stdio: 'ignore' });
  const tok = await require('./_wait')(path.join(D, 'relay.json'));
  for (let i = 0; i < 100; i++) { if ((await req('GET', '/status', tok)).code === 200) break; await sleep(100); }
  return tok;
};
const kill = async (sig = 'SIGKILL', wait = 1000) => { const p = relay; await new Promise((r) => { p.on('close', r); p.kill(sig); setTimeout(r, 3000); }); await sleep(wait); };
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x && !c ? '  ' + x : '')); };
const req = (m, p, tok, body, onData) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + tok, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; if (onData) onData(b, r); }); s.on('close', () => { let j = null; try { j = JSON.parse(b); } catch { /* lines */ } res({ code: s.statusCode, body: b, j }); }); s.on('error', () => {}); }); r.on('error', () => res({ code: 0, body: '', j: null })); if (d) r.write(d); r.end(); });
const lines = (b) => b.split('\n').filter(Boolean).map((l) => { try { return JSON.parse(l); } catch { return {}; } });
const log = () => { try { return fs.readFileSync(LOG, 'utf8'); } catch { return ''; } };
const say = async (tok, text, sid = 'new') => { const r = await req('POST', `/sessions/${sid}/send`, tok, { text, cwd: app, mode: 'acceptEdits' }); const l = lines(r.body), done = l.filter((x) => x.t === 'done'); return { l, done, sid: (l.filter((x) => x.t === 'session').pop() || {}).id, good: done.length === 1 && !done[0].error }; };
const chat = async (tok, sid) => ((await req('GET', `/sessions/${sid}/messages`, tok)).j || []);
const login = (o = {}) => { fs.writeFileSync(path.join(HOME, '.claude', '.credentials.json'), JSON.stringify({ claudeAiOauth: { accessToken: 'x', refreshToken: 'y', expiresAt: Date.now() + 9e7 } })); fs.writeFileSync(path.join(HOME, '.claude.json'), JSON.stringify({ oauthAccount: { a: 1 }, ...o })); };
(async () => {
  // ── the login ──
  login();
  let tok = await boot({ ANTHROPIC_API_KEY: 'sk-ant-wrong-0000000000000000', CLAUDECODE: '1' });
  let r = await say(tok, 'hello one');
  ok('1 logged in, with a wrong key lying around: it just works, like in the terminal', r.good && /RUN hello one key=none/.test(log()), JSON.stringify(r.done) + log().slice(0, 200));
  ok('2 a chat is not seen as part of the Claude session Hearth was started from', /RUN hello one .*nested=no/.test(log()));
  await kill();
  login({ customApiKeyResponses: { approved: ['0000good000000000000'], rejected: [] } });
  tok = await boot({ ANTHROPIC_API_KEY: 'sk-ant-000000000000000good000000000000' }); r = await say(tok, 'hello two');
  ok('3 a key you approved in the terminal is used', r.good && /RUN hello two key=sk-ant-/.test(log()), log().split('\n').slice(-2).join());
  await kill();
  login(); fs.writeFileSync(path.join(HOME, '.claude', 'settings.json'), JSON.stringify({ env: { ANTHROPIC_API_KEY: 'sk-ant-wrong-in-settings' } }));
  tok = await boot(); r = await say(tok, 'hello three');
  ok('4 a wrong key in the settings of Claude: tried again with your login, you see no error', r.good && !/Invalid/.test(JSON.stringify(r.l)), JSON.stringify(r.l).slice(0, 300));
  let c = await chat(tok, r.sid); ok('5 and your message is in the chat once', c.filter((m) => m.role === 'user').length === 1 && !/Invalid/.test(JSON.stringify(c)), JSON.stringify(c).slice(0, 300));
  let list = (await req('GET', '/sessions', tok)).j || []; ok('6 no empty or broken chat stays behind', list.filter((s) => /hello three/.test(s.title)).length === 1, JSON.stringify(list.map((s) => s.title)));
  r = await say(tok, 'hello four', r.sid); c = await chat(tok, r.sid || list[0].id); ok('7 the next message works at once', r.good && log().split('RUN hello four').length === 2, JSON.stringify(r.done));
  fs.unlinkSync(path.join(HOME, '.claude', 'settings.json')); await kill();
  fs.unlinkSync(path.join(HOME, '.claude', '.credentials.json')); fs.writeFileSync(path.join(HOME, '.claude.json'), '{}');
  tok = await boot({ ANTHROPIC_API_KEY: 'sk-ant-fine' }); r = await say(tok, 'hello five'); ok('8 without a login your key is used', r.good && /RUN hello five key=sk-ant-fine/.test(log()));
  await kill(); login(); tok = await boot();
  // ── Claude has a bad moment ──
  r = await say(tok, 'this one dies'); ok('9 Claude dies at the start: done again, no error', r.good && log().split('RUN this one dies').length === 3, JSON.stringify(r.done));
  const first = r.sid; r = await say(tok, 'overloaded now', first); c = await chat(tok, first);
  ok('10 the service is overloaded: done again, no error', r.good, JSON.stringify(r.done)); ok('11 and nothing is in the chat twice', c.filter((m) => m.role === 'user' && /overloaded/.test(m.text)).length === 1 && !c.some((m) => /529/.test(m.text)), JSON.stringify(c).slice(0, 400));
  let p = say(tok, 'always down', first); await sleep(1500); const st = await req('POST', '/stop', tok, { session: first }); const t0 = Date.now(); r = await p;
  ok('12 Stop works while it waits to try again', st.j && st.j.ok === true && Date.now() - t0 < 3000 && r.done.length === 1, JSON.stringify([st.j, r.done]));
  r = await say(tok, 'breaks halfway', first); await sleep(3000); c = await chat(tok, first);
  ok('12b the connection breaks in the middle of the work: no error, and it carries on by itself', r.good && /RUN The connection was lost for a moment/.test(log()) && c[c.length - 1].role === 'assistant' && /w2/.test(c[c.length - 1].text), JSON.stringify([r.done, c.slice(-1)]).slice(0, 300));
  // ── you drop off ──
  let sid = '', got = 0; await req('POST', '/sessions/new/send', tok, { text: 'a long story', cwd: app, mode: 'acceptEdits' }, (b, rq) => { const l = lines(b); sid = (l.find((x) => x.t === 'session') || {}).id || sid; got = l.length; if (got > 8) rq.destroy(); });
  await sleep(500); const back = await req('GET', `/sessions/${sid}/stream?from=${got}`, tok); const rest = lines(back.body);
  ok('13 the phone drops off and comes back: the rest follows exactly where it was', rest[0] && rest[0].n === got && rest.some((x) => x.t === 'done' && !x.error) && rest.filter((x) => x.t === 'delta').length + got - 1 >= 59, JSON.stringify([got, rest.slice(0, 2)]));
  p = say(tok, 'another long story', sid); await sleep(600); const two = await req('POST', `/sessions/${sid}/send`, tok, { text: 'me too', cwd: app }); ok('14 a second message during a run is refused clearly, not lost silently', two.code === 409 && /still working/.test(two.body), two.code + two.body.slice(0, 100)); await p;
  // ── the server is killed in the middle ──
  p = say(tok, 'long but killed', sid); await sleep(1200); await kill(); await p; await sleep(500); tok = await boot(); await sleep(4000);
  list = (await req('GET', '/sessions', tok)).j || []; const s0 = list.find((s) => s.id === sid) || {}; c = await chat(tok, sid);
  ok('15 after a crash of the server the chat and your message are still there', c.some((m) => m.role === 'user' && /long but killed/.test(m.text)), JSON.stringify(c.slice(-2)).slice(0, 300));
  ok('15b and Claude carried on by itself, once', /RUN Hearth was restarted/.test(log()) && log().split('RUN Hearth was restarted').length === 2 && (c[c.length - 1] || {}).role === 'assistant', JSON.stringify([s0.running, c.slice(-1)]).slice(0, 200));
  await kill('SIGTERM'); tok = await boot(); await sleep(2500); ok('15c a normal restart starts nothing', log().split('RUN Hearth was restarted').length === 2);
  r = await say(tok, 'go on', sid); ok('16 and it carries on', r.good, JSON.stringify(r.done));
  // ── a damaged settings file ──
  await kill(); const f = path.join(D, 'relay.json'); fs.writeFileSync(f, '{"token":"' + tok.slice(0, 5)); const same = await (async () => { const e = await boot().catch(() => ''); return e; })();
  ok('17 a damaged settings file: the same key, your devices stay paired', JSON.parse(fs.readFileSync(f, 'utf8')).token === tok && (await req('GET', '/status', tok)).code === 200, String(same).slice(0, 5));
  ok('18 nothing half written stays behind', !fs.readdirSync(D).some((x) => /\.tmp$/.test(x)), fs.readdirSync(D).join(' '));
  // ── many at once ──
  const many = await Promise.all(Array.from({ length: 8 }, (_, i) => say(tok, 'at once ' + i))); ok('19 eight chats started at the same moment all answer', many.every((x) => x.good) && new Set(many.map((x) => x.sid)).size === 8 && !/BADSETTINGS/.test(log()), JSON.stringify(many.map((x) => x.done)).slice(0, 300));
  // only the program that watches is killed, and a new one starts at the same moment: the old server lets go of the port and the new one takes over
  await kill('SIGKILL', 0); tok = await boot(); await sleep(5000);
  ok('20 killed and started again at once: one server, and it answers', relay.exitCode === null && (await req('GET', '/status', tok)).code === 200, 'exit ' + relay.exitCode);
  await kill(); tok = await boot(); r = await say(tok, 'a long first message');
  ok('22 a message in the first second after a start is left alone (not taken for one that was cut off)', r.good && log().split('RUN a long first message').length === 2, JSON.stringify(r.done));
  await kill(); ok('21 nothing keeps running when the watching program is killed', (await req('GET', '/status', tok)).code === 0);
  fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
