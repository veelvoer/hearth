// The models you can pick, newest first per family. The Rust relay has the same list in relay-rs/src/models.rs: change both.
const ALIASES = [
  { id: '', name: 'Default', note: 'What Claude Code uses' },
  { id: 'opus', name: 'Opus (latest)' },
  { id: 'sonnet', name: 'Sonnet (latest)' },
  { id: 'haiku', name: 'Haiku (latest)' },
  { id: 'fable', name: 'Fable (latest)' },
];
const FAMILIES = [
  { family: 'fable', name: 'Fable', note: 'Most capable, slowest, most usage', models: [
    { id: 'claude-fable-5-2', name: 'Fable 5.2' }, { id: 'claude-fable-5-1', name: 'Fable 5.1' }, { id: 'claude-fable-5', name: 'Fable 5' }] },
  { family: 'opus', name: 'Opus', note: 'Strong all-rounder for hard work', models: [
    { id: 'claude-opus-5-6', name: 'Opus 5.6' }, { id: 'claude-opus-5-5', name: 'Opus 5.5' }, { id: 'claude-opus-5', name: 'Opus 5' }, { id: 'claude-opus-4-8', name: 'Opus 4.8' }, { id: 'claude-opus-4-7', name: 'Opus 4.7' },
    { id: 'claude-opus-4-6', name: 'Opus 4.6' }, { id: 'claude-opus-4-5', name: 'Opus 4.5', note: 'Retires Jan 2027' }] },
  { family: 'sonnet', name: 'Sonnet', note: 'Fast, good for everyday coding', models: [
    { id: 'claude-sonnet-5-6', name: 'Sonnet 5.6' }, { id: 'claude-sonnet-5-5', name: 'Sonnet 5.5' }, { id: 'claude-sonnet-5', name: 'Sonnet 5' }, { id: 'claude-sonnet-4-6', name: 'Sonnet 4.6' }] },
  { family: 'haiku', name: 'Haiku', note: 'Fastest and lightest', models: [
    { id: 'claude-haiku-5-5', name: 'Haiku 5.5' }, { id: 'claude-haiku-4-5', name: 'Haiku 4.5' }] },
];
const EFFORTS = [
  { id: '', name: 'Default' },
  { id: 'low', name: 'Low', note: 'Quick answers, least usage' },
  { id: 'medium', name: 'Medium' },
  { id: 'high', name: 'High' },
  { id: 'xhigh', name: 'Extra high', note: 'Best for most coding' },
  { id: 'max', name: 'Max', note: 'Hardest problems, most usage' },
];
// Ultracode is its own switch now (any effort level): "ultracode" as an effort only still comes from 1.63.0 apps, and means extra high with the switch on.
/** What the "fable" alias means: the CLI does not know it yet. */
const FABLE_LATEST = 'claude-fable-5-2';
const ID_RE = /^claude-[a-z0-9-]{3,60}$/;
/** A model a chat may use: empty (the default), an alias, or an exact model id. Nothing else ever reaches the command line. */
const validModel = (m) => typeof m === 'string' && (m === '' || m === 'default' || ALIASES.some((a) => a.id === m) || ID_RE.test(m) || (/^[a-z][a-z0-9-]{1,30}$/.test(m) && !!cliFind(m)));
const validEffort = (e) => typeof e === 'string' && EFFORTS.some((x) => x.id === e);
/** An old app's effort "ultracode" -> extra high with the Ultracode switch on. Changes [b] in place. */
const normEffort = (b) => { if (b && b.effort === 'ultracode') { b.effort = 'xhigh'; b.ultra = true; } return b; };
/** The value for --model, or '' for none. A name Claude Code itself lists goes as it is; "fable" means the newest Fable when Claude Code does not know it. */
const cliModel = (m) => (!m || m === 'default' || !validModel(m) ? '' : cliFind(m) ? m : m === 'fable' ? (((families().find((f) => f.family === 'fable') || {}).models || [])[0] || { id: FABLE_LATEST }).id : m);
/** The exact model a chat's choice means: an alias through Claude Code's own list, an exact id as it is, '' when unknown. */
const resolveModel = (m) => { if (!m) { const d = cliFind('default'); return d ? d.resolvedModel : ''; } const c = cliFind(m); if (c) return c.resolvedModel || ''; return ID_RE.test(m) ? m : m === 'fable' ? cliModel('fable') : ''; };
/** The same model? ("claude-opus-5-5[1m]" is claude-opus-5-5) */
const sameModel = (a, b) => String(a || '').replace(/\[.*\]$/, '') === String(b || '').replace(/\[.*\]$/, '');

