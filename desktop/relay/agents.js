// The agents and workflows a chat's Claude started: from the live stream (newest state wins), merged with Claude Code's own files
// (plans, last step, agents that finished before a restart). The Rust relay builds the same view in relay-rs: change both.
const fs = require('fs'), path = require('path');

const MAX_AGENTS = 50, MAX_PLAN = 30, MAX_WF = 20;
const clip = (s, n) => { const t = String(s == null ? '' : s).replace(/\s+/g, ' ').trim(); return t.length > n ? t.slice(0, n - 1) + '…' : t; };
const num = (x) => (Number.isFinite(Number(x)) ? Number(x) : 0);
const ms = (x) => { if (x == null || x === '') return null; const n = typeof x === 'number' ? x : Date.parse(x); return Number.isFinite(n) && n > 0 ? n : null; };

/** A state word from Claude Code -> one of queued, running, done, failed, stopped. */
function stateOf(s) {
  const v = String(s || '').toLowerCase();
  if (/^(queued|pending|waiting)$/.test(v)) return 'queued';
  if (/^(done|completed|complete|success|succeeded|finished)$/.test(v)) return 'done';
  if (/^(failed|error|errored)$/.test(v)) return 'failed';
  if (/^(stopped|killed|cancell?ed|aborted|interrupted)$/.test(v)) return 'stopped';
  return 'running';
}
const wfState = (s) => { const v = stateOf(s); return v === 'queued' ? 'running' : v; };

// ── live: what the stream of a run says, kept per chat ──
function newLive() { return { workflows: new Map(), agents: new Map(), updated: 0 }; }

/** Takes one system event of the stream (task_started / task_progress / task_updated / task_notification). Returns true when it was one. */
function onEvent(st, o) {
  if (!o || o.type !== 'system' || !/^task_(started|progress|updated|notification)$/.test(o.subtype || '')) return false;
  const id = String(o.task_id || ''); if (!id) return false;
  const now = ms(o.written_at) || Date.now();
  st.updated = Date.now();
  const isWf = o.task_type === 'local_workflow' || st.workflows.has(id) || Array.isArray(o.workflow_progress);
  if (o.subtype === 'task_started') {
    if (o.task_type === 'local_workflow') st.workflows.set(id, { id, name: clip(o.workflow_name || 'Workflow', 80), description: clip(o.description, 200), state: 'running', phases: [], started: now });
    else if (o.task_type === 'local_agent' || !o.task_type) { const a = st.agents.get(id) || {}; st.agents.set(id, { ...a, id, label: clip(o.description || a.label || 'Agent', 80), workflow: '', phase: '', model: a.model || '', state: 'running', doing: a.doing || '', tokens: a.tokens || 0, toolCalls: a.toolCalls || 0, startedAt: a.startedAt || now, endedAt: null }); }
    return true;
  }
  if (isWf) {
    const w = st.workflows.get(id) || { id, name: 'Workflow', description: '', state: 'running', phases: [], started: now };
    if (o.subtype === 'task_progress' && Array.isArray(o.workflow_progress)) {
      const phases = o.workflow_progress.filter((p) => p && p.type === 'workflow_phase').sort((a, b) => num(a.index) - num(b.index)).map((p) => clip(p.title, 80));
      if (phases.length) w.phases = phases.slice(0, 30);
      for (const p of o.workflow_progress) {
        if (!p || p.type !== 'workflow_agent') continue;
        const aid = String(p.agentId || (id + ':' + num(p.index)));
        const a = st.agents.get(aid) || {};
        const startedAt = ms(p.startedAt) || ms(p.queuedAt) || a.startedAt || now;
        const state = stateOf(p.state === 'start' ? 'running' : p.state);
        st.agents.set(aid, { id: aid, label: clip(p.label || a.label || 'Agent', 80), workflow: id, phase: clip(p.phaseTitle || a.phase, 80), model: clip(p.model || a.model, 60), state,
          doing: clip(p.lastToolName ? p.lastToolName + (p.lastToolSummary ? ': ' + p.lastToolSummary : '') : a.doing, 120), tokens: num(p.tokens) || a.tokens || 0, toolCalls: num(p.toolCalls) || a.toolCalls || 0,
          startedAt, endedAt: state === 'done' || state === 'failed' || state === 'stopped' ? (p.durationMs ? startedAt + num(p.durationMs) : ms(p.lastProgressAt) || now) : null });
      }
    } else if (o.subtype === 'task_updated' || o.subtype === 'task_notification') {
      const s = o.subtype === 'task_updated' ? (o.patch || {}).status : o.status;
      if (s) w.state = wfState(s);
      if (w.state !== 'running') for (const a of st.agents.values()) if (a.workflow === id && (a.state === 'running' || a.state === 'queued')) { a.state = w.state === 'done' ? 'done' : w.state; a.endedAt = a.endedAt || now; }
    }
    st.workflows.set(id, w);
    return true;
  }
  const a = st.agents.get(id) || { id, label: clip(o.description || 'Agent', 80), workflow: '', phase: '', model: '', state: 'running', doing: '', tokens: 0, toolCalls: 0, startedAt: now, endedAt: null };
  if (o.subtype === 'task_progress') {
    const u = o.usage || {};
    a.doing = clip(o.description && o.description !== a.label ? o.description : o.last_tool_name || a.doing, 120);
    a.tokens = num(u.total_tokens) || a.tokens; a.toolCalls = num(u.tool_uses) || a.toolCalls;
    if (a.state === 'queued') a.state = 'running';
  } else {
    const s = o.subtype === 'task_updated' ? (o.patch || {}).status : o.status;
    if (s) { a.state = stateOf(s); if (a.state !== 'running' && a.state !== 'queued') a.endedAt = ms((o.patch || {}).end_time) || a.endedAt || now; }
    if (o.usage) { a.tokens = num(o.usage.total_tokens) || a.tokens; a.toolCalls = num(o.usage.tool_uses) || a.toolCalls; }
  }
  st.agents.set(id, a);
  return true;
}
/** The run ended: what was still going on is stopped now (unless the files say otherwise). */
function endRun(st) { for (const w of st.workflows.values()) if (w.state === 'running') w.state = 'stopped'; for (const a of st.agents.values()) if (a.state === 'running' || a.state === 'queued') { a.state = 'stopped'; a.endedAt = a.endedAt || Date.now(); } st.updated = Date.now(); }

