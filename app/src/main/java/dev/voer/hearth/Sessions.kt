package dev.voer.hearth

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.unit.sp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.Color
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.animation.core.tween
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloat
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.togetherWith
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

@Composable
fun Field(value: String, onChange: (String) -> Unit, hint: String, mono: Boolean = false, number: Boolean = false, singleLine: Boolean = true, modifier: Modifier = Modifier, bare: Boolean = false, selectAll: Boolean = false) {
    val cs = MaterialTheme.colorScheme
    var focused by remember { mutableStateOf(false) }   // Material 3 outlined field: the line turns primary and thicker while you type
    val fieldShape = RoundedCornerShape(if (Fx.m3) 4.dp else 16.dp)
    Box(if (bare) modifier.fillMaxWidth().padding(vertical = 10.dp) else if (Fx.m3) modifier.fillMaxWidth().clip(fieldShape).border(if (focused) 2.dp else 1.dp, if (focused) cs.primary else cs.outlineVariant, fieldShape).padding(horizontal = 16.dp, vertical = 14.dp)
        else modifier.fillMaxWidth().clip(fieldShape).background(cs.surfaceVariant).border(1.dp, cs.outlineVariant, fieldShape).padding(14.dp)) {
        if (value.isEmpty()) Txt(hint, T.body, muted = true)
        if (selectAll) {   // opens with the whole text selected and the keyboard up, so typing replaces it
            var tv by remember { mutableStateOf(androidx.compose.ui.text.input.TextFieldValue(value, androidx.compose.ui.text.TextRange(0, value.length))) }
            val fr = remember { androidx.compose.ui.focus.FocusRequester() }
            LaunchedEffect(Unit) { runCatching { fr.requestFocus() } }
            BasicTextField(tv, { tv = it; onChange(it.text) }, singleLine = singleLine, maxLines = if (singleLine) 1 else 6, cursorBrush = SolidColor(cs.primary),
                textStyle = T.body.copy(color = cs.onSurface), modifier = Modifier.fillMaxWidth().focusRequester(fr).onFocusChanged { focused = it.isFocused })
        } else
        BasicTextField(value, onChange, singleLine = singleLine, maxLines = if (singleLine) 1 else 6, cursorBrush = SolidColor(cs.primary),
            keyboardOptions = KeyboardOptions(keyboardType = if (number) KeyboardType.Number else KeyboardType.Text),
            textStyle = T.body.copy(color = cs.onSurface, fontFamily = if (mono) FontFamily.Monospace else FontFamily.Default),
            modifier = Modifier.fillMaxWidth().onFocusChanged { focused = it.isFocused })
    }
}

private fun short(p: String) = p.trimEnd('/').split('/').takeLast(2).joinToString("/")
private fun folder(p: String) = p.trimEnd('/').substringAfterLast('/').ifEmpty { "Other" }

// ───────────────────────── markdown ─────────────────────────

private fun inline(s: String, code: androidx.compose.ui.graphics.Color, bg: androidx.compose.ui.graphics.Color): AnnotatedString = buildAnnotatedString {
    val re = Regex("(`[^`\\n]+`)|(\\*\\*[^*\\n]+\\*\\*)")
    var last = 0
    for (m in re.findAll(s)) {
        append(s.substring(last, m.range.first))
        val t = m.value
        if (t.startsWith("**")) withStyle(SpanStyle(fontWeight = FontWeight.Bold)) { append(t.substring(2, t.length - 2)) }
        else withStyle(SpanStyle(fontFamily = FontFamily.Monospace, background = bg, color = code)) { append(t.substring(1, t.length - 1)) }
        last = m.range.last + 1
    }
    append(s.substring(last))
}

@Composable
fun MarkdownText(text: String) {
    val cs = MaterialTheme.colorScheme
    val parts = remember(text) {
        val out = ArrayList<Pair<Boolean, String>>()  // (isCode, text)
        var code = false
        val cur = StringBuilder()
        for (line in text.lines()) {
            if (line.trimStart().startsWith("```")) { if (cur.isNotEmpty() || code) out += code to cur.toString().trimEnd('\n'); cur.clear(); code = !code; continue }
            cur.append(line).append('\n')
        }
        if (cur.isNotEmpty()) out += code to cur.toString().trimEnd('\n')
        out
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        parts.forEach { (isCode, body) ->
            if (isCode) {
                val dk = cs.background.luminance() < .5f
                Box(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (dk) Color(0xFF141312) else Color(0xFF2A2823))
                    .horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 10.dp)) { Txt(body, T.small.copy(fontFamily = FontFamily.Monospace, lineHeight = 18.sp), color = if (dk) Color(0xFFE9E6DD) else Color(0xFFF1EEE6)) }
            } else body.split(Regex("\\n\\s*\\n")).filter { it.isNotBlank() }.forEach { para ->
                val lines = para.lines()
                Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    val tableAt = (0 until lines.size - 1).firstOrNull { i -> lines[i].contains('|') && isTableRule(lines[i + 1]) } ?: -1
                    val tableEnd = if (tableAt < 0) -1 else (tableAt + 2 until lines.size).firstOrNull { !lines[it].contains('|') } ?: lines.size
                    lines.forEachIndexed { li, l ->
                        val t = l.trimEnd()
                        when {
                            li == tableAt -> MdTable(listOf(cells(t)) + lines.subList(tableAt + 2, tableEnd).map { cells(it) })
                            tableAt in 0 until li && li < tableEnd -> {}
                            Regex("^\\s*([-*_])\\s*(\\1\\s*){2,}$").matches(t) -> Box(Modifier.fillMaxWidth().padding(vertical = 6.dp).height(1.dp).background(cs.outlineVariant))
                            t.trimStart().startsWith(">") -> Row(Modifier.height(androidx.compose.foundation.layout.IntrinsicSize.Min)) {
                                Box(Modifier.width(3.dp).fillMaxHeight().clip(RoundedCornerShape(2.dp)).background(cs.outline))
                                Spacer(Modifier.width(10.dp))
                                Text(inline(t.trimStart().trimStart('>').trim(), cs.primary, cs.surfaceVariant), style = T.body, color = cs.onSurfaceVariant)
                            }
                            t.startsWith("#") -> Txt(t.trimStart('#').trim(), T.h2)
                            Regex("^\\s*([-*+]|\\d+[.)])\\s+.*").matches(t) -> Row(Modifier.padding(start = (((t.length - t.trimStart().length) / 2).coerceAtMost(3) * 14).dp)) {
                                Txt(if (t.trimStart()[0].isDigit()) t.trimStart().substringBefore(' ') + " " else "•  ", T.body, muted = true)
                                Text(inline(t.trimStart().substringAfter(' '), cs.primary, cs.surfaceVariant), style = T.body, color = cs.onSurface)
                            }
                            else -> Text(inline(t, cs.primary, cs.surfaceVariant), style = T.body, color = cs.onSurface)
                        }
                    }
                }
            }
        }
    }
}

private fun isTableRule(l: String) = l.contains('-') && l.contains('|') && l.all { it in "|-: \t" }
private fun cells(l: String) = l.trim().removePrefix("|").removeSuffix("|").split('|').map { it.trim() }

/** A Markdown table: up to three columns share the width, more columns scroll sideways. */
@Composable
private fun MdTable(rows: List<List<String>>) {
    val cs = MaterialTheme.colorScheme
    val n = rows.maxOf { it.size }.coerceAtLeast(1); val wide = n > 3
    val box = Modifier.clip(RoundedCornerShape(12.dp)).border(1.dp, cs.outlineVariant, RoundedCornerShape(12.dp))
    Column(if (wide) Modifier.horizontalScroll(rememberScrollState()).then(box) else Modifier.fillMaxWidth().then(box)) {
        rows.forEachIndexed { i, row ->
            if (i > 0) Box((if (wide) Modifier.width((n * 132).dp) else Modifier.fillMaxWidth()).height(1.dp).background(cs.outlineVariant))
            Row(if (i == 0) Modifier.background(cs.surfaceVariant) else Modifier) {
                for (k in 0 until n) Text(inline(row.getOrElse(k) { "" }, cs.primary, cs.surfaceVariant), style = T.small.copy(fontSize = 14.sp, lineHeight = 19.sp, fontWeight = if (i == 0) FontWeight.SemiBold else FontWeight.Normal), color = cs.onSurface,
                    modifier = (if (wide) Modifier.width(132.dp) else Modifier.weight(1f)).padding(horizontal = 12.dp, vertical = 8.dp))
            }
        }
    }
}

/** Under a message: its time and a small Copy button for the whole message (press and hold on the text to select part of it). */
@Composable
private fun MsgFoot(ts: Long, text: String, modifier: Modifier = Modifier) {
    val c = LocalContext.current
    Row(modifier, verticalAlignment = Alignment.CenterVertically) {
        if (ts > 0) Txt(clock(ts), T.small.copy(fontSize = 12.sp), muted = true)
        if (text.isNotBlank()) IconAction("copy", "Copy message", Alignment.Center, 32.dp) {
            (c.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("Hearth", text))
            Toast.makeText(c, "Copied", Toast.LENGTH_SHORT).show()
        }
    }
}

/** Claude's plan before it builds: read it, then approve it (Claude starts working) or just reply to change it. */
@Composable
private fun PlanCard(plan: String, active: Boolean, onApprove: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(18.dp)).background(cs.surfaceVariant).border(1.dp, cs.outline, RoundedCornerShape(18.dp)).padding(16.dp)) {
        Txt(if (active) "PLAN READY FOR YOUR OK" else "PLAN", T.small.copy(fontWeight = FontWeight.SemiBold, letterSpacing = 1.sp), color = cs.primary)
        Spacer(Modifier.height(8.dp))
        MarkdownText(plan)
        if (active) {
            Spacer(Modifier.height(14.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Button(onClick = onApprove) { Text("Approve and build") }
                Txt("or reply below to change it", T.small, muted = true)
            }
        }
    }
}

@Composable
private fun ToolCard(name: String, detail: String, result: String?, err: Boolean, at: Long = 0) {
    var open by remember { mutableStateOf(false) }
    val cs = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(cs.surfaceVariant).border(1.dp, cs.outline, RoundedCornerShape(12.dp))
        .clickable { open = !open }.padding(horizontal = 12.dp, vertical = 9.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Txt(name.ifEmpty { "Tool" }, T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.primary)
            Spacer(Modifier.width(10.dp))
            Text(detail, style = T.small.copy(fontFamily = FontFamily.Monospace), color = cs.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Spacer(Modifier.width(8.dp))
            if (at > 0) { Txt(clock(at), T.small.copy(fontSize = 12.sp), muted = true); Spacer(Modifier.width(8.dp)) }
            Txt(if (result == null) "…" else if (err) "✗" else "✓", T.small, color = if (err) cs.error else cs.onSurfaceVariant)
        }
        if (open) {
            if (detail.isNotEmpty()) { Spacer(Modifier.height(6.dp)); Txt(detail, T.small.copy(fontFamily = FontFamily.Monospace)) }
            if (!result.isNullOrEmpty()) { Spacer(Modifier.height(6.dp)); Txt(result.take(1500), T.small.copy(fontFamily = FontFamily.Monospace), muted = true) }
        }
    }
}

// ───────────────────────── navigation ─────────────────────────

private sealed interface View {
    data object Home : View
    data object New : View
    data class Chat(val m: Machine, val s: Sess, val voice: Boolean = false) : View
}

