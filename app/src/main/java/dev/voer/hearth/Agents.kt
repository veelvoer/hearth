package dev.voer.hearth

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.expandVertically
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.core.animateFloat
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** A string field that may be missing or JSON null ("" then; org.json would say "null"). */
internal fun JSONObject.str(k: String): String = if (isNull(k)) "" else optString(k)

/** "API Error: 400 {…"message":"…"}" → the message in it, in words a person can read; the raw text stays in the details. */
internal fun plainError(t: String): String {
    val msg = Regex("\"message\"\\s*:\\s*\"((?:[^\"\\\\]|\\\\.)*)\"").find(t)?.groupValues?.get(1)?.replace("\\\"", "\"")
    val code = Regex("API Error:\\s*(\\d{3})").find(t)?.groupValues?.get(1)
    return if (code != null && !msg.isNullOrBlank()) "Claude's service refused it ($code): $msg" else if (code != null) t.substringBefore('{').trim() else t
}

/** Why the last run stopped, kept by the server with the chat until the next answer that works. [prompt] is the message that failed. */
data class ErrNote(val text: String, val detail: String, val at: Long, val retries: Int, val prompt: String) {
    companion object {
        fun of(o: JSONObject?): ErrNote? = if (o == null || o.str("text").isBlank()) null
            else ErrNote(plainError(o.str("text")), o.str("detail").ifBlank { o.str("text").takeIf { plainError(it) != it }.orEmpty() }, o.optLong("at"), o.optInt("retries"), o.str("prompt"))
    }
}

data class AgentStep(val id: String, val subject: String, val status: String)
data class AgentInfo(val id: String, val label: String, val workflow: String, val phase: String, val model: String, val state: String, val doing: String,
    val tokens: Long, val toolCalls: Int, val startedAt: Long, val endedAt: Long, val plan: List<AgentStep>) {
    val busy get() = state == "running" || state == "queued"
}
data class WorkflowInfo(val id: String, val name: String, val description: String, val state: String, val phases: List<String>)

/** What `/sessions/:id/agents` says: the agents Claude started in a chat, and the workflows they belong to. */
data class Agents(val running: Boolean, val workflows: List<WorkflowInfo>, val agents: List<AgentInfo>, val updated: Long) {
    val working get() = agents.count { it.busy }
    val any get() = agents.isNotEmpty() || workflows.isNotEmpty()
    companion object {
        private fun objs(a: JSONArray?): List<JSONObject> = if (a == null) emptyList() else (0 until a.length()).mapNotNull { a.optJSONObject(it) }
        private fun strs(a: JSONArray?): List<String> = if (a == null) emptyList() else (0 until a.length()).map { a.optString(it) }.filter { it.isNotBlank() }
        fun of(o: JSONObject) = Agents(o.optBoolean("running"),
            objs(o.optJSONArray("workflows")).map { WorkflowInfo(it.str("id"), it.str("name"), it.str("description"), it.str("state"), strs(it.optJSONArray("phases"))) },
            objs(o.optJSONArray("agents")).take(50).map { x ->
                AgentInfo(x.str("id"), x.str("label").ifBlank { "Agent" }, x.str("workflow"), x.str("phase"), x.str("model"), x.str("state"), x.str("doing"),
                    x.optLong("tokens"), x.optInt("toolCalls"), x.optLong("startedAt"), if (x.isNull("endedAt")) 0L else x.optLong("endedAt"),
                    objs(x.optJSONArray("plan")).take(30).map { p -> AgentStep(p.str("id"), p.str("subject"), p.str("status")) })
            }, o.optLong("updated"))
    }
}

/**
 * The agents Claude started in this chat: a compact bar above the typing bar ("3 agents working"), and a sheet with each one,
 * what it does now and its own plan. Read every 2 seconds while something runs, else once. Only on servers that have the agents view.
 */
