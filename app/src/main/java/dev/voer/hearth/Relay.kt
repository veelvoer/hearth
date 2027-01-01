package dev.voer.hearth

import org.json.JSONArray
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.SocketTimeoutException
import java.net.URL

data class Machine(val name: String, val host: String, val port: Int, val token: String, val secure: Boolean = false, val guest: Boolean = false, val label: String = "", val share: String = "") {
    /** Base URL; a server behind HTTPS is reached on the standard port without showing it. */
    val base get() = (if (secure) "https" else "http") + "://" + host + if ((secure && port == 443) || (!secure && port == 80)) "" else ":$port"
}
data class Sess(val id: String, val title: String, val cwd: String, val mtime: Long, val live: Boolean, val busy: Boolean = false, val running: Boolean = false, val kind: String = "code", val elsewhere: String = "", val tokens: Long = 0, val model: String = "", val root: Boolean = false, val shared: Int = -1, val interrupted: Boolean = false, val cost: Double = 0.0)
data class Msg(val role: String, val text: String, val name: String = "", val detail: String = "", val result: String? = null, val err: Boolean = false, val own: Boolean = false, val ts: Long = 0, val change: String = "")   // change: what an edit did, lines with - + or a space in front
data class Project(val name: String, val path: String)
data class Computer(val id: String, val name: String, val online: Boolean, val kind: String)

/** True for addresses that stay inside your home or your own VPN: private ranges, link-local, Tailscale (100.64/10), loopback and .local names. Anything else on plain http is readable by others on the way. */
fun isLocalHost(host: String): Boolean {
    val h = host.lowercase().trim('[', ']')
    if (h == "localhost" || h == "::1" || h.endsWith(".local") || h.endsWith(".ts.net") || (!h.contains('.') && !h.contains(':'))) return true
    val p = h.split('.').mapNotNull { it.toIntOrNull() }
    if (p.size != 4) return h.startsWith("fe80:") || h.startsWith("fd") || h.startsWith("fc")
    return p[0] == 10 || p[0] == 127 || (p[0] == 192 && p[1] == 168) || (p[0] == 172 && p[1] in 16..31) || (p[0] == 169 && p[1] == 254) || (p[0] == 100 && p[1] in 64..127)
}

/** Turns a pairing link (hearth://pair?url=…&token=…) or a typed address into a computer to connect to. */
fun parseMachine(input: String, name: String, token: String): Machine? {
    val s = input.trim()
    if (s.startsWith("hearth://")) {
        val u = android.net.Uri.parse(s)
        val url = u.getQueryParameter("url") ?: return null
        val t = u.getQueryParameter("token") ?: return null
        return parseMachine(url, u.getQueryParameter("name") ?: name, t)
    }
    if (s.isEmpty()) return null
    val rest = s.removePrefix("https://").removePrefix("http://").trimEnd('/')
    val hostOnly = rest.substringBefore(':').substringBefore('/')
    // a domain name (not an IP address) with no scheme is a server behind HTTPS
    val secure = s.startsWith("https://") || (!s.startsWith("http://") && hostOnly.contains('.') && hostOnly.any { it.isLetter() })
    val host = rest.substringBefore(':').substringBefore('/')
    val port = rest.substringAfter(':', "").substringBefore('/').toIntOrNull() ?: if (secure) 443 else 47601
    return Machine(name.ifBlank { host }, host, port, token, secure)
}

/** Client for claude_relay.py running on a computer. */
object Relay {
    internal fun open(m: Machine, path: String, post: Boolean = false, read: Int = 10_000): HttpURLConnection =
        (URL("${m.base}$path").openConnection() as HttpURLConnection).apply {
            connectTimeout = 5_000; readTimeout = read
            setRequestProperty("Authorization", "Bearer ${m.token}")
            if (post) { requestMethod = "POST"; doOutput = true; setRequestProperty("Content-Type", "application/json") }
        }

    internal fun getJson(m: Machine, path: String): String {
        val c = open(m, path)
        try {
            if (c.responseCode == 401) throw ApiException(401, "Wrong token for ${m.name}")
            if (c.responseCode != 200) throw ApiException(c.responseCode, "Relay error ${c.responseCode}")
            return c.inputStream.bufferedReader().readText()
        } finally { c.disconnect() }
    }

