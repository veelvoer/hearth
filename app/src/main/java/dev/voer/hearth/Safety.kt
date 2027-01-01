package dev.voer.hearth

import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

private fun hubOf(c: android.content.Context): Machine? = Store.machines(c).let { l -> l.firstOrNull { it.secure } ?: l.firstOrNull() }

/** What keeps you safe while Claude works: a snapshot before every run, a spending limit, and nightly backups of the chats. */
@Composable
fun SafetyCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var data by remember { mutableStateOf<JSONObject?>(null) }
    var err by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var keyEdit by remember { mutableStateOf(false) }
    var keyText by remember { mutableStateOf("") }
    val hub = remember { hubOf(c) }
    fun call(patch: JSONObject?) {
        if (hub == null) { err = "Connect a server first."; return }
        busy = true
        scope.launch {
            runCatching { withContext(Dispatchers.IO) { if (patch == null) Relay.safety(hub) else Relay.setSafety(hub, patch) } }
                .onSuccess { data = it; err = ""; if (it.optBoolean("ok") && patch?.has("backupNow") == true) Toast.makeText(c, "Backup made", Toast.LENGTH_SHORT).show() }
                .onFailure { err = if ((it.message ?: "").let { x -> x.contains("404") || x.contains("unknown", true) || x.contains("not found", true) }) "This server is too old for this. Update it first." else friendlyError(it, hub.name).substringBefore(" Your message") }
            busy = false
        }
    }
    LaunchedEffect(Unit) { call(null) }
    Card {
        Head("shield", "Safety", "Before every run Hearth keeps a copy of the project, so you can undo everything Claude did. A budget stops runs that would cost more than you want. Backups copy your chats every night.")
        if (err.isNotBlank()) { Spacer(Modifier.height(8.dp)); Txt(err, T.small, color = MaterialTheme.colorScheme.primary) }
        val d = data
        if (d == null) { Spacer(Modifier.height(10.dp)); Skeleton(56.dp, radius = 14.dp); return@Card }
        Row2("Plain language", "Claude explains in everyday words, without jargon or code unless you ask.") { Switch(d.optBoolean("plain", false), { Store.plainSent(c); call(JSONObject().put("plain", it)) }) }
        if (d.has("guard")) Row2("Guard against hidden orders", "Web pages, files, mails and tool results can hide orders meant for Claude. Hearth tells Claude they are data, checks what tools bring back, and when it finds such orders Claude asks you before every command for the rest of that run. You get a note in the chat.") { Switch(d.optBoolean("guard", true), { call(JSONObject().put("guard", it)) }) }   // only servers that have it say so
        Row2("A plan with every task", "Claude makes a checklist before it starts on a task (not for a question); you follow it in the chat and on your watch. Off: start a message with /plan to get one anyway.") { Switch(d.optBoolean("plans", true), { call(JSONObject().put("plans", it)) }) }
        if (d.has("improve")) {
            val cur = d.optString("improve", "button")
            Spacer(Modifier.height(8.dp)); Label("Improve my prompts"); Spacer(Modifier.height(4.dp))
            Txt("Haiku rewrites a prompt with more structure so Claude understands it better.", T.small, muted = true)
            Spacer(Modifier.height(8.dp))
            ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                listOf("off" to "Off", "button" to "Button", "auto" to "Always").forEach { (v, l) -> Chip(l, cur == v) { call(JSONObject().put("improve", v)) } }
            }
            Txt(when (cur) { "off" -> "No button, nothing is rewritten."; "auto" -> "Every prompt is improved as you send it (not slash commands)."; else -> "A button in the message box; you send the improved prompt yourself." }, T.small, muted = true)
        }
        d.optJSONObject("apiKey")?.let { k ->
            Row2("Run Claude on my API key", if (k.optBoolean("set")) "Key ending in ${k.optString("ends")}" + (if (k.optBoolean("use")) " · in use. You pay Anthropic per use; your plan's limits don't apply." else " · not in use: your Claude account is used.") else "Off: Claude runs on your Claude account. Add a key from console.anthropic.com to run on it instead.") {
                if (k.optBoolean("set")) Switch(k.optBoolean("use"), { call(JSONObject().put("useApiKey", it)) }) else TextAction("Add a key") { keyEdit = true }
            }
            if (k.optBoolean("set") && !keyEdit) ActionRow { TextAction("Change key") { keyEdit = true }; TextAction("Remove key", danger = true) { call(JSONObject().put("apiKey", "")) } }
            if (keyEdit) {
                androidx.compose.material3.OutlinedTextField(keyText, { keyText = it.trim() }, singleLine = true, placeholder = { Txt("sk-ant-…", T.small, muted = true) },
                    visualTransformation = androidx.compose.ui.text.input.PasswordVisualTransformation(), modifier = Modifier.fillMaxWidth())
                ActionRow {
                    TextAction("Use this key") { if (keyText.isNotBlank()) { call(JSONObject().put("apiKey", keyText).put("useApiKey", true)); keyText = ""; keyEdit = false } }
                    TextAction("Cancel") { keyText = ""; keyEdit = false }
                }
            }
        }
        Row2("Snapshot before every run", "A copy of the project folder, kept for the last 8 runs. In a chat: Options, Undo this run.") { Switch(d.optBoolean("snapshots", true), { call(JSONObject().put("snapshots", it)) }) }
        val b = d.optJSONObject("budget") ?: JSONObject()
        Spacer(Modifier.height(6.dp))
        Label("Limit per day · used ${"$%.2f".format(b.optDouble("usedDay", 0.0))}"); Txt("Counted at API prices. You do not pay this: it is included in your plan. Claude stops for the day when it is reached.", T.small, muted = true)
        Spacer(Modifier.height(8.dp))
        ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(0, 5, 10, 25, 50, 100).forEach { v -> Chip(if (v == 0) "Off" else "$$v", b.optInt("perDay") == v) { call(JSONObject().put("budget", JSONObject().put("perDay", v).put("perChat", b.optInt("perChat")))) } }
        }
        Spacer(Modifier.height(16.dp))
        Label("Limit per chat")
        Spacer(Modifier.height(8.dp))
        ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            listOf(0, 2, 5, 10, 25).forEach { v -> Chip(if (v == 0) "Off" else "$$v", b.optInt("perChat") == v) { call(JSONObject().put("budget", JSONObject().put("perDay", b.optInt("perDay")).put("perChat", v))) } }
        }
        val bk = d.optJSONObject("backups") ?: JSONObject()
        Spacer(Modifier.height(6.dp))
        Row2("Nightly backup of the chats", "Between 2 and 5 at night, the last 7 are kept. Restoring never overwrites a chat that is newer.") { Switch(bk.optBoolean("on"), { call(JSONObject().put("backups", it)) }) }
        val list = bk.optJSONArray("list")
        val last = list?.optJSONObject(0)
        Txt(if (last != null) "Last: " + java.text.DateFormat.getDateTimeInstance(java.text.DateFormat.SHORT, java.text.DateFormat.SHORT).format(java.util.Date(last.optLong("at"))) else "No backup yet", T.small, muted = true)
        ActionRow {
            TextAction(if (busy) "Working…" else "Back up now") { if (!busy) call(JSONObject().put("backupNow", true)) }
            if (last != null) TextAction("Restore the last backup") { call(JSONObject().put("restoreBackup", last.optString("name"))) }
        }
    }
}