// ── on disk: ~/.claude/projects/<folder>/<session>/subagents/..., read defensively and cached by file time ──
const cache = new Map();   // file -> { key, v }
function cached(file, fn) {
  let st; try { st = fs.statSync(file); } catch { cache.delete(file); return null; }
  const key = st.mtimeMs + ':' + st.size, c = cache.get(file);
  if (c && c.key === key) return c.v;
  let v = null; try { v = fn(file, st); } catch { v = null; }
  cache.set(file, { key, v });
  if (cache.size > 2000) cache.delete(cache.keys().next().value);
  return v;
}
const readJson = (f) => cached(f, () => JSON.parse(fs.readFileSync(f, 'utf8')));
/** The last [max] bytes of a file are plenty for a long agent: its plan lines and last step are near the end too, but the plan may start early, so a big file is read whole up to 8 MB. */
const lines = (f, st) => { const size = st.size, start = Math.max(0, size - 8 * 1024 * 1024); const fd = fs.openSync(f, 'r'); try { const b = Buffer.alloc(size - start); fs.readSync(fd, b, 0, b.length, start); const out = []; for (const l of b.toString('utf8').split('\n')) { if (!l.trim()) continue; try { out.push(JSON.parse(l)); } catch { /* a half written line */ } } return out; } finally { fs.closeSync(fd); } };
const toolLine = (name, input) => { const i = input || {}; const k = ['command', 'description', 'file_path', 'pattern', 'path', 'url', 'query', 'subject'].find((x) => typeof i[x] === 'string' && i[x]); return clip(name + (k ? ': ' + i[k] : ''), 120); };