// ── Claude Code's own list of models (what "opus" really means on this account), asked from Claude Code itself ──
let cli = null, cliVersion = '';
const cliFind = (v) => (cli || []).find((x) => x.value === v) || null;
/** The models part of Claude Code's answer to "initialize" -> the list /models hands out, or null. */
function parseInit(r) {
  if (!r || !Array.isArray(r.models)) return null;
  const clip = (x, n) => String(x == null ? '' : x).slice(0, n);
  const list = r.models.filter((m) => m && typeof m.value === 'string' && /^[a-z0-9][a-z0-9.\[\]-]{0,60}$/i.test(m.value)).slice(0, 30)
    .map((m) => ({ value: m.value, resolvedModel: clip(m.resolvedModel, 80), displayName: clip(m.displayName || m.value, 60), description: clip(m.description, 200), efforts: Array.isArray(m.supportedEffortLevels) ? m.supportedEffortLevels.filter((e) => typeof e === 'string').slice(0, 10) : [] }));
  return list.length ? list : null;
}
/** Asks Claude Code for its models (start a stream-json Claude, send initialize, read the answer; nothing is sent to Claude itself). */
function askCli(claude, env, cwd) {
  return new Promise((resolve) => {
    if (!claude) return resolve(null);
    let child; try { child = require('child_process').spawn(claude, ['-p', '--input-format', 'stream-json', '--output-format', 'stream-json', '--verbose', '--no-session-persistence', '--strict-mcp-config'], { cwd: cwd || require('os').tmpdir(), env, windowsHide: true, stdio: ['pipe', 'pipe', 'ignore'] }); } catch { return resolve(null); }
    let buf = '', done = false;
    const end = (v) => { if (done) return; done = true; clearTimeout(t); try { child.stdin.end(); } catch { /* gone */ } setTimeout(() => { try { child.kill('SIGKILL'); } catch { /* gone */ } }, 3000).unref(); resolve(v); };
    const t = setTimeout(() => end(null), 30000);
    child.on('error', () => end(null)); child.on('close', () => end(null));
    child.stdin.on('error', () => {}); child.stdout.on('error', () => {});
    child.stdout.setEncoding('utf8');
    child.stdout.on('data', (d) => {
      buf += d; let i;
      while ((i = buf.indexOf('\n')) >= 0) {
        const line = buf.slice(0, i); buf = buf.slice(i + 1);
        let o; try { o = JSON.parse(line); } catch { continue; }
        if (o.type === 'control_response' && o.response && o.response.request_id === 'hearth-models') return end(o.response.response || null);
      }
    });
    child.stdin.write(JSON.stringify({ type: 'control_request', request_id: 'hearth-models', request: { subtype: 'initialize' } }) + '\n');
  });
}
/** Reads Claude Code's list now and every 6 hours. [findClaude] and [env] are functions (the login may change). */
function startCli(findClaude, env, log) {
  if (process.env.HEARTH_TEST && !process.env.HEARTH_CLI_MODELS) return;   // the tests' stand-in Claude does not answer this unless a test asks for it
  const run = async () => {
    try {
      const r = await askCli(findClaude(), env());
      const list = parseInit(r);
      if (list) { const was = JSON.stringify(cli); cli = list; cliVersion = String(r.claude_code_version || '').slice(0, 30); if (was !== JSON.stringify(cli) && log) log('Claude Code ' + cliVersion + ' models: ' + list.map((m) => m.value + '=' + m.resolvedModel).join(' ')); }
    } catch { /* keep the last list */ }
  };
  setTimeout(run, Number(process.env.HEARTH_CLI_DELAY_MS) || 3000).unref(); setInterval(run, 6 * 3600000).unref();
}
// New models show up by themselves: Anthropic's public models page is read twice a day (no sign-in, nothing of yours is sent).
// The list above is only used until that worked once, or when it can't be reached.
const DOCS_URL = 'https://platform.claude.com/docs/en/about-claude/models/overview.md';
const FAM_ORDER = ['fable', 'opus', 'sonnet', 'haiku'];
const ver = (id) => (id.match(/-(\d+(?:-\d+)?)$/) || [, '0'])[1].split('-').map(Number);
const newer = (a, b) => { const x = ver(a), y = ver(b); return (y[0] - x[0]) || ((y[1] || 0) - (x[1] || 0)); };
/** The models table of the docs page -> families like FAMILIES (only models anyone can use: retired and limited ones are left out), or null. */
function parseDocs(md) {
  const found = new Map();
  for (const l of String(md || '').split('\n')) {
    const m = l.match(/^\|\s*\[Claude (Fable|Opus|Sonnet|Haiku) ([0-9.]+)\]\(https:\/\/platform\.claude\.com\/docs\/en\/models\/([a-z0-9-]+)\/overview\)([^|]*)\|/);
    if (!m || /limited|retired/i.test(m[4])) continue;
    const id = 'claude-' + m[3];
    if (!ID_RE.test(id) || !id.startsWith('claude-' + m[1].toLowerCase() + '-')) continue;
    found.set(id, { id, name: m[1] + ' ' + m[2], family: m[1].toLowerCase() });
  }
  if (found.size < 4) return null;   // the page changed shape: keep what we have
  const notes = new Map(FAMILIES.flatMap((f) => f.models.filter((x) => x.note).map((x) => [x.id, x.note])));
  return FAMILIES.map((f) => ({ ...f, models: [...found.values()].filter((x) => x.family === f.family).sort((a, b) => newer(a.id, b.id)).map((x) => (notes.has(x.id) ? { id: x.id, name: x.name, note: notes.get(x.id) } : { id: x.id, name: x.name })) })).filter((f) => f.models.length);
}
let live = null, liveAt = 0, cacheFile = '';
function setLive(fams) { live = fams; liveAt = Date.now(); known = new Set(fams.flatMap((f) => f.models.map((x) => x.id))); extraCache.at = 0; }
/** Starts the twice-a-day look at the docs page; [dir] keeps the last good list so a restart without internet still has it. */
function startUpdates(dir) {
  cacheFile = dir ? require('path').join(dir, 'models-cache.json') : '';
  try { const c = JSON.parse(require('fs').readFileSync(cacheFile, 'utf8')); if (Array.isArray(c.families) && c.families.length) { setLive(c.families); liveAt = c.at || 0; } } catch { /* none yet */ }
  const run = async () => {
    if (process.env.HEARTH_NO_MODEL_UPDATES) return;
    try {
      const r = await fetch(process.env.HEARTH_MODELS_URL || DOCS_URL, { signal: AbortSignal.timeout(15000), headers: { 'User-Agent': 'Hearth' } });
      const fams = r.ok ? parseDocs(await r.text()) : null;
      if (fams) { setLive(fams); if (cacheFile) require('fs').writeFileSync(cacheFile, JSON.stringify({ at: liveAt, families: fams }), { mode: 0o600 }); }
    } catch { /* offline: keep the last list */ }
  };
  setTimeout(run, Number(process.env.HEARTH_MODELS_DELAY_MS) || 5000).unref(); setInterval(run, 12 * 3600000).unref();
}
const families = () => live || FAMILIES;
let known = new Set(FAMILIES.flatMap((f) => f.models.map((x) => x.id)));
let extraCache = { at: 0, list: [] };
/** The catalog, plus the models this machine's own chats used that are not in it. [sessions] lists the chats (cached by core). */
function catalog(sessions) {
  if (Date.now() - extraCache.at > 60000) {
    const seen = new Set();
    try { for (const s of sessions()) { const m = String(s.model || ''); if (ID_RE.test(m) && !known.has(m)) seen.add(m); } } catch { /* no chats to look at */ }
    const { labelOf } = require('./pricing');
    extraCache = { at: Date.now(), list: [...seen].sort().reverse().slice(0, 30).map((id) => ({ id, name: labelOf(id) })) };
  }
  const aliases = cli ? ALIASES.map((a) => { const c = cliFind(a.id || 'default'); return c && c.resolvedModel ? { ...a, resolved: c.resolvedModel } : a; }) : ALIASES;
  // ultra, agents, guard, delegate: what this server can do (old servers leave them out, so apps keep the old behaviour)
  return { aliases, families: families(), efforts: EFFORTS, extra: extraCache.list, updated: liveAt || null, ultra: true, agents: true, guard: true, delegate: true, ...(cli ? { cli, cliVersion } : {}) };
}
module.exports = { ALIASES, FAMILIES, EFFORTS, FABLE_LATEST, validModel, validEffort, normEffort, cliModel, resolveModel, sameModel, catalog, parseDocs, parseInit, startUpdates, startCli };
