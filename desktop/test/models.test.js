// Every model can be picked, older ones too, and nothing else reaches the command line. Run: node desktop/test/models.test.js (RELAY=rs to test the Rust relay binary in $HEARTH_RS)
const { spawn } = require('child_process');
const fs = require('fs'), os = require('os'), path = require('path'), http = require('http');
if (process.platform === 'win32') { console.log('skipped on Windows'); process.exit(0); }
fs.mkdirSync(path.join(os.homedir(), '.cache'), { recursive: true }); const T = fs.mkdtempSync(path.join(os.homedir(), '.cache', 'hearth-models-'));
const proj = path.join(T, 'proj', 'app'), HOME = path.join(T, 'home'), P = path.join(HOME, '.claude', 'projects', proj.replace(/[^A-Za-z0-9]/g, '-'));
for (const d of [proj, P, path.join(T, 'bin')]) fs.mkdirSync(d, { recursive: true });
// an old chat that used a model the list does not have: it shows up under "extra"
fs.writeFileSync(path.join(P, 'old1.jsonl'), [JSON.stringify({ type: 'user', cwd: proj, timestamp: '2026-10-20T10:00:00Z', message: { content: 'hello' } }),
  JSON.stringify({ type: 'assistant', cwd: proj, timestamp: '2026-10-20T10:00:05Z', message: { id: 'm1', role: 'assistant', model: 'claude-sonnet-3-9', usage: { input_tokens: 5, output_tokens: 5 }, content: [{ type: 'text', text: 'hi' }] } })].join('\n') + '\n');