/** Rules that always say no, and what was decided lately. */
@Composable
fun RulesCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val hub = remember { hubOf(c) }
    var deny by remember { mutableStateOf<List<Pair<String, String>>?>(null) }
    var log by remember { mutableStateOf<List<Triple<Long, String, String>>>(emptyList()) }
    var word by remember { mutableStateOf("") }
    var err by remember { mutableStateOf("") }
    fun load() { if (hub == null) return; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.rules(hub) to Relay.decisions(hub) } }.onSuccess { (o, l) -> val a = o.optJSONArray("denyRules"); deny = (0 until (a?.length() ?: 0)).map { a!!.getJSONObject(it).let { x -> x.optString("id") to x.optString("label") } }; log = l; err = "" }.onFailure { err = if ((it.message ?: "").contains("404")) "This server is too old for this. Update it first." else friendlyError(it, hub.name).substringBefore(" Your message") } } }
    LaunchedEffect(Unit) { load() }
    Card {
        Head("lock", "Never allow", "Claude asks before it runs a command. A word you add here is refused at once, without asking: for example \"rm -rf\" or \"sudo\". Below you see what was allowed and refused lately.")
        if (err.isNotBlank()) { Spacer(Modifier.height(8.dp)); Txt(err, T.small, color = MaterialTheme.colorScheme.primary) }
        deny?.forEach { (id, label) ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Txt(label, T.body.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace), modifier = Modifier.weight(1f))
                TextAction("Remove", danger = true) { if (hub != null) scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.ruleChange(hub, JSONObject().put("removeDeny", id)) } }; load() } }
            }
        }
        Spacer(Modifier.height(6.dp))
        Row(verticalAlignment = Alignment.CenterVertically) {
            Box(Modifier.weight(1f)) { Field(word, { word = it }, "Command words, e.g. rm -rf") }
            Spacer(Modifier.width(16.dp))
            TextAction("Add") { if (hub != null && word.isNotBlank()) scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.ruleChange(hub, JSONObject().put("addDeny", word.trim())) } }; word = ""; load() } }
        }
        if (log.isNotEmpty()) {
            Spacer(Modifier.height(10.dp)); Label("Lately")
            log.forEach { (at, result, text) ->
                Spacer(Modifier.height(6.dp))
                Row(verticalAlignment = Alignment.Top) {
                    val good = result.startsWith("allowed"); val bad = result.startsWith("denied")
                    Box(Modifier.padding(top = 6.dp).size(8.dp).clip(Rounded(50)).background(if (bad) MaterialTheme.colorScheme.primary else if (good) androidx.compose.ui.graphics.Color(0xFF4CAF7D) else MaterialTheme.colorScheme.outlineVariant))
                    Spacer(Modifier.width(10.dp))
                    Column(Modifier.weight(1f)) { Txt(text, T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 12.sp), maxLines = 1); Txt(result, T.small.copy(fontSize = 12.sp), muted = true) }
                }
            }
        }
    }
}

