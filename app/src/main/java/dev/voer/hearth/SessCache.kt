package dev.voer.hearth

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import org.json.JSONArray
import org.json.JSONObject

/** The chat lists of the last visit, kept in memory and in a file, so the list never starts empty. */
object SessCache {
    private var mem: MutableMap<String, List<Sess>>? = null
    private val seen = HashMap<String, Long>()   // when each list was last read from its computer
    private var wroteAt = 0L
    private const val TIMES = "_times"
    private fun file(c: Context) = java.io.File(c.filesDir, "chat-lists.json")

    @Synchronized
    fun all(c: Context): Map<String, List<Sess>> {
        mem?.let { return it.toMap() }
        val m = mutableMapOf<String, List<Sess>>()
        runCatching {
            val o = JSONObject(file(c).readText())
            o.optJSONObject(TIMES)?.let { t -> t.keys().forEach { k -> seen[k] = t.optLong(k) } }
            o.keys().forEach { k ->
                val a = o.optJSONArray(k) ?: return@forEach
                m[k] = List(a.length()) { i ->
                    val s = a.getJSONObject(i)
                    Sess(s.getString("id"), s.optString("title"), s.optString("cwd"), s.optLong("mtime"), s.optBoolean("live"), s.optBoolean("busy"), s.optBoolean("running"), s.optString("kind", "code").ifBlank { "code" }, s.optString("elsewhere"), s.optLong("tokens"), s.optString("model"), s.optBoolean("root"), s.optInt("shared", -1), s.optBoolean("interrupted"))
                }
            }
        }
        mem = m
        return m.toMap()
    }

    /** When the list of [key] was last read from its computer; 0 = not known. */
    @Synchronized
    fun at(key: String): Long = seen[key] ?: 0L

    @Synchronized
    fun put(c: Context, key: String, list: List<Sess>) {
        val m = mem ?: all(c).toMutableMap().also { mem = it }
        val now = System.currentTimeMillis()
        seen[key] = now
        if (m[key] == list && now - wroteAt < 60_000) return   // nothing new: only the time is saved, once a minute
        m[key] = list; wroteAt = now
        runCatching {
            val o = JSONObject().put(TIMES, JSONObject().also { t -> seen.forEach { (k, v) -> t.put(k, v) } })
            m.forEach { (k, l) ->
                o.put(k, JSONArray().also { a -> l.take(300).forEach { s -> a.put(JSONObject().put("id", s.id).put("title", s.title).put("cwd", s.cwd).put("mtime", s.mtime).put("live", s.live).put("busy", s.busy).put("running", s.running).put("kind", s.kind).put("elsewhere", s.elsewhere).put("tokens", s.tokens).put("model", s.model).put("root", s.root).put("shared", s.shared).put("interrupted", s.interrupted)) } })
            }
            val tmp = java.io.File(file(c).path + ".tmp"); tmp.writeText(o.toString()); tmp.renameTo(file(c))
        }
    }
}

/** The messages of the chats you looked at last: in memory (a chat opens at once) and in the app's own private files (it also opens without a connection). */
object MsgCache {
    private const val KEEP = 30
    private val mem = object : LinkedHashMap<String, List<Msg>>(16, 0.75f, true) { override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, List<Msg>>) = size > 12 }
    private val seen = HashMap<String, Long>()
    private val wrote = HashMap<String, List<Msg>>()
    private fun dir(c: Context) = java.io.File(c.noBackupFilesDir, "chats")
    private fun file(c: Context, id: String) = java.io.File(dir(c), id.replace(Regex("[^A-Za-z0-9_-]"), "_") + ".json")

    @Synchronized fun get(id: String): List<Msg>? = if (id.isEmpty()) null else mem[id]
    /** When these messages were last read from the computer; 0 = not known. */
    @Synchronized fun at(id: String): Long = seen[id] ?: 0L
    @Synchronized fun put(id: String, l: List<Msg>) { if (id.isNotEmpty()) { mem[id] = l; seen[id] = System.currentTimeMillis() } }

    /** From the file. Reads a disk: not on the main thread. */
    @Synchronized
    fun load(c: Context, id: String): List<Msg>? {
        if (id.isEmpty()) return null
        mem[id]?.let { return it }
        return runCatching {
            val o = JSONObject(file(c, id).readText()); val a = o.getJSONArray("msgs")
            val l = List(a.length()) { i -> a.getJSONObject(i).let { m -> Msg(m.getString("role"), m.optString("text"), m.optString("name"), m.optString("detail"), if (m.has("result")) m.optString("result") else null, m.optBoolean("err"), m.optBoolean("own"), m.optLong("ts"), m.optString("change")) } }
            seen[id] = maxOf(o.optLong("at"), file(c, id).lastModified()); mem[id] = l; wrote[id] = l
            l
        }.getOrNull()
    }

    /** Keeps the messages for a visit without a connection. Writes a disk: not on the main thread. */
    @Synchronized
    fun save(c: Context, id: String) {
        val l = mem[id] ?: return
        if (wrote[id] == l) { file(c, id).setLastModified(System.currentTimeMillis()); return }
        runCatching {
            dir(c).mkdirs()
            val a = JSONArray()
            l.takeLast(200).forEach { m -> a.put(JSONObject().put("role", m.role).put("text", m.text).put("name", m.name).put("detail", m.detail).put("err", m.err).put("own", m.own).put("ts", m.ts).also { o -> if (m.result != null) o.put("result", m.result); if (m.change.isNotEmpty()) o.put("change", m.change) }) }
            val f = file(c, id); val tmp = java.io.File(f.path + ".tmp")
            tmp.writeText(JSONObject().put("at", at(id)).put("msgs", a).toString()); tmp.renameTo(f)
            wrote.clear(); wrote[id] = l
            dir(c).listFiles()?.sortedByDescending { it.lastModified() }?.drop(KEEP)?.forEach { it.delete() }
        }
    }

    /** A deleted chat leaves nothing behind on the phone. */
    @Synchronized fun drop(c: Context, id: String) { mem.remove(id); seen.remove(id); wrote.remove(id); runCatching { file(c, id).delete() } }
}