@Composable
fun SessionsScreen() {
    val c = LocalContext.current
    var machines by remember(Ui.machinesRev) { mutableStateOf(Store.machines(c)) }
    var view by remember { mutableStateOf<View>(View.Home) }
    // the shared chats of friends: kept on your own server too, so every device of yours has the same ones
    var guests by remember { mutableStateOf(Shares.guests(c)) }
    var joinOpen by remember { mutableStateOf(false) }
    LaunchedEffect(Ui.machinesRev) { while (true) { machines.firstOrNull { it.secure }?.let { m -> runCatching { withContext(Dispatchers.IO) { Shares.sync(c, m) } } }; val before = guests; guests = Shares.guests(c); if (before.map { it.share + it.token } != guests.map { it.share + it.token }) CallService.sync(c); pollDelay(15_000) } }
    LaunchedEffect(Ui.shareRev) { if (Ui.pendingJoin != null) joinOpen = true }
    if (joinOpen) JoinDialog(Ui.pendingJoin ?: "", { joinOpen = false; Ui.pendingJoin = null }) { g -> joinOpen = false; Ui.pendingJoin = null; guests = Shares.guests(c); view = View.Home; CallService.sync(c) }
    LaunchedEffect(Ui.startNew) { if (Ui.startNew) { Ui.startNew = false; view = View.New } }
    val po = Ui.pendingOpen
    LaunchedEffect(po) {
        if (po != null) {
            (Store.machines(c) + Shares.guests(c)).firstOrNull { it.host == po.host }?.let { view = View.Chat(it, Sess(po.session, po.title, po.cwd, 0, true), po.voice) }   // chatOpen now: the dock is gone before the chat is drawn
            Ui.pendingOpen = null
        }
    }
    val v = view
    androidx.compose.runtime.SideEffect { Ui.hasMachines = machines.isNotEmpty() && v is View.Home }
    BackHandler(v !is View.Home) { view = View.Home }
    androidx.compose.animation.AnimatedContent(v, label = "screen", transitionSpec = {   // a screen slides in from the side when you go deeper and back out when you return
        if (!Fx.motion) androidx.compose.animation.EnterTransition.None togetherWith androidx.compose.animation.ExitTransition.None
        else if (Fx.m3) { val deeper = targetState !is View.Home   // expressive: the new screen grows up out of the list, the list sinks back behind it
            if (deeper) (androidx.compose.animation.slideInVertically(Spr.move()) { it / 6 } + androidx.compose.animation.scaleIn(Spr.move(), initialScale = .92f) + androidx.compose.animation.fadeIn(Spr.fade())) togetherWith
                (androidx.compose.animation.scaleOut(Spr.move(), targetScale = .94f) + androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(160)))
            else (androidx.compose.animation.scaleIn(Spr.move(), initialScale = .94f) + androidx.compose.animation.fadeIn(Spr.fade())) togetherWith
                (androidx.compose.animation.slideOutVertically(Spr.move()) { it / 6 } + androidx.compose.animation.scaleOut(Spr.move(), targetScale = .92f) + androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(180))) }
        else if (targetState !is View.Home) (androidx.compose.animation.slideInHorizontally(tween(280)) { it / 5 } + androidx.compose.animation.fadeIn(tween(280))) togetherWith (androidx.compose.animation.slideOutHorizontally(tween(280)) { -it / 8 } + androidx.compose.animation.fadeOut(tween(200)))
        else (androidx.compose.animation.slideInHorizontally(tween(280)) { -it / 8 } + androidx.compose.animation.fadeIn(tween(280))) togetherWith (androidx.compose.animation.slideOutHorizontally(tween(280)) { it / 5 } + androidx.compose.animation.fadeOut(tween(200)))
    }) { v ->
    when (v) {
        is View.Home -> Home(machines, guests, { machines = it; Store.saveMachines(c, it); CallService.sync(c) }, { view = View.New }, { m -> view = View.Chat(m, Sess("", "New talk", "", 0, false, kind = "talk")) }, { joinOpen = true }) { m, s -> view = View.Chat(m, s) }
        is View.New -> NewSession(machines, { view = View.Home }) { m, path, kind, asRoot -> view = View.Chat(m, Sess("", if (kind == "talk") "New talk" else "New session", path, 0, false, kind = kind, root = asRoot)) }
        is View.Chat -> Chat(v.m, v.s, v.voice, onClear = { view = View.Chat(v.m, Sess("", "New session", v.s.cwd, 0, false, kind = v.s.kind, root = v.s.root)) }) { view = View.Home }
    }
    }
}

@Composable
private fun Home(machines: List<Machine>, guests: List<Machine>, save: (List<Machine>) -> Unit, newSession: () -> Unit, talk: (Machine) -> Unit, join: () -> Unit, open: (Machine, Sess) -> Unit) {
    val c = LocalContext.current
    // the last known lists show at once (also when you come back from a chat or open the app); the fresh ones replace them
    val lists = remember { mutableStateMapOf<String, List<Sess>?>().apply { putAll(SessCache.all(c)) } }
    val errs = remember { mutableStateMapOf<String, String>() }
    val now by tick()
    val current by rememberUpdatedState(machines)
    LaunchedEffect(Unit) {
        while (true) {  // a computer whose IP address changed is found again by name
            val f = withContext(Dispatchers.IO) { Relay.discover(c) }
            val moved = current.map { mm -> if (mm.secure) mm else f.firstOrNull { it.name == mm.name && it.host != mm.host }?.let { mm.copy(host = it.host, port = it.port) } ?: mm }
            if (moved != current) save(moved)
            pollDelay(30_000)
        }
    }
    var refreshing by remember { mutableStateOf(false) }
    var refreshTick by remember { mutableIntStateOf(0) }
    LaunchedEffect(machines, guests, refreshTick) {
        while (true) {
            // every computer is asked at the same time and shows up as soon as it answers; a computer that is off must not hold the others back
            (machines + guests).map { mm -> launch { val k = mm.host + "|" + mm.token.take(8); runCatching { withContext(Dispatchers.IO) { Relay.sessions(mm) } }.onSuccess { SessCache.put(c, k, it) }.onSuccess { errs.remove(k) }.onFailure { errs[k] = friendlyError(it, mm.name).replace(" Your message is back in the box.", "").replace(" Your message is back in the box: try again in a moment.", " Try again in a moment.").replace(" Your message is back in the box: try again.", "") }
                .fold({ lists[k] = it }, { e -> if ((e is ApiException && e.code in listOf(401, 403, 404)) || !lists.containsKey(k)) lists[k] = null }) } }.forEach { it.join() }   // no connection: the last known list stays, so you can still read
            (machines.firstOrNull { it.secure } ?: machines.firstOrNull())?.let { hm ->   // pins and names live on the server, so the phone and the computer agree
                runCatching { withContext(Dispatchers.IO) {
                    val t = Relay.chatTags(hm)
                    if (!Store.tagsSynced(c)) { Store.localTags(c).forEach { (id, v) -> if (!t.has(id)) Relay.setChatTag(hm, id, v.first.takeIf { it }, v.second.takeIf { it.isNotBlank() }) }; Store.markTagsSynced(c); Relay.chatTags(hm) } else t
                } }.onSuccess { t -> if (System.currentTimeMillis() - Ui.tagPushAt > 8_000 && Store.replaceTags(c, t)) Ui.chatPrefsRev++ }   // the server is the truth: a pin removed elsewhere goes here too
            }
            pollDelay(12_000)
        }
    }
    var query by remember { mutableStateOf("") }
    var hits by remember { mutableStateOf<List<Triple<Machine, Sess, String>>>(emptyList()) }
    LaunchedEffect(query) {   // words inside the chats are looked for a moment after you stop typing
        hits = emptyList()
        val q = query.trim()
        if (q.length >= 2) { delay(450); hits = machines.flatMap { mm -> runCatching { withContext(Dispatchers.IO) { Relay.search(mm, q) } }.getOrDefault(emptyList()).map { Triple(mm, it.first, it.second) } }.distinctBy { it.second.id }.take(20) }
    }
    var onlyWorking by remember { mutableStateOf(false) }
    var onlyShared by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    var delChat by remember { mutableStateOf<Pair<Machine, Sess>?>(null) }
    var actChat by remember { mutableStateOf<Pair<Machine, Sess>?>(null) }
    var renChat by remember { mutableStateOf<Sess?>(null) }
    val prefsRev = Ui.chatPrefsRev
    fun pushTag(id: String, pin: Boolean?, name: String?) { Ui.tagPushAt = System.currentTimeMillis(); (machines.firstOrNull { it.secure } ?: machines.firstOrNull())?.let { hm -> scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.setChatTag(hm, id, pin, name) } } } } }
    fun setPin(id: String, v: Boolean) { Store.setPinned(c, id, v); pushTag(id, v, null); Ui.chatPrefsRev++; Toast.makeText(c, if (v) "Pinned" else "Unpinned", Toast.LENGTH_SHORT).show() }
    var delErr by remember { mutableStateOf<String?>(null) }   // shared chats are kept apart: not in the normal list, but under their own chip
    Box(Modifier.fillMaxSize()) {
    @OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
    androidx.compose.material3.pulltorefresh.PullToRefreshBox(isRefreshing = refreshing, onRefresh = { refreshTick++; refreshing = true; scope.launch { delay(900); refreshing = false } }, modifier = Modifier.fillMaxSize()) {
    Screen {
        Header("Chats") {
            if (machines.isNotEmpty()) Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(48.dp).clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.surfaceVariant).border(1.dp, MaterialTheme.colorScheme.outline, RoundedCornerShape(50))
                    .clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "Talk") { talk(machines.firstOrNull { it.secure } ?: machines.first()) }, contentAlignment = Alignment.Center) { Glyph("mic", 22.dp) }
                if (!Fx.m3) Box(Modifier.size(48.dp).tourTarget("new").clip(RoundedCornerShape(50)).background(MaterialTheme.colorScheme.primary).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "New chat") { newSession() }, contentAlignment = Alignment.Center) {
                    Glyph("plus", 24.dp, MaterialTheme.colorScheme.onPrimary)
                }
            }
        }
        if (machines.isEmpty()) {
            Card {
                Txt("Connect a computer", T.h2)
                Spacer(Modifier.height(6.dp))
                Txt("Put the phone on the same Wi-Fi as your computer and open Hearth there. Or use the address and code of your server.", T.small, muted = true)
                Spacer(Modifier.height(10.dp))
                FindComputers(flat = true) { list -> Store.setCallMe(c, true); save(list) }
                Spacer(Modifier.height(10.dp))
                AddComputerInline(machines) { save(it); if (machines.isEmpty()) Store.setCallMe(c, true) }
            }
            return@Screen
        }
        Field(query, { query = it }, "Search chats")
        actChat?.let { (mm, sx) ->
            val own = !(mm.guest || sx.shared > 0); val isPinned = Store.pinned(c, sx.id)
            androidx.compose.material3.AlertDialog(onDismissRequest = { actChat = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
                title = { androidx.compose.foundation.text.selection.DisableSelection { Text(Store.chatName(c, sx.id).ifBlank { sx.title }, style = T.h2, maxLines = 2, overflow = TextOverflow.Ellipsis) } },
                text = { androidx.compose.foundation.text.selection.DisableSelection { Column {
                    TextAction(if (isPinned) "Unpin" else "Pin") { setPin(sx.id, !isPinned); actChat = null }
                    TextAction("Rename") { renChat = sx; actChat = null }
                    if (own) TextAction("Delete") { delChat = mm to sx; actChat = null }
                } } },
                confirmButton = { TextAction("Close") { actChat = null } })
        }
        renChat?.let { sx ->
            var nm by remember(sx.id) { mutableStateOf(Store.chatName(c, sx.id).ifBlank { sx.title }) }
            androidx.compose.material3.AlertDialog(onDismissRequest = { renChat = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
                title = { Txt("Rename chat", T.h2) },
                text = { Column { Field(nm, { nm = it }, "Name", selectAll = true); Spacer(Modifier.height(6.dp)); Txt("Only changes the name on this phone. Leave it empty to use the original name.", T.small, muted = true) } },
                confirmButton = { TextAction("Save") { Store.setChatName(c, sx.id, nm); pushTag(sx.id, null, nm); Ui.chatPrefsRev++; renChat = null } },
                dismissButton = { TextAction("Cancel") { renChat = null } })
        }
        delChat?.let { (mm, sx) -> androidx.compose.material3.AlertDialog(onDismissRequest = { delChat = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
            title = { Txt("Delete this chat?", T.h2) }, text = { androidx.compose.foundation.text.selection.DisableSelection { Txt("\"${sx.title}\" goes to the trash on the server for 30 days.", T.body) } },
            confirmButton = { TextAction("Delete") { delChat = null; scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(mm, "/sessions/${sx.id}/delete", JSONObject()) } }.onSuccess { val k = mm.host + "|" + mm.token.take(8); lists[k] = lists[k]?.filter { it.id != sx.id } }.onFailure { delErr = it.message ?: "Couldn't delete it" } } } },
            dismissButton = { TextAction("Cancel") { delChat = null } }) }
        delErr?.let { Txt(it, T.small, color = MaterialTheme.colorScheme.error) }
        ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { Chip("All", !onlyWorking && !onlyShared) { onlyWorking = false; onlyShared = false }; Chip("Working", onlyWorking) { onlyWorking = true; onlyShared = false }; Chip("Shared", onlyShared) { onlyShared = true; onlyWorking = false } }
        fun key(mm: Machine) = mm.host + "|" + mm.token.take(8)
        val offline = machines.filter { errs.containsKey(key(it)) }
        // a computer that is off is normal: one quiet line; only the server (which holds every chat) gets the full explanation and a restart button
        val offPcs = offline.filter { !it.secure }; val offSrv = offline.filter { it.secure }
        if (offPcs.isNotEmpty()) Txt("Offline: " + offPcs.joinToString { it.name }, T.small, muted = true)
        if (offSrv.isNotEmpty()) Txt(offSrv.joinToString { it.name } + " can't load chats right now" + (offSrv.mapNotNull { errs[key(it)] }.firstOrNull()?.let { " ($it)" } ?: "") + ". It tries again on its own, and a stuck server restarts itself within a couple of minutes.", T.small, muted = true)
        if (offline.isNotEmpty()) { val srv = offline.firstOrNull { it.secure }; if (srv != null) { TextAction("Restart ${srv.name}") { scope.launch { delErr = (Updates.restartServer(srv, false) ?: "Restarting… it is back in a few seconds.") } } } }
        // the server holds every chat, so its list is the list (same as on the desktop app); other computers only fill in what it lacks
        val hub = machines.firstOrNull { it.secure && lists[key(it)] != null }
        val all = (machines + guests).flatMap { mm -> (lists[key(mm)] ?: emptyList()).map { mm to it } }
            .groupBy { (mm, s) -> if (mm.guest) mm.share + ":" + s.id else s.id }.values.map { g ->
                g.firstOrNull { (mm, _) -> mm === hub } ?: g.reduce { a, b -> if (a.second.running != b.second.running) (if (a.second.running) a else b) else if (b.second.mtime > a.second.mtime + 2500) b else a }
            }.sortedByDescending { (_, s) -> s.mtime }
            .map { (mm, s) -> mm to (Store.chatName(c, s.id).takeIf { it.isNotBlank() }?.let { n -> s.copy(title = n) } ?: s) }
            .filter { (mm, s) -> (if (onlyShared) (mm.guest || s.shared > 0) else onlyWorking || !(mm.guest || s.shared > 0)) && (!onlyWorking || s.running || s.busy) && (query.isBlank() || (s.title + " " + folder(s.cwd)).contains(query.trim(), ignoreCase = true)) }
        if (all.isEmpty() && lists.size < machines.size + guests.size && query.isBlank()) { Skeleton(76.dp); Skeleton(76.dp); Skeleton(76.dp) }   // the list has its shape while it loads
        if (all.isEmpty() && hits.isEmpty() && offline.size < machines.size && lists.size == machines.size + guests.size) EmptyState(if (query.isNotBlank()) "No chat matches" else if (onlyWorking) "Nothing is running" else if (onlyShared) "No shared chats yet" else "No chats yet", if (query.isNotBlank() || onlyWorking || onlyShared) null else "Tap the plus to start one.")
        if (onlyShared && query.isBlank()) androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterStart) { TextAction("Join a shared chat") { join() } }
        if (hits.isNotEmpty()) { Label("In messages"); hits.forEach { (mm, s, snip) -> Card(Modifier.pressable { open(mm, s) }) { androidx.compose.foundation.text.selection.DisableSelection { Txt(Store.chatName(c, s.id).ifBlank { s.title }, T.body.copy(fontWeight = FontWeight.SemiBold)); Spacer(Modifier.height(2.dp)); Txt(snip, T.small, muted = true) } } } }
        // same as the desktop: "Pinned" on top, then Today / Yesterday / This week / Older
        val pinnedPart = all.filter { (_, s) -> prefsRev >= 0 && Store.pinned(c, s.id) }
        val restPart = all.filter { (_, s) -> !(prefsRev >= 0 && Store.pinned(c, s.id)) }.take(60)
        val day0 = java.util.Calendar.getInstance().apply { set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0); set(java.util.Calendar.MILLISECOND, 0) }.timeInMillis
        fun dayHead(t: Long) = if (t >= day0) "Today" else if (t >= day0 - 86_400_000L) "Yesterday" else if (t >= day0 - 6 * 86_400_000L) "This week" else "Older"
        val heads = query.isBlank()
        var lastHead = ""
        (pinnedPart + restPart).forEachIndexed { i, (mm, s) -> val isPinned = i < pinnedPart.size
            val hd = if (isPinned) "Pinned" else dayHead(s.mtime)
            if (heads && hd != lastHead) { lastHead = hd; androidx.compose.runtime.key("head:" + hd) { Label(hd, Modifier.padding(start = 6.dp, top = if (i == 0) 2.dp else 10.dp)) } }
            androidx.compose.runtime.key(if (mm.guest) mm.share + ":" + s.id else s.id) { Box((if (i == 0) Modifier.tourTarget("list") else Modifier).glide()) { val own = !(mm.guest || s.shared > 0)
            SwipeRow(   // Material 3: swipe right to pin, left to delete (it still asks first)
                start = SwipeAction("pin", if (isPinned) "Unpin" else "Pin", { MaterialTheme.colorScheme.secondaryContainer }, { MaterialTheme.colorScheme.onSecondaryContainer }) { setPin(s.id, !isPinned) },
                end = if (own) SwipeAction("trash", "Delete", { MaterialTheme.colorScheme.errorContainer }, { MaterialTheme.colorScheme.onErrorContainer }) { delChat = mm to s } else null,
                shape = RoundedCornerShape(20.dp)) { SessionCard(s, if (mm.guest) "shared by " + mm.label else if (s.shared > 0) (if (s.shared > 0) "shared with ${s.shared}" else "shared") else s.elsewhere.ifBlank { null }?.let { "only on $it" }, now, onLong = { actChat = mm to s }, pinned = isPinned) { open(mm, s) } } } } }
    }
    }
    }
}