/** Last week at a glance, once a week on Home. Gone for the week after you close it. */
@Composable
fun RecapCard() {
    val c = LocalContext.current
    val hub = remember { hubOf(c) } ?: return
    val week = remember { java.time.LocalDate.now().let { it.year * 100 + it.get(java.time.temporal.IsoFields.WEEK_OF_WEEK_BASED_YEAR) } }
    var shown by remember { mutableStateOf(Store.recapClosed(c) != week) }
    var d by remember { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(Unit) { if (shown) d = runCatching { withContext(Dispatchers.IO) { Relay.recap(hub) } }.getOrNull() }
    val r = d ?: return
    if (!shown || r.optBoolean("empty", true) || java.time.LocalDate.now().dayOfWeek.value > 2) return   // Monday and Tuesday only
    Card {
        Row(verticalAlignment = Alignment.CenterVertically) { Label("Your last 7 days", Modifier.weight(1f)); IconAction("x", "Close", Alignment.CenterEnd, 40.dp) { Store.setRecapClosed(c, week); shown = false } }
        Spacer(Modifier.height(6.dp))
        Txt("You used Claude on ${r.optInt("activeDays")} days: ${r.optInt("prompts")} prompts in ${r.optInt("sessions")} chats.", T.body)
        val b = r.optJSONObject("busiest")
        if (b != null) Txt("Busiest day: " + runCatching { java.time.LocalDate.parse(b.getString("date")).format(java.time.format.DateTimeFormatter.ofPattern("EEEE")) }.getOrDefault(b.optString("date")) + (if (r.optString("favorite").isNotBlank()) " · mostly ${r.optString("favorite")}" else ""), T.small, muted = true)
        Txt("Would cost about ${money(r.optDouble("cost", 0.0))} via the API, included in your plan." + (if (r.optInt("streak") > 1) " Streak: ${r.optInt("streak")} days." else ""), T.small, muted = true)
    }
}

/** "Start with…": ready questions for a new chat, and the templates you saved. */
@Composable
fun StartIdeas(current: String, code: Boolean = false, onPick: (String) -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var saving by remember { mutableStateOf(false) }
    var tplName by remember { mutableStateOf("") }
    val hub = remember { hubOf(c) }
    var saved by remember { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    LaunchedEffect(Unit) { if (hub != null) saved = runCatching { withContext(Dispatchers.IO) { Relay.templates(hub) } }.getOrDefault(emptyList()) }
    val guided = if (code) listOf(
        "Explain this project" to "Look at this project and explain in plain words what it does and how it is built.",
        "What is next?" to "Look at this project and suggest three useful next steps. Do not change anything yet.",
        "Find and fix a bug" to "Something does not work in this project. Ask me what I see, then find the cause and fix it.",
        "Review my changes" to "Look at the changes in this project and tell me what is risky or can be better.",
        "Write tests" to "Find the most important part of this project without tests and add tests for it.",
    ) else listOf(
        "Write an email" to "Help me write an email. Ask me who it is for and what I want to say, one question at a time.",
        "Plan a trip" to "Help me plan a trip. Ask me where, when, the budget and what I like, one question at a time, then make a day by day plan.",
        "Fix my computer" to "Something is wrong with my computer. Ask me what happens, step by step, and guide me to fix it in plain words.",
        "Explain an error" to "I will paste an error. Explain what it means in plain words and tell me how to fix it.",
        "Review my changes" to "Look at the changes in this project and tell me what is risky or can be better.",
    )
    Label("Start with")
    Spacer(Modifier.height(8.dp))
    ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        (saved + guided).forEach { (n, t) -> Chip(n, false) { onPick(t) } }
        if (current.isNotBlank() && hub != null) Chip("Save this as a template", false) { saving = true }
    }
    if (saving) androidx.compose.material3.AlertDialog(onDismissRequest = { saving = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Save as a template", T.h2) },
        text = { Column { Field(tplName, { tplName = it.take(40) }, "Name, e.g. Review", selectAll = true); Spacer(Modifier.height(6.dp)); Txt("Your message is kept as a starting point for new chats on this server.", T.small, muted = true) } },
        confirmButton = { TextAction("Save") { val n = tplName.trim(); if (n.isNotEmpty() && hub != null) scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.addTemplate(hub, n, current) } }.onSuccess { saved = saved.filter { it.first != n } + (n to current); Toast.makeText(c, "Template saved", Toast.LENGTH_SHORT).show() }.onFailure { Toast.makeText(c, "Could not save: " + (it.message ?: ""), Toast.LENGTH_LONG).show() } }; saving = false; tplName = "" } },
        dismissButton = { TextAction("Cancel") { saving = false } })
}

