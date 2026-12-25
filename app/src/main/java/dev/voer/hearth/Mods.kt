package dev.voer.hearth

import android.content.Context
import android.content.Intent
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/** One mod as the server lists it. */
data class ModInfo(val id: String, val name: String, val description: String, val version: String, val author: String, val enabled: Boolean, val hasPhone: Boolean, val onlyComputer: Boolean)

/**
 * Mods on the phone. A mod is one `.hearthmod` file kept on your Hearth server (the same files the computer app uses); the phone can only
 * apply the `=== phone ===` part of a mod: an accent colour, a page colour and a text size. The rest of a mod runs on the computer.
 * The phone also manages them: switch on and off, share, add, delete, and the AI that writes them.
 */
object PhoneMods {
    var accent by mutableStateOf<Color?>(null)
    var background by mutableStateOf<Color?>(null)
    var scale by mutableFloatStateOf(1f)
    /** dark or light, whatever the phone says */
    var theme by mutableStateOf<String?>(null)
    /** sharp, normal or round corners */
    var corners by mutableStateOf<String?>(null)
    var card by mutableStateOf<Color?>(null)
    var text by mutableStateOf<Color?>(null)
    var motionOff by mutableStateOf(false)
    private var loaded = false
    private fun sp(c: Context) = c.getSharedPreferences("phonemods", Context.MODE_PRIVATE)
    private fun hex(s: String?): Color? = s?.takeIf { it.length == 7 && it.startsWith("#") }?.let { runCatching { Color(android.graphics.Color.parseColor(it)) }.getOrNull() }

    fun load(c: Context) { if (loaded) return; loaded = true; apply(runCatching { JSONObject(sp(c).getString("tweaks", "{}") ?: "{}") }.getOrDefault(JSONObject())) }
    private fun apply(o: JSONObject) {
        accent = hex(o.optString("accent")); background = hex(o.optString("background")); scale = o.optDouble("text-scale", 1.0).toFloat().coerceIn(0.8f, 1.4f)
        theme = o.optString("theme").lowercase().takeIf { it == "dark" || it == "light" }
        corners = o.optString("corners").lowercase().takeIf { it == "sharp" || it == "round" }
        card = hex(o.optString("card")); text = hex(o.optString("text"))
        motionOff = o.opt("animations").let { it == false || it == "off" }
    }
    /** How round everything is: a mod can make it sharp or rounder. */
    val roundness get() = when (corners) { "sharp" -> .2f; "round" -> 1.5f; else -> 1f }
    fun shapes(base: androidx.compose.material3.Shapes): androidx.compose.material3.Shapes {
        if (corners == null) return base
        return androidx.compose.material3.Shapes(extraSmall = Rounded(4.dp), small = Rounded(8.dp), medium = Rounded(12.dp), large = Rounded(16.dp), extraLarge = Rounded(28.dp))
    }

    /** What a mod does on the phone: its own phone part, and for the rest what it does in the computer app when the phone can do that too (colours, corners, text size, dark or light, animations). */
    fun partOf(mod: JSONObject): JSONObject {
        val out = JSONObject(); val n = mod.optJSONObject("native")
        if (n != null) for ((from, to) in listOf("accent" to "accent", "color-primary" to "accent", "color-accent" to "accent", "background" to "background", "color-background" to "background", "color-surface" to "background",
            "color-card" to "card", "color-container" to "card", "color-text" to "text", "color-on-surface" to "text", "text-scale" to "text-scale", "theme" to "theme", "corners" to "corners", "animations" to "animations")) if (n.has(from) && !n.isNull(from)) out.put(to, n.get(from))
        mod.optJSONObject("phone")?.let { p -> p.keys().forEach { k -> out.put(k, p.get(k)) } }
        return out
    }

    /** Reads the mods of the server and applies the phone parts of the enabled ones (later mods win). */
    fun refresh(c: Context) {
        val m = Store.machines(c).let { l -> l.firstOrNull { it.secure } ?: l.firstOrNull() } ?: return
        val list = runCatching { Relay.mods(m) }.getOrNull() ?: return
        val merged = JSONObject()
        list.second.forEach { mod -> if (mod.optBoolean("enabled")) partOf(mod).let { p -> p.keys().forEach { k -> merged.put(k, p.get(k)) } } }
        sp(c).edit().putString("tweaks", merged.toString()).apply()
        apply(merged)
    }

