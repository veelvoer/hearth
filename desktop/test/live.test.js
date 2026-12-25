// A Claude that stays: a word during the work, something in the background, a quick next message, a fresh chat from an old one.
// Only the Rust server does this. Run: HEARTH_RS=<hearth-relay> node desktop/test/live.test.js
const { spawn } = require('child_process'); const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32' || !process.env.HEARTH_RS) { console.log('skipped: needs HEARTH_RS, the Rust server'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-live-')), HOME = path.join(T, 'home'), app = path.join(T, 'proj', 'app'), PORT = 47781;
fs.mkdirSync(app, { recursive: true }); fs.mkdirSync(HOME); fs.mkdirSync(path.join(T, 'bin')); fs.copyFileSync(path.join(__dirname, '..', '..', 'scripts', 'demo', 'claude'), path.join(T, 'bin', 'claude')); fs.chmodSync(path.join(T, 'bin', 'claude'), 0o755);
const env = { ...Object.fromEntries(Object.entries(process.env).filter(([k]) => !/^(CLAUDE|ANTHROPIC|HEARTH)/.test(k))), HOME, HEARTH_TEST: '1', HEARTH_LIVE: '1', HEARTH_NO_MODEL_UPDATES: '1', PATH: path.join(T, 'bin') + path.delimiter + process.env.PATH };
const relay = spawn(process.env.HEARTH_RS, ['--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')], { env, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms)); let pass = 0, fail = 0, tok = '';
const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x && !c ? '  ' + x : '')); };
const req = (m, p, body, key = tok, onData) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + key, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; if (onData) onData(b); }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* lines */ } res({ code: s.statusCode, j, l: b.split('\n').filter(Boolean).map((x) => { try { return JSON.parse(x); } catch { return {}; } }) }); }); }); r.on('error', () => res({ code: 0, l: [] })); if (d) r.write(d); r.end(); });
const say = (sid, text, x = {}, onSid) => req('POST', `/sessions/${sid}/send`, { text, cwd: app, mode: 'acceptEdits', ...x }, tok, (b) => { const m = /"t":"session"[^\n]*/.exec(b) && /"id":"([0-9a-f-]{36})"/.exec(b); if (m && onSid) onSid(m[1]); });
const row = async (sid) => ((await req('GET', '/sessions')).j || []).find((x) => x.id === sid) || {};
const chat = async (sid) => ((await req('GET', `/sessions/${sid}/messages`)).j || []).filter((m) => m.role !== 'meta').map((m) => `${m.role}:${m.text}`);
const words = (r) => r.l.filter((x) => x.t === 'delta').map((x) => x.text).join('');
const procs = () => { try { return require('child_process').execSync(`ps -eo args | grep -c "^node ${T}/bin/claude\\|^[^ ]*node ${T}/bin/claude"`).toString().trim(); } catch (e) { return String(e.stdout || '').trim(); } };
(async () => {
  tok = await require('./_wait')(path.join(T, 'd', 'relay.json'));
  let sid = ''; const p = say('new', 'count to ten', {}, (s) => { sid = s; }); for (let i = 0; i < 60 && !sid; i++) await sleep(100);
  await sleep(600); const st = await req('POST', `/sessions/${sid}/steer`, { text: 'use the metric system' }); let r = await p;
  ok('1 a word during the work goes in at once, and the same answer uses it', st.code === 200 && /as you said: use the metric system/.test(words(r)) && r.l.filter((x) => x.t === 'end').length === 1, JSON.stringify([st, words(r)]));
  ok('2 every device that follows the work sees it', r.l.some((x) => x.t === 'user' && x.text === 'use the metric system'));
  let c = await chat(sid); ok('3 and it is in the chat afterwards, once', c.filter((x) => x === 'user:use the metric system').length === 1, c.join(' | '));
  ok('4 after the work there is nothing to say it to: the app sends it the normal way', (await req('POST', `/sessions/${sid}/steer`, { text: 'late' })).code === 409);
  // a limited key may not talk into the work of the owner
  const lk = (await req('POST', '/keys', { name: 'Tablet' })).j.key; const p2 = say(sid, 'count to ten again'); await sleep(900);
  ok('5 a limited key cannot', (await req('POST', `/sessions/${sid}/steer`, { text: 'rm -rf' }, lk)).code === 403); await p2;
  // something in the background
  let t0 = Date.now(); r = await say(sid, 'start the dev server please'); let me = await row(sid);
  ok('6 a dev server in the background: the answer is finished when it is finished', Date.now() - t0 < 5000 && r.l.some((x) => x.t === 'done' && !x.error), String(Date.now() - t0));
  ok('7 the chat is not "working", and says what still runs', !me.running && (me.bg || [])[0] === 'Run the dev server', JSON.stringify(me));
  r = await say(sid, 'and now a question'); me = await row(sid); ok('8 the next message works at once, and the server keeps running', /search box/.test(words(r)) && (me.bg || []).length === 1, JSON.stringify([words(r), me.bg]));
  ok('8b in the same Claude, not a second one', procs() === '1', procs());
  await sleep(6500); c = await chat(sid); me = await row(sid); ok('9 when it ends by itself Claude says so, and nothing is left', c[c.length - 1] === 'assistant:The dev server has stopped.' && !me.bg && !me.running, JSON.stringify([c.slice(-2), me.bg, me.running]));
  await say(sid, 'a long dev server'); const s1 = await req('POST', '/stop', { session: sid }); await sleep(900); me = await row(sid); ok('10 Stop ends what runs in the background', s1.j.ok === true && !me.bg && procs() === '0', JSON.stringify([s1.j, me.bg, procs()]));
  r = await say(sid, 'still there?'); ok('11 and the chat goes on after that', /search box/.test(words(r)));
  // goes on elsewhere (a terminal, another computer): the Claude that stayed does not know that, so a new one reads the chat
  me = await row(sid); ok('12 how full the chat is', me.ctx === 13140 && me.ctxMax === 400000, JSON.stringify([me.ctx, me.ctxMax]));
  // a fresh chat that goes on from this one
  let nid = ''; r = await say('new', 'go on with the search box', { from: sid }, (s) => { nid = s; }); const m = (await req('GET', `/sessions/${nid}/messages`)).j;
  ok('13 a fresh chat from an old one: you see your own words, and where it comes from', nid !== sid && m[0].text === 'go on with the search box' && m[0].from === 'count to ten', JSON.stringify(m[0]));
  const raw = fs.readFileSync(require('child_process').execSync(`ls ${HOME}/.claude/projects/*/${nid}.jsonl`).toString().trim(), 'utf8'); ok('14 Claude gets the account of the old chat', /First request:\\ncount to ten/.test(raw) && /The dev server has stopped/.test(raw) && /The whole chat is in/.test(raw));
  ok('15 its name is your words', (await row(nid)).title === 'go on with the search box', (await row(nid)).title);
  ok('16 a chat that is not there', (await say('new', 'x', { from: 'nope' })).code === 404);
  // Stop during the work: not an error, and the same Claude goes on
  { const before = await procs(); const w = say(nid, 'count to a hundred'); await sleep(1200); const t1 = Date.now(), s2 = await req('POST', '/stop', { session: nid }); const rr = await w; const d = rr.l.filter((x) => x.t === 'done');
    ok('17 Stop is quick and is not an error', s2.j.ok && Date.now() - t1 < 1500 && d.length === 1 && !d[0].error && d[0].stopped === true, JSON.stringify([Date.now() - t1, d]));
    r = await say(nid, 'go on then'); ok('17b and the chat goes on in the same Claude', /search box/.test(words(r)) && procs() === before, JSON.stringify([before, procs()])); }
  // Claude gets ready while you type
  for (const l of ['x', 'y', 'z']) await say('new', l); await req('POST', '/stop', { session: nid }); const n0 = ((await req('GET', '/sessions')).j || []).length;
  const g = await req('POST', '/sessions/new/ready', { cwd: app, mode: 'acceptEdits' }), g2 = await req('POST', '/sessions/new/ready', { cwd: app, mode: 'acceptEdits' }); await sleep(700); const before = procs();
  ok('18 Claude gets ready while you type: one, and no chat appears', g.j.ok === true && g2.j.ok === false && ((await req('GET', '/sessions')).j || []).length === n0, JSON.stringify([g.j, g2.j]));
  let rid = ''; r = await say('new', 'the message', { model: 'sonnet' }, (s) => { rid = s; }); ok('19 your message goes to that one', /search box/.test(words(r)) && procs() === before && (await chat(rid))[0] === 'user:the message', JSON.stringify([before, procs(), words(r)]));
  ok('20 a limited key cannot start one', (await req('POST', '/sessions/new/ready', { cwd: app }, lk)).j.ok === false); ok('21 nor one in a folder that is not there', (await req('POST', '/sessions/new/ready', { cwd: app + '/nope' })).j.ok === false);
  // things that go wrong
  const killAll = () => { for (const l of require('child_process').execSync('ps -eo pid,args').toString().split('\n')) if (l.includes(T + '/bin/claude')) try { process.kill(Number(l.trim().split(' ')[0]), 'SIGKILL'); } catch { /* gone */ } };
  await say(nid, 'one more'); killAll(); r = await say(nid, 'after a crash'); ok('23 the Claude that stayed died: your next message just works', /search box/.test(words(r)) && !r.l.some((x) => x.error), JSON.stringify(r.l.filter((x) => x.t !== 'delta')).slice(0, 300));
  await sleep(300); killAll(); await sleep(500); r = await say(nid, 'and a while later'); ok('24 also when it died a while ago', /search box/.test(words(r)) && !r.l.some((x) => x.error));
  await say(nid, 'a long dev server'); killAll(); await sleep(700); me = await row(nid); r = await say(nid, 'and now'); ok('25 what ran in the background died with it: it is not shown any more, and the chat goes on', !me.bg && /search box/.test(words(r)), JSON.stringify(me.bg));
  const many = await Promise.all(Array.from({ length: 6 }, (_, i) => say('new', 'at once ' + i))); await sleep(1500); ok('26 six at once: all answer, and only two stay ready', many.every((x) => /search box/.test(words(x))) && Number(procs()) <= 2, procs());
  const twice = await Promise.all([say(nid, 'first'), say(nid, 'second')]); ok('27 two messages to one chat at the same moment: one goes, the other is told to wait', twice.filter((x) => x.code === 200).length === 1 && twice.some((x) => x.code === 409), JSON.stringify(twice.map((x) => x.code)));
  relay.kill('SIGTERM'); await sleep(1200); ok('22 nothing stays behind when Hearth stops', procs() === '0', procs());
  fs.rmSync(T, { recursive: true, force: true }); console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