@Composable
private fun SessionCard(s: Sess, machine: String?, now: Long, onLong: (() -> Unit)? = null, pinned: Boolean = false, onClick: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    val working = s.running || s.busy
    val dark = cs.background.luminance() < .5f
    val shape = RoundedCornerShape(20.dp)
    Row(Modifier.fillMaxWidth().pressable(onLong, shape = shape, onClick = onClick).panel(shape).padding(14.dp), verticalAlignment = Alignment.CenterVertically) { androidx.compose.foundation.text.selection.DisableSelection {   // a long press here is for deleting, not for selecting text
        val name = if (s.kind == "talk") "Talk" else folder(s.cwd)
        val tint = if (systemColors()) cs.primary else listOf(Color(0xFFB04D2A), Color(0xFF3A86E8), Color(0xFF2E9A4E), Color(0xFF8E3FA8), Color(0xFF5E7A92), Color(0xFFB8821F))[Math.floorMod(name.lowercase().hashCode(), 6)]   // every project has its own color, so the list reads at a glance
        Box(Modifier.size(44.dp).clip(RoundedCornerShape(14.dp)).background(tint.copy(alpha = .16f)), contentAlignment = Alignment.Center) {
            Txt(name.take(1).uppercase(), T.title.copy(fontSize = 20.sp), color = tint)
        }
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (pinned) { Glyph("pin", 14.dp, cs.primary.copy(alpha = .75f), desc = "Pinned"); Spacer(Modifier.width(6.dp)) }
                Text(s.title, style = T.body.copy(fontSize = 16.sp, fontWeight = FontWeight.SemiBold), color = cs.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (working) { Box(Modifier.size(6.dp).clip(RoundedCornerShape(50)).background(cs.primary)); Spacer(Modifier.width(6.dp)) }
                Txt(listOfNotNull(if (working) "Working" else if (s.interrupted) "Interrupted, tap to see your message" else null, name, machine, if (working) null else age(now - s.mtime)).joinToString(" · "),
                    T.small.copy(fontSize = 12.sp, fontWeight = if (working) FontWeight.SemiBold else FontWeight.Normal), muted = !working, color = if (working) cs.primary else Color.Unspecified)
            }
        }
    }
    }
}

@Composable
internal fun AddComputer(suggest: Machine?, flat: Boolean = false, scan: Boolean = true, done: (Machine?) -> Unit) {
    val scope = rememberCoroutineScope()
    var name by remember { mutableStateOf("") }
    var host by remember { mutableStateOf(suggest?.host ?: "") }
    var tok by remember { mutableStateOf("") }
    var err by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    Card(flat = flat) {
        Label("Add a computer or server")
        Spacer(Modifier.height(6.dp))
        Txt("Scan the QR code from “Connect your phone” on the computer, paste the pairing link, or enter the address and the token or 6-digit code.", T.small, muted = true)
        if (scan) { Spacer(Modifier.height(10.dp)); ScanQrButton() }
        Spacer(Modifier.height(10.dp)); Field(host, { host = it.trim() }, "Pairing link or address")
        Spacer(Modifier.height(8.dp)); Field(tok, { tok = it.trim() }, "Token or 6-digit code", mono = true)
        Spacer(Modifier.height(8.dp)); Field(name, { name = it }, "Name (optional)")
        err?.let { Spacer(Modifier.height(6.dp)); Txt(it, T.small, color = MaterialTheme.colorScheme.primary) }
        Spacer(Modifier.height(12.dp))
        Button(if (busy) "Connecting…" else "Connect", Modifier.fillMaxWidth()) {
            if (busy) return@Button
            busy = true; err = null
            scope.launch {
                val r = withContext(Dispatchers.IO) {
                    runCatching {
                        val m = parseMachine(host, name, tok) ?: throw ApiException(0, "Enter an address first")
                        if (!host.startsWith("hearth://") && !host.startsWith("hearth://") && Regex("\\d{6}").matches(tok)) Relay.pair(m, tok).copy(name = name.ifBlank { m.host })
                        else { Relay.sessions(m); m }   // proves the address and token work before saving
                    }
                }
                r.onSuccess { done(it) }.onFailure { err = if (it is ApiException && it.code == 401) "That token isn't right." else friendlyError(it) }
                busy = false
            }
        }
        TextAction("Cancel") { done(null) }
    }
}

@Composable
private fun AddComputerInline(machines: List<Machine>, onSaved: (List<Machine>) -> Unit) {
    val c = LocalContext.current
    AddComputer(null, flat = true) { r -> if (r != null) { onSaved(machines.filter { !(it.host == r.host && it.port == r.port) } + r); Toast.makeText(c, "Connected to ${r.name}", Toast.LENGTH_SHORT).show() } }
}

/** Everything about which computers and servers this phone talks to lives here, not on the sessions screen. */
@Composable
fun ComputersCard() {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var machines by remember(Ui.machinesRev) { mutableStateOf(Store.machines(c)) }
    var adding by remember { mutableStateOf(false) }
    var manual by remember { mutableStateOf(false) }
    fun commit(l: List<Machine>) { machines = l; Store.saveMachines(c, l); Ui.machinesRev++; CallService.sync(c) }
    Card(Modifier.tourTarget("computers")) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Head("server", "Computers and servers", "The computers and servers this phone talks to. Chats run on whichever you pick. Add one by tapping Connect next to a computer on your Wi-Fi, or with a server address and 6-digit code.", Modifier.weight(1f))
        }
        machines.forEach { mm ->
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Txt(mm.name, T.body); Txt(if (mm.secure) "Server · ${mm.host}" else "Computer · ${mm.host}", T.small, muted = true) }
                androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterEnd) { TextAction("Remove") { commit(machines - mm) } }
            }
        }
        Spacer(Modifier.height(8.dp))
        if (adding) {
            if (!manual) { ScanQrButton(); Spacer(Modifier.height(8.dp)) }
            FindComputers(flat = true) { list ->
                if (machines.isEmpty()) Store.setCallMe(c, true)
                commit(machines.filter { h -> list.none { it.host == h.host } } + list); adding = false
                Toast.makeText(c, "Connected to ${list.first().name}", Toast.LENGTH_SHORT).show()
            }
            Spacer(Modifier.height(8.dp))
            if (manual) AddComputer(null, flat = true) { r ->
                if (r != null) { if (machines.isEmpty()) Store.setCallMe(c, true); commit(machines.filter { !(it.host == r.host && it.port == r.port) } + r); Toast.makeText(c, "Connected to ${r.name}", Toast.LENGTH_SHORT).show(); adding = false }
                manual = false
            } else Row(horizontalArrangement = Arrangement.spacedBy(20.dp)) { TextAction("Enter the address myself") { manual = true }; TextAction("Cancel") { adding = false } }
        } else androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterStart) { TextAction("Add") { adding = true } }
    }
}

/** Your own computers come first; a server is only preselected if it is the only thing connected. */
private fun defaultMachine(machines: List<Machine>, c: android.content.Context): Machine {
    val last = Store.lastMachine(c)
    return machines.firstOrNull { it.host == last && !it.secure } ?: machines.firstOrNull { !it.secure } ?: machines.first()
}

/** Browse the folders of the server, pick one to work in, or make a new one. */
@Composable
private fun FolderBrowser(m: Machine, start: String, onPick: (String) -> Unit, onClose: () -> Unit) {
    val scope = rememberCoroutineScope()
    var cur by remember { mutableStateOf<Relay.Listing?>(null) }
    var err by remember { mutableStateOf<String?>(null) }
    var hidden by remember { mutableStateOf(false) }
    var name by remember { mutableStateOf("") }
    fun load(p: String) { scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.browse(m, p, hidden) } }.onSuccess { cur = it; err = null }.onFailure { err = it.message ?: "Can't open that folder" } } }
    LaunchedEffect(Unit) { load(start) }
    BackHandler { onClose() }
    Screen {
        Header("Pick a folder") { TextAction("Close", onClose) }
        Txt(m.name + (cur?.let { " · " + it.path } ?: ""), T.small.copy(fontFamily = FontFamily.Monospace), muted = true)
        err?.let { Txt(it, T.small, color = MaterialTheme.colorScheme.error) }
        val l = cur
        if (l != null) {
            Button("Work in this folder", Modifier.fillMaxWidth()) { onPick(l.path) }
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.weight(1f)) { Field(name, { name = it }, "New folder name") }
                TextAction("Make") { if (name.isNotBlank()) scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.makeDir(m, l.path, name.trim()) } }.onSuccess { name = ""; load(it) }.onFailure { err = it.message } } }
            }
            ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { Chip("Show hidden folders", hidden) { hidden = !hidden; load(l.path) } }
            if (l.parent != null) Card(Modifier.clickable { load(l.parent) }) { Txt("↑ ..", T.body, muted = true) }
            l.dirs.forEach { d -> Card(Modifier.clickable { load(d.path) }) { Row(verticalAlignment = Alignment.CenterVertically) { Txt(d.name, T.body, modifier = Modifier.weight(1f)); if (d.git) Txt("git", T.small, muted = true) } } }
            if (l.dirs.isEmpty()) Txt("No folders in here.", T.small, muted = true)
        } else if (err == null) Loading()
    }
}