@Composable
fun AgentsDock(m: Machine, sid: String, working: Boolean) {
    var a by remember(sid) { mutableStateOf<Agents?>(null) }
    var open by remember(sid) { mutableStateOf(false) }
    val supported = Models.catalog(m).agents
    LaunchedEffect(sid, working, supported) {
        if (!supported || sid.isEmpty()) return@LaunchedEffect
        while (true) {
            val got = withContext(Dispatchers.IO) { Relay.agents(m, sid) }
            if (got != null && got != a) a = got
            if (!(working || got?.running == true || got?.agents?.any { it.busy } == true)) break   // nothing runs: once is enough
            delay(2_000)
        }
    }
    val cur = a
    val cs = MaterialTheme.colorScheme
    AnimatedVisibility(supported && cur != null && cur.any, enter = expandVertically(Spr.move()) + fadeIn(Spr.fade()), exit = shrinkVertically(Spr.move()) + fadeOut(Spr.fade())) {
        val n = cur?.working ?: 0; val all = cur?.agents?.size ?: 0; val failed = cur?.agents?.count { it.state == "failed" } ?: 0
        val text = if (n > 0) "$n agent${if (n == 1) "" else "s"} working" else if (all > 0) "$all agent${if (all == 1) "" else "s"} done" + (if (failed > 0) " · $failed failed" else "") else (cur?.workflows?.firstOrNull()?.name?.ifBlank { null } ?: "Workflow") + (if (cur?.running == true) " starting" else " done")
        val now = cur?.agents?.firstOrNull { it.state == "running" && it.doing.isNotBlank() }
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp).clip(Rounded(20.dp)).background(raisedFill())
            .clickable(onClickLabel = "Show the agents") { open = true }.heightIn(min = 48.dp).padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
            AgentDot(if (n > 0) "running" else if (failed > 0 && failed == all) "failed" else "done")
            Spacer(Modifier.width(12.dp))
            Txt(text, T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.onSurface)
            if (now != null) Txt(" · " + now.label, T.small, muted = true, maxLines = 1, modifier = Modifier.weight(1f)) else Spacer(Modifier.weight(1f))
            Spacer(Modifier.width(8.dp)); Glyph("chevr", 18.dp)
        }
    }
    if (open && cur != null) AgentsSheet(m, cur) { open = false }
}

/** A small sign of how an agent stands: a dot that breathes while it works, a ring while it waits, a check when it is done. */
@Composable
private fun AgentDot(state: String) {
    val cs = MaterialTheme.colorScheme
    Box(Modifier.size(20.dp), contentAlignment = Alignment.Center) {
        when (state) {
            "running" -> {
                val tr = androidx.compose.animation.core.rememberInfiniteTransition(label = "breathe")
                val s by tr.animateFloat(.7f, 1f, androidx.compose.animation.core.infiniteRepeatable(androidx.compose.animation.core.tween(1100), androidx.compose.animation.core.RepeatMode.Reverse), label = "s")
                Box(Modifier.size(12.dp).graphicsLayer { val k = if (Fx.motion) s else 1f; scaleX = k; scaleY = k; alpha = if (Fx.motion) .55f + .45f * s else 1f }.clip(Rounded(50)).background(cs.primary))
            }
            "queued" -> androidx.compose.foundation.Canvas(Modifier.size(14.dp)) { val w = 2.dp.toPx(); drawCircle(cs.outline, size.minDimension / 2 - w / 2, style = androidx.compose.ui.graphics.drawscope.Stroke(w)) }
            "failed", "stopped" -> Glyph("x", 16.dp, cs.onSurfaceVariant)
            else -> Glyph("check", 18.dp, cs.primary)
        }
    }
}

private fun stateWord(s: String) = when (s) { "running" -> "Working"; "queued" -> "Waiting"; "failed" -> "Failed"; "stopped" -> "Stopped"; else -> "Done" }

@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
private fun AgentsSheet(m: Machine, a: Agents, onDismiss: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    val state = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true)
    androidx.compose.material3.ModalBottomSheet(onDismissRequest = onDismiss, sheetState = state, containerColor = cs.surfaceVariant, contentColor = cs.onSurface) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp).animateContentSize(Spr.move())) {
            Txt("Agents", T.h2, color = cs.onSurface, modifier = Modifier.padding(start = 4.dp, bottom = 2.dp))
            val n = a.working
            Txt(if (n > 0) "$n of ${a.agents.size} working" else "${a.agents.size} done", T.small, muted = true, modifier = Modifier.padding(start = 4.dp, bottom = 8.dp))
            val known = a.workflows.map { it.id }.toSet()
            a.workflows.forEach { w ->
                val mine = a.agents.filter { it.workflow == w.id }
                Column(Modifier.padding(top = 12.dp, bottom = 8.dp, start = 4.dp)) {
                    Txt(w.name.ifBlank { "Workflow" }, T.body.copy(fontWeight = FontWeight.SemiBold), color = cs.primary)
                    if (w.description.isNotBlank()) Txt(w.description, T.small, muted = true, maxLines = 3)
                    if (w.phases.isNotEmpty()) {
                        val at = mine.lastOrNull { it.busy }?.phase ?: ""
                        Txt(w.phases.mapIndexed { i, p -> "${i + 1} $p" }.joinToString("  ·  "), T.small.copy(fontSize = 13.sp), muted = at.isBlank(), modifier = Modifier.padding(top = 4.dp))
                        if (at.isNotBlank()) Txt("Now: $at", T.small.copy(fontWeight = FontWeight.Medium), color = cs.primary)
                    }
                }
                AgentGroup(m, mine)
            }
            val loose = a.agents.filter { it.workflow.isEmpty() || it.workflow !in known }
            if (loose.isNotEmpty()) {
                if (a.workflows.isNotEmpty()) Txt("Other agents", T.body.copy(fontWeight = FontWeight.SemiBold), color = cs.primary, modifier = Modifier.padding(start = 4.dp, top = 16.dp, bottom = 8.dp))
                else Spacer(Modifier.height(4.dp))
                AgentGroup(m, loose)
            }
        }
    }
}