/** One line about the project of this chat: its chats, what they cost and what changed. */
@Composable
fun ProjectLine(m: Machine, cwd: String) {
    if (cwd.isBlank()) return
    var line by remember(cwd) { mutableStateOf("") }
    LaunchedEffect(cwd) {
        line = runCatching { withContext(Dispatchers.IO) { JSONObject(Relay.get(m, "/projects/summary?cwd=" + java.net.URLEncoder.encode(cwd, "UTF-8"))) } }.getOrNull()?.let { o ->
            listOfNotNull("${o.optInt("chats")} chats", money(o.optDouble("cost", 0.0)) + " so far", if (o.isNull("changed")) null else "${o.optInt("changed")} changed file${if (o.optInt("changed") == 1) "" else "s"}", o.optString("branch").takeIf { it.isNotBlank() && !it.startsWith("No commits") }).joinToString(" · ")
        } ?: ""
    }
    if (line.isNotBlank()) Row(verticalAlignment = Alignment.CenterVertically) { Glyph("home", 16.dp); Spacer(Modifier.width(8.dp)); Txt(line, T.small, muted = true, modifier = Modifier.weight(1f)) }
}

/** One-tap tools for Claude: Memory, up-to-date docs, GitHub and more. */
@Composable
fun ToolCatalogCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val hub = remember { hubOf(c) }
    var tools by remember { mutableStateOf<List<Triple<String, String, String>>?>(null) }
    var err by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf("") }
    var asking by remember { mutableStateOf<Triple<String, String, String>?>(null) }
    var secret by remember { mutableStateOf("") }
    LaunchedEffect(Unit) { if (hub != null) runCatching { withContext(Dispatchers.IO) { Relay.mcpCatalog(hub) } }.onSuccess { tools = it }.onFailure { err = if ((it.message ?: "").contains("404")) "This server is too old for this. Update it first." else friendlyError(it, hub.name).substringBefore(" Your message") } }
    fun add(id: String, secret: String) { if (hub == null) return; busy = id; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.mcpInstall(hub, id, secret) } }.onSuccess { Toast.makeText(c, it, Toast.LENGTH_LONG).show(); err = "" }.onFailure { err = it.message ?: "Could not add it." }; busy = "" } }
    Fold("plug", "Add a tool for Claude", "Ready-made tools that you add with one tap. New chats can use them. Some need a key from the service.") {
        Spacer(Modifier.height(8.dp))
        if (err.isNotBlank()) Txt(err, T.small, color = MaterialTheme.colorScheme.primary)
        if (tools == null && err.isBlank()) Skeleton(48.dp, radius = 14.dp)
        tools?.forEach { t ->
            val (name, about) = t.second.split("|", limit = 2).let { it[0] to it.getOrElse(1) { "" } }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).padding(vertical = 6.dp)) { Txt(name, T.body.copy(fontWeight = FontWeight.SemiBold)); Txt(about, T.small, muted = true) }
                TextAction(if (busy == t.first) "Adding…" else "Add") { if (busy.isEmpty()) { if (t.third.isNotBlank()) { asking = t; secret = "" } else add(t.first, "") } }
            }
        }
    }
    asking?.let { t -> androidx.compose.material3.AlertDialog(onDismissRequest = { asking = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt(t.second.substringBefore("|"), T.h2) },
        text = { Column { Txt("This tool needs ${t.third}. It is kept on your server, in the settings of Claude Code.", T.small, muted = true); Spacer(Modifier.height(8.dp)); Field(secret, { secret = it.trim() }, "Paste it here", mono = true) } },
        confirmButton = { TextAction("Add") { val s = secret; asking = null; add(t.first, s) } }, dismissButton = { TextAction("Cancel") { asking = null } }) }
}