@Composable
private fun NewSession(machines: List<Machine>, back: () -> Unit, start: (Machine, String, String, Boolean) -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var sel by remember { mutableStateOf(defaultMachine(machines, c)) }
    var root by remember { mutableStateOf<String?>(null) }
    var projects by remember { mutableStateOf<List<Project>?>(null) }
    var delProj by remember { mutableStateOf<Project?>(null) }
    var delText by remember { mutableStateOf("") }
    var delMsg by remember { mutableStateOf("") }
    delProj?.let { pr -> androidx.compose.material3.AlertDialog(onDismissRequest = { delProj = null; delText = "" }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Delete project ${pr.name}?", T.h2) },
        text = { androidx.compose.foundation.text.selection.DisableSelection { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { Txt("Its files and all its chats go to the trash on the server for 30 days. Type the project name to confirm.", T.body); Field(delText, { delText = it }, pr.name) } } },
        confirmButton = { TextAction("Delete") {
            if (!delText.trim().equals(pr.name, ignoreCase = true)) { delMsg = "The name did not match. Nothing was deleted."; delProj = null; delText = ""; return@TextAction }
            val mm = sel; delProj = null; delText = ""
            scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(mm, "/projects/delete", JSONObject().put("cwd", pr.path)) } }.onSuccess { projects = projects?.filter { it.path != pr.path }; delMsg = "Deleted ${pr.name}. You can bring it back from the desktop app (trash, 30 days)." }.onFailure { delMsg = it.message ?: "Couldn't delete it" } } } },
        dismissButton = { TextAction("Cancel") { delProj = null; delText = "" } }) }
    var err by remember { mutableStateOf<String?>(null) }
    var name by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var talk by remember { mutableStateOf(false) }
    val m = sel
    LaunchedEffect(m) {
        projects = null; root = null; err = null
        runCatching { withContext(Dispatchers.IO) { Relay.projects(m) } }.onSuccess { root = it.first; projects = it.second }.onFailure { err = it.message ?: "Can't reach ${m.name}" }
    }
    var opts by remember(m) { mutableStateOf<Relay.Options?>(null) }
    var asRoot by remember(m) { mutableStateOf(false) }
    var browse by remember { mutableStateOf(false) }
    LaunchedEffect(m) { opts = if (m.secure) runCatching { withContext(Dispatchers.IO) { Relay.options(m) } }.getOrNull() else null }
    // "Separate branch": the chat works in its own git worktree on a new branch, so several chats can change one project at once
    var separate by remember { mutableStateOf(false) }
    var wtBranch by remember { mutableStateOf("") }
    var wtProj by remember(m) { mutableStateOf<String?>(null) }
    var wtBases by remember(m) { mutableStateOf<Pair<List<String>, String>?>(null) }
    var wtBase by remember(m) { mutableStateOf("") }
    var wtErr by remember(m) { mutableStateOf<String?>(null) }
    fun go(path: String, wt: Boolean = false) {
        Ui.newWorktree = if (wt) JSONObject().apply { if (wtBranch.isNotBlank()) put("branch", wtBranch.trim()); if (wtBase.isNotBlank()) put("base", wtBase) } else null
        if (!m.secure) Store.setLastMachine(c, m.host); start(m, path, "code", asRoot && opts?.root == true)
    }
    /** A project was tapped: straight in, or first pick the branch to start from. */
    fun pick(path: String) {
        if (!separate) { go(path); return }
        wtProj = path; wtBases = null; wtErr = null; wtBase = ""
        scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.branches(m, path) } }.onSuccess { wtBases = it; wtBase = it.second }.onFailure { wtErr = friendlyError(it, m.name) } }
    }
    if (browse) { FolderBrowser(m, root ?: "", onPick = { browse = false; pick(it) }, onClose = { browse = false }); return }
    Screen {
        Header("New session") { TextAction("Back", back) }
        ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Coding", !talk) { talk = false }
            Chip("Talk", talk) { talk = true }
        }
        if (machines.size > 1) {
            Label("Where should it run?")
            ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                machines.sortedBy { it.secure }.forEach { mm -> Chip(mm.name, mm == m) { sel = mm } }
            }
            if (m.secure) {
                var pcs by remember(m) { mutableStateOf<List<Computer>>(emptyList()) }
                LaunchedEffect(m) { Ui.newRun = "vps"; runCatching { withContext(Dispatchers.IO) { Relay.computers(m) } }.onSuccess { pcs = it.filter { x -> x.kind == "computer" } } }
                if (pcs.isNotEmpty()) {
                    Label("Which computer should work on it?")
                    ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        (listOf("Server" to "vps") + pcs.map { (if (it.online) "● " else "○ ") + it.name to it.id }).forEach { (l, v) -> Chip(l, Ui.newRun == v) { Ui.newRun = v } }
                    }
                } else Txt("Runs on the server, so it keeps going when your computer is off.", T.small, muted = true)
            }
        }
        err?.let { Card { Txt(it, T.small, color = MaterialTheme.colorScheme.primary) } }
        if (talk) {
            Card {
                Label("Just talking")
                Spacer(Modifier.height(6.dp))
                Txt("A normal conversation, no project. It uses the cheaper Haiku model and can't change any files, so it costs far fewer tokens.", T.small, muted = true)
                Spacer(Modifier.height(12.dp))
                Button("Start talking", Modifier.fillMaxWidth()) { start(m, "", "talk", false) }
            }
            return@Screen
        }
        val o = opts
        if (o != null && ((o.root && o.rootOk) || (o.outside && o.outsideAvailable))) Card {
            Label("On the server")
            Spacer(Modifier.height(8.dp))
            if (o.outside && o.outsideAvailable) { Button("Browse the server…", Modifier.fillMaxWidth()) { browse = true }; Spacer(Modifier.height(4.dp)) }
            if (o.root && o.rootOk) {
                ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { Chip("Run as root", asRoot) { asRoot = !asRoot } }
                if (asRoot) { Spacer(Modifier.height(6.dp)); Txt("Root chat: Claude gets full administrator rights on this server and knows it. Be sure of what you ask.", T.small, color = MaterialTheme.colorScheme.error) }
            }
        }
        Card {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) {
                    Label("Separate branch")
                    Txt("Claude works in its own copy of the project on a new branch, so several chats can work at once. Merge it when done.", T.small, muted = true)
                }
                Spacer(Modifier.width(10.dp))
                androidx.compose.material3.Switch(separate, { separate = it; wtProj = null })
            }
            if (separate) { Spacer(Modifier.height(10.dp)); Field(wtBranch, { wtBranch = it }, "Branch name (optional)", mono = true) }
        }
        val wp = wtProj
        if (separate && wp != null) Card {
            Label("Start ${short(wp)} from")
            Spacer(Modifier.height(8.dp))
            val bs = wtBases
            when {
                wtErr != null -> Txt(wtErr ?: "", T.small, color = MaterialTheme.colorScheme.error)
                bs == null -> Loading()
                bs.first.isEmpty() -> Txt("This project is not a git repository (or has no commits yet), so it cannot get its own branch.", T.small, muted = true)
                else -> ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) { bs.first.take(12).forEach { b -> Chip(b, wtBase == b) { wtBase = b } } }
            }
            Spacer(Modifier.height(10.dp))
            if (bs != null && bs.first.isNotEmpty()) Button("Start on a new branch", Modifier.fillMaxWidth()) { go(wp, true) }
            else if (bs != null || wtErr != null) Button("Start without a branch", Modifier.fillMaxWidth()) { go(wp) }
            TextAction("Cancel") { wtProj = null }
        }
        if (root != null) Card {
            Label("New project")
            Spacer(Modifier.height(10.dp)); Field(name, { name = it }, "Name, e.g. budget-app")
            Spacer(Modifier.height(10.dp))
            Button(if (busy) "Creating…" else "Create and start", Modifier.fillMaxWidth()) {
                if (name.isBlank() || busy) return@Button
                busy = true; err = null
                scope.launch {
                    runCatching { withContext(Dispatchers.IO) { Relay.createProject(m, name.trim()) } }.onSuccess { go(it) }.onFailure { err = it.message }
                    busy = false
                }
            }
        }
        val ps = projects
        if (ps == null && err == null) Loading()
        if (delMsg.isNotEmpty()) Txt(delMsg, T.small, muted = true)
        if (ps != null && ps.isNotEmpty()) { Label(if (root != null) "Or continue a project" else "Recent projects"); ps.forEach { p ->
            Card(Modifier.pressable({ if (root != null) delProj = p }) { pick(p.path) }) { androidx.compose.foundation.text.selection.DisableSelection { Txt(p.name, T.h2); Txt(short(p.path), T.small, muted = true) } }
        } }
        if (ps != null && ps.isEmpty() && root == null) Txt("No projects on ${m.name} yet. Start a chat in a folder from your computer first.", T.small, muted = true)
    }
}

// ───────────────────────── chat ─────────────────────────

private class Part(val tool: Boolean, val text: String = "", val name: String = "", val detail: String = "", val id: String = "", val result: String? = null, val err: Boolean = false, val at: Long = System.currentTimeMillis())

/** When something happened: just the time today, with the weekday this week, else the date. */
private fun clock(ms: Long): String {
    if (ms <= 0) return ""
    val t = java.util.Calendar.getInstance().apply { timeInMillis = ms }; val n = java.util.Calendar.getInstance()
    val hm = String.format("%02d:%02d", t.get(java.util.Calendar.HOUR_OF_DAY), t.get(java.util.Calendar.MINUTE))
    val days = (n.timeInMillis - ms) / 86_400_000L
    return if (t.get(java.util.Calendar.DAY_OF_YEAR) == n.get(java.util.Calendar.DAY_OF_YEAR) && t.get(java.util.Calendar.YEAR) == n.get(java.util.Calendar.YEAR)) hm
    else if (days < 6) t.getDisplayName(java.util.Calendar.DAY_OF_WEEK, java.util.Calendar.SHORT, java.util.Locale.getDefault()) + " " + hm
    else java.text.DateFormat.getDateInstance(java.text.DateFormat.SHORT).format(java.util.Date(ms)) + " " + hm
}

private fun sess0Shared(s: Sess) = s.shared >= 0

/** The last few chats' messages stay in memory, so opening one again shows it at once while the fresh copy loads. */
private object MsgCache {
    private val m = object : LinkedHashMap<String, List<Msg>>(16, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<String, List<Msg>>) = size > 12 }
    @Synchronized fun get(id: String): List<Msg>? = if (id.isEmpty()) null else m[id]
    @Synchronized fun put(id: String, l: List<Msg>) { if (id.isNotEmpty()) m[id] = l }
}