const LOG = path.join(T, 'args.txt');
fs.writeFileSync(path.join(T, 'bin', 'claude'), `#!/usr/bin/env node
if (process.argv.includes('--input-format')) {   // asked for its own list of models (initialize)
  let b = ''; process.stdin.on('data', (d) => { b += d; const i = b.indexOf('\\n'); if (i < 0) return; const o = JSON.parse(b.slice(0, i));
    const m = (value, resolvedModel, displayName, description) => ({ value, resolvedModel, displayName, description, supportedEffortLevels: ['low', 'medium', 'high', 'xhigh', 'max'] });
    console.log(JSON.stringify({ type: 'control_response', response: { subtype: 'success', request_id: o.request_id, response: { claude_code_version: '9.9.9', models: [m('default', 'claude-opus-5-5', 'Default (recommended)', 'Opus 5.5 · Best for everyday, complex tasks'), m('opus', 'claude-opus-5-5', 'Opus', 'Opus 5.5 · Best for everyday, complex tasks'), m('sonnet', 'claude-sonnet-5-5', 'Sonnet', 'Sonnet 5.5 · Efficient for routine tasks'), m('haiku', 'claude-haiku-5-5', 'Haiku', 'Haiku 5.5 · Fastest')] } } })); });
  process.stdin.on('end', () => process.exit(0));
  return;
}
require('fs').appendFileSync(${JSON.stringify(LOG)}, process.argv.slice(2).join(' ') + '\\n');
let t = ''; process.stdin.on('data', (d) => { t += d; }); process.stdin.on('end', () => {
  const mi = process.argv.indexOf('--model'), mo = mi > 0 ? process.argv[mi + 1] : 'opus';
  console.log(JSON.stringify({ type: 'system', subtype: 'init', session_id: 'mod-' + process.pid, model: /^claude-/.test(mo) ? mo : 'claude-' + mo + '-5-5' }));
  console.log(JSON.stringify({ type: 'result', is_error: false, result: 'ok', usage: {} }));
});
setTimeout(() => process.stdin.emit('end'), 300);
`, { mode: 0o755 });
const PORT = 47781;
// a stand-in for Anthropic's models page, with a model newer than any in the built-in list
const DOC = ['| Model | x |', '| :-- | :-- |'].concat([['Fable 7', 'fable-7'], ['Opus 9.1', 'opus-9-1'], ['Opus 5.5', 'opus-5-5'], ['Sonnet 9', 'sonnet-9'], ['Haiku 5.5', 'haiku-5-5']].map(([n, slug]) => `| [Claude ${n}](https://platform.claude.com/docs/en/models/${slug}/overview) | 1M |`), ['| [Claude Mythos 9](https://platform.claude.com/docs/en/models/mythos-9/overview) (limited availability) | 1M |', '| Claude Opus 4 (retired) | 200K |']).join('\n');
const docSrv = http.createServer((q, r) => { r.end(DOC); }).listen(47782, '127.0.0.1');
const args = ['--dir', path.join(T, 'd'), '--port', String(PORT), '--host', '127.0.0.1', '--projects', path.join(T, 'proj')];
const env = { ...process.env, HOME, HEARTH_TEST: '1', HEARTH_MODELS_URL: 'http://127.0.0.1:47782/overview.md', HEARTH_MODELS_DELAY_MS: '8000', HEARTH_CLI_MODELS: '1', HEARTH_CLI_DELAY_MS: '300', PATH: path.join(T, 'bin') + path.delimiter + process.env.PATH };
const relay = process.env.RELAY === 'rs' ? spawn(process.env.HEARTH_RS, args, { env, stdio: 'ignore' })
  : spawn('node', [path.join(__dirname, '..', 'relay', 'standalone.js'), ...args], { env: { ...env, HEARTH_MEM_CHILD: '1' }, stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let pass = 0, fail = 0; const ok = (n, c, x = '') => { c ? pass++ : fail++; console.log((c ? 'PASS ' : 'FAIL ') + n + (x ? '  ' + x : '')); };
const req = (m, p, tok, body) => new Promise((res) => { const d = body ? Buffer.from(JSON.stringify(body)) : null; const r = http.request({ host: '127.0.0.1', port: PORT, path: p, method: m, headers: { Authorization: 'Bearer ' + tok, ...(d ? { 'Content-Type': 'application/json', 'Content-Length': d.length } : {}) } }, (s) => { let b = ''; s.on('data', (c) => { b += c; }); s.on('end', () => { let j = null; try { j = JSON.parse(b); } catch { /* not json */ } res({ code: s.statusCode, j, body: b }); }); }); r.on('error', () => res({ code: 0, j: null, body: '' })); if (d) r.write(d); r.end(); });
const lastArgs = () => { try { return fs.readFileSync(LOG, 'utf8').trim().split('\n').pop(); } catch { return ''; } };
const start = async (tok, extra) => { try { fs.unlinkSync(LOG); } catch { /* none yet */ } await req('POST', '/sessions/new/send', tok, { text: 'hi', cwd: proj, ...extra }); for (let i = 0; i < 20 && !lastArgs(); i++) await sleep(100); return lastArgs(); };
(async () => {
  const tok = await require('./_wait')(path.join(T, 'd', 'relay.json'));
  const c = (await req('GET', '/models', tok)).j || {};
  ok('1 the list has aliases, families, efforts and extra', Array.isArray(c.aliases) && Array.isArray(c.families) && Array.isArray(c.efforts) && Array.isArray(c.extra), JSON.stringify(c).slice(0, 160));
  ok('2 the aliases start with the default', c.aliases && c.aliases.map((a) => a.id).join() === ',opus,sonnet,haiku,fable' && c.aliases[0].name === 'Default');
  const fam = (f) => (c.families || []).find((x) => x.family === f) || { models: [] };
  ok('3 every family lists exact models, older ones too', ['fable', 'opus', 'sonnet', 'haiku'].every((f) => fam(f).models.length > 0 && fam(f).name && fam(f).note) && fam('opus').models.some((m) => m.id === 'claude-opus-4-5' && m.note) && fam('fable').models[0].id === 'claude-fable-5-2');
  ok('4 the efforts go from default to max (Ultracode is its own switch now)', c.efforts && c.efforts.map((e) => e.id).join() === ',low,medium,high,xhigh,max' && c.efforts.find((e) => e.id === 'xhigh').name === 'Extra high');
  ok('4b the server says what it can do', c.ultra === true && c.agents === true && c.guard === true && c.delegate === true, JSON.stringify([c.ultra, c.agents, c.guard, c.delegate]));
  ok('5 a model an old chat used is offered under extra', (c.extra || []).some((x) => x.id === 'claude-sonnet-3-9' && x.name === 'Sonnet 3.9'), JSON.stringify(c.extra));
  ok('6 a guest key cannot read it', (await req('GET', '/models', 'share.abcd.abcdefghijklmnop')).code === 401);
  let a = await start(tok, { model: 'claude-opus-4-7', effort: 'xhigh' });
  ok('7 a new chat starts on an exact older model', / --model claude-opus-4-7( |$)/.test(a) && / --effort xhigh( |$)/.test(a), a.slice(0, 200));
  const settingsOf = (x) => { const m = / --settings (\S+)/.exec(x); try { return JSON.parse(fs.readFileSync(m[1], 'utf8')); } catch { return {}; } };
  a = await start(tok, { model: 'opus', effort: 'ultracode' });
  ok('7b an old app\'s effort "ultracode": extra high with the Ultracode switch on', / --effort xhigh( |$)/.test(a) && !/--effort ultracode/.test(a) && settingsOf(a).ultracode === true, a.slice(0, 200));
  a = await start(tok, { model: 'opus', effort: 'low', ultra: true });
  ok('7c the Ultracode switch works with any effort level', / --effort low( |$)/.test(a) && settingsOf(a).ultracode === true && settingsOf(a).hooks && settingsOf(a).hooks.PermissionRequest, a.slice(0, 200));
  a = await start(tok, { model: 'opus', effort: 'high' });
  ok('7d a chat without it does not get it', / --effort high( |$)/.test(a) && settingsOf(a).ultracode === undefined, a.slice(0, 200));
  a = await start(tok, { kind: 'talk', ultra: true, effort: 'ultracode' });
  ok('7e a talk chat never gets Ultracode', settingsOf(a).ultracode === undefined && !/--effort/.test(a), a.slice(0, 200));
  a = await start(tok, { model: 'fable' });
  ok('8 the fable alias means the newest Fable', / --model claude-fable-5-2( |$)/.test(a), a.slice(0, 200));
  a = await start(tok, { model: 'x; rm -rf /', effort: 'huge' });
  ok('9 a strange model or effort never reaches the command line', a !== '' && !/--model/.test(a) && !/--effort/.test(a) && !/rm -rf/.test(a), a.slice(0, 200));
  const p1 = (await req('POST', '/sessions/abc/prefs', tok, { model: 'claude-opus-4-7', effort: 'high' })).j || {};
  ok('10 a chat keeps an exact model as its choice', p1.model === 'claude-opus-4-7' && p1.effort === 'high' && (await req('GET', '/sessions/abc/prefs', tok)).j.model === 'claude-opus-4-7', JSON.stringify(p1));
  const p3 = (await req('POST', '/sessions/abc/prefs', tok, { ultra: true, delegate: false })).j || {};
  ok('10b Ultracode and "agents do the work" are kept with the chat', p3.ultra === true && p3.delegate === false && p3.effort === 'high' && (await req('GET', '/sessions/abc/prefs', tok)).j.ultra === true, JSON.stringify(p3));
  const p4 = (await req('POST', '/sessions/abc/prefs', tok, { effort: 'ultracode' })).j || {};
  ok('10c an old app that picks "ultracode" gets extra high with the switch on', p4.effort === 'xhigh' && p4.ultra === true, JSON.stringify(p4));
  await req('POST', '/sessions/abc/prefs', tok, { effort: 'high', ultra: false });
  const p2 = (await req('POST', '/sessions/abc/prefs', tok, { model: 'x; rm', effort: 'huge' })).j || {};
  ok('11 a strange model is not kept', p2.model === 'claude-opus-4-7' && p2.effort === 'high', JSON.stringify(p2));
  ok('12 going back to the default is kept', ((await req('POST', '/sessions/abc/prefs', tok, { model: '' })).j || {}).model === '');
  let cat = {}; for (let i = 0; i < 40; i++) { cat = (await req('GET', '/models', tok)).j || {}; if (JSON.stringify(cat).includes('claude-opus-9-1')) break; await sleep(500); }
  const opus = ((cat.families || []).find((f) => f.family === 'opus') || {}).models || [];
  ok('13 new models show up by themselves, newest first, without limited or retired ones', opus[0] && opus[0].id === 'claude-opus-9-1' && opus[0].name === 'Opus 9.1' && !JSON.stringify(cat).includes('mythos') && !JSON.stringify(cat).includes('claude-opus-4"'), JSON.stringify(cat.families || []).slice(0, 300));
  a = await start(tok, { model: 'fable' });
  ok('14 the fable alias follows the newest Fable on the page', / --model claude-fable-7( |$)/.test(a), a.slice(0, 200));
  let cc = {}; for (let i = 0; i < 30 && !cc.cli; i++) { cc = (await req('GET', '/models', tok)).j || {}; if (!cc.cli) await sleep(300); }
  const co = (cc.cli || []).find((x) => x.value === 'opus') || {};
  ok('15 Claude Code\'s own list of models is handed out', co.resolvedModel === 'claude-opus-5-5' && co.displayName === 'Opus' && /Opus 5\.5/.test(co.description) && co.efforts.includes('max') && cc.cliVersion === '9.9.9', JSON.stringify(cc.cli || null).slice(0, 200));
  ok('16 "opus (latest)" is what Claude Code uses, not the newest on the page', ((cc.aliases || []).find((x) => x.id === 'opus') || {}).resolved === 'claude-opus-5-5');
  const sr = await req('POST', '/sessions/new/send', tok, { text: 'hi', cwd: proj, model: 'sonnet' });
  const sid = ((sr.body.split('\n').map((l) => { try { return JSON.parse(l); } catch { return {}; } }).find((x) => x.t === 'session')) || {}).id;
  const pr = (await req('GET', '/sessions/' + sid + '/prefs', tok)).j || {};
  ok('17 the model that really answered is kept with the chat', pr.realModel === 'claude-sonnet-5-5' && pr.lastError === null && pr.delegate === true && pr.ultra === false, JSON.stringify(pr));
  docSrv.close(); relay.kill(); await sleep(300); fs.rmSync(T, { recursive: true, force: true });
  console.log(`\n${pass} passed, ${fail} failed`); process.exit(fail ? 1 : 0);
})();
