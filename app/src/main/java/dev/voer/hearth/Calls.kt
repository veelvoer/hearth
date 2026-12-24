package dev.voer.hearth

import android.app.*
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.os.Bundle
import android.os.IBinder
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.app.NotificationCompat
import androidx.core.app.Person
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import org.json.JSONObject
import kotlin.math.max

data class CallEvent(val id: Long, val kind: String, val session: String, val title: String, val cwd: String,
                     val text: String, val seconds: Int, val req: String, val machine: String, val call: Boolean = true, val boot: String = "",
                     val question: String = "", val options: List<String> = emptyList(), val multi: Boolean = false,
                     val tool: String = "", val detail: String = "", val suggest: String = "", val forMember: String = "",
                     val desc: String = "")   // desc: Claude's own words for what it wants to do ("Install the test runner")

object CallApi {
    private fun post(m: Machine, path: String, body: JSONObject) {
        val c = Relay.open(m, path, post = true)
        try { c.outputStream.use { it.write(body.toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    fun setAway(m: Machine, on: Boolean) = post(m, "/away", JSONObject().put("on", on))
    /** Sends your answer. Throws when the server refuses it (a limited key: its own words say why). False = nothing was waiting any more, it was already answered. */
    fun decide(m: Machine, req: String, behavior: String): Boolean {
        val c = Relay.open(m, "/decision", post = true)
        try {
            c.outputStream.use { it.write(JSONObject().put("req", req).put("behavior", behavior).toString().toByteArray()) }
            val code = c.responseCode
            val body = (if (code == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            val o = runCatching { JSONObject(body) }.getOrDefault(JSONObject())
            if (code != 200) throw ApiException(code, o.optString("error").ifBlank { "Relay error $code" })
            return o.optBoolean("ok", true)
        } finally { c.disconnect() }
    }

    /** Questions and permission requests waiting for you on [m], with everything the approval card shows. */
    fun pending(m: Machine): List<CallEvent> { val a = org.json.JSONArray(Relay.get(m, "/pending")); return List(a.length()) { eventOf(a.getJSONObject(it)) } }

    private fun eventOf(o: JSONObject): CallEvent {
        val tool = o.optString("tool"); val inp = o.optJSONObject("input")
        return CallEvent(o.optLong("id"), o.getString("kind"), o.optString("session"), o.optString("title"),
            o.optString("cwd"), o.optString("text"), o.optInt("seconds"), o.optString("req"), o.optString("machine"),
            o.optBoolean("call", true), o.optString("boot"), o.optString("question"),
            o.optJSONArray("options")?.let { op -> List(op.length()) { i -> op.getJSONObject(i).optString("label") } } ?: emptyList(), o.optBoolean("multi"),
            tool, Ask.preview(tool, inp), o.optJSONObject("suggest")?.optString("label").orEmpty(), o.optString("forMember"), Ask.ownWords(tool, inp))
    }

    /** Blocks while connected to the relay's event stream; returns when it drops or [active] turns false. */
    fun listen(m: Machine, active: () -> Boolean, since: Long = 0, boot: String = "", onEvent: (CallEvent) -> Unit) {
        // with since/boot the server replays what came while this phone was away (same start of the server only); resync=1: it says so when even that is too old
        val c = Relay.open(m, if (since > 0 && boot.isNotEmpty()) "/events?since=$since&boot=${java.net.URLEncoder.encode(boot, "UTF-8")}&resync=1" else "/events", read = 45_000)
        try {
            if (c.responseCode != 200) throw ApiException(c.responseCode, "Relay error ${c.responseCode}")
            c.inputStream.bufferedReader().use { r ->
                while (active()) {
                    val line = r.readLine() ?: break
                    if (!line.startsWith("data: ")) continue
                    val o = JSONObject(line.removePrefix("data: "))
                    onEvent(eventOf(o))
                }
            }
        } finally { c.disconnect() }
    }
}

/** A permission request in plain words: the same sentence, command and warning in the chat, on the full-screen call and in the notification. */
object Ask {
    private const val CUT = "\n… (long: the rest is not shown here)"

    /** What Claude itself says it is about to do. Not for tools of others: there "description" is just one of the things being sent. */
    fun ownWords(tool: String, i: JSONObject?): String = if (i == null || tool.startsWith("mcp__")) "" else i.optString("description").replace(Regex("\\s+"), " ").trim()

    /** A sentence by tool, for when Claude gave none. [target] is the file, command or address it works on. */
    fun byTool(tool: String, target: String = ""): String {
        val file = target.substringBefore('\n').trim().trimEnd('/').substringAfterLast('/')
        return when {
            tool.startsWith("mcp__") -> "Use " + toolName(tool)
            tool == "Bash" || tool == "PowerShell" -> "Run a command"
            tool in setOf("Write", "Edit", "MultiEdit", "NotebookEdit") -> "Change " + file.ifBlank { "a file" }
            tool == "Read" -> "Read " + file.ifBlank { "a file" }
            tool == "WebFetch" -> "Open a web page"
            tool == "WebSearch" -> "Search the web"
            tool == "Grep" || tool == "Glob" -> "Search the files"
            tool == "Task" || tool == "Agent" -> "Start a helper"
            tool.isBlank() -> "Do something that needs your OK"
            else -> "Use $tool"
        }
    }

    /** "mcp__github__create_issue" becomes "create issue from github"; every other tool keeps its name. */
    fun toolName(tool: String): String {
        if (!tool.startsWith("mcp__")) return tool
        val rest = tool.removePrefix("mcp__"); val server = rest.substringBefore("__"); val name = rest.substringAfter("__", "")
        return (if (name.isBlank()) "a tool" else name.replace('_', ' ')) + " from " + server.replace('_', ' ')
    }

    /** Everything the tool wants to do, as text: the whole command, or the file and the lines that change (- old, + new), or what is sent. */
    fun preview(tool: String, i: JSONObject?): String {
        if (i == null) return ""
        fun lines(prefix: String, t: String) = t.split("\n").joinToString("\n") { prefix + it }
        fun cut(max: Int, vararg v: String) = if (v.any { it.length >= max }) CUT else ""   // the server sends at most this much of a long text
        return when (tool) {
            "Bash" -> { val cmd = i.optString("command"); cmd + if (cmd.length == 1500) CUT else "" }   // servers from before this version cut a command here
            "Edit", "NotebookEdit" -> { val a = i.optString("old_string"); val b = i.optString("new_string"); i.optString("file_path") + "\n" + lines("- ", a) + "\n" + lines("+ ", b) + cut(1500, a, b) }
            "MultiEdit" -> { val e = i.optJSONArray("edits"); i.optString("file_path") + (0 until (e?.length() ?: 0)).joinToString("") { k -> val x = e!!.getJSONObject(k); val a = x.optString("old_string"); val b = x.optString("new_string"); "\n" + lines("- ", a) + "\n" + lines("+ ", b) + cut(800, a, b) } }
            "Write" -> { val t = i.optString("content"); i.optString("file_path") + "\n" + lines("+ ", t) + cut(1500, t) }
            else -> { val ks = i.keys().asSequence().toList().filter { it != "description" || tool.startsWith("mcp__") }; ks.joinToString("\n") { k -> val v = i.optString(k); (if (ks.size == 1) v else "$k: $v") + cut(300, v) } }
        }
    }

    fun tool(e: CallEvent): String = e.tool.ifBlank { e.text.substringBefore(": ", "").let { t -> if (t.any { it.isWhitespace() }) "" else t } }   // an older server only sends "Bash: npm test"
    fun command(e: CallEvent): String = e.detail.ifBlank { if (tool(e).isEmpty()) e.text else e.text.substringAfter(": ", "") }
    fun sentence(e: CallEvent): String = e.desc.ifBlank { byTool(tool(e), command(e)) }

    /** One plain sentence for the few commands that are clearly risky, else null. */
    fun risk(e: CallEvent): String? {
        if (tool(e) != "Bash") return null
        val c = command(e)
        fun has(re: String) = Regex(re).containsMatchIn(c)
        val at = "(^|[\\s;&|(`\"'/])"   // the start of a command, also inside another one
        return listOfNotNull(
            if (has(at + "rm\\s([^\\n;&|]*\\s)?(-[a-zA-Z]*[rR]|--recursive)") || has("\\bfind\\s[^\\n]*\\s-delete\\b")) "This can delete files." else null,
            if (has(at + "mkfs") || has(at + "dd\\s[^\\n]*\\bof=")) "This can erase a whole disk." else null,
            if (has("\\bgit\\s[^\\n;&|]*\\bpush\\s([^\\n;&|]*\\s)?(--force|-[a-zA-Z]*f\\b)")) "This can overwrite work that is already online." else null,
            if (has("\\bgit\\s[^\\n;&|]*\\b(reset\\s[^\\n;&|]*--hard|clean\\s[^\\n;&|]*-[a-zA-Z]*f)")) "This can throw away changes that were not committed." else null,
            if (has("\\b(curl|wget)\\s[^\\n]*\\|\\s*(sudo\\s+)?(ba|z|da)?sh\\b")) "This runs a script straight from the internet." else null,
            if (has(at + "(chmod|chown)\\s([^\\n;&|]*\\s)?(-[a-zA-Z]*R|--recursive)")) "This changes who can use many files at once." else null,
            if (has(at + "sudo\\s")) "This runs with full administrator rights." else null,
        ).joinToString(" ").ifBlank { null }
    }

    /** The label of the third choice, or null when there is no safe "always" for this. */
    fun always(e: CallEvent): String? = when {
        e.tool == "Bash" -> if (e.suggest.isBlank()) null else "Always allow \"${e.suggest}\""
        e.tool.isNotBlank() -> "Always allow ${toolName(e.tool)} in this chat"
        else -> null
    }

    /** Why your answer did not count, in words. */
    fun failed(t: Throwable, name: String): String = if (t is ApiException && t.code == 403) (t.message ?: "This key may not decide this.") else friendlyError(t, name).substringBefore(" Your message is back") + " Nothing was decided yet."

    fun oneLine(e: CallEvent): String {
        val cmd = command(e).replace(Regex("\\s+"), " ").trim()
        return listOfNotNull(risk(e), sentence(e) + if (cmd.isEmpty()) "" else ": $cmd").joinToString(" ").take(300)
    }
    fun full(e: CallEvent): String {
        val cmd = command(e)
        return listOfNotNull(risk(e), sentence(e), if (cmd.length > 1200) cmd.take(1200) + "\n… (open Hearth to see all of it)" else cmd.ifBlank { null }, if (e.cwd.isBlank()) null else "In ${e.cwd}").joinToString("\n")
    }
}

/** What Claude wants to do: a plain sentence, the exact command (all of it, it scrolls), the folder, and a warning when it is clearly risky. */
@Composable
internal fun PermissionBody(e: CallEvent, maxCommand: Dp) {
    val cs = MaterialTheme.colorScheme
    val dark = cs.background.luminance() < .5f
    val cmd = Ask.command(e); val edits = Ask.tool(e) in setOf("Edit", "Write", "MultiEdit", "NotebookEdit")
    val mono = T.small.copy(fontFamily = FontFamily.Monospace, fontSize = 13.sp); val ink = Color(0xFFF1EEE6)
    val scroll = rememberScrollState()
    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Txt(Ask.sentence(e), T.body.copy(fontSize = 18.sp, lineHeight = 24.sp, fontWeight = FontWeight.SemiBold), maxLines = 4)
        if (cmd.isNotBlank()) Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (dark) Color(0xFF141312) else Color(0xFF2A2823)).heightIn(max = maxCommand).verticalScroll(scroll).padding(horizontal = 12.dp, vertical = 10.dp)) {
            if (!edits) Text(cmd, style = mono, color = ink)
            else cmd.lines().forEachIndexed { i, l -> Text(l, style = mono, color = if (l.startsWith("+ ")) Color(0xFF8FD3A5) else if (l.startsWith("- ")) Color(0xFFF09A8C) else if (i == 0) Color(0xFFB9B4A8) else ink) }
        }
        if (scroll.maxValue in 1 until Int.MAX_VALUE) Txt("Scroll in the box to read all of it.", T.small.copy(fontSize = 12.sp), muted = true)
        if (e.cwd.isNotBlank()) Row(verticalAlignment = Alignment.CenterVertically) { Glyph("folder", 16.dp); Spacer(Modifier.width(8.dp)); Txt(e.cwd, T.small, muted = true, maxLines = 2, modifier = Modifier.weight(1f)) }
        Ask.risk(e)?.let { Txt(it, T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.error) }
    }
}

/** Allow and Don't allow: big, apart, clearly different, and nothing chosen beforehand. [always] is the smaller third choice below them. */
@Composable
internal fun DecisionButtons(enabled: Boolean, always: String?, allow: String = "Allow", risky: Boolean = false, onAlways: () -> Unit, onDeny: () -> Unit, onAllow: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    val shape = RoundedCornerShape(if (Fx.m3) 28.dp else 14.dp)
    val role = androidx.compose.ui.semantics.Role.Button
    val strong = T.body.copy(fontWeight = FontWeight.SemiBold)
    Column(Modifier.fillMaxWidth().alpha(if (enabled) 1f else .6f)) {
        Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Box(Modifier.weight(1f).fillMaxHeight().heightIn(min = 56.dp).clip(shape).then(if (risky) Modifier.border(2.dp, cs.error, shape) else Modifier.background(cs.primary)).clickable(enabled = enabled, role = role, onClick = onAllow).padding(horizontal = 10.dp, vertical = 8.dp), contentAlignment = Alignment.Center) {
                Text(if (risky && allow == "Allow") "Allow anyway" else allow, style = strong, color = if (risky) cs.error else cs.onPrimary, textAlign = TextAlign.Center)
            }
            Box(Modifier.weight(1f).fillMaxHeight().heightIn(min = 56.dp).clip(shape).then(if (risky) Modifier.background(cs.primary) else Modifier.border(2.dp, cs.outlineVariant, shape)).clickable(enabled = enabled, role = role, onClick = onDeny).padding(horizontal = 10.dp, vertical = 8.dp), contentAlignment = Alignment.Center) {
                Text("Don't allow", style = strong, color = if (risky) cs.onPrimary else cs.onSurface, textAlign = TextAlign.Center)
            }
        }
        if (always != null) Box(Modifier.fillMaxWidth().padding(top = 8.dp).heightIn(min = 48.dp).clip(RoundedCornerShape(12.dp)).clickable(enabled = enabled, role = role, onClick = onAlways).padding(horizontal = 10.dp, vertical = 6.dp), contentAlignment = Alignment.Center) {
            Text(always, style = T.small.copy(fontWeight = FontWeight.Medium), color = cs.primary, textAlign = TextAlign.Center)
        }
    }
}

object Calls {
    private const val CALL = "call"
    private const val LISTEN = "listen"
    internal const val MSG = "claude_messages"   // a new channel: the old ones were silent (Android keeps a channel's importance once made)
    private const val REQ = "requests"

    fun channels(c: Context) {
        val nm = c.getSystemService(NotificationManager::class.java)
        nm.createNotificationChannel(NotificationChannel(LISTEN, "Listening for calls", NotificationManager.IMPORTANCE_MIN))
        listOf("messages", "messages_quiet").forEach { runCatching { nm.deleteNotificationChannel(it) } }
        nm.createNotificationChannel(NotificationChannel(MSG, "Messages from Claude", NotificationManager.IMPORTANCE_HIGH).apply { enableVibration(true) })   // sound and a pop-up: done, a question, it needs your OK
        nm.createNotificationChannel(NotificationChannel(REQ, "Needs your decision (friends, support mail, usage limit)", NotificationManager.IMPORTANCE_HIGH))   // pops up on screen
        nm.createNotificationChannel(NotificationChannel(CALL, "Claude calls", NotificationManager.IMPORTANCE_HIGH).apply {
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION_RINGTONE).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
            enableVibration(true); vibrationPattern = longArrayOf(0, 600, 400, 600, 400, 600)
            lockscreenVisibility = Notification.VISIBILITY_PUBLIC
        })
    }

    fun listening(c: Context): Notification = NotificationCompat.Builder(c, LISTEN).setSmallIcon(R.drawable.ic_stat)
        .setContentTitle("Hearth").setContentText("Keeping your widgets and Claude updates live")
        .setOngoing(true).setSilent(true).build()

    /** Every milestone arrives as a message; only the ones you asked for ring like a call. */
    fun deliver(c: Context, m: Machine, e: CallEvent) {
        if (e.kind == "resync") { message(c, m, e); return }
        if (e.kind == "resolved") { c.getSystemService(NotificationManager::class.java).cancel(2000 + (e.req.hashCode() and 0xFFFF)); return }
        if (e.call) ring(c, m, e) else message(c, m, e)
    }

    private fun project(cwd: String) = cwd.trimEnd('/').substringAfterLast('/').ifEmpty { "Claude" }

    fun message(c: Context, m: Machine, e: CallEvent) {
        channels(c)
        val nid = 2000 + ((if (e.kind == "permission" || e.kind == "request" || ((e.kind == "limit" || e.kind == "support") && e.req.isNotEmpty())) e.req.hashCode() else e.session.hashCode()) and 0xFFFF)
        val fl = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val open = PendingIntent.getActivity(c, nid, Intent(c, MainActivity::class.java).putExtra("open_host", m.host).putExtra("open_session", e.session)
            .putExtra("open_title", e.title).putExtra("open_cwd", e.cwd).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP), fl)
        val title = when (e.kind) {
            "request" -> "${e.text.substringBefore(':').ifBlank { "A friend" }} wants to use your Claude"
            "permission" -> "${project(e.cwd)}: needs your OK"
            "question" -> "${project(e.cwd)}: Claude has a question"
            "limit" -> "${project(e.cwd)}: usage limit reached"
            "support" -> "Support mail: ${e.title.ifBlank { "new message" }}"
            "error" -> "${project(e.cwd)}: something went wrong"
            "queued" -> "${project(e.cwd)}: waiting for your laptop"
            "started" -> "${project(e.cwd)}: your laptop started"
            "resync" -> "${m.name}: you missed some updates"
            else -> "${project(e.cwd)}: Claude is done"
        }
        val isReq = e.kind == "request" || ((e.kind == "support" || e.kind == "limit") && e.req.isNotEmpty())   // things that wait for your decision pop up, whatever the status bar setting is
        val b = NotificationCompat.Builder(c, if (isReq) REQ else MSG).setSmallIcon(R.drawable.ic_stat).setContentTitle(title)
            .setContentText(if (e.kind == "permission") Ask.oneLine(e) else e.text.ifEmpty { e.tool.ifEmpty { e.title } })
            .setStyle(NotificationCompat.BigTextStyle().bigText(if (e.kind == "permission") Ask.full(e) else e.text.ifEmpty { e.tool.ifEmpty { e.title } }))   // a permission reads "Install the test runner", then the command and the folder
            .setContentIntent(open).setAutoCancel(true).setPriority(NotificationCompat.PRIORITY_HIGH).setDefaults(NotificationCompat.DEFAULT_ALL)
        if (e.kind == "permission" && e.req.isNotEmpty()) {
            fun act(behavior: String, label: String, code: Int) = NotificationCompat.Action.Builder(0, label, PendingIntent.getBroadcast(c, nid + code,
                Intent(c, CallReceiver::class.java).setAction("decide").putExtra("host", m.host).putExtra("req", e.req).putExtra("behavior", behavior).putExtra("nid", nid), fl)).build()
            // with the app lock on, Allow opens Hearth (the lock first) instead of allowing from the notification; "Don't allow" is safe in one tap
            b.addAction(if (Store.appLock(c)) NotificationCompat.Action.Builder(0, "Allow…", open).build() else act("allow", "Allow", 1)).addAction(act("deny", "Don't allow", 2))
        }
        if (e.kind == "support" && e.req.isNotEmpty()) {   // a support mail: give it to Claude, put it on your list (Google Tasks), or ignore it
            fun act(behavior: String, label: String, code: Int) = NotificationCompat.Action.Builder(0, label, PendingIntent.getBroadcast(c, nid + code,
                Intent(c, CallReceiver::class.java).setAction("decide").putExtra("host", m.host).putExtra("req", e.req).putExtra("behavior", behavior).putExtra("nid", nid), fl)).build()
            b.addAction(act("claude", "Give to Claude", 1)).addAction(act("list", "Add to list", 2)).addAction(act("ignore", "Ignore", 3))
        }
        if (e.kind == "limit" && e.req.isNotEmpty()) {   // the plan limit stopped a chat: carry on when usage is back, or not
            fun act(behavior: String, label: String, code: Int) = NotificationCompat.Action.Builder(0, label, PendingIntent.getBroadcast(c, nid + code,
                Intent(c, CallReceiver::class.java).setAction("decide").putExtra("host", m.host).putExtra("req", e.req).putExtra("behavior", behavior).putExtra("nid", nid), fl)).build()
            b.addAction(act("continue", "Continue when back", 1)).addAction(act("skip", "Not now", 2))
        }
        if (e.kind == "request" && e.req.isNotEmpty() && e.forMember.isEmpty()) {   // a friend asks to use your Claude: run it as it is (plan only) or say no, right from the notification
            fun act(behavior: String, label: String, code: Int) = NotificationCompat.Action.Builder(0, label, PendingIntent.getBroadcast(c, nid + code,
                Intent(c, CallReceiver::class.java).setAction("decide").putExtra("host", m.host).putExtra("req", e.req).putExtra("behavior", behavior).putExtra("nid", nid), fl)).build()
            b.addAction(if (Store.appLock(c)) NotificationCompat.Action.Builder(0, "Open to decide", open).build() else act("allow", "Run it (plan only)", 1)).addAction(act("deny", "Deny", 2))
        }
        runCatching { c.getSystemService(NotificationManager::class.java).notify(nid, b.build()) }
    }

