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
  { id: 'ultracode', name: 'Ultracode', note: 'Extra high, and several Claudes work together on big tasks. Uses much more' },
];
/** What the "fable" alias means: the CLI does not know it yet. */
const FABLE_LATEST = 'claude-fable-5-2';
const ID_RE = /^claude-[a-z0-9-]{3,60}$/;
/** A model a chat may use: empty (the default), an alias, or an exact model id. Nothing else ever reaches the command line. */
const validModel = (m) => typeof m === 'string' && (m === '' || ALIASES.some((a) => a.id === m) || ID_RE.test(m));
const validEffort = (e) => typeof e === 'string' && EFFORTS.some((x) => x.id === e);
/** The value for --model, or '' for none. */
const cliModel = (m) => (!m || !validModel(m) ? '' : m === 'fable' ? (((families().find((f) => f.family === 'fable') || {}).models || [])[0] || { id: FABLE_LATEST }).id : m);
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
  return { aliases: ALIASES, families: families(), efforts: EFFORTS, extra: extraCache.list, updated: liveAt || null };
}
module.exports = { ALIASES, FAMILIES, EFFORTS, FABLE_LATEST, validModel, validEffort, cliModel, catalog, parseDocs, startUpdates };