/** Your own MCP servers (an address and, if it needs one, a key): add, test, switch "use in every chat", remove. The same list as in the desktop app. */
/** Keys for other devices or people that can chat but cannot change the server (no Full auto, no folders outside the projects, no tools installs, no new keys). */
@Composable
fun LimitedKeysCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val hub = remember { hubOf(c) }
    var list by remember { mutableStateOf<List<JSONObject>?>(null) }
    var err by remember { mutableStateOf("") }
    var name by remember { mutableStateOf("") }; var shown by remember { mutableStateOf("") }; var busy by remember { mutableStateOf(false) }
    fun load() { if (hub == null) return; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.limitedKeys(hub) } }.onSuccess { list = it; err = "" }.onFailure { err = if (it is ApiException && it.code == 404) "Your server does not know limited keys yet. Update it in Settings, Updates." else friendlyError(it, hub.name) } } }
    LaunchedEffect(Unit) { load() }
    val cs = MaterialTheme.colorScheme
    Fold("key", "Limited keys", "A key for another device or person: it can chat in your projects, but cannot switch on Full auto, open folders outside the projects, install tools, or make keys. Commands wait until you allow them here. Your own key keeps every right.") {
        Spacer(Modifier.height(8.dp))
        if (hub == null) Txt("Connect a server first.", T.small, muted = true)
        if (err.isNotBlank()) Txt(err, T.small, color = cs.error)
        if (list == null && err.isBlank() && hub != null) Skeleton(48.dp, radius = 14.dp)
        list?.filter { Relay.keyScope(it) != "device" }?.forEach { k ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).padding(vertical = 6.dp)) { Txt(k.optString("name"), T.body.copy(fontWeight = FontWeight.SemiBold)); Txt("Made " + java.text.DateFormat.getDateInstance().format(java.util.Date(k.optLong("created"))), T.small, muted = true) }
                TextAction("Remove", danger = true) { val h = hub ?: return@TextAction; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.limitedKeyRemove(h, k.optString("id")) } }.onSuccess { load() }.onFailure { err = friendlyError(it, h.name) } } }
            }
        }
        if (list?.none { Relay.keyScope(it) != "device" } == true) Txt("No limited keys yet.", T.small, muted = true)
        if (shown.isNotBlank()) {
            Spacer(Modifier.height(6.dp))
            Txt("Open this link on the other device. It is shown only once: copy it now.", T.small, color = cs.primary)
            Txt(shown, T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace), maxLines = 4)
            TextAction("Copy link") { (c.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("Hearth link", shown)); android.widget.Toast.makeText(c, "Copied", android.widget.Toast.LENGTH_SHORT).show() }
        }
        if (hub != null) {
            Spacer(Modifier.height(6.dp))
            Field(name, { name = it.take(60) }, "Name (for example: Tablet)")
            Spacer(Modifier.height(6.dp))
            Button(if (busy) "Making…" else "Make a limited key", Modifier.fillMaxWidth()) {
                if (busy) return@Button; busy = true
                scope.launch {
                    runCatching { withContext(Dispatchers.IO) { Relay.limitedKeyMake(hub, name) } }
                        .onSuccess { o -> shown = "hearth://pair?url=" + java.net.URLEncoder.encode(hub.base, "UTF-8") + "&token=" + o.optString("key") + "&name=" + java.net.URLEncoder.encode(hub.name, "UTF-8"); name = ""; load() }
                        .onFailure { err = friendlyError(it, hub.name) }
                    busy = false
                }
            }
        }
    }
}

/** Every paired phone or computer has its own key: see them, remove one, or remove all when a phone is lost. */
@Composable
fun DevicesCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val hub = remember { hubOf(c) }
    var list by remember { mutableStateOf<List<JSONObject>?>(null) }
    var err by remember { mutableStateOf("") }
    var removing by remember { mutableStateOf<JSONObject?>(null) }
    var all by remember { mutableStateOf(false) }
    var done by remember { mutableStateOf("") }
    fun load() { if (hub == null) return; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.limitedKeys(hub).filter { Relay.keyScope(it) == "device" } } }.onSuccess { list = it; err = "" }.onFailure { err = if (it is ApiException && it.code == 404) "Your server does not list devices yet. Update it in Settings, Updates." else friendlyError(it, hub.name) } } }
    LaunchedEffect(Unit) { load() }
    val cs = MaterialTheme.colorScheme
    Fold("lock", "Devices with access", "Every phone or computer you paired with this server has its own key. Remove one you no longer use. Lost a phone? Remove it here so it can no longer reach your server.") {
        Spacer(Modifier.height(8.dp))
        if (hub == null) Txt("Connect a server first.", T.small, muted = true)
        if (err.isNotBlank()) Txt(err, T.small, color = cs.error)
        if (done.isNotBlank()) Txt(done, T.small, color = cs.primary)
        if (list == null && err.isBlank() && hub != null) Skeleton(48.dp, radius = 14.dp)
        val now = System.currentTimeMillis()
        list?.forEach { k ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
                    Txt(k.optString("name").ifBlank { "Unnamed device" }, T.body.copy(fontWeight = FontWeight.SemiBold))
                    val seen = Relay.keyLastSeen(k)
                    Txt(if (seen <= 0) "Not used yet" else if (now - seen < 60_000) "Last seen just now" else "Last seen " + dur(now - seen) + " ago", T.small, muted = true)
                }
                TextAction("Remove", danger = true) { removing = k }
            }
        }
        if (list?.isEmpty() == true) Txt("No paired devices.", T.small, muted = true)
        if (hub != null && list?.isNotEmpty() == true) {
            Spacer(Modifier.height(6.dp))
            TextAction("Lost a phone? Remove all devices", danger = true) { all = true }
        }
    }
    removing?.let { k -> androidx.compose.material3.AlertDialog(onDismissRequest = { removing = null }, containerColor = cs.surfaceVariant,
        title = { Txt("Remove ${k.optString("name").ifBlank { "this device" }}?", T.h2) },
        text = { Txt("It can no longer reach your server. To use it again, pair it again.", T.body) },
        confirmButton = { TextAction("Remove", danger = true) { removing = null; val h = hub ?: return@TextAction; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.limitedKeyRemove(h, k.optString("id")) } }.onSuccess { load() }.onFailure { err = friendlyError(it, h.name) } } } },
        dismissButton = { TextAction("Cancel") { removing = null } }) }
    if (all) androidx.compose.material3.AlertDialog(onDismissRequest = { all = false }, containerColor = cs.surfaceVariant,
        title = { Txt("Remove every device?", T.h2) },
        text = { Txt("Every paired phone and computer loses access to your server right away, this phone too if it was paired. Each one has to pair again before it can be used.\n\nThis phone keeps working only if it uses the server's main key. If you are not sure, keep a way to pair again ready (the desktop app or the server's pairing code).", T.body) },
        confirmButton = { TextAction("Remove all", danger = true) { all = false; val h = hub ?: return@TextAction; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.revokeAllDevices(h) } }.onSuccess { n -> done = "Removed $n device" + (if (n == 1) "" else "s") + "."; load() }.onFailure { err = friendlyError(it, h.name) } } } },
        dismissButton = { TextAction("Cancel") { all = false } })
}