    fun tint(s: androidx.compose.material3.ColorScheme): androidx.compose.material3.ColorScheme {
        var r = s; fun on(c: Color) = if (c.luminance() > .45f) Color(0xFF1B1A19) else Color(0xFFF7F5F0)
        // every shade the app uses follows, or half of the screen keeps the old colours
        val page = background; val words = text ?: page?.let { on(it) } ?: card?.let { on(it) }
        if (words != null) r = r.copy(onSurface = words, onBackground = words, onSurfaceVariant = words.copy(alpha = .72f).compositeOver(page ?: card ?: r.surface))
        if (page != null) r = r.copy(background = page, surface = page, surfaceDim = page, surfaceContainerLowest = page)
        val base = card ?: page?.let { r.onSurface.copy(alpha = .06f).compositeOver(it) }
        if (base != null) { fun up(a: Float) = r.onSurface.copy(alpha = a).compositeOver(base)
            r = r.copy(surfaceVariant = base, surfaceContainer = base, surfaceContainerLow = page?.let { base.copy(alpha = .6f).compositeOver(it) } ?: base, surfaceContainerHigh = up(.05f), surfaceContainerHighest = up(.10f), surfaceBright = up(.10f), outline = up(.16f), outlineVariant = up(.28f)) }
        accent?.let { a -> val soft = a.copy(alpha = .26f).compositeOver(r.surface)
            r = r.copy(primary = a, onPrimary = on(a), primaryContainer = soft, onPrimaryContainer = r.onSurface, secondary = a, onSecondary = on(a), secondaryContainer = a.copy(alpha = .18f).compositeOver(r.surface), onSecondaryContainer = r.onSurface, tertiary = a, tertiaryContainer = a.copy(alpha = .12f).compositeOver(r.surface), onTertiaryContainer = r.onSurface, surfaceTint = a) }
        return r
    }
}

/** The app's rounded corners. Everything uses this and not Compose's own, so a mod can change them all at once. */
fun Rounded(v: androidx.compose.ui.unit.Dp) = androidx.compose.foundation.shape.RoundedCornerShape(v * PhoneMods.roundness)
fun Rounded(percent: Int) = androidx.compose.foundation.shape.RoundedCornerShape(if (PhoneMods.corners == "sharp") percent / 6 else percent)
fun Rounded(topStart: androidx.compose.ui.unit.Dp = 0.dp, topEnd: androidx.compose.ui.unit.Dp = 0.dp, bottomEnd: androidx.compose.ui.unit.Dp = 0.dp, bottomStart: androidx.compose.ui.unit.Dp = 0.dp) =
    PhoneMods.roundness.let { f -> androidx.compose.foundation.shape.RoundedCornerShape(topStart * f, topEnd * f, bottomEnd * f, bottomStart * f) }

private fun Color.compositeOver(bg: Color): Color { val a = alpha; return Color(red * a + bg.red * (1 - a), green * a + bg.green * (1 - a), blue * a + bg.blue * (1 - a)) }

