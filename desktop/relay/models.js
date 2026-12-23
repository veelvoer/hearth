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
    { id: 'claude-opus-5-5', name: 'Opus 5.5' }, { id: 'claude-opus-5', name: 'Opus 5' }, { id: 'claude-opus-4-8', name: 'Opus 4.8' }, { id: 'claude-opus-4-7', name: 'Opus 4.7' },
    { id: 'claude-opus-4-6', name: 'Opus 4.6' }, { id: 'claude-opus-4-5', name: 'Opus 4.5', note: 'Retires Jan 2027' }] },
  { family: 'sonnet', name: 'Sonnet', note: 'Fast, good for everyday coding', models: [
    { id: 'claude-sonnet-5-5', name: 'Sonnet 5.5' }, { id: 'claude-sonnet-5', name: 'Sonnet 5' }, { id: 'claude-sonnet-4-6', name: 'Sonnet 4.6' }] },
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
/** What the "fable" alias means: the CLI does not know it yet. */
const FABLE_LATEST = 'claude-fable-5-2';
const ID_RE = /^claude-[a-z0-9-]{3,60}$/;
/** A model a chat may use: empty (the default), an alias, or an exact model id. Nothing else ever reaches the command line. */
const validModel = (m) => typeof m === 'string' && (m === '' || ALIASES.some((a) => a.id === m) || ID_RE.test(m));
const validEffort = (e) => typeof e === 'string' && EFFORTS.some((x) => x.id === e);
/** The value for --model, or '' for none. */
const cliModel = (m) => (!m || !validModel(m) ? '' : m === 'fable' ? FABLE_LATEST : m);
const known = new Set(FAMILIES.flatMap((f) => f.models.map((x) => x.id)));
let extraCache = { at: 0, list: [] };
/** The catalog, plus the models this machine's own chats used that are not in it. [sessions] lists the chats (cached by core). */
function catalog(sessions) {
  if (Date.now() - extraCache.at > 60000) {
    const seen = new Set();
    try { for (const s of sessions()) { const m = String(s.model || ''); if (ID_RE.test(m) && !known.has(m)) seen.add(m); } } catch { /* no chats to look at */ }
    const { labelOf } = require('./pricing');
    extraCache = { at: Date.now(), list: [...seen].sort().reverse().slice(0, 30).map((id) => ({ id, name: labelOf(id) })) };
  }
  return { aliases: ALIASES, families: FAMILIES, efforts: EFFORTS, extra: extraCache.list };
}
module.exports = { ALIASES, FAMILIES, EFFORTS, FABLE_LATEST, validModel, validEffort, cliModel, catalog };