@Composable
private fun Chat(m: Machine, s0: Sess, startVoice: Boolean = false, onClear: () -> Unit = {}, back: () -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var sess by remember { mutableStateOf(s0) }
    val msgs = remember { mutableStateListOf<Msg>().also { l -> MsgCache.get(s0.id)?.let { l.addAll(it) } } }   // a chat you looked at a moment ago opens at once, then catches up
    val settled = remember { mutableIntStateOf(-1) }   // how many messages were there when the chat opened: later ones glide in
    val unsent = remember { mutableStateListOf<Pair<String, Long>>() }   // sent, but not in the computer's copy of the chat yet: they stay visible until they show up
    val parts = remember { mutableStateListOf<Part>() }
    var sending by remember { mutableStateOf(false) }
    var serverBusy by remember { mutableStateOf(false) }
    val draftKey = remember { m.host + ":" + m.port + ":" + s0.id.ifEmpty { "new:" + s0.cwd } }
    var input by remember { mutableStateOf(if (s0.id.isEmpty()) Ui.prefill.also { Ui.prefill = "" }.ifEmpty { Store.draft(c, draftKey) } else Store.draft(c, draftKey)) }
    LaunchedEffect(input) { kotlinx.coroutines.delay(400); Store.setDraft(c, draftKey, input) }   // what you are writing survives the app being closed
    var err by remember { mutableStateOf<String?>(null) }
    val appCtx = LocalContext.current
    var mode by remember { mutableStateOf(Store.chatMode(appCtx, sess.id).ifEmpty { if (m.secure) "auto" else "acceptEdits" }) }
    var call by remember { mutableStateOf("off") }
    var run by remember { mutableStateOf("auto") }
    var options by remember { mutableStateOf(false) }
    var delAsk by remember { mutableStateOf(false) }
    var undoAsk by remember { mutableStateOf(false) }
    var changesOpen by remember { mutableStateOf(false) }
    var model by remember { mutableStateOf(Store.chatModel(appCtx, sess.id)) }
    var effort by remember { mutableStateOf(Store.chatEffort(appCtx, sess.id)) }
    // what you chose belongs to the chat: a new chat gets its choices saved under its id, and every chat comes back with its own mode, model and effort
    LaunchedEffect(sess.id) {
        if (sess.id.isEmpty()) return@LaunchedEffect
        if (Store.hasChatPrefs(appCtx, sess.id)) { mode = Store.chatMode(appCtx, sess.id); model = Store.chatModel(appCtx, sess.id); effort = Store.chatEffort(appCtx, sess.id) }
        else Store.saveChatPrefs(appCtx, sess.id, mode, model, effort)
        // the server keeps the chat's settings for all your devices: what was picked on the computer or the watch wins over this phone's memory
        if (!m.guest) {
            val got = runCatching { withContext(Dispatchers.IO) { Relay.runSettings(m, sess.id) } }.getOrNull()
            if (got != null) { if (got.first.isNotEmpty()) mode = got.first; model = got.second; effort = got.third; Store.saveChatPrefs(appCtx, sess.id, mode, model, effort) }
            else if (Store.hasChatPrefs(appCtx, sess.id)) withContext(Dispatchers.IO) { runCatching { Relay.setRunSettings(m, sess.id, mode, model, effort) } }   // a chat from before: this phone's choice becomes the chat's
        }
    }
    // the prompt improver: Settings → Safety (Off / Button / Always); the button rewrites the text, you read it and send it yourself
    var improveOn by remember(m.host) { mutableStateOf(false) }
    var improving by remember { mutableStateOf(false) }
    var undoText by remember(sess.id) { mutableStateOf<String?>(null) }
    LaunchedEffect(m.host) { if (!m.guest) improveOn = withContext(Dispatchers.IO) { Relay.improveMode(m) } == "button" }
    fun pushRun() { if (sess.id.isNotEmpty() && !m.guest) scope.launch(Dispatchers.IO) { runCatching { Relay.setRunSettings(m, sess.id, mode, model, effort) } } }
    var asks by remember { mutableStateOf<List<CallEvent>>(emptyList()) }
    if (changesOpen) ChangesDialog(m, sess.id, sess.cwd, onUndo = { changesOpen = false; undoAsk = true }, onClose = { changesOpen = false })
    if (undoAsk) androidx.compose.material3.AlertDialog(onDismissRequest = { undoAsk = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Undo the last run?", T.h2) },
        text = { androidx.compose.foundation.text.selection.DisableSelection { Txt("Every file of this project goes back to how it was before Claude's last run: changed files come back, new files are removed. A copy of how it is now is kept, so you can undo the undo.", T.body) } },
        confirmButton = { TextAction("Undo") { undoAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.undo(m, sess.id) } }.onSuccess { Toast.makeText(c, "Project is back to before the last run", Toast.LENGTH_LONG).show() }.onFailure { err = it.message ?: "Could not undo" } } } },
        dismissButton = { TextAction("Cancel") { undoAsk = false } })
    if (delAsk) androidx.compose.material3.AlertDialog(onDismissRequest = { delAsk = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Delete this chat?", T.h2) },
        text = { androidx.compose.foundation.text.selection.DisableSelection { Txt("\"${sess.title}\" goes to the trash on the server for 30 days. You can restore it from the desktop app.", T.body) } },
        confirmButton = { TextAction("Delete") { delAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/delete", JSONObject()) } }.onSuccess { back() }.onFailure { err = it.message ?: "Couldn't delete it" } } } },
        dismissButton = { TextAction("Cancel") { delAsk = false } })
    // a chat on its own branch (its folder is under .hearth-worktrees): merge it back, or remove it
    val onBranch = sess.cwd.contains("/.hearth-worktrees/") && !m.guest
    var wt by remember(sess.cwd) { mutableStateOf<Relay.Worktree?>(null) }
    var wtRev by remember { mutableIntStateOf(0) }
    var mergeAsk by remember { mutableStateOf(false) }
    var removeAsk by remember { mutableStateOf(false) }
    var dropBranch by remember { mutableStateOf(true) }
    var wtMsg by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(sess.cwd, wtRev) { if (onBranch) wt = runCatching { withContext(Dispatchers.IO) { Relay.worktrees(m, sess.cwd) } }.getOrNull()?.firstOrNull { it.path.trimEnd('/') == sess.cwd.trimEnd('/') } }
    wt?.let { w ->
        if (mergeAsk) androidx.compose.material3.AlertDialog(onDismissRequest = { mergeAsk = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
            title = { Txt("Merge into ${w.base}?", T.h2) },
            text = { androidx.compose.foundation.text.selection.DisableSelection { Txt("The ${w.ahead} commit${if (w.ahead == 1) "" else "s"} of ${w.branch} go into ${w.base} with a merge commit. This only happens when the branch has no uncommitted changes and git finds no conflicts; otherwise nothing changes and you see why." + (if (w.dirty) "\n\nThis branch has uncommitted changes now: ask Claude to commit them first." else ""), T.body) } },
            confirmButton = { TextAction("Merge") { mergeAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.mergeWorktree(m, sess.cwd, w.path) } }.onSuccess { wtMsg = "Merged ${w.branch} into ${w.base}. You can remove the branch now."; wtRev++ }.onFailure { wtMsg = friendlyError(it, m.name) } } } },
            dismissButton = { TextAction("Cancel") { mergeAsk = false } })
        if (removeAsk) androidx.compose.material3.AlertDialog(onDismissRequest = { removeAsk = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
            title = { Txt("Remove ${w.branch}?", T.h2) },
            text = { androidx.compose.foundation.text.selection.DisableSelection { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Txt("This chat's copy of the project is deleted. The chat itself stays, but it can no longer change files." + (if (w.dirty) " It has uncommitted changes: they are thrown away." else "") + (if (w.ahead > 0 && dropBranch) " Its ${w.ahead} commit${if (w.ahead == 1) " is" else "s are"} not merged into ${w.base} yet and go with the branch." else ""), T.body)
                Row(verticalAlignment = Alignment.CenterVertically) { androidx.compose.material3.Switch(dropBranch, { dropBranch = it }); Spacer(Modifier.width(10.dp)); Txt("Delete the branch too", T.small) }
            } } },
            confirmButton = { TextAction(if (w.dirty) "Remove and discard" else "Remove") { removeAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.removeWorktree(m, sess.cwd, w.path, dropBranch, w.dirty) } }.onSuccess { wtMsg = if (it.optBoolean("branchDeleted")) "Removed the folder and the branch ${w.branch}." else "Removed the folder. The branch ${w.branch} is kept."; wt = null }.onFailure { wtMsg = friendlyError(it, m.name) } } } },
            dismissButton = { TextAction("Cancel") { removeAsk = false } })
    }
    wtMsg?.let { msg -> androidx.compose.material3.AlertDialog(onDismissRequest = { wtMsg = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Branch", T.h2) }, text = { Txt(msg, T.body) }, confirmButton = { TextAction("OK") { wtMsg = null } }) }
    val guest = m.guest   // a shared chat of a friend: you read it, what you send goes to them to approve
    var gInfo by remember { mutableStateOf<GuestInfo?>(null) }
    var shareOpen by remember { mutableStateOf(false) }
    var isShared by remember { mutableStateOf(sess0Shared(s0)) }
    var choiceRev by remember { mutableIntStateOf(0) }
    var optionsOpen by remember { mutableStateOf(false) }
    var ownBusy by remember { mutableStateOf(false) }
    val sharedChat = guest || isShared
    val shareKey = gInfo?.shareId.orEmpty()
    // whose usage a prompt of mine uses in this chat: mine, the host's, or another person's
    val choice = if (sharedChat && gInfo != null && shareKey.isNotEmpty()) { choiceRev; Shares.choice(c, shareKey, guest, gInfo!!.people) } else if (guest) "host" else "mine"
    val files = remember { mutableStateListOf<Pair<String, String>>() }   // (name, path on the computer)
    var uploading by remember { mutableStateOf(false) }
    val ctx = LocalContext.current
    fun attach(uri: android.net.Uri) {
        scope.launch {
            uploading = true; err = null
            runCatching {
                withContext(Dispatchers.IO) {
                    val name = ctx.contentResolver.query(uri, null, null, null, null)?.use { cur -> val i = cur.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME); if (cur.moveToFirst() && i >= 0) cur.getString(i) else null } ?: ("file-" + System.currentTimeMillis())
                    val bytes = ctx.contentResolver.openInputStream(uri)?.use { it.readBytes() } ?: throw ApiException(0, "Couldn't read that file")
                    if (bytes.size > 25_000_000) throw ApiException(0, "That file is over 25 MB")
                    val path = Relay.upload(m, sess.id, sess.cwd, name, bytes); Thumbs.make(bytes)?.let { Thumbs.map[path] = it }; name to path
                }
            }.onSuccess { files.add(it) }.onFailure { err = it.message ?: "Upload failed" }
            uploading = false
        }
    }
    val pick = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.GetContent()) { uri -> if (uri != null) attach(uri) }
    var photoUri by remember { mutableStateOf<android.net.Uri?>(null) }
    val camera = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.TakePicture()) { done -> if (done) photoUri?.let { attach(it) } }
    val dictate = androidx.activity.compose.rememberLauncherForActivityResult(androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult()) { r ->
        val said = r.data?.getStringArrayListExtra(android.speech.RecognizerIntent.EXTRA_RESULTS)?.firstOrNull()
        if (!said.isNullOrBlank()) input = (input + " " + said).trim()
    }
    LaunchedEffect(Unit) { if (s0.id.isEmpty() && Ui.prefillUris.isNotEmpty()) { val l = Ui.prefillUris.toList(); Ui.prefillUris.clear(); l.forEach { attach(it) } } }   // pictures shared from another app
    var voice by remember { mutableStateOf(startVoice || (CallSession.active && CallSession.sessId == s0.id)) }
    val list = rememberLazyListState()
    val cs = MaterialTheme.colorScheme
    DisposableEffect(Unit) { Ui.chatDepth++; onDispose { Ui.chatDepth = (Ui.chatDepth - 1).coerceAtLeast(0) } }
    if (shareOpen) ShareDialog(m, sess.id, sess.title) { shareOpen = false; isShared = true }
    if (optionsOpen) UsageDialog(gInfo, guest, shareKey, choice, onChanged = { choiceRev++ }) { optionsOpen = false }
    BackHandler { back() }

    suspend fun reload() {
        if (sess.id.isEmpty()) return
        runCatching { withContext(Dispatchers.IO) { Relay.messages(m, sess.id) } }
            .onSuccess { raw ->
                val norm = { t: String -> t.replace(Regex("\\s+"), " ").trim() }
                val seen = raw.filter { x -> x.role == "user" }.takeLast(40).map { x -> norm(x.text) }
                unsent.removeAll { u -> val t = norm(u.first); System.currentTimeMillis() - u.second > 30 * 60_000 || seen.any { x -> x == t || (t.length > 24 && (x.contains(t) || (t.contains(x) && x.length > 24))) } }
                val it = raw + unsent.map { u -> Msg("user", u.first) }
                if (input.isBlank() && raw.any { x -> x.role == "meta" && x.text.contains("interrupted before it could be saved") }) raw.firstOrNull { x -> x.role == "user" }?.let { x -> input = x.text }   // an interrupted run: the prompt is already in the box, one tap sends it again
                MsgCache.put(sess.id, raw)
                if (it.size != msgs.size || it.lastOrNull()?.text != msgs.lastOrNull()?.text || it.lastOrNull()?.result != msgs.lastOrNull()?.result) { msgs.clear(); msgs.addAll(it) }; if (settled.intValue < 0) settled.intValue = msgs.size; err = null }
            .onFailure { if (!sending) err = friendlyError(it, m.name).replace(" Your message is back in the box.", "").replace(" Your message is back in the box: try again in a moment.", " Try again in a moment.").replace(" Your message is back in the box: try again.", "") }   // while Claude is running, a failed look at the chat is not an error: the run itself says when it is over
    }
    LaunchedEffect(sess.id) {
        // the messages come first and on their own: the small extras load beside them instead of in front of them
        if (sess.id.isNotEmpty()) {
            launch { runCatching { withContext(Dispatchers.IO) { Relay.prefs(m, sess.id) } }.onSuccess { call = it } }
            launch { runCatching { withContext(Dispatchers.IO) { Relay.runPref(m, sess.id) } }.onSuccess { run = it } }
        }
        var round = 0
        while (sess.id.isNotEmpty()) {
            launch { runCatching { withContext(Dispatchers.IO) { Relay.pending(m) } }.onSuccess { l -> asks = l.filter { it.session == sess.id && (it.kind == "question" || it.kind == "permission" || it.kind == "request" || it.kind == "limit") } } }
            launch {
                val w = withContext(Dispatchers.IO) { Relay.working(m, sess.id) }
                if (w != null) serverBusy = w
                else if (round++ % 3 == 0) runCatching { withContext(Dispatchers.IO) { Relay.sessions(m) } }.onSuccess { l -> serverBusy = l.firstOrNull { it.id == sess.id }?.let { it.running || it.busy } == true }   // an older server: ask the whole list
            }
            if (guest) launch { runCatching { withContext(Dispatchers.IO) { Shares.guestInfo(m, sess.id) } }.onSuccess { gInfo = it } }
            else if (isShared) launch { runCatching { withContext(Dispatchers.IO) { Shares.hostInfo(m, sess.id) } }.onSuccess { gInfo = it; if (it == null) isShared = false } }
            if (!sending) reload()
            pollDelay(if (serverBusy || sending) 3_000 else 8_000)   // idle chat: a third of the requests
        }
    }
    // back from the background: the answer that came in meanwhile shows at once (a send that was cut off by the phone sleeping must not hold the chat on "sending")
    LaunchedEffect(Ui.resumes) {
        if (Ui.resumes == 0 || sess.id.isEmpty()) return@LaunchedEffect
        val w = withContext(Dispatchers.IO) { Relay.working(m, sess.id) }
        if (w == false && sending) { sending = false; parts.clear() }
        if (w != null) serverBusy = w
        reload()
    }
    val total = msgs.size + parts.size
    LaunchedEffect(total, parts.lastOrNull()?.text?.length) { if (total > 0) list.scrollToItem(total) }

    val side = remember { mutableStateListOf<Triple<String, String, Boolean>>() }   // side questions (like /btw): question, answer, failed. They answer while Claude keeps working and are not part of the chat
    val queued = remember { mutableStateListOf<String>() }   // messages written while Claude is busy: they go out one by one when it is free
    fun doSend(text: String) {
        sending = true; parts.clear(); err = null
        if (!guest) { msgs.add(Msg("user", text)); unsent.add(text to System.currentTimeMillis()) }   // a friend's prompt only shows once the host runs it
        val isNew = sess.id.isEmpty(); val sentAt = System.currentTimeMillis()
        scope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    var attempt = 0; var gotEvent = false   // a proxy that says 502/503/504 while the server restarts: try again a few times before giving up
                    while (true) { try {
                    Relay.send(m, sess.id, text, mode, cwd = if (isNew) sess.cwd else null, kind = if (isNew && sess.kind == "talk") "talk" else null, model = model, effort = effort, run = if (isNew && m.secure && Ui.newRun != "vps") Ui.newRun else null, root = isNew && sess.root, worktree = if (isNew && sess.kind != "talk") Ui.newWorktree else null) { t, tx, e ->
                        gotEvent = true
                        when (t) {
                            "session" -> if (isNew && tx.isNotEmpty()) { sess = sess.copy(id = tx, title = text.take(60)); Ui.newWorktree = null }
                            "prefs" -> call = tx
                            "queued" -> err = if (tx.startsWith("approval:")) "Sent to ${tx.substringAfter(":")}. They have to approve it first, and may change it." else if (tx.startsWith("auto:")) "It runs at once: ${tx.substringAfter(":")} gave you full permission." else if (tx == "now") "Sent to your laptop. It runs there now. Progress appears here in a few seconds." else "Queued. It runs on your laptop as soon as it is online."
                            "delta" -> { val l = parts.lastOrNull(); if (l != null && !l.tool) parts[parts.size - 1] = Part(false, l.text + tx, at = l.at) else parts.add(Part(false, tx)) }
                            "tool" -> { val f = tx.split('\u0000'); parts.add(Part(true, name = f.getOrElse(0) { "" }, detail = f.getOrElse(1) { "" }, id = f.getOrElse(2) { "" })) }
                            "result" -> { val f = tx.split('\u0000', limit = 2); val i = parts.indexOfFirst { it.tool && it.id == f[0] }
                                if (i >= 0) parts[i] = Part(true, name = parts[i].name, detail = parts[i].detail, id = parts[i].id, result = f.getOrElse(1) { "" }, err = e, at = parts[i].at) }
                            "done" -> if (e) err = tx.ifBlank { "Claude reported an error." }
                        }
                    }
                    break } catch (x: ApiException) { if (x.code in 502..504 && !gotEvent && attempt < 3) { attempt++; Thread.sleep(2000L * attempt) } else throw x } }
                }
            }.onFailure {
                if (it is ApiException && it.code == 409 && (it.message ?: "").contains("still working")) {   // busy from somewhere else: wait for it, then send
                    queued.add(0, text); unsent.removeAll { u -> u.first == text }
                    val ix = msgs.indexOfLast { x -> x.role == "user" && x.text == text }; if (ix >= 0) msgs.removeAt(ix)
                    serverBusy = true
                } else {
                    // a new chat whose connection dropped before its id came back: the server may well have started it. Look before saying it failed, so a resend does not run it twice
                    val found = if (isNew && sess.id.isEmpty() && it !is ApiException) withContext(Dispatchers.IO) {
                        var hit: Sess? = null
                        for (i in 0 until 5) { hit = runCatching { Relay.sessions(m) }.getOrNull()?.firstOrNull { x -> x.cwd == sess.cwd && x.mtime > sentAt - 10_000 && (x.title.startsWith(text.take(30).trim()) || text.startsWith(x.title.take(30).trim())) }; if (hit != null) break; Thread.sleep(2000) }
                        hit
                    } else null
                    if (found != null) { sess = sess.copy(id = found.id, title = found.title); err = "The connection dropped, but your message arrived. Here is the chat." }
                    else { err = friendlyError(it, m.name); if (input.isBlank()) input = text }   // whatever went wrong, what you wrote is back in the box
                }
            }
            parts.clear(); sending = false; reload()
        }
    }
    /** Your own usage in a shared chat: the prompt runs on your own server, and the answer is posted into the chat. [by]/[req]: someone asked for it and you said yes. */
    fun runOwnShared(t: String, by: String? = null, req: String? = null, mode: String = "acceptEdits") {
        val gi = gInfo ?: return
        val own = Store.machines(c).firstOrNull { it.secure }
        if (own == null) { err = "Your own usage runs on your own server. Connect one first (Settings)."; return }
        if (ownBusy) { err = "Your Claude is still working on the last one."; return }
        ownBusy = true
        val (sid0, seen) = Shares.ownSession(c, gi.shareId); val dir = Shares.cwd(c, gi.shareId)
        val others = msgs.filter { it.ts > seen && (it.role == "user" || it.role == "assistant") && !(it.own && it.name.startsWith(gi.myName + "'s Claude")) }.takeLast(40)
        val prompt = "You are in a shared chat called \"${sess.title}\" with ${gi.people.joinToString(", ") { it.name }}. " + (if (by != null) "The next message comes from $by, not from the owner of this account. Answer it directly." else "Answer ${gi.myName} directly.") +
            (if (others.isNotEmpty()) "\n\nWhat was said in the chat since your last turn:\n" + others.joinToString("\n") { "${it.name.ifBlank { if (it.role == "user") "Someone" else "Claude" }}: ${it.text}" } else "") + "\n\n${by ?: gi.myName}: $t"
        scope.launch(Dispatchers.IO) {
            val out = StringBuilder(); var failed = ""; var newSid = sid0
            runCatching {
                Shares.postJson(m, "/sessions/${sess.id}/post", JSONObject().put("role", "user").put("text", t).apply { if (req != null) put("req", req) })
                Shares.postJson(m, "/sessions/${sess.id}/working", JSONObject().put("on", true))
                Relay.send(own, sid0, prompt, mode, cwd = if (sid0.isEmpty() && dir.isNotEmpty()) dir else null, kind = if (sid0.isEmpty() && dir.isEmpty()) "talk" else null, run = "vps") { ty, tx, _ ->
                    when (ty) { "session" -> if (tx.isNotEmpty()) newSid = tx; "delta" -> out.append(tx); "fail" -> failed = tx.ifBlank { "Your Claude failed" } }
                }
            }.onFailure { failed = it.message ?: "Your Claude failed" }
            Shares.setOwnSession(c, gi.shareId, newSid, System.currentTimeMillis() - 1)
            runCatching { if (out.isNotBlank() || failed.isNotEmpty()) Shares.postJson(m, "/sessions/${sess.id}/post", JSONObject().put("role", "assistant").put("text", out.toString().trim().ifEmpty { "($failed)" }).apply { if (req != null) put("req", req) }) }
            runCatching { Shares.postJson(m, "/sessions/${sess.id}/working", JSONObject().put("on", false)) }
            if (req != null) runCatching { Shares.postJson(m, "/sessions/${sess.id}/requests/$req", JSONObject().put("decision", if (failed.isEmpty()) "done" else "failed").put("note", failed)) }
            withContext(Dispatchers.Main) { ownBusy = false; reload() }
        }
    }
    fun send() {
        if (input.isNotBlank() && Store.betaOn(c, "sounds")) Toys.sound(c, "send")
        val text = (input.trim() + files.joinToString("") { "\n@" + it.second }).trim()
        if (text.isEmpty() || uploading) return
        Toys.egg(text)?.let { msg -> input = ""; if (text.trim().lowercase() in listOf("/confetti", "/party")) Ui.burst++; Toast.makeText(c, msg, Toast.LENGTH_LONG).show(); return }
        if (text.equals("/clear", ignoreCase = true)) { input = ""; files.clear(); onClear(); return }   // like /clear in Claude Code: a fresh start in the same project
        input = ""; files.clear()
        if (sharedChat && gInfo != null) {   // a shared chat: the prompt goes to whoever's usage is chosen
            val others = gInfo!!.people.firstOrNull { it.id == choice }
            if (guest && choice == "host") { doSend(text); return }
            if (guest && choice == "mine") { runOwnShared(text); return }
            if (choice != "mine" && others != null) { scope.launch { runCatching { withContext(Dispatchers.IO) { if (guest) Shares.askFromGuest(m, sess.id, choice, text) else Shares.askHostShare(m, gInfo!!.shareId, choice, text) } }.onSuccess { err = "Sent to ${others.name}. They have to approve it first, then their own Claude answers here." }.onFailure { err = it.message } }; return }
        }
        if (sending || serverBusy) queued.add(text) else doSend(text)
    }
    // a friend you gave "always run" for: their request to use your Claude runs without a question
    val handledInc = remember { mutableSetOf<String>() }
    LaunchedEffect(gInfo?.incoming?.map { it.id + it.status }) {
        val gi = gInfo ?: return@LaunchedEffect
        if (guest) gi.incoming.filter { it.status == "pending" && it.id !in handledInc }.forEach { q -> Shares.autoMode(c, gi.shareId, q.from)?.let { md -> handledInc.add(q.id); runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/requests/${q.id}", JSONObject().put("decision", "approve").put("text", q.text).put("mode", md)) } }.onSuccess { runOwnShared(q.text, q.fromName, q.id, md) } } }
    }
    LaunchedEffect(serverBusy, sending, queued.size) { if (!serverBusy && !sending && queued.isNotEmpty()) doSend(queued.removeAt(0)) }
    fun setCall(v: String) { val nv = if (call == v) "off" else v; call = nv; if (sess.id.isNotEmpty()) scope.launch(Dispatchers.IO) { runCatching { Relay.setPrefs(m, sess.id, nv) } } }

    if (voice && sess.id.isNotEmpty()) { CallScreen(m, sess, mode) { voice = false; scope.launch { reload() } }; return }
    val working = sending || serverBusy
    val speaker = remember { ReadAloud(ctx) }
    DisposableEffect(Unit) { onDispose { speaker.shutdown() } }
    var wasWorking by remember { mutableStateOf(false) }
    LaunchedEffect(working) { if (wasWorking && !working && msgs.isNotEmpty()) { if (Store.betaOn(c, "confetti")) Ui.burst++; if (Store.betaOn(c, "sounds")) Toys.sound(c, "done") }; wasWorking = working }
    Column(Modifier.fillMaxSize().imePadding().padding(top = 12.dp)) {
        Row(Modifier.padding(horizontal = 20.dp).padding(bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            IconAction("back", "Back", Alignment.CenterStart, 40.dp, back)
            Spacer(Modifier.width(8.dp))
            Column(Modifier.weight(1f)) {
                Text(sess.title, style = T.h2.copy(fontSize = 17.sp, lineHeight = 21.sp), color = cs.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Row(verticalAlignment = Alignment.CenterVertically) {
                    if (working) { Box(Modifier.size(6.dp).clip(RoundedCornerShape(50)).background(cs.primary)); Spacer(Modifier.width(6.dp)) }
                Txt(listOf(if (guest) "Shared by ${m.label}" else if (sess.kind == "talk") "Talk" else folder(sess.cwd), if (guest) null else m.name, if (sess.root) "root" else null, if (call != "off") "will call you" else null, if (working) "working" else null).filterNotNull().joinToString(" · "), T.small.copy(fontSize = 12.sp), muted = true, modifier = Modifier.weight(1f, fill = false), maxLines = 1)
                }
            }
            if (sess.id.isNotEmpty() && sharedChat) { IconAction("people", "Shared chat settings", Alignment.CenterEnd, 40.dp) { optionsOpen = true } }
            if (sess.id.isNotEmpty() && !guest) { IconAction("mic", "Talk", Alignment.CenterEnd, 40.dp) { voice = true } }
            // the model pill above the typing bar opens the same options; this button only stands in while an approval card hides that pill
            if (!guest && asks.any { it.kind == "permission" || (it.kind == "request" && it.forMember.isEmpty()) }) { IconAction("sliders", "Options", Alignment.CenterEnd, 40.dp) { options = true } }
        }
        // model, effort and the chat's other options live in one sheet, opened from the chip above the typing bar or the sliders button
        if (options) ModelSheet(m, model, effort, showModel = sess.kind != "talk",
            onModel = { v -> model = v; Store.setChatModel(appCtx, sess.id, v); pushRun() },
            onEffort = { v -> effort = v; Store.setChatEffort(appCtx, sess.id, v); pushRun() },
            onDismiss = { options = false }) {
            ProjectLine(m, sess.cwd)
            Pick("Permissions", listOf("Auto" to "auto", "Edits" to "acceptEdits", "Plan only" to "plan", "Ask me" to "manual", "Full auto" to "bypassPermissions"), mode) { v -> mode = v; Store.setChatMode(appCtx, sess.id, v); pushRun(); if (sess.id.isNotEmpty()) scope.launch(Dispatchers.IO) { runCatching { Relay.setAuto(m, sess.id, v == "bypassPermissions") }.onFailure { err = it.message ?: "Couldn't change Full auto" } } }
            if (mode == "bypassPermissions") Txt("Full auto: no questions asked.", T.small, color = cs.primary)
            if (m.secure) {
                var pcs by remember { mutableStateOf<List<Computer>>(emptyList()) }
                LaunchedEffect(options) { runCatching { withContext(Dispatchers.IO) { Relay.computers(m) } }.onSuccess { pcs = it.filter { x -> x.kind == "computer" } } }
                Pick("Runs on", listOf("Auto" to "auto", "Server" to "vps") + pcs.map { (if (it.online) "● " else "○ ") + it.name to it.id }, run) { v -> run = v; scope.launch(Dispatchers.IO) { runCatching { Relay.setRun(m, sess.id, v) } } }
            }
            if (sess.kind != "talk" && !guest) WorkflowPanel(m, sess.id)
            Pick("Call me", listOf("Never" to "off", "When it's done" to "done", "Also if it needs me" to "attention"), call) { v -> if (v == "off") { if (call != "off") setCall(call) } else if (call != v) setCall(v) }
            if (sess.id.isNotEmpty() && !guest) {
                Spacer(Modifier.height(4.dp))
                androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterStart) {
                TextAction("Share this chat") { options = false; shareOpen = true }
                TextAction("See what changed") { options = false; changesOpen = true }
                TextAction("Undo this run") { options = false; undoAsk = true }   // puts the project folder back the way it was before the last run
                wt?.let { w ->
                    if (w.base.isNotEmpty()) TextAction("Merge into ${w.base}") { options = false; wtRev++; mergeAsk = true }
                    TextAction("Remove branch…") { options = false; removeAsk = true }
                }
                TextAction("Delete this chat…") { options = false; delAsk = true }   // far from the send button and asks first, so it cannot happen by accident
                }
            }
        }
        androidx.compose.foundation.text.selection.SelectionContainer(Modifier.weight(1f).clipToBounds()) {   // press and hold on any text to select and copy it
        LazyColumn(Modifier.fillMaxSize().padding(horizontal = 20.dp), state = list, verticalArrangement = Arrangement.spacedBy(10.dp), contentPadding = PaddingValues(vertical = 12.dp)) {
            if (msgs.isEmpty() && parts.isEmpty() && sess.id.isEmpty()) item { Txt(if (sess.kind == "talk") "What's on your mind?" else "What should we build in ${folder(sess.cwd)}?", T.title, modifier = Modifier.padding(top = 24.dp)) }
            if (msgs.isEmpty() && parts.isEmpty() && sess.id.isEmpty() && !guest && sess.kind != "talk") item { StartIdeas(input) { input = it } }
            itemsIndexed(msgs) { idx, msg ->
              Box((if (settled.intValue in 0..idx) Modifier.appear() else Modifier).animateItem()) {
                when (msg.role) {
                    "user" -> if (msg.own) Column(Modifier.fillMaxWidth()) { Txt(msg.name, T.small.copy(fontSize = 12.sp), muted = true); Box(Modifier.widthIn(max = 320.dp).clip(RoundedCornerShape(18.dp)).background(softFill()).padding(horizontal = 14.dp, vertical = 11.dp)) { Txt(msg.text, T.body) }; MsgFoot(msg.ts, msg.text) } else Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
                        Column(horizontalAlignment = Alignment.End) {
                        val (said, att) = splitAttachments(msg.text)
                        Box(Modifier.widthIn(max = 320.dp).clip(RoundedCornerShape(18.dp, 18.dp, 4.dp, 18.dp)).background(softFill()).padding(horizontal = 14.dp, vertical = 11.dp)) { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { AttachedRow(att); if (said.isNotBlank()) Txt(said, T.body) } }
                        MsgFoot(msg.ts, said.ifBlank { msg.text }, Modifier.padding(top = 2.dp, end = 4.dp))
                        }
                    }
                    "tool" -> if (msg.name == "ExitPlanMode" && msg.detail.isNotBlank()) PlanCard(msg.detail, active = msgs.drop(idx + 1).none { it.role == "user" || it.role == "assistant" } && !working && !guest) {
                        mode = "acceptEdits"; Store.setChatMode(appCtx, sess.id, "acceptEdits"); pushRun(); doSend("The plan is approved. Go ahead and build it.")
                    } else if (!Store.simpleView(c) && !planTool(msg.name, msg.detail + msg.text)) ToolCard(msg.name, msg.detail.ifEmpty { msg.text }, msg.result, msg.err, msg.ts)
                    "meta" -> if (!Regex("^[0-9.,]+k? output").containsMatchIn(msg.text)) Txt(msg.text, T.small, muted = true)   // token counts after each reply are for the computer view, not the phone
                    else -> if (msg.own) Column { Txt(msg.name + " · own account", T.small.copy(fontSize = 12.sp), muted = true); MarkdownText(msg.text); MsgFoot(0, msg.text) } else Column {
                        val newest = idx == msgs.indexOfLast { it.role == "assistant" } && !working
                        MarkdownText(msg.text); if (newest) { if (msg.ts > 0) Txt(clock(msg.ts), T.small.copy(fontSize = 12.sp), muted = true) } else MsgFoot(msg.ts, msg.text)
                        if (newest) androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterStart) { Row {   // the newest reply can be copied or sent on in one tap
                            TextAction("Copy") { (c.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("Claude", msg.text)); Toast.makeText(c, "Copied", Toast.LENGTH_SHORT).show() }
                            TextAction(if (speaker.speaking) "Stop reading" else "Read") { speaker.toggle(msg.text) }
                            TextAction("Share") { c.startActivity(android.content.Intent.createChooser(android.content.Intent(android.content.Intent.ACTION_SEND).setType("text/plain").putExtra(android.content.Intent.EXTRA_TEXT, msg.text), null)) }
                        } }
                    }
                }
              }
            }
            itemsIndexed(parts) { _, p -> if (p.tool) { if (!Store.simpleView(c) && !planTool(p.name, p.detail)) ToolCard(p.name, p.detail, p.result, p.err, p.at) } else Column { MarkdownText(p.text); Txt(clock(p.at), T.small.copy(fontSize = 12.sp), muted = true) } }
            queued.forEachIndexed { qi, q -> item("q$qi") { Column {
                Txt("Queued · " + q.take(80), T.small, muted = true)
                if (working && sess.id.isNotEmpty() && !guest) TextAction("Ask on the side") {   // answered now, from what the chat knows, without stopping Claude
                    queued.removeAt(qi); side.add(0, Triple(q, "", false))
                    scope.launch {
                        val r = runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/btw", JSONObject().put("text", q)).optString("text") } }
                        val i = side.indexOfFirst { it.first == q && it.second.isEmpty() && !it.third }
                        if (i >= 0) side[i] = r.fold({ Triple(q, it.ifBlank { "No answer." }, false) }, { Triple(q, if ((it.message ?: "").contains("404")) "This server is too old for side questions. Update it first." else (it.message ?: "Could not answer."), true) })
                    }
                }
                if (working && sess.id.isNotEmpty() && !guest) TextAction("Send now") {   // Claude stops what it is doing, takes this in, and carries on with the same chat
                    queued.removeAt(qi); queued.add(0, "Wait, one more thing before you continue what you were doing: $q")
                    // once the stop is through it goes out at once (if the run is still winding down, the server says so and it waits for the next check)
                    scope.launch { if (withContext(Dispatchers.IO) { runCatching { Relay.stop(m, sess.id) }.isSuccess }) { delay(400); serverBusy = false } }
                }
            } } }
            side.forEachIndexed { si, sq -> item("side$si") { Card {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Txt("On the side · " + sq.first.take(80), T.small, muted = true, modifier = Modifier.weight(1f))
                    IconAction("x", "Dismiss", Alignment.CenterEnd, 40.dp) { side.removeAt(si) }
                }
                if (sq.second.isEmpty()) Skeleton(24.dp) else if (sq.third) Txt(sq.second, T.small, color = MaterialTheme.colorScheme.primary) else MarkdownText(sq.second)
            } } }
            if (working) item { WorkingIndicator() }
            if (!working && sess.id.isNotEmpty() && msgs.lastOrNull { it.role != "meta" }?.role == "assistant" && parts.any { it.tool && it.name in setOf("Edit", "Write", "MultiEdit", "NotebookEdit") }) item {
                ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Chip("Open a PR", false) { input = "Open a pull request with these changes."; send() }
                    Chip("Show diff", false) { input = "Show me the diff of what you changed."; send() }
                }
            }
            if (sharedChat) gInfo?.let { gi -> item {
                Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    gi.reqs.filter { System.currentTimeMillis() - it.ts < 15 * 60_000L || it.status == "pending" }.take(4).reversed().forEach { q ->
                        val label = when (q.status) { "pending" -> "Waiting for ${q.toName.ifBlank { gi.host }} to approve"; "approved" -> "Approved, starting"; "running" -> "Running"; "done" -> "Done"; "denied" -> "Not run"; else -> "Failed" }
                        Txt("$label${if (q.edited) " (changed by ${q.toName.ifBlank { gi.host }})" else ""}: \"${q.text.take(70)}\"", T.small, color = if (q.status == "pending") cs.primary else cs.onSurfaceVariant)
                    }
                    if (guest && gi.auto && choice == "host") Txt("${gi.host} gave you full permission: what you send runs at once.", T.small, color = cs.primary)
                }
            } }
            item { Spacer(Modifier.height(4.dp)) }
        }
        }
        err?.let { e ->
            Txt(e, T.small, color = cs.primary, modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp))
            var shown by remember(e) { mutableStateOf("") }
            Row(Modifier.padding(horizontal = 14.dp), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TextAction("Details") { scope.launch { shown = runCatching { withContext(Dispatchers.IO) { Relay.logs(m) } }.getOrElse { "Could not read the server log: " + (it.message ?: "") } } }
                TextAction("Report") { scope.launch { val l = shown.ifBlank { withContext(Dispatchers.IO) { runCatching { Relay.logs(m) }.getOrDefault("(not available)") } }; Ui.supportDraft = "Something went wrong in a chat.\n\nWhat I saw: $e\nServer: ${m.name}\nPhone app: ${Updates.current(c)}\n\nServer log:\n" + l; Ui.openSupport = true; Ui.tab = 3 } }
            }
            if (shown.isNotBlank()) Txt(shown, T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace, fontSize = 11.sp), muted = true, modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp))
        }
        asks.filter { it.kind != "permission" && it.kind != "request" }.forEach { a -> AskCard(m, a) { asks = asks - a } }
        if (files.isNotEmpty() || uploading) Row(Modifier.padding(horizontal = 20.dp).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            files.toList().forEach { f ->
                val th = Thumbs.map[f.second]
                if (th != null) Box(Modifier.size(64.dp)) {
                    androidx.compose.foundation.Image(th.asImageBitmap(), f.first, Modifier.matchParentSize().clip(RoundedCornerShape(12.dp)), contentScale = androidx.compose.ui.layout.ContentScale.Crop)
                    Box(Modifier.align(Alignment.TopEnd).size(24.dp).clip(RoundedCornerShape(50)).background(androidx.compose.ui.graphics.Color(0xB3000000)).pressable { files.remove(f) }, contentAlignment = Alignment.Center) { Glyph("x", 14.dp, androidx.compose.ui.graphics.Color.White) }
                } else Chip("${f.first.takeLast(24)}  ×", true) { files.remove(f) }
            }
            if (uploading) Txt("Uploading…", T.small, muted = true, modifier = Modifier.padding(vertical = 8.dp))
        }
        if (sess.id.isNotEmpty() && !guest) PlanDock(m, sess.id, working)
        // a chat left alone for a while loses its cache on Claude's side: the next message reads the whole conversation again, which can use a big piece of the session at once
        run {
            var gone by remember(sess.id) { mutableStateOf(false) }
            val idle = sess.mtime > 0 && System.currentTimeMillis() - sess.mtime > 3_600_000L
            androidx.compose.animation.AnimatedVisibility(!gone && !working && idle && !guest && msgs.size >= 12 && input.isEmpty()) {
                Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp).clip(RoundedCornerShape(16.dp)).background(cs.surfaceContainerHigh).clickable(onClickLabel = "Hide") { gone = true }.padding(horizontal = 14.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                    Txt("This chat has been quiet for a while. Claude has to read the whole conversation again, so the first message can use a big part of your session. A short chat or a new one is cheaper.", T.small, muted = true, modifier = Modifier.weight(1f))
                }
            }
        }
        val perm = asks.firstOrNull { it.kind == "permission" }
        val reqAsk = asks.firstOrNull { it.kind == "request" && it.forMember.isEmpty() }
        val incoming = if (guest) gInfo?.incoming?.firstOrNull { it.status == "pending" && it.id !in handledInc } else null
        if (perm != null) PermDock(m, perm) { asks = asks - perm }   // the approval sits right on top of the message box, like in a terminal agent
        else if (reqAsk != null) RequestDock(m, reqAsk) { asks = asks - reqAsk }   // a friend wants to use your Claude
        else if (incoming != null) IncomingDock(gInfo!!, incoming, onDeny = { scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/requests/${incoming.id}", JSONObject().put("decision", "deny")) } } } }) { text, mode, always ->
            handledInc.add(incoming.id); if (always) Shares.setAuto(c, gInfo!!.shareId, incoming.from, mode)
            scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/requests/${incoming.id}", JSONObject().put("decision", "approve").put("text", text).put("mode", mode)) } }.onSuccess { runOwnShared(text, incoming.fromName, incoming.id, mode) }.onFailure { err = it.message } }
        }   // a person asks to use your Claude here
        // the chat's model and effort at a glance ("Opus 5.5 · High"); a tap opens the sheet with every model and the other options
        if (!guest && perm == null && reqAsk == null && incoming == null) {
            LaunchedEffect(m.host, m.port) { Models.load(m) }
            Row(Modifier.fillMaxWidth().background(cs.background).padding(start = 16.dp, end = 14.dp, top = 4.dp)) { ModelChip(if (sess.kind == "talk") "Options" else Models.label(m, model, effort)) { options = true } }
        }
        val boxR = if (Fx.m3) 28.dp else 24.dp
        val boxShape = if (perm != null || reqAsk != null || incoming != null) RoundedCornerShape(0.dp, 0.dp, boxR, boxR) else RoundedCornerShape(boxR)
        Box(Modifier.fillMaxWidth().background(cs.background).padding(start = 14.dp, end = 14.dp, bottom = 12.dp, top = if (perm != null || reqAsk != null || incoming != null) 0.dp else 8.dp)) {
            Row(Modifier.fillMaxWidth().clip(boxShape).background(if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant).let { if (Fx.m3) it else it.border(1.dp, cs.outline, boxShape) }.padding(start = 4.dp, top = 4.dp, bottom = 4.dp, end = 6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                if (!guest) IconAction("clip", "Attach", Alignment.Center) { pick.launch("*/*") }
                if (!guest) IconAction("camera", "Take a photo", Alignment.Center) { runCatching { val f = java.io.File(ctx.cacheDir, "shots").also { it.mkdirs() }.let { d -> java.io.File(d, "photo-" + System.currentTimeMillis() + ".jpg") }; val u = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f); photoUri = u; camera.launch(u) }.onFailure { err = "The camera could not be opened." } }
                if (guest) Spacer(Modifier.width(12.dp))
                Box(Modifier.weight(1f)) { Field(input, { input = it }, if (guest) "Ask ${m.label}'s Claude… they approve it first" else if (sess.id.isEmpty() && sess.kind != "talk") "Describe your idea" else "Message Claude", singleLine = false, bare = true) }
val canStop = working && sess.id.isNotEmpty()
                // while Claude works: what you type is queued with the send button (or sent at once with "Send now" on it), and Stop sits beside it
                val stop = canStop && input.isBlank()
                if (!guest && improveOn && input.isNotBlank() && !working) IconAction("sparkle", if (undoText != null) "Undo the improvement" else "Improve my prompt", Alignment.Center) {
                    val back = undoText
                    if (back != null) { input = back; undoText = null }
                    else if (!improving) { improving = true; val orig = input
                        scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.improve(m, orig) } }.onSuccess { input = it; undoText = orig }.onFailure { err = it.message ?: "Couldn't improve it" }; improving = false } }
                }
                if (!guest && !working && input.isBlank()) IconAction("mic", "Speak your message", Alignment.Center) { runCatching { dictate.launch(android.content.Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH).putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE_MODEL, android.speech.RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)) }.onFailure { err = "This phone has no speech input." } }
                if (canStop && !stop) Box(Modifier.size(40.dp).semantics { contentDescription = "Stop"; role = androidx.compose.ui.semantics.Role.Button }.pressable { scope.launch(Dispatchers.IO) { runCatching { Relay.stop(m, sess.id) }.onFailure { err = "Couldn't stop: " + (it.message ?: "no connection") } } }.clip(RoundedCornerShape(50)).background(cs.surfaceContainerHighest), contentAlignment = Alignment.Center) { MorphGlyph("stop", 20.dp, cs.onSurface) }
                Box(Modifier.size(40.dp).semantics { contentDescription = if (stop) "Stop" else if (canStop) "Queue this message" else if (sending) "Sending" else "Send"; role = androidx.compose.ui.semantics.Role.Button }.pressable { if (stop) scope.launch(Dispatchers.IO) { runCatching { Relay.stop(m, sess.id) }.onFailure { err = "Couldn't stop: " + (it.message ?: "no connection") } } else send() }.clip(RoundedCornerShape(50)).background(cs.primary), contentAlignment = Alignment.Center) {
                    if (sending && !canStop) androidx.compose.material3.CircularProgressIndicator(Modifier.size(20.dp), color = cs.onPrimary, strokeWidth = 2.dp) else MorphGlyph(if (stop) "stop" else "send", 22.dp, cs.onPrimary)
                }
            }
        }
    }
}