/** What an agent's own file says: plan, last step, tokens, tool calls, times, and whether it ended. */
function agentFile(f) {
  return cached(f, (file, st) => {
    const recs = lines(file, st);
    const plan = new Map(); const createdBy = new Map(); let doing = '', toolCalls = 0, tokens = 0, first = null, last = null, ended = false, model = '';
    for (const o of recs) {
      const t = ms(o.timestamp); if (t) { if (!first) first = t; last = t; }
      const m = o.message || {}, c = Array.isArray(m.content) ? m.content : [];
      if (o.type === 'assistant') {
        if (m.model && !model) model = m.model;
        const u = m.usage || {}; const tot = num(u.input_tokens) + num(u.cache_read_input_tokens) + num(u.cache_creation_input_tokens) + num(u.output_tokens); if (tot) tokens = tot;
        let tools = 0;
        for (const b of c) {
          if (!b || b.type !== 'tool_use') continue;
          tools++; toolCalls++; doing = toolLine(b.name, b.input);
          const i = b.input || {};
          if (b.name === 'TaskCreate') createdBy.set(b.id, { subject: clip(i.subject || i.description, 120), status: 'pending' });
          else if (b.name === 'TaskUpdate' && i.taskId != null) { const it = plan.get(String(i.taskId)); if (it) { if (i.status === 'deleted') plan.delete(String(i.taskId)); else { if (i.status) it.status = i.status; if (i.subject) it.subject = clip(i.subject, 120); } } }
          else if (b.name === 'TodoWrite' && Array.isArray(i.todos)) { plan.clear(); i.todos.slice(0, MAX_PLAN).forEach((x, n) => plan.set(String(n + 1), { id: String(n + 1), subject: clip(x.content || x.subject, 120), status: x.status })); }
        }
        ended = !tools && m.stop_reason === 'end_turn';
      } else if (o.type === 'user') {
        for (const b of c) {
          if (!b || b.type !== 'tool_result' || !createdBy.has(b.tool_use_id)) continue;
          const txt = typeof b.content === 'string' ? b.content : Array.isArray(b.content) ? b.content.map((x) => (x && x.text) || '').join(' ') : '';
          const mm = /Task #(\d+) created/.exec(txt); const it = createdBy.get(b.tool_use_id); createdBy.delete(b.tool_use_id);
          if (mm && !b.is_error) plan.set(mm[1], { id: mm[1], ...it });
        }
      }
    }
    const items = [...plan.values()].slice(0, MAX_PLAN).map((x) => ({ id: String(x.id), subject: x.subject || '', status: x.status === 'completed' || x.status === 'in_progress' ? x.status : 'pending' }));
    return { plan: items, doing, toolCalls, tokens, startedAt: first, lastAt: last, ended, model };
  }) || { plan: [], doing: '', toolCalls: 0, tokens: 0, startedAt: null, lastAt: null, ended: false, model: '' };
}
const list = (d) => { try { return fs.readdirSync(d); } catch { return []; } };
/** Name, description and phases from a workflow's script (its "meta"). */
function scriptMeta(script) {
  const s = String(script || ''), m = /meta\s*=\s*\{([\s\S]*?)\n\}/.exec(s) || [null, s.slice(0, 4000)];
  const str = (k) => { const r = new RegExp(k + "\\s*:\\s*(['\"`])((?:\\\\.|(?!\\1).)*)\\1").exec(m[1]); return r ? r[2].replace(/\\(.)/g, '$1') : ''; };
  const phases = []; const pm = /phases\s*:\s*\[([\s\S]*?)\]\s*,?\s*(?:\n|$)/.exec(m[1]);
  if (pm) { const re = /title\s*:\s*(['"`])((?:\\.|(?!\1).)*)\1/g; let x; while ((x = re.exec(pm[1])) && phases.length < 30) phases.push(clip(x[2], 80)); }
  return { name: clip(str('name'), 80), description: clip(str('description'), 200), phases };
}

/** Everything on disk for one chat. [sdir] is the chat's folder (its transcript file without ".jsonl"). */
function fromDisk(sdir) {
  const workflows = new Map(), agents = new Map();
  if (!sdir) return { workflows, agents };
  const runToId = new Map();
  for (const f of list(path.join(sdir, 'workflows')).filter((x) => /\.json$/.test(x))) {
    const j = readJson(path.join(sdir, 'workflows', f)); if (!j) continue;
    const run = String(j.runId || f.replace(/\.json$/, '')), id = String(j.taskId || run), meta = scriptMeta(j.script);
    runToId.set(run, id);
    workflows.set(id, { id, name: meta.name || 'Workflow', description: meta.description, state: 'done', phases: meta.phases, started: ms(j.timestamp) });
  }
  const sub = path.join(sdir, 'subagents');
  const addAgent = (dirp, file, wf, journal) => {
    const aid = file.replace(/^agent-/, '').replace(/\.jsonl$/, '');
    const meta = readJson(path.join(dirp, 'agent-' + aid + '.meta.json')) || {};
    const a = agentFile(path.join(dirp, file));
    const j = journal && journal.get(aid);
    const ended = meta.finished === true || (j && j.done) || a.ended;
    agents.set(aid, { id: aid, label: clip(meta.description || (j && j.label) || 'Agent', 80), workflow: wf, phase: clip(meta.workflowPhase || (j && j.phase) || '', 80), model: clip(meta.pickedEffortModel || meta.model || a.model, 60),
      state: j && j.failed ? 'failed' : ended ? 'done' : 'running', doing: a.doing, tokens: a.tokens, toolCalls: a.toolCalls, startedAt: a.startedAt, endedAt: ended ? a.lastAt : null, plan: a.plan, lastAt: a.lastAt });
  };
  for (const f of list(sub)) if (/^agent-.*\.jsonl$/.test(f)) addAgent(sub, f, '', null);
  const wfd = path.join(sub, 'workflows');
  for (const run of list(wfd)) {
    const d = path.join(wfd, run), id = runToId.get(run) || run;
    const journal = new Map();
    const jr = cached(path.join(d, 'journal.jsonl'), lines) || [];
    for (const o of jr) {
      if (!o || !o.agentId) continue;
      const x = journal.get(o.agentId) || {};
      if (o.type === 'started') { x.label = o.label; x.phase = o.phase; }
      if (o.type === 'result') { x.done = true; if (o.error || o.is_error) x.failed = true; }
      journal.set(o.agentId, x);
    }
    if (!workflows.has(id)) workflows.set(id, { id, name: 'Workflow', description: '', state: 'done', phases: [], started: null });
    for (const f of list(d)) if (/^agent-.*\.jsonl$/.test(f)) addAgent(d, f, id, journal);
  }
  return { workflows, agents };
}

/**
 * The view /sessions/:id/agents hands out. [live] is the chat's live state (or null), [sdir] its folder on disk, [running] whether a run of this chat is going on.
 * An agent that the files still show as running while no run goes on (and nothing is live) was cut off: stopped.
 */
function view(live, sdir, running) {
  const disk = fromDisk(sdir);
  const wfs = new Map(disk.workflows), ags = new Map();
  for (const [id, a] of disk.agents) ags.set(id, { ...a });
  if (live) {
    for (const [id, w] of live.workflows) { const d = wfs.get(id); wfs.set(id, { ...(d || {}), ...w, phases: w.phases.length ? w.phases : (d && d.phases) || [], name: w.name !== 'Workflow' ? w.name : (d && d.name) || w.name, description: w.description || (d && d.description) || '' }); }
    for (const [id, a] of live.agents) {
      const d = ags.get(id);
      if (!d) { ags.set(id, { ...a, plan: [] }); continue; }
      const liveEnded = a.state !== 'running' && a.state !== 'queued';
      ags.set(id, { ...d, label: a.label && a.label !== 'Agent' ? a.label : d.label, workflow: a.workflow || d.workflow, phase: a.phase || d.phase, model: a.model || d.model,
        state: liveEnded || d.state !== 'done' ? a.state : d.state, doing: a.doing || d.doing, tokens: Math.max(a.tokens || 0, d.tokens || 0), toolCalls: Math.max(a.toolCalls || 0, d.toolCalls || 0),
        startedAt: a.startedAt || d.startedAt, endedAt: a.endedAt || d.endedAt || null });
    }
  }
  if (!running) { for (const a of ags.values()) if (a.state === 'running' || a.state === 'queued') { a.state = 'stopped'; a.endedAt = a.endedAt || a.lastAt || null; } for (const w of wfs.values()) if (w.state === 'running') w.state = 'stopped'; }
  for (const w of wfs.values()) if (w.state === 'done' && [...ags.values()].some((a) => a.workflow === w.id && a.state === 'failed')) w.state = 'failed';
  const agents = [...ags.values()].sort((a, b) => (b.startedAt || 0) - (a.startedAt || 0)).slice(0, MAX_AGENTS).reverse()
    .map((a) => ({ id: clip(a.id, 80), label: clip(a.label, 80), workflow: clip(a.workflow || '', 80), phase: clip(a.phase || '', 80), model: clip(a.model || '', 60), state: a.state, doing: clip(a.doing || '', 120), tokens: num(a.tokens), toolCalls: num(a.toolCalls), startedAt: a.startedAt || null, endedAt: a.state === 'running' || a.state === 'queued' ? null : a.endedAt || null, plan: (a.plan || []).slice(0, MAX_PLAN) }));
  const used = new Set(agents.map((a) => a.workflow).filter(Boolean));
  const workflows = [...wfs.values()].filter((w) => used.has(w.id) || w.state === 'running' || (live && live.workflows.has(w.id))).sort((a, b) => (a.started || 0) - (b.started || 0)).slice(-MAX_WF)
    .map((w) => ({ id: clip(w.id, 80), name: clip(w.name, 80), description: clip(w.description, 200), state: w.state, phases: (w.phases || []).slice(0, 30) }));
  const busy = agents.some((a) => a.state === 'running' || a.state === 'queued') || workflows.some((w) => w.state === 'running');
  return { running: busy, workflows, agents, updated: Math.max((live && live.updated) || 0, ...agents.map((a) => a.endedAt || a.startedAt || 0), 0) || Date.now() };
}

module.exports = { newLive, onEvent, endRun, view, fromDisk, scriptMeta, stateOf };
