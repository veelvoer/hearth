package dev.voer.hearth

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject

/** The chat lists of the last visit, kept in memory and in a file, so the list never starts empty. */
object SessCache {
    private var mem: MutableMap<String, List<Sess>>? = null
    private fun file(c: Context) = java.io.File(c.filesDir, "chat-lists.json")

    @Synchronized
    fun all(c: Context): Map<String, List<Sess>> {
        mem?.let { return it.toMap() }
        val m = mutableMapOf<String, List<Sess>>()
        runCatching {
            val o = JSONObject(file(c).readText())
            o.keys().forEach { k ->
                val a = o.getJSONArray(k)
                m[k] = List(a.length()) { i ->
                    val s = a.getJSONObject(i)
                    Sess(s.getString("id"), s.optString("title"), s.optString("cwd"), s.optLong("mtime"), s.optBoolean("live"), s.optBoolean("busy"), s.optBoolean("running"), s.optString("kind", "code").ifBlank { "code" }, s.optString("elsewhere"), s.optLong("tokens"), s.optString("model"), s.optBoolean("root"), s.optInt("shared", -1), s.optBoolean("interrupted"))
                }
            }
        }
        mem = m
        return m.toMap()
    }

    @Synchronized
    fun put(c: Context, key: String, list: List<Sess>) {
        val m = mem ?: all(c).toMutableMap().also { mem = it }
        if (m[key] == list) return
        m[key] = list
        runCatching {
            val o = JSONObject()
            m.forEach { (k, l) ->
                o.put(k, JSONArray().also { a -> l.take(300).forEach { s -> a.put(JSONObject().put("id", s.id).put("title", s.title).put("cwd", s.cwd).put("mtime", s.mtime).put("live", s.live).put("busy", s.busy).put("running", s.running).put("kind", s.kind).put("elsewhere", s.elsewhere).put("tokens", s.tokens).put("model", s.model).put("root", s.root).put("shared", s.shared).put("interrupted", s.interrupted)) } })
            }
            val tmp = java.io.File(file(c).path + ".tmp"); tmp.writeText(o.toString()); tmp.renameTo(file(c))
        }
    }
}