    private fun extras(i: Intent, m: Machine, e: CallEvent, nid: Int) = i.putExtra("host", m.host).putExtra("kind", e.kind)
        .putExtra("title", e.title).putExtra("text", e.text).putExtra("session", e.session).putExtra("cwd", e.cwd)
        .putExtra("req", e.req).putExtra("nid", nid).putExtra("tool", e.tool).putExtra("desc", e.desc).putExtra("suggest", e.suggest)
        .putExtra("detail", if (e.detail.length > 50_000) e.detail.take(50_000) + "\n… (open the chat to see all of it)" else e.detail)

    fun ring(c: Context, m: Machine, e: CallEvent) {
        channels(c)
        val nid = 100 + (e.id % 800).toInt()
        val fl = PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT
        val answer = PendingIntent.getActivity(c, nid, extras(Intent(c, CallActivity::class.java), m, e, nid)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), fl)
        val decline = PendingIntent.getBroadcast(c, nid, extras(Intent(c, CallReceiver::class.java), m, e, nid), fl)
        val what = when (e.kind) { "permission" -> "needs your OK"; "question" -> "has a question"; else -> "is done" }
        val n = NotificationCompat.Builder(c, CALL).setSmallIcon(R.drawable.ic_stat)
            .setContentTitle("Claude $what").setContentText(if (e.kind == "permission") Ask.oneLine(e) else e.text.ifEmpty { e.title })
            .setCategory(NotificationCompat.CATEGORY_CALL).setPriority(NotificationCompat.PRIORITY_MAX)
            .setOngoing(true).setTimeoutAfter(45_000).setFullScreenIntent(answer, true)
            .setStyle(NotificationCompat.CallStyle.forIncomingCall(Person.Builder().setName("Claude · ${e.title}").setImportant(true).build(), decline, answer))
            .build()
        n.flags = n.flags or Notification.FLAG_INSISTENT
        runCatching { c.getSystemService(NotificationManager::class.java).notify(nid, n) }
    }
}