@Composable
fun ModsCard(openUpdates: () -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    val hub = remember { Store.machines(c).let { l -> l.firstOrNull { it.secure } ?: l.firstOrNull() } }
    var mods by remember { mutableStateOf<List<ModInfo>?>(null) }
    var problems by remember { mutableStateOf<List<String>>(emptyList()) }
    var err by remember { mutableStateOf("") }
    var tooOld by remember { mutableStateOf(false) }   // the server does not know mods: nothing on this page can work before an update
    var paste by remember { mutableStateOf("") }
    var confirm by remember { mutableStateOf<String?>(null) }
    var selecting by remember { mutableStateOf(false) }
    val picked = remember { mutableStateListOf<String>() }
    var makerInput by remember { mutableStateOf("") }
    var editing by remember { mutableStateOf<Pair<ModInfo, String>?>(null) }
    var editErr by remember { mutableStateOf("") }
    var editAsk by remember { mutableStateOf("") }
    fun load() { if (hub == null) return; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.mods(hub) } }.onSuccess { (l, raw, pr) -> mods = l; problems = pr; err = ""; tooOld = false; withContext(Dispatchers.IO) { PhoneMods.refresh(c) } }.onFailure { tooOld = it is ApiException && it.code == 404; err = friendlyError(it, hub.name).substringBefore(" Your message") } } }
    LaunchedEffect(hub?.host) { load() }
    val file = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { u -> if (u != null) scope.launch { val t = withContext(Dispatchers.IO) { runCatching { c.contentResolver.openInputStream(u)?.bufferedReader()?.readText() }.getOrNull() }; if (t != null) confirm = t else err = "Could not read that file." } }
    Card {
        Head("sparkle", "Mods", "A mod is one small file that changes how Hearth looks or works. On the phone a mod can change the accent colour, the page and card colours, the text colour and size, dark or light, the corners and the animations; the rest of a mod works in the computer app. They live on your server.")
        if (hub == null) { Txt("Connect a server first.", T.small, muted = true); return@Card }
        if (tooOld) {
            Txt("${hub.name} is too old for mods. Update it, and this page works.", T.body)
            Spacer(Modifier.height(16.dp))
            Button("Open Updates", Modifier.fillMaxWidth(), openUpdates)
            return@Card
        }
        if (err.isNotBlank()) Txt(err, T.small, color = MaterialTheme.colorScheme.primary)
        if (mods == null && err.isNotBlank()) { TextAction("Try again") { err = ""; load() }; return@Card }
        val l = mods
        if (l == null) { Spacer(Modifier.height(8.dp)); Skeleton(48.dp, radius = 14.dp) }
        else if (l.isEmpty()) Txt("No mods yet. Ask the mod maker below, or add one from a friend.", T.small, muted = true)
        else {
            if (l.size > 1 || selecting) ActionRow {
                TextAction(if (selecting) "Done selecting" else "Select") { selecting = !selecting; if (!selecting) picked.clear() }
                if (selecting) {
                    TextAction(if (picked.size == l.size) "Select none" else "Select all") { if (picked.size == l.size) picked.clear() else { picked.clear(); picked.addAll(l.map { it.id }) } }
                    Txt("${picked.size} selected", T.small, muted = true, modifier = Modifier.padding(vertical = 14.dp))
                }
            }
            if (selecting && picked.isNotEmpty()) ActionRow {
                fun each(f: (String) -> Unit) { val ids = picked.toList(); scope.launch { withContext(Dispatchers.IO) { ids.forEach { id -> runCatching { f(id) } } }; load() } }
                TextAction("Switch on") { each { Relay.modSet(hub, it, enabled = true) } }
                TextAction("Switch off") { each { Relay.modSet(hub, it, enabled = false) } }
                TextAction("Share") { scope.launch { val ids = picked.toList(); val t = withContext(Dispatchers.IO) { ids.mapNotNull { runCatching { Relay.modText(hub, it) }.getOrNull() }.joinToString("\n\n") }; if (t.isNotBlank()) c.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, t), "Share mods").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                TextAction("Delete", danger = true) { each { Relay.modSet(hub, it, delete = true) }; picked.clear() }
            }
        l.forEach { m ->
            if (selecting) androidx.compose.material3.Checkbox(m.id in picked, { on -> if (on) picked.add(m.id) else picked.remove(m.id) })
            Row2(m.name + "  v" + m.version, listOf(m.description, if (m.hasPhone) "Changes the phone app" else "Only changes the computer app", m.author.takeIf { it.isNotBlank() }?.let { "By $it" }).filterNotNull().filter { it.isNotBlank() }.joinToString(" · ")) {
                Switch(m.enabled, { on -> scope.launch { val r = runCatching { withContext(Dispatchers.IO) { Relay.modSet(hub, m.id, enabled = on) } }; load(); r.onFailure { err = friendlyError(it, hub.name).substringBefore(" Your message") } } })
            }
            ActionRow {
                TextAction("Edit") { scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.modText(hub, m.id) } }.onSuccess { editing = m to it; editErr = ""; editAsk = "" }.onFailure { err = it.message ?: "Could not open it." } } }
                TextAction("Share") { scope.launch { val t = runCatching { withContext(Dispatchers.IO) { Relay.modText(hub, m.id) } }.getOrNull(); if (t != null) c.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_SUBJECT, m.id + ".hearthmod").putExtra(Intent.EXTRA_TEXT, t), "Share " + m.name).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } }
                TextAction("Delete", danger = true) { scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.modSet(hub, m.id, delete = true) } }; load() } }
            }
        }
        }
        problems.forEach { Txt(it, T.small, color = MaterialTheme.colorScheme.primary) }
        Spacer(Modifier.height(8.dp))
        TextAction("Add a mod file…") { file.launch("*/*") }
        Field(paste, { paste = it }, "Or paste a mod here", singleLine = false)
        if (paste.isNotBlank()) TextAction("Add pasted mod") { confirm = paste }
        confirm?.let { text ->
            val head = Regex("^---\\n([\\s\\S]*?)\\n---").find(text.replace("\r\n", "\n"))?.groupValues?.get(1).orEmpty()
            fun f(k: String) = Regex("^$k:\\s*(.*)$", RegexOption.MULTILINE).find(head)?.groupValues?.get(1).orEmpty()
            androidx.compose.material3.AlertDialog(onDismissRequest = { confirm = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
                title = { Txt("Add “${f("name").ifBlank { "this mod" }}”?", T.h2) },
                text = { Txt(f("description") + (if (f("author").isNotBlank()) "\nBy " + f("author") else "") + (if (text.contains("=== js ===")) "\n\nIt contains code that runs in the computer app with Hearth's own access. " else "\n\n") + "Only add mods from people you trust. It is added switched off; you switch it on yourself.", T.body) },
                confirmButton = { TextAction("Add") { val t = text; confirm = null; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.modImport(hub, t) } }.onSuccess { paste = ""; load() }.onFailure { err = it.message ?: "Not a mod file." } } } },
                dismissButton = { TextAction("Cancel") { confirm = null } })
        }
        editing?.let { (m, text0) ->
            var text by remember(m.id) { mutableStateOf(text0) }
            androidx.compose.material3.AlertDialog(onDismissRequest = { editing = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
                title = { Txt("Edit “${m.name}”", T.h2) },
                text = { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Field(text, { text = it }, "The mod file", singleLine = false, mono = true, modifier = Modifier.heightIn(max = 320.dp))
                    if (editErr.isNotBlank()) Txt(editErr, T.small, color = MaterialTheme.colorScheme.primary)
                    Field(editAsk, { editAsk = it }, "Or tell the mod maker what to change")
                    if (editAsk.isNotBlank()) TextAction("Ask the mod maker") { makerInput = "Change the mod “${m.name}” (${m.id}.hearthmod): " + editAsk.trim(); editing = null }
                } },
                confirmButton = { TextAction("Save") { val t = text; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.modSave(hub, m.id, t) } }.onSuccess { editing = null; load() }.onFailure { editErr = it.message ?: "Could not save." } } } },
                dismissButton = { TextAction("Cancel") { editing = null } })
        }
        Spacer(Modifier.height(16.dp))
        ModMaker(hub, makerInput, { makerInput = it }) { load() }
    }
}