@Composable
fun McpServersCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val hub = remember { hubOf(c) }
    var list by remember { mutableStateOf<List<JSONObject>?>(null) }
    var err by remember { mutableStateOf("") }
    var adding by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }; var url by remember { mutableStateOf("") }; var key by remember { mutableStateOf("") }
    var every by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf("") }; var busy by remember { mutableStateOf(false) }
    fun load() { if (hub == null) return; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.mcpServers(hub) } }.onSuccess { list = it; err = "" }.onFailure { err = if ((it.message ?: "").contains("404")) "This server is too old for this. Update it first." else "Could not read your servers." } } }
    LaunchedEffect(Unit) { load() }
    val cs = MaterialTheme.colorScheme
    Fold("plug", "Your own MCP servers", "Connect a server of your own by its address (https://…). It stays on your server; the key never comes back to the phone.") {
        Spacer(Modifier.height(8.dp))
        if (hub == null) Txt("Connect a server first.", T.small, muted = true)
        if (err.isNotBlank()) Txt(err, T.small, color = cs.primary)
        if (list == null && err.isBlank() && hub != null) Skeleton(48.dp, radius = 14.dp)
        list?.forEach { s ->
            Column(Modifier.fillMaxWidth()) {
                Column(Modifier.padding(top = 8.dp)) {
                    Txt(s.optString("name"), T.body.copy(fontWeight = FontWeight.SemiBold)); Txt(s.optString("url") + if (s.optBoolean("hasKey")) " · has a key" else "", T.small, muted = true)
                    Txt(if (s.optBoolean("default")) "Used in every chat" else "Pick it per chat", T.small, muted = true)
                }
                ActionRow {
                TextAction(if (s.optBoolean("default")) "Not in every chat" else "Use in every chat") { if (hub != null) scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.mcpUpdate(hub, s.optString("id"), !s.optBoolean("default")) } }; load() } }
                TextAction("Remove", danger = true) { if (hub != null) scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.mcpRemove(hub, s.optString("id")) } }; load() } }
                }
            }
        }
        if (list?.isEmpty() == true) Txt("No servers of your own yet.", T.small, muted = true)
        if (hub != null) TextAction("Add a server") { adding = true; name = ""; url = ""; key = ""; every = false; note = "" }
    }
    if (adding && hub != null) androidx.compose.material3.AlertDialog(onDismissRequest = { if (!busy) adding = false }, containerColor = cs.surfaceVariant,
        title = { Txt("Add an MCP server", T.h2) },
        text = { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Field(name, { name = it }, "Name, e.g. second-brain")
            Field(url, { url = it; note = "" }, "Address, https://…")
            Field(key, { key = it; note = "" }, "Key (leave empty if it needs none)")
            Row(verticalAlignment = Alignment.CenterVertically) { Switch(every, { every = it }); Spacer(Modifier.width(10.dp)); Txt("Use in every chat", T.small) }
            if (note.isNotBlank()) Txt(note, T.small, color = if (note.startsWith("Works")) cs.primary else cs.error)
        } },
        confirmButton = { TextAction(if (busy) "Checking…" else "Add") {
            if (!busy) { busy = true; scope.launch {
                val t = runCatching { withContext(Dispatchers.IO) { Relay.mcpTest(hub, url.trim(), key.trim()) } }
                val o = t.getOrNull()
                if (o == null) note = "Could not ask your server. Is it online?"
                else if (!o.optBoolean("ok")) note = o.optString("error", "That did not work.")   // the real reason: no key, wrong address, not an MCP address
                else {
                    val r = runCatching { withContext(Dispatchers.IO) { Relay.mcpSave(hub, name.trim(), url.trim(), key.trim(), every) } }
                    if (r.isSuccess) { adding = false; load(); android.widget.Toast.makeText(c, "Added. It offers ${o.optJSONArray("tools")?.length() ?: 0} tools.", android.widget.Toast.LENGTH_LONG).show() }
                    else note = r.exceptionOrNull()?.message?.take(160) ?: "Could not save it."
                }
                busy = false } } } },
        dismissButton = { TextAction("Cancel") { if (!busy) adding = false } })
}