    /** Asks a computer on this Wi-Fi to let this phone in. The person at the computer presses Accept; no address or code is typed. Returns the request id. */
    fun askToConnect(m: Machine, device: String): String {
        val c = open(m, "/pair/request", post = true)
        try {
            c.outputStream.use { it.write(JSONObject().put("name", device).toString().toByteArray()) }
            val code = c.responseCode
            val body = (if (code == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText() ?: ""
            if (code != 200) throw ApiException(code, runCatching { JSONObject(body).optString("error") }.getOrNull()?.ifBlank { null } ?: "The computer said $code")
            return JSONObject(body).getString("id")
        } finally { c.disconnect() }
    }
    fun askStatus(m: Machine, id: String): JSONObject {
        val c = open(m, "/pair/request/$id")
        try { return JSONObject(c.inputStream.bufferedReader().readText()) } finally { c.disconnect() }
    }

    /** Trades the 6-digit code on the computer's screen for its pairing token. */
    fun pair(m: Machine, code: String): Machine {
        val host = m.host
        val c = open(m, "/pair", post = true)
        try {
            c.outputStream.use { it.write(JSONObject().put("code", code).toString().toByteArray()) }
            val body = (if (c.responseCode == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            val o = runCatching { JSONObject(body) }.getOrDefault(JSONObject())
            if (c.responseCode != 200) throw ApiException(c.responseCode, o.optString("error").ifBlank { "Pairing failed" }.replaceFirstChar { it.uppercase() })
            return Machine(o.optString("name", host), host, m.port, o.getString("token"), m.secure)
        } finally { c.disconnect() }
    }

    /** Machines on the local network answering the relay's discovery ping (token left empty). */
    /** The computers on this Wi-Fi. The question goes out through the Wi-Fi itself (not through a VPN such as Tailscale or mobile data, where a broadcast never reaches the computer) and to the network's own broadcast address as well. */
    fun discover(c: android.content.Context? = null, thorough: Boolean = false): List<Machine> {
        val found = LinkedHashMap<String, Machine>()
        runCatching {
            val cm = c?.getSystemService(android.net.ConnectivityManager::class.java)
            val wifi = runCatching { cm?.allNetworks?.firstOrNull { n -> cm.getNetworkCapabilities(n)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) == true } }.getOrNull()
            val targets = linkedSetOf("255.255.255.255"); val near = LinkedHashSet<String>()   // near: every address of this network, for routers that hold back a call to everybody
            runCatching { wifi?.let { cm?.getLinkProperties(it)?.linkAddresses } }.getOrNull()?.forEach { la ->
                val a = la.address
                if (a is java.net.Inet4Address && la.prefixLength in 8..30) {
                    val ip = a.address.fold(0) { acc, b -> (acc shl 8) or (b.toInt() and 255) }; val mask = (-1 shl (32 - la.prefixLength)); val bc = ip or mask.inv()
                    targets += listOf(24, 16, 8, 0).joinToString(".") { ((bc ushr it) and 255).toString() }
                    val base = ip and (-1 shl 8); for (i in 1..254) { val h = base or i; if (h != ip) near += listOf(24, 16, 8, 0).joinToString(".") { ((h ushr it) and 255).toString() } }
                }
            }
            DatagramSocket().use { s ->
                runCatching { wifi?.bindSocket(s) }
                s.broadcast = true; s.soTimeout = 1500
                val ping = "CLAUDE_METER_DISCOVER".toByteArray()
                for (t in targets) runCatching { s.send(DatagramPacket(ping, ping.size, InetAddress.getByName(t), 47600)) }
                val buf = ByteArray(512)
                fun listen() { while (true) {
                    val p = DatagramPacket(buf, buf.size)
                    try { s.receive(p) } catch (_: SocketTimeoutException) { break }
                    runCatching { val o = JSONObject(String(p.data, 0, p.length)); val host = p.address.hostAddress ?: return@runCatching
                        found[host] = Machine(o.optString("name", host), host, o.optInt("port", 47601), "") }
                } }
                listen()
                // many routers do not pass on a call to everybody: ask every address of this network itself
                if (thorough && found.isEmpty() && near.isNotEmpty()) { near.forEachIndexed { i, t -> runCatching { s.send(DatagramPacket(ping, ping.size, InetAddress.getByName(t), 47600)) }; if (i % 32 == 31) Thread.sleep(15) }; listen() }
            }
            // and when that is held back too: knock on Hearth's own door at every address
            if (thorough && found.isEmpty() && near.isNotEmpty() && wifi != null) {
                val pool = java.util.concurrent.Executors.newFixedThreadPool(48); val hits = java.util.Collections.synchronizedList(ArrayList<Machine>())
                near.forEach { h -> pool.execute { runCatching {
                    wifi.socketFactory.createSocket().use { k -> k.connect(java.net.InetSocketAddress(h, 47601), 500) }
                    val con = wifi.openConnection(java.net.URL("http://$h:47601/info")) as java.net.HttpURLConnection; con.connectTimeout = 1000; con.readTimeout = 1500
                    val o = JSONObject(con.inputStream.bufferedReader().readText()); if (o.has("claude")) hits += Machine(o.optString("name", h), h, 47601, "")
                } } }
                pool.shutdown(); pool.awaitTermination(5, java.util.concurrent.TimeUnit.SECONDS); pool.shutdownNow()
                synchronized(hits) { hits.forEach { found[it.host] = it } }
            }
        }
        return found.values.toList()
    }

    /** Words inside the chats (what was written), newest first; each hit comes with the piece of text around the match. */
    fun search(m: Machine, q: String): List<Pair<Sess, String>> {
        val a = JSONObject(getJson(m, "/search?q=" + java.net.URLEncoder.encode(q, "UTF-8"))).optJSONArray("results") ?: return emptyList()
        return (0 until a.length()).map { val o = a.getJSONObject(it); Sess(o.getString("id"), o.optString("title"), o.optString("cwd"), o.optLong("mtime"), false) to o.optString("snippet") }
    }
    /** The last lines of the server's own log (newest last), with its version. */
    fun logs(m: Machine, tail: Int = 14): String {
        val o = JSONObject(getJson(m, "/admin/logs?tail=$tail"))
        val a = o.optJSONArray("lines")
        return "Server ${o.optString("version")}\n" + (0 until (a?.length() ?: 0)).joinToString("\n") { a!!.getString(it) }.ifBlank { "(nothing logged)" }
    }
    /** The server's own health check: (name, ok, what it found, what to do). */
    fun doctor(m: Machine): List<List<Any>> {
        val a = JSONObject(getJson(m, "/admin/doctor")).optJSONArray("checks") ?: return emptyList()
        return (0 until a.length()).map { val o = a.getJSONObject(it); listOf(o.optString("name"), o.optBoolean("ok"), o.optString("text"), o.optString("fix")) }
    }
    // ── safety, rules, recap, templates ──
    /** Claude's checklist for the newest message of a chat: (text, status) with status pending, in_progress or completed. Empty on an older server. */
    fun plan(m: Machine, id: String): List<Pair<String, String>> = runCatching {
        val a = JSONObject(getJson(m, "/sessions/$id/plan")).optJSONArray("items") ?: return emptyList()
        (0 until a.length()).map { a.getJSONObject(it) }.map { it.optString("text") to it.optString("status") }.filter { it.first.isNotBlank() }
    }.getOrDefault(emptyList())
    fun safety(m: Machine): JSONObject = JSONObject(getJson(m, "/admin/safety"))
    fun setSafety(m: Machine, patch: JSONObject): JSONObject = postJson(m, "/admin/safety", patch)
    fun undo(m: Machine, sessionId: String): JSONObject = postJson(m, "/sessions/$sessionId/undo", JSONObject())
    fun rules(m: Machine): JSONObject = JSONObject(getJson(m, "/admin/options"))
    fun ruleChange(m: Machine, patch: JSONObject): JSONObject = postJson(m, "/admin/options", patch)
    fun decisions(m: Machine): List<Triple<Long, String, String>> {
        val a = JSONObject(getJson(m, "/admin/decisions?tail=12")).optJSONArray("decisions") ?: return emptyList()
        return (0 until a.length()).map { val o = a.getJSONObject(it); Triple(o.optLong("at"), o.optString("result"), o.optString("text")) }
    }
    fun get(m: Machine, path: String): String = getJson(m, path)
    fun recap(m: Machine): JSONObject = JSONObject(getJson(m, "/recap?days=7"))
    fun templates(m: Machine): List<Pair<String, String>> {
        val a = JSONObject(getJson(m, "/templates")).optJSONArray("templates") ?: return emptyList()
        return (0 until a.length()).map { val o = a.getJSONObject(it); o.optString("name") to o.optString("text") }
    }
    fun addTemplate(m: Machine, name: String, text: String): JSONObject = postJson(m, "/templates", JSONObject().put("add", JSONObject().put("name", name).put("text", text)))
    fun mcpCatalog(m: Machine): List<Triple<String, String, String>> {
        val a = JSONObject(getJson(m, "/mcp/catalog")).optJSONArray("tools") ?: return emptyList()
        return (0 until a.length()).map { val o = a.getJSONObject(it); Triple(o.optString("id"), o.optString("name") + "|" + o.optString("about"), o.optString("needs")) }
    }
    fun mcpInstall(m: Machine, id: String, secret: String = ""): String = postJson(m, "/mcp/install", JSONObject().put("id", id).put("secret", secret)).optString("text", "Added.")
    /** Your own MCP servers (kept on the server; the keys never come back to the app). */
    fun mcpServers(m: Machine): List<JSONObject> { val a = JSONObject(getJson(m, "/mcp-servers")).optJSONArray("servers") ?: return emptyList(); return (0 until a.length()).map { a.getJSONObject(it) } }
    fun mcpSave(m: Machine, name: String, url: String, key: String, default: Boolean): JSONObject = postJson(m, "/mcp-servers", JSONObject().put("add", JSONObject().put("name", name).put("url", url).put("token", key).put("default", default).put("allow", false)))
    fun mcpTest(m: Machine, url: String, key: String): JSONObject = postJson(m, "/mcp-servers", JSONObject().put("test", JSONObject().put("url", url).put("token", key)))
    fun mcpUpdate(m: Machine, id: String, default: Boolean): JSONObject = postJson(m, "/mcp-servers", JSONObject().put("update", JSONObject().put("id", id).put("default", default)))
    fun limitedKeys(m: Machine): List<JSONObject> { val a = JSONObject(getJson(m, "/keys")).optJSONArray("keys") ?: return emptyList(); return (0 until a.length()).map { a.getJSONObject(it) } }
    /** A key's scope ("device" = a paired phone or computer; anything else a limited key) and when it was last used (0 = never / not known). */
    fun keyScope(k: JSONObject): String = k.optString("scope", "")
    fun keyLastSeen(k: JSONObject): Long = k.optLong("lastSeen", 0L)
    /** Removes every paired device's key at once (lost phone). Returns how many. */
    fun revokeAllDevices(m: Machine): Int = postJson(m, "/keys/revoke-all-devices", JSONObject()).optInt("removed", 0)
    fun limitedKeyMake(m: Machine, name: String): JSONObject = postJson(m, "/keys", JSONObject().put("name", name))
    fun limitedKeyRemove(m: Machine, id: String) { val c = open(m, "/keys?id=" + java.net.URLEncoder.encode(id, "UTF-8")); try { c.requestMethod = "DELETE"; if (c.responseCode != 200) throw ApiException(c.responseCode, "Could not remove it") } finally { c.disconnect() } }
    fun mcpRemove(m: Machine, id: String): JSONObject = postJson(m, "/mcp-servers", JSONObject().put("remove", id))
    /** The models this computer offers (exact ids, grouped by family). Old servers answer 404. */
    fun models(m: Machine): JSONObject = JSONObject(getJson(m, "/models"))
    fun chatTags(m: Machine): JSONObject = JSONObject(getJson(m, "/chat-tags")).optJSONObject("tags") ?: JSONObject()
    fun setChatTag(m: Machine, id: String, pin: Boolean?, name: String?) { val b = JSONObject().put("id", id); if (pin != null) b.put("pin", pin); if (name != null) b.put("name", name); postJson(m, "/chat-tags", b) }

    fun sessions(m: Machine): List<Sess> {
        val a = JSONArray(getJson(m, "/sessions"))
        return List(a.length()) {
            val o = a.getJSONObject(it)
            Sess(o.getString("id"), o.getString("title"), o.optString("cwd"), o.getLong("mtime"), o.optBoolean("live"), o.optBoolean("busy"), o.optBoolean("running"), o.optString("kind", "code").ifBlank { "code" }, o.optString("elsewhere", ""), o.optLong("tokens", 0), o.optString("model", ""), o.optBoolean("root"), o.optInt("shared", -1), o.optBoolean("interrupted"), o.optDouble("cost", 0.0))
        }
    }

    fun messages(m: Machine, id: String): List<Msg> {
        val a = JSONArray(getJson(m, "/sessions/$id/messages"))
        return List(a.length()) {
            val o = a.getJSONObject(it)
            val inp = o.optJSONObject("input")
            val detail = inp?.let { i -> listOf("plan", "command", "file_path", "pattern", "path", "url").firstNotNullOfOrNull { k -> i.optString(k).takeIf { v -> v.isNotBlank() } } }.orEmpty()
            Msg(o.getString("role"), o.getString("text"), o.optString("name"), detail, if (o.has("result")) o.optString("result") else null, o.optBoolean("error"), o.optBoolean("own"), o.optLong("ts"), Code.change(o.optString("name"), inp))
        }
    }

    fun projects(m: Machine): Pair<String?, List<Project>> {
        val o = JSONObject(getJson(m, "/projects"))
        val a = o.getJSONArray("projects")
        return (o.optString("root").takeIf { !o.isNull("root") && it.isNotBlank() } ?: o.optString("newIn").takeIf { !o.isNull("newIn") && it.isNotBlank() }) to List(a.length()) { a.getJSONObject(it).let { p -> Project(p.getString("name"), p.getString("path")) } }
    }

    fun createProject(m: Machine, name: String): String {
        val c = open(m, "/projects", post = true)
        try {
            c.outputStream.use { it.write(JSONObject().put("name", name).toString().toByteArray()) }
            val body = (if (c.responseCode == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            val o = runCatching { JSONObject(body) }.getOrDefault(JSONObject())
            if (c.responseCode != 200) throw ApiException(c.responseCode, o.optString("error").ifBlank { "Couldn't create the project" })
            return o.getString("path")
        } finally { c.disconnect() }
    }

    private fun parsePlan(o: JSONObject): WeekPlan {
        val a = o.optJSONArray("days")
        val days = if (a == null) emptyList() else List(a.length()) { a.getJSONObject(it).let { d -> PlanDay(d.getInt("wd"), d.getString("name"), d.getString("state"), d.getDouble("used"), d.getDouble("planned"), d.optBoolean("fixed"), if (d.isNull("target")) null else d.getDouble("target"), d.optBoolean("start")) } }
        val sa = o.optJSONArray("segs")
        val segs = if (sa == null) emptyList() else List(sa.length()) { sa.getJSONObject(it).let { d -> PlanSeg(d.getInt("wd"), d.getDouble("f"), d.getString("state"), d.getDouble("used"), d.getDouble("w")) } }
        val to = o.optJSONObject("targets")
        val targets = HashMap<Int, Double>().also { m -> to?.keys()?.forEach { k -> k.toIntOrNull()?.let { wd -> m[wd] = to.getDouble(k) } } }
        return WeekPlan(if (o.has("unavailable")) o.getString("unavailable") else null, o.optDouble("left", 0.0), o.optBoolean("over"), o.optDouble("leftover", 0.0), o.optDouble("unknown", 0.0), o.optInt("autoDays"), o.optDouble("autoEach", 0.0), days, segs, targets, o.optDouble("R", 0.0))
    }

    /** The week planned day by day (the computer works it out, so the phone and the desktop always agree). [tz] = minutes east of UTC. */
    fun weekPlan(m: Machine, tz: Int): WeekPlan = parsePlan(JSONObject(getJson(m, "/weekplan?tz=$tz")))

    /** Pins [day] (0 = Sunday) to [pct] percent of the week, or gives it back to even sharing when [pct] is null. */
    fun setWeekDay(m: Machine, day: Int, pct: Double?, tz: Int): WeekPlan {
        val c = open(m, "/weekplan", post = true)
        try {
            c.outputStream.use { it.write(JSONObject().put("day", day).put("pct", pct ?: JSONObject.NULL).put("tz", tz).toString().toByteArray()) }
            val body = (if (c.responseCode == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            val o = runCatching { JSONObject(body) }.getOrDefault(JSONObject())
            if (c.responseCode != 200) throw ApiException(c.responseCode, o.optString("error").ifBlank { "Couldn't save" })
            return parsePlan(o)
        } finally { c.disconnect() }
    }

    /** What the server keeps in sync: chats and project files, and which of your computers are linked. */
    fun syncText(m: Machine): String {
        val o = JSONObject(getJson(m, "/sync/status"))
        val parts = ArrayList<String>()
        if (o.has("chats")) parts += o.optInt("chats").let { n -> "$n chat" + if (n == 1) "" else "s" }
        o.optJSONObject("files")?.let { f -> if (f.has("count")) parts += f.optInt("count").let { n -> "$n project file" + if (n == 1) "" else "s" } }
        val pcs = o.optJSONArray("computers")
        if (pcs != null && pcs.length() > 0) parts += (0 until pcs.length()).joinToString(", ") { i -> pcs.getJSONObject(i).let { c -> c.optString("name") + if (c.optBoolean("online")) " online" else " offline" } }
        return if (parts.isEmpty()) "Nothing is synced here yet" else parts.joinToString(" · ")
    }

    data class MemInfo(val pct: Int, val availableMb: Int, val totalMb: Int, val usedMb: Int, val canRestart: Boolean)
    fun memory(m: Machine): MemInfo = JSONObject(getJson(m, "/admin/memory")).let { MemInfo(it.getInt("pct"), it.getInt("availableMb"), it.getInt("totalMb"), it.getInt("usedMb"), it.optBoolean("canRestart")) }
    fun setMemory(m: Machine, pct: Int, restart: Boolean) {
        val c = open(m, "/admin/memory", post = true)
        try {
            c.outputStream.use { it.write(JSONObject().put("pct", pct).put("restart", restart).toString().toByteArray()) }
            val body = (if (c.responseCode == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            if (c.responseCode != 200) throw ApiException(c.responseCode, runCatching { JSONObject(body).optString("error") }.getOrDefault("").ifBlank { "Couldn't save" })
        } finally { c.disconnect() }
    }

    /** Plan limits as reported by the real Claude Code on that computer (no account tokens are involved). Null until it has run once. */
    fun usage(m: Machine): Usage? {
        val o = JSONObject(getJson(m, "/usage"))
        if (!o.has("at")) return null
        fun lim(k: String) = o.optJSONObject(k)?.let { Limit(it.getDouble("pct"), if (it.isNull("resetsAt")) null else it.getLong("resetsAt")) }
        return Usage(lim("session"), lim("week"), lim("opus"), lim("sonnet"), null, o.getLong("at"))
    }

    /** What the chosen period would have cost at API prices, and the cost of each of its days (the Home screen's tile and chart). */
    fun cost(m: Machine, range: Int = 30): ApiCost? {   // range: the days chosen at the top of Home, 0 = all time
        val o = JSONObject(getJson(m, "/usage-report?days=$range"))
        val a = o.optJSONArray("days") ?: return null
        val all = List(a.length()) { a.getJSONObject(it).optDouble("cost", 0.0) }
        return ApiCost(o.optJSONObject("totals")?.optDouble("cost", 0.0) ?: all.sum(), all.takeLast(if (range in 1..90) maxOf(range, 2) else 90), o.optJSONObject("totals")?.optDouble("out", 0.0) ?: 0.0, o)
    }

    /** Asks that computer to read the limits again with one tiny request. Only when you press Refresh. */
    fun refreshUsage(m: Machine) {
        val c = open(m, "/usage/refresh", post = true, read = 90_000)
        try { c.outputStream.use { it.write("{}".toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    /** Questions and permission requests waiting for you on [m]. */
    fun pending(m: Machine): List<CallEvent> {
        val a = JSONArray(getJson(m, "/pending"))
        return List(a.length()) { val o = a.getJSONObject(it)
            CallEvent(o.optLong("id"), o.getString("kind"), o.optString("session"), o.optString("title"), o.optString("cwd"), o.optString("text"), 0, o.optString("req"), o.optString("machine"), o.optBoolean("call", true), "", o.optString("question"),
                o.optJSONArray("options")?.let { op -> List(op.length()) { i -> op.getJSONObject(i).optString("label") } } ?: emptyList(), o.optBoolean("multi"), o.optString("tool"), previewOf(o.optString("tool"), o.optJSONObject("input")), o.optJSONObject("suggest")?.optString("label").orEmpty()) }
    }

    /** What the server allows (work in any folder, Full auto, root chats) and the commands allowed for good. */
    data class Rule(val id: String, val label: String)
    data class Options(val outside: Boolean, val outsideAvailable: Boolean, val bypass: Boolean, val bypassFixed: Boolean, val root: Boolean, val rootOk: Boolean, val rootWhy: String, val rules: List<Rule>)
    private fun parseOptions(o: JSONObject): Options {
        val ra = o.optJSONArray("rules"); val rr = o.optJSONObject("rootReady")
        return Options(o.optBoolean("outside", true), o.optBoolean("outsideAvailable"), o.optBoolean("bypass"), o.optBoolean("bypassFixed"), o.optBoolean("root"), rr?.optBoolean("ok") ?: false, rr?.optString("why").orEmpty(),
            if (ra == null) emptyList() else List(ra.length()) { ra.getJSONObject(it).let { r -> Rule(r.getString("id"), r.optString("label").ifBlank { r.optString("prefix") }) } })
    }
    /** The workflow of a chat: state, steps, which step, minutes left. */
    fun workflow(m: Machine, sid: String): JSONObject = JSONObject(getJson(m, "/sessions/$sid/workflow"))
    /** The Hearth API keys of this server (without the secrets) and what the presets allow. */
    fun apiKeys(m: Machine): JSONObject = JSONObject(getJson(m, "/admin/apikeys"))
    data class Skill(val name: String, val desc: String, val src: String, val own: Boolean)
    /** Every skill and slash command this computer knows: yours, from your Claude account, plugins. */
    fun skills(m: Machine): List<Skill> {
        val a = org.json.JSONArray(getJson(m, "/commands"))
        return (0 until a.length()).map { a.getJSONObject(it) }.filter { it.optString("src") != "built in" }.map { Skill(it.getString("name"), it.optString("desc"), it.optString("src"), it.optBoolean("own")) }
    }
    fun options(m: Machine): Options = parseOptions(JSONObject(getJson(m, "/admin/options")))
    private fun postJson(m: Machine, path: String, body: JSONObject): JSONObject {
        val c = open(m, path, post = true)
        try {
            c.outputStream.use { it.write(body.toString().toByteArray()) }
            val text = (if (c.responseCode == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            val o = runCatching { JSONObject(text) }.getOrDefault(JSONObject())
            if (c.responseCode != 200) throw ApiException(c.responseCode, o.optString("error").ifBlank { "Couldn't save" })
            return o
        } finally { c.disconnect() }
    }
    fun setOptions(m: Machine, body: JSONObject): Options = parseOptions(postJson(m, "/admin/options", body))

    /** A chat's own branch (a git worktree under <project>/.hearth-worktrees). */
    data class Worktree(val path: String, val branch: String, val base: String, val ahead: Int, val behind: Int, val dirty: Boolean, val chat: String)
    /** The project's local branches (newest first) and the one it is on; empty when it is not a git repository. */
    fun branches(m: Machine, cwd: String): Pair<List<String>, String> {
        val o = JSONObject(getJson(m, "/branches?cwd=" + java.net.URLEncoder.encode(cwd, "UTF-8"))); val a = o.optJSONArray("branches") ?: JSONArray()
        return List(a.length()) { a.getString(it) } to o.optString("current")
    }
    fun worktrees(m: Machine, cwd: String): List<Worktree> {
        val a = JSONObject(getJson(m, "/worktrees?cwd=" + java.net.URLEncoder.encode(cwd, "UTF-8"))).optJSONArray("worktrees") ?: return emptyList()
        return List(a.length()) { a.getJSONObject(it).let { w -> Worktree(w.optString("path"), w.optString("branch"), w.optString("base"), w.optInt("ahead"), w.optInt("behind"), w.optBoolean("dirty"), w.optString("chat")) } }
    }
    fun mergeWorktree(m: Machine, cwd: String, path: String): JSONObject = postJson(m, "/worktrees/merge", JSONObject().put("cwd", cwd).put("path", path))
    fun removeWorktree(m: Machine, cwd: String, path: String, deleteBranch: Boolean, force: Boolean): JSONObject = postJson(m, "/worktrees/remove", JSONObject().put("cwd", cwd).put("path", path).put("deleteBranch", deleteBranch).put("force", force))
    fun setAuto(m: Machine, id: String, on: Boolean) { postJson(m, "/sessions/$id/auto", JSONObject().put("on", on)) }

    data class Dir(val name: String, val path: String, val git: Boolean)
    data class Listing(val path: String, val parent: String?, val dirs: List<Dir>)
    fun browse(m: Machine, path: String, hidden: Boolean): Listing {
        val o = JSONObject(getJson(m, "/fs?path=" + java.net.URLEncoder.encode(path, "UTF-8") + (if (hidden) "&hidden=1" else "")))
        val a = o.getJSONArray("dirs")
        return Listing(o.getString("path"), if (o.isNull("parent")) null else o.optString("parent"), List(a.length()) { a.getJSONObject(it).let { d -> Dir(d.getString("name"), d.getString("path"), d.optBoolean("git")) } })
    }
    fun makeDir(m: Machine, parent: String, name: String): String = postJson(m, "/fs/mkdir", JSONObject().put("path", parent).put("name", name)).getString("path")

    /** What a tool wants to do, as lines for the approval prompt: the command, or the lines that change (- old, + new). */
    private fun previewOf(tool: String, i: JSONObject?): String {
        if (i == null) return ""
        fun lines(prefix: String, t: String) = t.split("\n").joinToString("\n") { prefix + it }
        return when (tool) {
            "Bash" -> "$ " + i.optString("command")
            "Edit", "NotebookEdit" -> i.optString("file_path") + "\n" + lines("- ", i.optString("old_string")) + "\n" + lines("+ ", i.optString("new_string"))
            "Write" -> i.optString("file_path") + "\n" + lines("+ ", i.optString("content").lines().take(10).joinToString("\n"))
            else -> ""
        }
    }

    fun answer(m: Machine, req: String, text: String) {
        val c = open(m, "/answer", post = true)
        try { c.outputStream.use { it.write(JSONObject().put("req", req).put("answer", text).toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    /** "off", "done" (call me once when it's done) or "attention" (call me when it's done or needs me). */
    /** The computers of the user that are linked to this server (and the server itself). */
    fun computers(m: Machine): List<Computer> { val a = JSONArray(getJson(m, "/computers")); return List(a.length()) { val o = a.getJSONObject(it); Computer(o.getString("id"), o.getString("name"), o.optBoolean("online"), o.optString("kind")) } }
    fun prefs(m: Machine, id: String): String = JSONObject(getJson(m, "/sessions/$id/prefs")).optString("call", "off")

    /** Where this chat runs: "auto" (your laptop when it is online, else the server), "laptop" (wait for it) or "vps". */
    fun runPref(m: Machine, id: String): String = JSONObject(getJson(m, "/sessions/$id/prefs")).optString("run", "auto")

    fun setRun(m: Machine, id: String, run: String) {
        val c = open(m, "/sessions/$id/prefs", post = true)
        try { c.outputStream.use { it.write(JSONObject().put("run", run).toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    /** The mods of that server: (the list, the raw json, problems). Throws on an older server. */
    fun mods(m: Machine): Triple<List<ModInfo>, List<JSONObject>, List<String>> {
        val o = JSONObject(getJson(m, "/mods?full=1"))
        val a = o.optJSONArray("mods") ?: JSONArray()
        val raw = List(a.length()) { a.getJSONObject(it) }
        val pr = o.optJSONArray("problems")?.let { p -> List(p.length()) { p.getJSONObject(it).let { x -> x.optString("file") + ": " + x.optString("error") } } } ?: emptyList()
        return Triple(raw.map { ModInfo(it.optString("id"), it.optString("name"), it.optString("description"), it.optString("version"), it.optString("author"), it.optBoolean("enabled"), PhoneMods.partOf(it).length() > 0, it.optBoolean("hasJs") || it.optBoolean("hasCss")) }, raw, pr)
    }
    fun modText(m: Machine, id: String): String = JSONObject(getJson(m, "/mods/" + java.net.URLEncoder.encode(id, "UTF-8"))).optString("text")
    fun modSet(m: Machine, id: String, enabled: Boolean? = null, delete: Boolean = false) { val b = JSONObject().put("id", id); if (enabled != null) b.put("enabled", enabled); if (delete) b.put("delete", true); postJson(m, "/mods", b) }
    fun modSave(m: Machine, id: String, text: String) { postJson(m, "/mods", JSONObject().put("id", id).put("save", text)) }
    fun modImport(m: Machine, text: String) { postJson(m, "/mods", JSONObject().put("import", text)) }

    /** The prompt improver's mode on that server: "off", "button" or "auto". An older server has none: "off". */
    fun improveMode(m: Machine): String = runCatching { JSONObject(getJson(m, "/admin/safety")).optString("improve", "off") }.getOrDefault("off")

    /** The same prompt with more structure (Haiku on the server). */
    fun improve(m: Machine, text: String): String {
        val c = open(m, "/improve", post = true, read = 70_000)
        try {
            c.outputStream.use { it.write(JSONObject().put("text", text).toString().toByteArray()) }
            val code = c.responseCode
            val body = (if (code == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            if (code != 200) throw ApiException(code, runCatching { JSONObject(body).optString("error") }.getOrDefault("").ifBlank { "Couldn't improve it ($code)" })
            return JSONObject(body).optString("text").ifBlank { throw ApiException(502, "No improved prompt came back.") }
        } finally { c.disconnect() }
    }

    /** The chat's settings as kept on the server. [ultra] and [delegate] are null on servers that do not know them; [real] is the model that really answered, when the server knows it. */
    class RunPrefs(val mode: String, val model: String, val effort: String, val ultra: Boolean?, val delegate: Boolean?, val real: String, val lastError: ErrNote?, val any: Boolean)
    /** The chat's mode, model and effort as kept on the server (the same on every device); [RunPrefs.any] is false when the server keeps none yet. */
    fun runSettings(m: Machine, id: String): RunPrefs {
        val o = JSONObject(getJson(m, "/sessions/$id/prefs"))
        val eff = o.str("effort")
        return RunPrefs(o.str("mode"), o.str("model"), if (eff == "ultracode") "xhigh" else eff, if (o.has("ultra")) o.optBoolean("ultra") else if (eff == "ultracode") true else null,
            if (o.has("delegate")) o.optBoolean("delegate") else null, o.str("realModel"), ErrNote.of(o.optJSONObject("lastError")), o.has("mode") || o.has("model") || o.has("effort"))
    }
    /** Tells the server what you picked, so your other devices (and the watch) use the same. [ultra]/[delegate] only go to servers that know them. */
    fun setRunSettings(m: Machine, id: String, mode: String, model: String, effort: String, ultra: Boolean = false, delegate: Boolean? = null) {
        val cat = Models.catalog(m)
        val b = JSONObject().put("mode", mode).put("model", model).put("effort", Models.wireEffort(m, effort, ultra))
        if (cat.ultra) b.put("ultra", ultra); if (cat.delegate && delegate != null) b.put("delegate", delegate)
        val c = open(m, "/sessions/$id/prefs", post = true)
        try { c.outputStream.use { it.write(b.toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    /** The agents of a chat (and the workflows they belong to); null when the server cannot say. */
    fun agents(m: Machine, id: String): Agents? = runCatching { Agents.of(JSONObject(getJson(m, "/sessions/$id/agents"))) }.getOrNull()

    /** Sends the message that failed once more (the server keeps it with the error note). Answers at once; the run is followed with [follow]. 404: nothing to retry, 409: it runs already. */
    fun retry(m: Machine, id: String) { postJson(m, "/sessions/$id/retry", JSONObject()) }
    /** Follows the chat's run from its start, as [send] does after a dropped connection, until it is over. */
    fun follow(m: Machine, id: String, onEvent: (String, String, Boolean) -> Unit) { val r = RunReader(id, onEvent); r.rejoin(m, first = true) }

    fun setPrefs(m: Machine, id: String, call: String) {
        val c = open(m, "/sessions/$id/prefs", post = true)
        try { c.outputStream.use { it.write(JSONObject().put("call", call).toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    /** Saves a photo or file inside the project on [m] and returns its path there, so a message can point at it. */
    fun upload(m: Machine, sessionId: String, cwd: String, name: String, bytes: ByteArray): String {
        val q = if (sessionId.isNotEmpty()) "session=" + java.net.URLEncoder.encode(sessionId, "UTF-8") else "cwd=" + java.net.URLEncoder.encode(cwd, "UTF-8")
        val c = open(m, "/upload?$q&name=" + java.net.URLEncoder.encode(name, "UTF-8"), post = true, read = 120_000)
        try {
            c.setRequestProperty("Content-Type", "application/octet-stream")
            c.setFixedLengthStreamingMode(bytes.size)
            c.outputStream.use { it.write(bytes) }
            val body = (if (c.responseCode == 200) c.inputStream else c.errorStream)?.bufferedReader()?.readText().orEmpty()
            val o = runCatching { JSONObject(body) }.getOrDefault(JSONObject())
            if (c.responseCode != 200) throw ApiException(c.responseCode, o.optString("error").ifBlank { "Upload failed" }.replaceFirstChar { it.uppercase() })
            return o.getString("path")
        } finally { c.disconnect() }
    }

    fun stop(m: Machine, id: String) {
        val c = open(m, "/stop", post = true)
        try { c.outputStream.use { it.write(JSONObject().put("session", id).toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }

    /** Streams one turn. [onEvent] gets ("delta"|"tool"|"done", text, isError). Blocks until the turn ends. */
    fun send(m: Machine, id: String, text: String, mode: String, brief: Boolean = false, oneOff: Boolean = false, cwd: String? = null, kind: String? = null, model: String? = null, effort: String? = null, run: String? = null, root: Boolean = false, worktree: JSONObject? = null, from: String = "", ultra: Boolean? = null, delegate: Boolean? = null, onEvent: (String, String, Boolean) -> Unit) {
        val r = RunReader(id, onEvent)
        val c = open(m, "/sessions/${id.ifEmpty { "new" }}/send", post = true, read = 5 * 60_000)
        try {
            val body = JSONObject().put("text", text).put("mode", mode).put("brief", brief)
            if (oneOff) body.put("oneOff", true)   // this run's settings are not the chat's (a voice call)
            if (id.isEmpty() && cwd != null) body.put("cwd", cwd)
            if (id.isEmpty() && kind != null) body.put("kind", kind)
            if (model != null) body.put("model", model)
            if (effort != null) body.put("effort", effort)
            if (ultra != null) body.put("ultra", ultra)
            if (delegate != null) body.put("delegate", delegate)
            if (run != null) body.put("run", run)
            if (id.isEmpty() && root) body.put("root", true)
            if (id.isEmpty() && from.isNotEmpty()) body.put("from", from)   // goes on from an earlier chat: the server adds a short account of it
            if (id.isEmpty() && worktree != null) body.put("worktree", worktree)   // its own branch in its own folder
            c.outputStream.use { it.write(body.toString().toByteArray()) }
            if (c.responseCode != 200) {
                val msg = runCatching { JSONObject(c.errorStream?.bufferedReader()?.readText().orEmpty()).optString("error") }.getOrNull()
                throw ApiException(c.responseCode, msg?.takeIf { it.isNotBlank() }?.replaceFirstChar { it.uppercase() } ?: "Relay error ${c.responseCode}")
            }
            c.inputStream.bufferedReader().forEachLine { r.take(it) }
        } catch (e: ApiException) { throw e } catch (e: java.io.IOException) { /* the connection dropped: join the run again below */ } finally { c.disconnect() }
        r.rejoin(m)
    }

    /** You are typing: Claude gets ready for your message, so the answer starts sooner. Nothing is said and nothing is used. */
    fun ready(m: Machine, id: String, cwd: String, kind: String, mode: String, model: String?, effort: String?, run: String?, ultra: Boolean? = null, delegate: Boolean? = null) = runCatching {
        val b = JSONObject().put("mode", mode); if (id.isEmpty()) b.put("cwd", cwd).put("kind", kind); if (model != null) b.put("model", model); if (effort != null) b.put("effort", effort); if (run != null) b.put("run", run)
        if (ultra != null) b.put("ultra", ultra); if (delegate != null) b.put("delegate", delegate)
        val c = open(m, "/sessions/${id.ifEmpty { "new" }}/ready", post = true); try { c.outputStream.use { it.write(b.toString().toByteArray()) }; c.responseCode } finally { c.disconnect() }
    }
    /** Says something to Claude while it works. Throws when that cannot be (an older server, or it is just finishing): then it waits its turn. */
    fun steer(m: Machine, id: String, text: String) {
        val c = open(m, "/sessions/$id/steer", post = true)
        try { c.outputStream.use { it.write(JSONObject().put("text", text).toString().toByteArray()) }; if (c.responseCode != 200) throw ApiException(c.responseCode, "Not now") } finally { c.disconnect() }
    }
    /** How a chat stands: does Claude work on it, what still runs in the background, how many tokens Claude has in mind. */
    class State(val busy: Boolean, val bg: List<String>, val ctx: Long, val room: Long)
    fun state(m: Machine, id: String): State? = runCatching {
        val o = JSONObject(getJson(m, "/sessions/$id/state")); val b = o.optJSONArray("bg")
        State(o.optBoolean("busy"), if (b == null) emptyList() else (0 until b.length()).map { b.getString(it) }, o.optLong("ctx"), o.optLong("ctxMax"))
    }.getOrNull()

    /** Is Claude working on this chat right now? Null when this server is too old to say. */
    fun working(m: Machine, id: String): Boolean? = runCatching {
        val o = JSONObject(getJson(m, "/sessions/$id/state")); o.optBoolean("busy")
    }.getOrNull()
}


/** Reads the lines of a run and hands them on. Events carry a running number, so one that was already seen (after joining the run again) is skipped. */
private class RunReader(var chat: String, val onEvent: (String, String, Boolean) -> Unit) {
    var lastN = -1; var finished = false
    fun take(line: String) {
        val o = runCatching { JSONObject(line) }.getOrNull() ?: return
        val n = o.optInt("n", -1)
        if (n >= 0) { if (n <= lastN) return; lastN = n }
        val t = o.optString("t")
        if (t == "session" && o.optString("id").isNotEmpty()) chat = o.optString("id")
        if (t == "end" || t == "fail") finished = true
        val payload = when (t) { "session" -> o.optString("id"); "prefs" -> o.optString("call"); "queued" -> if (o.optBoolean("approval")) "approval:" + o.optString("to") else if (o.optBoolean("auto")) "auto:" + o.optString("to") else if (o.optBoolean("online")) "now" else "later"; "tool" -> o.optString("name") + "\u0000" + (o.optJSONObject("input")?.let { i -> listOf("command", "file_path", "pattern", "path", "url").firstNotNullOfOrNull { k -> i.optString(k).takeIf { v -> v.isNotBlank() } } }.orEmpty()) + "\u0000" + o.optString("id") + "\u0000" + (o.optJSONObject("input")?.optString("description").orEmpty()) + "\u0000" + Code.change(o.optString("name"), o.optJSONObject("input"))
            "result" -> o.optString("id") + "\u0000" + o.optString("text"); else -> o.optString("text") }
        onEvent(t, payload, o.optBoolean("error"))
    }
    /** The connection dropped (mobile network, sleep, a proxy) before the run said it was over, or [first]: joining a run started elsewhere. The run goes on at the computer, so join it where we left off. */
    fun rejoin(m: Machine, first: Boolean = false) {
        var attempt = 0
        while (!finished) {
            attempt++
            if (attempt > 60 || chat.isEmpty()) throw ApiException(0, "Lost the connection to ${m.name}. Claude may still be working; open the chat again in a moment.")
            if (!(first && attempt == 1)) Thread.sleep(minOf(4000L, 400L * attempt))
            val r = Relay.open(m, "/sessions/$chat/stream?from=${lastN + 1}", read = 5 * 60_000)
            try {
                when (r.responseCode) {
                    404 -> { onEvent("end", "", false); finished = true }   // no run any more: it finished while we were away
                    200 -> { attempt = 0; r.inputStream.bufferedReader().forEachLine { take(it) } }
                }
            } catch (e: java.io.IOException) { /* still unreachable: try again */ } finally { r.disconnect() }
        }
    }
}

/** What went wrong, in words a person can use: the raw Java and proxy messages say nothing. */
fun friendlyError(e: Throwable, name: String? = null): String {
    val who = name?.takeIf { it.isNotBlank() } ?: "the computer"
    val msg = e.message.orEmpty()
    val code = (e as? ApiException)?.code ?: 0
    val cert = generateSequence(e) { it.cause }.take(6).any { it is javax.net.ssl.SSLException || it is java.security.cert.CertificateException }
    return when {
        cert -> "The secure connection to $who failed. Its certificate is not valid, or this phone's date and time is wrong. Check the date and time first."
        generateSequence(e) { it.cause }.take(6).any { it is java.net.UnknownHostException } -> "$who cannot be found. Check the address and your internet connection."
        code in 502..504 -> "$who is not answering right now (it may be restarting). Your message is back in the box: try again in a moment."
        code == 500 && msg.isNotBlank() && !msg.startsWith("Relay error") -> "$who: $msg Your message is back in the box."
        code == 500 -> "$who had a problem with that (error 500). Your message is back in the box: try again."
        msg.contains("failed to connect", true) || msg.contains("timeout", true) || msg.contains("timed out", true) || msg.contains("unreachable", true) || msg.contains("No route", true) || msg.contains("Connection refused", true) -> "Can't reach $who. Is it on, and on the same Wi-Fi? Your message is back in the box."
        msg.startsWith("Lost the connection") -> msg
        msg.isBlank() -> "Connection lost. Your message is back in the box."
        else -> msg
    }
}