/** Claude waiting on you: a permission to allow or deny, or a question with options and a free answer. */
/** The approval prompt, joined to the top of the message box: what Claude wants to do, then Yes / Yes and don't ask again / No. */
/**
 * The plan: Claude's checklist for the newest message, just above the message box. A check for each step that is done,
 * a turning ring for the one it works on now, an empty ring for what is still to come. Read every 2 seconds while
 * Claude works; folded to one line when everything is done (tap to open it again).
 */
/** The steps of the plan (and loading its tools) show in the plan card above the message box, not as tool calls in the chat. */
private fun planTool(name: String, detail: String) = name in setOf("TaskCreate", "TaskUpdate", "TaskList", "TaskGet", "TodoWrite") || (name == "ToolSearch" && Regex("Task(Create|Update)|TodoWrite").containsMatchIn(detail))

@Composable
private fun PlanDock(m: Machine, id: String, working: Boolean) {
    var items by remember(id) { mutableStateOf<List<Pair<String, String>>>(emptyList()) }
    var open by remember(id) { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(id, working) {
        while (true) {
            val got = withContext(Dispatchers.IO) { Relay.plan(m, id) }
            if (got != items) items = got
            delay(if (working) 2_000 else 20_000)
        }
    }
    val cs = MaterialTheme.colorScheme
    androidx.compose.animation.AnimatedVisibility(items.isNotEmpty() && working, enter = androidx.compose.animation.expandVertically(Spr.move()) + androidx.compose.animation.fadeIn(Spr.fade()),   // only while Claude is working: after the run, a step that was left as "in progress" must not keep spinning
        exit = androidx.compose.animation.shrinkVertically(Spr.move()) + androidx.compose.animation.fadeOut(Spr.fade())) {
        val done = items.count { it.second == "completed" }; val all = done == items.size
        val isOpen = open ?: !all
        val now = items.firstOrNull { it.second == "in_progress" }
        Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp).clip(RoundedCornerShape(20.dp)).background(cs.surfaceContainerHigh)
            .animateContentSize(Spr.move())) {
            Row(Modifier.fillMaxWidth().clickable(onClickLabel = if (isOpen) "Fold the plan" else "Show the plan") { open = !isOpen }.padding(horizontal = 16.dp, vertical = 12.dp), verticalAlignment = Alignment.CenterVertically) {
                Txt("Plan", T.small.copy(fontWeight = FontWeight.Bold), color = cs.primary)
                Spacer(Modifier.width(10.dp))
                Txt(if (all) "All ${items.size} steps done" else "$done of ${items.size} done" + (if (!isOpen && now != null) " · ${now.first}" else ""), T.small, muted = true, maxLines = 1, modifier = Modifier.weight(1f))
                val turn by androidx.compose.animation.core.animateFloatAsState(if (isOpen) 180f else 0f, Spr.move(), label = "chev")
                Box(Modifier.graphicsLayer { rotationZ = turn }) { Glyph("chevd", 18.dp) }
            }
            val frac by androidx.compose.animation.core.animateFloatAsState(done.toFloat() / items.size.coerceAtLeast(1), Spr.move(), label = "frac")
            Box(Modifier.fillMaxWidth().height(2.dp).background(cs.outlineVariant)) { Box(Modifier.fillMaxHeight().fillMaxWidth(frac).background(cs.primary)) }
            if (isOpen) Column(Modifier.padding(start = 16.dp, end = 16.dp, top = 10.dp, bottom = 12.dp).heightIn(max = 220.dp).verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                items.forEach { (text, st) -> PlanStep(text, st) }
            }
        }
    }
}