/** One file in a diff: its path, the lines of its patch (without the header) and its +/− counts. */
internal data class FileDiff(val path: String, val status: String, val lines: List<String>, val added: Int, val removed: Int)

/** Splits `git diff -p` output (with or without a --stat block in front) into files; files only in the status list (new, not yet tracked) get an empty patch. */
internal fun splitDiff(diff: String, files: org.json.JSONArray?): List<FileDiff> {
    val out = mutableListOf<FileDiff>()
    var path: String? = null; var body = mutableListOf<String>()
    fun flush() {
        val p = path ?: return
        val hunk = body.dropWhile { !it.startsWith("@@") && !it.startsWith("Binary") }
        val add = hunk.count { it.startsWith("+") && !it.startsWith("+++") }; val del = hunk.count { it.startsWith("-") && !it.startsWith("---") }
        val st = when { body.any { it.startsWith("new file") } -> "new"; body.any { it.startsWith("deleted file") } -> "deleted"; else -> "changed" }
        out += FileDiff(p, st, hunk, add, del)
    }
    for (l in diff.lines()) {
        if (l.startsWith("diff --git ")) { flush(); path = l.substringAfter(" b/", l.removePrefix("diff --git ")); body = mutableListOf() }
        else if (path != null) body.add(l)
    }
    flush()
    for (i in 0 until (files?.length() ?: 0)) {
        val f = files!!.getJSONObject(i); val p = f.optString("path").substringAfter(" -> ")
        if (p.isNotBlank() && out.none { it.path == p || it.path.endsWith("/$p") || p.endsWith("/${it.path}") }) out += FileDiff(p, f.optString("status", "changed"), emptyList(), 0, 0)
    }
    return out
}