/** Runs in the background: listens to your servers for Claude's messages and calls, and keeps widgets and usage live. */
class CallService : Service() {
    @Volatile private var gen = 0
    private var screen: BroadcastReceiver? = null
    private val lastSeen = HashMap<String, Long>()
    private val boot = HashMap<String, String>()
    override fun onBind(i: Intent?): IBinder? = null

    override fun onStartCommand(i: Intent?, f: Int, id: Int): Int {
        Calls.channels(this)
        ServiceCompat.startForeground(this, 1, Calls.listening(this), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        startLoops()
        if (net == null) runCatching {   // wifi to mobile, or back from a tunnel: the old socket is dead but would only be noticed after its read timeout, so start over at once
            val cm = getSystemService(android.net.ConnectivityManager::class.java)
            var first = true
            net = object : android.net.ConnectivityManager.NetworkCallback() {
                override fun onAvailable(n: android.net.Network) { if (first) { first = false; return }; val t = System.currentTimeMillis(); if (t - lastRestart > 3_000) { lastRestart = t; startLoops() } }
            }
            cm.registerDefaultNetworkCallback(net!!)
        }
        if (screen == null) {
            screen = object : BroadcastReceiver() {
                override fun onReceive(c: Context, i: Intent) { Thread { WidgetUpdater.updateAll(c); refreshIfStale(c, 2) }.start() }
            }
            ContextCompat.registerReceiver(this, screen, android.content.IntentFilter(Intent.ACTION_SCREEN_ON).apply { addAction(Intent.ACTION_USER_PRESENT) }, ContextCompat.RECEIVER_NOT_EXPORTED)
        }
        return START_STICKY
    }

    private var net: android.net.ConnectivityManager.NetworkCallback? = null
    @Volatile private var lastRestart = 0L
    private fun startLoops() {
        val g = ++gen
        if (Store.callMe(this)) (Store.machines(this) + Shares.guests(this)).forEach { m -> Thread { loop(m, g) }.apply { isDaemon = true; start() } }
        Thread { ticker(g) }.apply { isDaemon = true; start() }
    }

    private fun loop(m: Machine, g: Int) {
        var wait = 3_000L
        while (g == gen) {
            runCatching {
                if (!m.guest) CallApi.setAway(m, true)
                wait = 3_000L; Ui.unreachable.remove(m.host + "|" + m.token.take(8))
                CallApi.listen(m, { g == gen }, lastSeen[m.host] ?: 0, boot[m.host] ?: "") { e ->
                    if (e.kind == "resync") { Calls.deliver(this, m, e); return@listen }
                    if (e.boot != boot[m.host]) { boot[m.host] = e.boot; lastSeen[m.host] = 0 }
                    if (e.id > (lastSeen[m.host] ?: 0)) { lastSeen[m.host] = e.id; Calls.deliver(this, m, e) }
                }
            }
            if (g != gen) break
            if (!m.guest) Ui.unreachable[m.host + "|" + m.token.take(8)] = m.name   // a chat someone shared with you going away is not "your computer is down"
            Thread.sleep(wait); wait = (wait * 2).coerceAtMost(60_000)
        }
    }

    /** Every 30 s the widgets are redrawn (so countdowns are live); usage is refetched every few minutes. */
    private fun ticker(g: Int) {
        while (g == gen) {
            if (getSystemService(android.os.PowerManager::class.java)?.isInteractive == false) { Thread.sleep(30_000); continue }   // screen off: nobody sees the widgets; the screen-on receiver refreshes them
            runCatching { WidgetUpdater.updateAll(this); refreshIfStale(this, if (getSystemService(android.net.ConnectivityManager::class.java)?.isActiveNetworkMetered == true) 15 else 5) }   // on mobile data only every 15 minutes
            Thread.sleep(30_000)
        }
    }

    private fun refreshIfStale(c: Context, minutes: Int) {
        if (!Store.signedIn(c)) return
        val u = Store.usage(c)
        if (u == null || System.currentTimeMillis() - u.at > minutes * 60_000L) runCatching { kotlinx.coroutines.runBlocking { Repo.refresh(c) } }
    }

    override fun onDestroy() { gen++; net?.let { n -> runCatching { getSystemService(android.net.ConnectivityManager::class.java).unregisterNetworkCallback(n) } }; net = null; screen?.let { runCatching { unregisterReceiver(it) } }; screen = null; super.onDestroy() }

    companion object {
        /** Needed whenever there are widgets to keep live, or servers to listen to. */
        fun needed(c: Context) = (Store.callMe(c) && Store.machines(c).isNotEmpty()) || (Store.signedIn(c) && WidgetUpdater.hasWidgets(c))

        fun sync(c: Context) {
            val i = Intent(c, CallService::class.java)
            if (needed(c)) runCatching { ContextCompat.startForegroundService(c, i) } else c.stopService(i)
        }

        fun turnOff(c: Context) {
            val machines = Store.machines(c)
            Thread { machines.forEach { runCatching { CallApi.setAway(it, false) } } }.start()
            sync(c)
        }
    }
}

class CallReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) {
        c.getSystemService(NotificationManager::class.java).cancel(i.getIntExtra("nid", 0))
        val m = Store.machines(c).firstOrNull { it.host == i.getStringExtra("host") } ?: return
        val req = i.getStringExtra("req") ?: return
        val behavior = when {
            i.action == "decide" -> i.getStringExtra("behavior") ?: return
            i.getStringExtra("kind") == "permission" -> "deny"   // declining a permission call denies it
            else -> return
        }
        if (behavior == "allow" && Store.appLock(c)) {   // an Allow from a notification posted before the lock was on: it must go through the lock too
            runCatching {
                Calls.channels(c)
                val open = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
                c.getSystemService(NotificationManager::class.java).notify(i.getIntExtra("nid", 0), NotificationCompat.Builder(c, Calls.MSG).setSmallIcon(R.drawable.ic_stat)
                    .setContentTitle("Hearth is locked").setContentText("Open Hearth to allow it. Nothing was decided yet.")
                    .setContentIntent(open).setAutoCancel(true).build())
            }
            return
        }
        val pr = goAsync()
        Thread {
            runCatching { CallApi.decide(m, req, behavior) }.onFailure {   // a tap that did not arrive must not look like it did: Claude would keep waiting
                runCatching {
                    Calls.channels(c)
                    val open = PendingIntent.getActivity(c, 0, Intent(c, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)
                    c.getSystemService(NotificationManager::class.java).notify(i.getIntExtra("nid", 0), NotificationCompat.Builder(c, Calls.MSG).setSmallIcon(R.drawable.ic_stat)
                        .setContentTitle(if (it is ApiException) "Nothing was decided yet" else "Your answer did not reach ${m.name}").setContentText(if (it is ApiException && it.code == 403) Ask.failed(it, m.name) else "Open Hearth and answer there. Nothing was decided yet.")
                        .setContentIntent(open).setAutoCancel(true).build())
                }
            }
            pr.finish()
        }.start()
    }
}

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(c: Context, i: Intent) { CallService.sync(c) }
}

class CallActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setShowWhenLocked(true); setTurnScreenOn(true)
        val x = intent
        val kind = x.getStringExtra("kind") ?: "done"
        val host = x.getStringExtra("host") ?: ""
        val req = x.getStringExtra("req") ?: ""
        val title = x.getStringExtra("title") ?: "Claude"
        getSystemService(NotificationManager::class.java).cancel(x.getIntExtra("nid", 0))
        val machine = Store.machines(this).firstOrNull { it.host == host }
        val ask = CallEvent(0, kind, x.getStringExtra("session").orEmpty(), title, x.getStringExtra("cwd").orEmpty(), x.getStringExtra("text").orEmpty(), 0, req, "",
            tool = x.getStringExtra("tool").orEmpty(), detail = x.getStringExtra("detail").orEmpty(), suggest = x.getStringExtra("suggest").orEmpty(), desc = x.getStringExtra("desc").orEmpty())
        val busy = mutableStateOf(false)
        val note = mutableStateOf("")
        fun decide(b: String) {   // the screen only closes when the answer arrived: otherwise Claude would keep waiting while you think it is settled
            if (busy.value) return
            if (machine == null) { note.value = "This computer is no longer connected to this phone."; return }
            busy.value = true; note.value = ""
            Thread {
                val r = runCatching { CallApi.decide(machine, req, b) }
                runOnUiThread { r.onSuccess { ok -> if (ok) { finish() } else { note.value = "This was already answered." } }.onFailure { e -> busy.value = false; note.value = Ask.failed(e, machine.name) } }
            }.start()
        }
        fun openChat(voice: Boolean = false) {
            startActivity(Intent(this, MainActivity::class.java).putExtra("open_host", host).putExtra("open_session", x.getStringExtra("session"))
                .putExtra("open_title", title).putExtra("open_cwd", x.getStringExtra("cwd")).putExtra("open_voice", voice).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP))
            finish()
        }
        setContent {
            ClaudeTheme {
                if (kind == "permission") Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).systemBarsPadding().padding(24.dp)) {
                    // what it is about scrolls, the buttons always stay in sight
                    Column(Modifier.weight(1f).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Spacer(Modifier.height(24.dp))
                        Spark(48.dp)
                        Label("Claude needs your OK")
                        Txt(title, T.small, muted = true)
                        PermissionBody(ask, 280.dp)
                    }
                    Spacer(Modifier.height(16.dp))
                    if (note.value.isNotEmpty()) { Txt(note.value, T.small, color = MaterialTheme.colorScheme.error); Spacer(Modifier.height(10.dp)) }
                    val locked = Store.appLock(this@CallActivity)   // app lock on: allowing goes through the lock
                    if (req.isNotEmpty()) DecisionButtons(!busy.value, if (locked) null else Ask.always(ask), if (locked) "Open to allow" else "Allow", risky = Ask.risk(ask) != null, onAlways = { decide("allow_always") }, onDeny = { decide("deny") }) { if (locked) openChat() else decide("allow") }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(24.dp)) { TextAction("Open chat") { openChat() }; TextAction("Dismiss") { finish() } }
                } else Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).systemBarsPadding().padding(32.dp),
                    verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
                    Spark(64.dp)
                    Spacer(Modifier.height(24.dp))
                    Label(if (kind == "question") "Has a question" else "Finished")
                    Spacer(Modifier.height(8.dp))
                    Txt(title, T.title)
                    Spacer(Modifier.height(10.dp))
                    Txt(x.getStringExtra("text").orEmpty(), T.body, muted = true)
                    Spacer(Modifier.height(36.dp))
                    Button("Talk", Modifier.fillMaxWidth()) { openChat(voice = true) }
                    Spacer(Modifier.height(10.dp))
                    TextAction("Open chat") { openChat() }
                    Spacer(Modifier.height(10.dp))
                    TextAction("Dismiss") { finish() }
                }
            }
        }
    }
}