/** The messages of a chat. Of a tool step, [Msg.text] is what it does in words: Claude's own description, else a sentence by tool. */
fun chatMessages(m: Machine, id: String, tail: Int = 80): List<Msg> {
    val a = JSONArray(Relay.get(m, "/sessions/$id/messages?tail=$tail"))
    return List(a.length()) {
        val o = a.getJSONObject(it); val inp = o.optJSONObject("input"); val name = o.optString("name")
        val detail = inp?.let { i -> listOf("plan", "command", "file_path", "pattern", "path", "url", "query").firstNotNullOfOrNull { k -> i.optString(k).takeIf { v -> v.isNotBlank() } } }.orEmpty()
        val role = o.getString("role")
        val text = if (role == "tool") Ask.ownWords(name, inp).ifBlank { Ask.byTool(name, detail) } else o.getString("text")
        Msg(role, text, name, detail, if (o.has("result")) o.optString("result") else null, o.optBoolean("error"), o.optBoolean("own"), o.optLong("ts"), Code.change(name, inp))
    }
}

/** What you (or the wait running out) decided about a permission of one chat. */
data class Decision(val at: Long, val text: String, val result: String)

/** From the server's own log (it keeps the last 200 since it started). Throws with a limited key: that one may not read it. */
fun chatDecisions(m: Machine, id: String): List<Decision> {
    val a = JSONObject(Relay.get(m, "/admin/decisions?tail=200")).optJSONArray("decisions") ?: return emptyList()
    return List(a.length()) { a.getJSONObject(it) }.filter { it.optString("chat") == id && it.optString("result") in setOf("allowed by you", "denied by you", "no answer in time") }
        .map { Decision(it.optLong("at"), it.optString("text"), it.optString("result")) }.sortedBy { it.at }
}

/** Does the phone itself have a network? (Not: does a server answer.) */
fun phoneOnline(c: Context): Boolean = runCatching { c.getSystemService(ConnectivityManager::class.java).activeNetwork != null }.getOrDefault(true)

/** The same, followed while it is on screen. */
@Composable
fun rememberPhoneOnline(): Boolean {
    val c = LocalContext.current
    var on by remember { mutableStateOf(phoneOnline(c)) }
    DisposableEffect(Unit) {
        val cm = c.getSystemService(ConnectivityManager::class.java)
        val cb = object : ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: Network) { on = true }
            override fun onLost(network: Network) { on = false }
        }
        val ok = runCatching { cm.registerDefaultNetworkCallback(cb) }.isSuccess
        onDispose { if (ok) runCatching { cm.unregisterNetworkCallback(cb) } }
    }
    return on
}

/** When something happened: just the time today, with the weekday this week, else the date. The time follows the phone's 12 or 24 hour setting. */
fun clock(c: Context, ms: Long): String {
    if (ms <= 0) return ""
    val t = java.util.Calendar.getInstance().apply { timeInMillis = ms }; val n = java.util.Calendar.getInstance()
    val hm = java.text.SimpleDateFormat(if (android.text.format.DateFormat.is24HourFormat(c)) "HH:mm" else "h:mm a", java.util.Locale.getDefault()).format(java.util.Date(ms))
    val days = (n.timeInMillis - ms) / 86_400_000L
    return if (t.get(java.util.Calendar.DAY_OF_YEAR) == n.get(java.util.Calendar.DAY_OF_YEAR) && t.get(java.util.Calendar.YEAR) == n.get(java.util.Calendar.YEAR)) hm
    else if (days < 6) t.getDisplayName(java.util.Calendar.DAY_OF_WEEK, java.util.Calendar.SHORT, java.util.Locale.getDefault()) + " " + hm
    else java.text.DateFormat.getDateInstance(java.text.DateFormat.SHORT).format(java.util.Date(ms)) + " " + hm
}
