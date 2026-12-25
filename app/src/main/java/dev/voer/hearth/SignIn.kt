package dev.voer.hearth

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Only a page of Anthropic is ever opened for a login. */
fun claudePage(u: String): Boolean = runCatching { Uri.parse(u).let { it.scheme == "https" && it.userInfo == null && listOf("claude.ai", "claude.com", "anthropic.com").any { d -> it.host == d || it.host?.endsWith(".$d") == true } } }.getOrDefault(false)

/**
 * Claude cannot work on [m] because it is not logged in there, or not installed: helps with that, from the phone. Shows nothing when all is well,
 * and with servers that are too old to say. [look] asks again (after a message that failed).
 */
@Composable
fun ClaudeCard(m: Machine, look: Any?) {
    val c = LocalContext.current; val scope = rememberCoroutineScope(); val cs = MaterialTheme.colorScheme
    var st by remember(m.host, m.port) { mutableStateOf<JSONObject?>(null) }
    var code by remember { mutableStateOf("") }; var busy by remember { mutableStateOf(false) }; var err by remember { mutableStateOf("") }
    suspend fun load() { withContext(Dispatchers.IO) { runCatching { JSONObject(Relay.getJson(m, "/claude/login")) }.getOrNull() }?.let { st = it } }
    LaunchedEffect(m.host, m.port, look) { load(); while (st?.optString("need").orEmpty().isNotEmpty()) { delay(if (st?.optString("state") in listOf("waiting", "busy", "checking")) 2_000 else 8_000); load() } }
    fun act(path: String, body: JSONObject, then: (JSONObject) -> Unit = {}) { busy = true; err = ""; scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, path, body) } }.onSuccess { st = it; then(it) }.onFailure { err = friendlyError(it, m.name) }; busy = false } }
    fun page(u: String) { if (claudePage(u)) runCatching { c.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(u)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }.onFailure { err = "No browser on this phone could open the page." } }
    val s = st ?: return; val need = s.optString("need"); if (need.isEmpty()) return
    val state = s.optString("state"); val url = s.optString("url"); val said = err.ifBlank { s.optString("error") }; val name = s.optString("name").ifBlank { m.label }
    Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp).clip(RoundedCornerShape(24.dp)).background(cs.secondaryContainer).padding(18.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        val ink = cs.onSecondaryContainer
        Txt(if (need == "install") "Claude Code is not on $name yet" else "Claude is not logged in on $name", T.body.copy(fontWeight = FontWeight.SemiBold), color = ink)
        when {
            need == "install" && state == "busy" -> Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) { MorphLoader(20.dp, ink); Txt("Installing. This takes a minute or two.", T.small, color = ink) }
            need == "install" -> { Txt("Hearth works with Claude Code, the program of Anthropic. It is free to install; you use it with your Claude plan.", T.small, color = ink)
                Button(if (state == "failed") "Try again" else "Install Claude Code") { if (!busy) act("/claude/install", JSONObject()) } }
            state == "waiting" || state == "checking" -> {
                Txt("Log in on the page that opened. Copy the code it gives you, come back and paste it here.", T.small, color = ink)
                Field(code, { code = it }, "Code from the page")
                ActionRow { Button(if (busy) "Checking…" else "Log in") { if (!busy && code.isNotBlank()) act("/claude/login", JSONObject().put("code", code.trim())) { r -> if (r.optString("need").isEmpty()) code = "" } }; TextAction("Open the page") { page(url) }; TextAction("Cancel") { code = ""; act("/claude/login", JSONObject().put("cancel", true)) } }
            }
            else -> { Txt("Log in with your Claude account. You do this once.", T.small, color = ink)
                Button(if (busy) "One moment…" else if (state == "failed") "Try again" else "Log in to Claude") { if (!busy) act("/claude/login", JSONObject()) { r -> page(r.optString("url")) } } }
        }
        if (said.isNotBlank() && (state == "failed" || err.isNotBlank())) Txt(said, T.small, color = cs.error)
    }
}

/** A server with an older Hearth than this phone: some things do not work there, and nobody would know why. Once a day, on the chat list. */
@Composable
fun OldServerCard() {
    val c = LocalContext.current; val scope = rememberCoroutineScope(); val p = remember { c.getSharedPreferences("oldserver", 0) }; val day = System.currentTimeMillis() / 86_400_000L
    var old by remember { mutableStateOf<Pair<Machine, String>?>(null) }; var busy by remember { mutableStateOf(false) }; var said by remember { mutableStateOf("") }
    LaunchedEffect(Ui.resumes, Ui.machinesRev) { if (p.getLong("later", 0) != day && old == null) for (m in Store.machines(c)) { val i = Updates.serverInfo(m) ?: continue; val v = i.version ?: continue; if (i.canUpdate && Updates.newer(Updates.current(c), v)) { old = m to v; break } } }
    val (m, v) = old ?: return
    Card(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
        Head("sync", "${m.name} has an older Hearth")
        Txt(said.ifBlank { "It runs $v, this phone has ${Updates.current(c)}. New things only work there after an update. Your chats stay as they are." }, T.body)
        ActionRow {
            if (said.isBlank()) TextAction(if (busy) "Updating…" else "Update it") { if (!busy) { busy = true; scope.launch { val e = Updates.updateServer(m); said = e ?: "It is updating and starts again in a moment."; busy = false } } }
            TextAction(if (said.isBlank()) "Later" else "Close") { p.edit().putLong("later", day).apply(); old = null }
        }
    }
}