/** Agents that belong together: one group, rows 3 dp apart. */
@Composable
private fun AgentGroup(m: Machine, l: List<AgentInfo>) {
    Column(verticalArrangement = Arrangement.spacedBy(GROUP_GAP)) { l.forEachIndexed { i, x -> AgentRow(m, x, groupShape(i, l.size)) } }
}

@Composable
private fun AgentRow(m: Machine, x: AgentInfo, shape: androidx.compose.ui.graphics.Shape) {
    val cs = MaterialTheme.colorScheme
    var all by remember(x.id) { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().clip(shape).background(if (Fx.m3) cs.surfaceContainerHigh else cs.background).padding(horizontal = 14.dp, vertical = 12.dp), verticalAlignment = Alignment.Top) {
        Box(Modifier.padding(top = 2.dp)) { AgentDot(x.state) }
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f).animateContentSize(Spr.move())) {
            Txt(x.label, T.body.copy(fontWeight = FontWeight.Medium), maxLines = 2)
            Txt(listOfNotNull(stateWord(x.state), x.model.takeIf { it.isNotBlank() }?.let { Models.modelName(Models.catalog(m), it) }, x.phase.takeIf { it.isNotBlank() },
                if (x.toolCalls > 0) "${x.toolCalls} step${if (x.toolCalls == 1) "" else "s"}" else null).joinToString(" · "), T.small, muted = true, maxLines = 1,
                modifier = Modifier.semantics { contentDescription = "${x.label}: ${stateWord(x.state)}" })
            if (x.busy && x.doing.isNotBlank()) Txt(x.doing, T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 12.sp), color = cs.onSurface, maxLines = 2, modifier = Modifier.padding(top = 4.dp))
            if (x.plan.isNotEmpty()) {
                val shown = if (all || x.plan.size <= 6) x.plan else x.plan.filter { it.status != "completed" }.take(6).ifEmpty { x.plan.takeLast(6) }
                Column(Modifier.padding(top = 10.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) { shown.forEach { p -> PlanStep(p.subject, p.status) } }
                if (x.plan.size > 6) TextAction(if (all) "Fewer steps" else "All ${x.plan.size} steps (${x.plan.count { it.status == "completed" }} done)") { all = !all }
            }
        }
    }
}

/**
 * The run ended in an error: it stays at the end of the chat until an answer works, with the reason, when, and Try again.
 * [failed] is set for a message that never reached the server ("Not sent"); [onEdit] puts it back in the box.
 */
@Composable
fun ErrorNote(note: ErrNote, busy: Boolean, onRetry: () -> Unit, onEdit: (() -> Unit)? = null, onDrop: (() -> Unit)? = null) {
    val c = LocalContext.current
    val cs = MaterialTheme.colorScheme
    var details by remember(note) { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().clip(Rounded(20.dp)).background(raisedFill()).padding(start = 16.dp, end = 8.dp, top = 12.dp, bottom = 4.dp).animateContentSize(Spr.move())) {
        Row(verticalAlignment = Alignment.Top) {
            Box(Modifier.padding(top = 2.dp)) { Glyph("info", 18.dp, cs.primary) }
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f).padding(end = 8.dp)) {
                Txt(note.text, T.body.copy(fontWeight = FontWeight.Medium))
                Txt(listOfNotNull(if (note.at > 0) clock(c, note.at) else null, if (note.retries > 0) "tried again ${note.retries} time${if (note.retries == 1) "" else "s"}" else null).joinToString(" · ").ifBlank { " " }, T.small, muted = true)
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            TextAction(if (busy) "Sending…" else "Try again") { if (!busy) onRetry() }
            if (onEdit != null) TextAction("Edit") { onEdit() }
            if (note.detail.isNotBlank()) TextAction(if (details) "Hide details" else "Details") { details = !details }
            if (onDrop != null) TextAction("Remove") { onDrop() }
        }
        if (details) Txt(note.detail, T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 11.sp), muted = true, modifier = Modifier.padding(end = 8.dp, bottom = 10.dp))
    }
}