/** The AI that writes mods: a small conversation. Its chats are not in your list of chats. */
@Composable
private fun ModMaker(hub: Machine, input: String, setInput: (String) -> Unit, changed: () -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var sid by remember { mutableStateOf(c.getSharedPreferences("phonemods", Context.MODE_PRIVATE).getString("chat", "") ?: "") }
    val log = remember { mutableStateListOf<Pair<Boolean, String>>() }
    var busy by remember { mutableStateOf(false) }
    var status by remember { mutableStateOf("") }
    Label("Mod maker (AI)"); Spacer(Modifier.height(4.dp))
    Txt("Say what you want changed: “make the accent blue”, “bigger text”. It writes a mod; you can switch it off any time.", T.small, muted = true)
    Spacer(Modifier.height(8.dp))
    Column(Modifier.fillMaxWidth().heightIn(max = 240.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        log.forEach { (me, t) -> Txt(t, T.body.copy(fontWeight = if (me) FontWeight.SemiBold else FontWeight.Normal), muted = !me) }
        if (busy) Txt(status.ifBlank { "Working…" }, T.small, muted = true)
    }
    Field(input, setInput, "What should change?", singleLine = false)
    ActionRow {
        TextAction(if (busy) "Working…" else "Send") {
            val text = input.trim(); if (text.isEmpty() || busy) return@TextAction
            setInput(""); log.add(true to text); busy = true; status = "Working…"
            scope.launch {
                var reply = ""
                runCatching { withContext(Dispatchers.IO) {
                    Relay.send(hub, sid, text, "acceptEdits", kind = if (sid.isEmpty()) "mod" else null) { ty, tx, e ->
                        when (ty) { "session" -> if (tx.isNotEmpty()) { sid = tx; c.getSharedPreferences("phonemods", Context.MODE_PRIVATE).edit().putString("chat", tx).apply() }
                            "delta" -> { reply += tx; status = "Writing…" }; "tool" -> status = if (tx.startsWith("Write") || tx.startsWith("Edit")) "Writing the mod…" else "Looking at the app…"
                            "done" -> if (e && tx.isNotBlank()) reply = tx }
                    } } }.onFailure { reply = it.message ?: "It did not go through." }
                if (reply.isNotBlank()) log.add(false to reply.trim())
                busy = false; changed()
            }
        }
        if (sid.isNotEmpty() && !busy) TextAction("New conversation") { sid = ""; log.clear(); c.getSharedPreferences("phonemods", Context.MODE_PRIVATE).edit().remove("chat").apply() }
    }
}