/** What is different in the project right now (git), sized for a phone: a summary, one card per file (tap to fold), coloured lines that scroll sideways, and a commit box. */
@Composable
fun ChangesDialog(m: Machine, sid: String, cwd: String = "", onUndo: () -> Unit, onClose: () -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var data by remember { mutableStateOf<JSONObject?>(null) }
    var err by remember { mutableStateOf("") }
    var rev by remember { mutableIntStateOf(0) }
    var msg by remember { mutableStateOf("") }
    var committing by remember { mutableStateOf(false) }
    var commitErr by remember { mutableStateOf("") }
    var askCommit by remember { mutableStateOf(false) }
    LaunchedEffect(sid, rev) {
        runCatching { withContext(Dispatchers.IO) { JSONObject(Relay.get(m, "/sessions/$sid/changes")) } }
            .onSuccess { data = it; err = "" }.onFailure { err = if ((it.message ?: "").contains("404")) "This server is too old for this. Update it first." else "Could not read the changes." }
    }
    val cs = MaterialTheme.colorScheme
    val d = data
    val files = remember(d) { if (d == null || !d.optBoolean("git")) emptyList() else splitDiff(d.optString("diff"), d.optJSONArray("files")) }
    val open = remember(d) { mutableStateMapOf<String, Boolean>() }
    val mono = T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 12.sp, lineHeight = 16.sp)
    androidx.compose.ui.window.Dialog(onDismissRequest = onClose, properties = androidx.compose.ui.window.DialogProperties(usePlatformDefaultWidth = false)) {
        androidx.compose.material3.Surface(Modifier.fillMaxSize().padding(horizontal = 8.dp, vertical = 24.dp), shape = Rounded(24.dp), color = cs.surfaceVariant) {
            Column(Modifier.padding(16.dp)) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Txt("What changed", T.h2)
                        if (files.isNotEmpty()) Txt("${files.size} file${if (files.size == 1) "" else "s"}, +${files.sumOf { it.added }} −${files.sumOf { it.removed }}" + (if (d?.optBoolean("cut") == true) " (long diff, cut)" else ""), T.small, muted = true)
                    }
                    if (files.size > 1) TextAction(if (open.values.count { it } == files.size) "Fold all" else "Open all") { val all = open.values.count { it } != files.size; files.forEach { open[it.path] = all } }
                    IconAction("x", "Close", Alignment.Center, 40.dp) { onClose() }
                }
                Spacer(Modifier.height(10.dp))
                androidx.compose.foundation.lazy.LazyColumn(Modifier.weight(1f).fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    when {
                        err.isNotBlank() -> item { Txt(err, T.small, color = cs.error) }
                        d == null -> item { Skeleton(60.dp) }
                        !d.optBoolean("git") -> item { Txt("This project does not use git, so there is nothing to compare with. You can still undo the last run.", T.small) }
                        files.isEmpty() -> item { Txt("Nothing is different from the last commit.", T.small) }
                        else -> files.forEach { f -> item(f.path) {
                            val isOpen = open[f.path] ?: (files.size <= 3)
                            Column(Modifier.fillMaxWidth().clip(Rounded(14.dp)).background(cs.surface)) {
                                Row(Modifier.fillMaxWidth().clickable { open[f.path] = !isOpen }.padding(horizontal = 12.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                                    Txt(if (isOpen) "▾" else "▸", T.small, muted = true); Spacer(Modifier.width(8.dp))
                                    Column(Modifier.weight(1f)) {
                                        Txt(f.path.substringAfterLast('/'), T.body.copy(fontWeight = FontWeight.SemiBold), maxLines = 1)
                                        if (f.path.contains('/')) Txt(f.path.substringBeforeLast('/'), T.small.copy(fontSize = 12.sp), muted = true, maxLines = 1)
                                    }
                                    if (f.status != "changed") { Txt(f.status, T.small, muted = true); Spacer(Modifier.width(8.dp)) }
                                    if (f.added > 0) Txt("+${f.added}", T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.tertiary)
                                    if (f.removed > 0) { Spacer(Modifier.width(6.dp)); Txt("−${f.removed}", T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.error) }
                                }
                                if (isOpen) {
                                    if (f.lines.isEmpty()) Txt(if (f.status == "new") "New file, not tracked by git yet. Its lines show after the first commit." else "No line changes to show (binary, or only renamed).", T.small, muted = true, modifier = Modifier.padding(start = 12.dp, end = 12.dp, bottom = 10.dp))
                                    else Box(Modifier.fillMaxWidth().horizontalScroll(androidx.compose.foundation.rememberScrollState()).padding(bottom = 8.dp)) {
                                        Column(Modifier.width(IntrinsicSize.Max)) {   // every line as wide as the longest, so the colours run edge to edge
                                            f.lines.take(600).forEach { l ->
                                                val (fg, bg) = when {
                                                    l.startsWith("+") -> cs.onTertiaryContainer to cs.tertiaryContainer
                                                    l.startsWith("-") -> cs.onErrorContainer to cs.errorContainer
                                                    l.startsWith("@@") -> cs.onSurfaceVariant to cs.surfaceVariant
                                                    else -> cs.onSurface to androidx.compose.ui.graphics.Color.Transparent
                                                }
                                                androidx.compose.material3.Text(l.ifEmpty { " " }, color = fg, style = mono, softWrap = false, maxLines = 1,
                                                    modifier = Modifier.fillMaxWidth().background(bg).padding(horizontal = 12.dp))
                                            }
                                            if (f.lines.size > 600) Txt("… ${f.lines.size - 600} more lines", T.small, muted = true, modifier = Modifier.padding(horizontal = 12.dp))
                                        }
                                    }
                                }
                            }
                        } }
                    }
                }
                Spacer(Modifier.height(10.dp))
                if (askCommit) {
                    Field(msg, { msg = it }, "What did you change? (commit message)", singleLine = false)
                    if (commitErr.isNotBlank()) Txt(commitErr, T.small, color = cs.error)
                    ActionRow(Modifier.fillMaxWidth(), spread = true) {
                        TextAction("Cancel") { askCommit = false; commitErr = "" }
                        Button(if (committing) "Committing…" else "Commit all", Modifier) {
                            if (committing) return@Button
                            if (msg.isBlank()) { commitErr = "Write a short description first."; return@Button }
                            committing = true; commitErr = ""
                            scope.launch {
                                runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/tools/git/commit", JSONObject().put("cwd", cwd).put("message", msg.trim())) } }
                                    .onSuccess { Toast.makeText(c, "Committed", Toast.LENGTH_SHORT).show(); msg = ""; askCommit = false; rev++ }
                                    .onFailure { commitErr = if (it is ApiException && it.code == 404) "This server is too old to commit from the phone. Update it first." else it.message ?: "Could not commit." }
                                committing = false
                            }
                        }
                    }
                } else ActionRow(Modifier.fillMaxWidth(), spread = true) {
                    TextAction("Undo the last run") { onUndo() }
                    if (files.isNotEmpty() && cwd.isNotBlank()) Button("Commit…", Modifier) { askCommit = true }
                }
            }
        }
    }
}