@Composable
private fun PlanStep(text: String, status: String) {
    val cs = MaterialTheme.colorScheme
    Row(verticalAlignment = Alignment.Top) {
        Box(Modifier.padding(top = 1.dp).size(20.dp), contentAlignment = Alignment.Center) {
            when (status) {
                "completed" -> {
                    val pop = remember { androidx.compose.animation.core.Animatable(0.6f) }
                    LaunchedEffect(Unit) { pop.animateTo(1f, androidx.compose.animation.core.spring(dampingRatio = 0.45f, stiffness = 500f)) }
                    androidx.compose.foundation.Canvas(Modifier.size(20.dp).graphicsLayer { scaleX = pop.value; scaleY = pop.value }) {
                        drawCircle(cs.primary)
                        val p = androidx.compose.ui.graphics.Path().apply { moveTo(size.width * .28f, size.height * .53f); lineTo(size.width * .44f, size.height * .68f); lineTo(size.width * .73f, size.height * .36f) }
                        drawPath(p, cs.onPrimary, style = androidx.compose.ui.graphics.drawscope.Stroke(2.2.dp.toPx(), cap = androidx.compose.ui.graphics.StrokeCap.Round, join = androidx.compose.ui.graphics.StrokeJoin.Round))
                    }
                }
                "in_progress" -> {
                    val tr = androidx.compose.animation.core.rememberInfiniteTransition(label = "spin")
                    val a by tr.animateFloat(0f, 360f, androidx.compose.animation.core.infiniteRepeatable<Float>(androidx.compose.animation.core.tween(900, easing = androidx.compose.animation.core.LinearEasing)), label = "a")
                    androidx.compose.foundation.Canvas(Modifier.size(20.dp).graphicsLayer { rotationZ = if (Fx.motion) a else 0f }) {
                        val w = 2.4.dp.toPx(); val r = size.minDimension / 2 - w / 2
                        drawCircle(cs.primary.copy(alpha = .22f), r, style = androidx.compose.ui.graphics.drawscope.Stroke(w))
                        drawArc(cs.primary, -90f, 110f, false, androidx.compose.ui.geometry.Offset(w / 2, w / 2), androidx.compose.ui.geometry.Size(size.width - w, size.height - w), style = androidx.compose.ui.graphics.drawscope.Stroke(w, cap = androidx.compose.ui.graphics.StrokeCap.Round))
                    }
                }
                else -> androidx.compose.foundation.Canvas(Modifier.size(20.dp)) { val w = 2.dp.toPx(); drawCircle(cs.outline, size.minDimension / 2 - w / 2, style = androidx.compose.ui.graphics.drawscope.Stroke(w)) }
            }
        }
        Spacer(Modifier.width(12.dp))
        Txt(text, T.body.copy(fontWeight = if (status == "in_progress") FontWeight.SemiBold else FontWeight.Normal), color = if (status == "completed") cs.onSurfaceVariant else cs.onSurface, modifier = Modifier.weight(1f))
    }
}

@Composable
private fun PermDock(m: Machine, a: CallEvent, done: () -> Unit) {
    val scope = rememberCoroutineScope()
    val cs = MaterialTheme.colorScheme
    val dark = cs.background.luminance() < .5f
    fun decide(b: String) { scope.launch(Dispatchers.IO) { runCatching { CallApi.decide(m, a.req, b) } }; done() }
    val shape = RoundedCornerShape(topStart = 22.dp, topEnd = 22.dp)
    val againLabel = if (a.tool == "Bash") (if (a.suggest.isNotEmpty()) "Yes, and don't ask again for \"${a.suggest}\"" else null) else if (a.tool.isNotEmpty()) "Yes, and don't ask again for ${a.tool} in this chat" else null
    Column(Modifier.fillMaxWidth().background(cs.background).padding(start = 14.dp, end = 14.dp, top = 8.dp)) {
        Column(Modifier.fillMaxWidth().clip(shape).background(cs.surfaceVariant).border(1.dp, cs.primary, shape).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(if (a.tool.isNotEmpty()) "Claude wants to use ${a.tool}" else "Claude needs your OK")
            Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).background(if (dark) Color(0xFF141312) else Color(0xFF2A2823)).horizontalScroll(rememberScrollState()).padding(horizontal = 12.dp, vertical = 10.dp)) {
                val lines = if (a.detail.isNotBlank()) a.detail.lines().take(16) else listOf(a.text)
                lines.forEachIndexed { i, l ->
                    val col = when { l.startsWith("+ ") -> Color(0xFF8FD3A5); l.startsWith("- ") -> Color(0xFFF09A8C); a.tool != "Bash" && i == 0 && a.detail.isNotBlank() -> Color(0xFF9A968C); else -> Color(0xFFF1EEE6) }
                    Text(l, style = T.small.copy(fontFamily = FontFamily.Monospace, fontSize = 12.sp), color = col, softWrap = false)
                }
            }
            val opts = listOfNotNull("Yes" to "allow", if (againLabel != null) againLabel to "allow_always" else null, "No" to "deny")
            opts.forEachIndexed { i, (label, b) ->
                Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).border(1.dp, if (b == "deny") cs.outline else cs.primary.copy(alpha = .6f), RoundedCornerShape(12.dp)).clickable { decide(b) }.padding(horizontal = 12.dp, vertical = 11.dp), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.clip(RoundedCornerShape(6.dp)).background(softFill()).padding(horizontal = 8.dp, vertical = 2.dp)) { Txt("${i + 1}", T.small.copy(fontFamily = FontFamily.Monospace, fontWeight = FontWeight.Bold), color = if (b == "deny") cs.onSurfaceVariant else cs.primary) }
                    Spacer(Modifier.width(12.dp))
                    Txt(label, T.body)
                }
            }
        }
    }
}

@Composable
private fun AskCard(m: Machine, a: CallEvent, done: () -> Unit) {
    val scope = rememberCoroutineScope()
    val cs = MaterialTheme.colorScheme
    var text by remember(a.req) { mutableStateOf("") }
    val picked = remember(a.req) { mutableStateListOf<String>() }
    fun send(answer: String) { scope.launch(Dispatchers.IO) { runCatching { Relay.answer(m, a.req, answer) } }; done() }
    fun decide(b: String) { scope.launch(Dispatchers.IO) { runCatching { CallApi.decide(m, a.req, b) } }; done() }
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp).clip(RoundedCornerShape(14.dp)).background(cs.surfaceVariant).border(1.dp, cs.primary, RoundedCornerShape(14.dp)).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (a.kind == "limit") {
            Label("Usage limit reached")
            Txt(a.text, T.small, muted = true)
            Button("Continue when it's back", Modifier.fillMaxWidth()) { decide("continue") }
            TextAction("Not now") { decide("skip") }
        } else         if (a.kind == "permission") {
            Label("Claude needs your OK")
            Txt(a.text, T.small.copy(fontFamily = FontFamily.Monospace))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) { Button("Allow") { decide("allow") }; TextAction("Deny") { decide("deny") } }
        } else {
            Label("Claude asks")
            Txt(a.question.ifEmpty { a.text }, T.body)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                a.options.forEach { o -> Chip(o, o in picked) { if (a.multi) { if (o in picked) picked.remove(o) else picked.add(o) } else send(o) } }
            }
            Field(text, { text = it }, "Or type your own answer")
            Button(if (a.multi) "Send choices" else "Send", Modifier.fillMaxWidth()) { val r = (picked + text.trim()).filter { it.isNotBlank() }.joinToString(", "); if (r.isNotBlank()) send(r) }
        }
    }
}
