package dev.voer.hearth

import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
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
    val fieldShape = Rounded(if (Fx.m3) (if (singleLine) 28.dp else 24.dp) else 16.dp)
    Box(if (bare) modifier.fillMaxWidth().padding(vertical = 10.dp) else if (Fx.m3) modifier.fillMaxWidth().clip(fieldShape).background(cs.surfaceContainerHigh).border(2.dp, if (focused) cs.primary else Color.Transparent, fieldShape).padding(horizontal = 20.dp, vertical = 16.dp)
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
        val out = ArrayList<Triple<Boolean, String, String>>()  // (isCode, text, language)
        var code = false; var lang = ""
        val cur = StringBuilder()
        for (line in text.lines()) {
            if (line.trimStart().startsWith("```")) { if (cur.isNotEmpty() || code) out += Triple(code, cur.toString().trimEnd('\n'), lang); cur.clear(); code = !code; lang = if (code) line.trim().trimStart('`').substringBefore(' ') else ""; continue }
            cur.append(line).append('\n')
        }
        if (cur.isNotEmpty()) out += Triple(code, cur.toString().trimEnd('\n'), lang)
        out
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        parts.forEach { (isCode, body, lang) ->
            if (isCode) {
                val dk = cs.background.luminance() < .5f
                Box(Modifier.fillMaxWidth().clip(Rounded(if (Fx.m3) 20.dp else 12.dp)).background(if (dk) Color(0xFF1A1816) else Color(0xFF2A2623))
                    .horizontalScroll(rememberScrollState()).padding(horizontal = 16.dp, vertical = 14.dp)) { Text(remember(body, lang) { Code.paint(body, lang) }, style = T.small.copy(fontFamily = FontFamily.Monospace, fontSize = 13.sp, lineHeight = 19.sp, letterSpacing = 0.sp), color = Code.Ink) }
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
                                Box(Modifier.width(3.dp).fillMaxHeight().clip(Rounded(2.dp)).background(cs.outline))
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
    val box = Modifier.clip(Rounded(if (Fx.m3) 20.dp else 12.dp)).then(if (Fx.m3) Modifier.background(cs.surfaceContainerLow) else Modifier.border(1.dp, cs.outlineVariant, Rounded(12.dp)))
    Column(if (wide) Modifier.horizontalScroll(rememberScrollState()).then(box) else Modifier.fillMaxWidth().then(box)) {
        rows.forEachIndexed { i, row ->
            if (i > 0 && !Fx.m3) Box((if (wide) Modifier.width((n * 132).dp) else Modifier.fillMaxWidth()).height(1.dp).background(cs.outlineVariant))
            Row(if (i == 0) Modifier.background(if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant) else Modifier) {
                for (k in 0 until n) Text(inline(row.getOrElse(k) { "" }, cs.primary, cs.surfaceVariant), style = T.small.copy(fontSize = 14.sp, lineHeight = 19.sp, fontWeight = if (i == 0) FontWeight.SemiBold else FontWeight.Normal), color = cs.onSurface,
                    modifier = (if (wide) Modifier.width(132.dp) else Modifier.weight(1f)).padding(horizontal = 12.dp, vertical = 8.dp))
            }
        }
    }
}

private fun copyText(c: android.content.Context, text: String) {
    (c.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("Hearth", text))
    Toast.makeText(c, "Copied", Toast.LENGTH_SHORT).show()
}

/** A quiet icon under an answer: small and grey, but as easy to hit as any other button. */
@Composable
private fun SmallAction(glyph: String, desc: String, onClick: () -> Unit) =
    Box(Modifier.size(48.dp).clip(Rounded(50)).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = desc, onClick = onClick).semantics { contentDescription = desc }, contentAlignment = Alignment.Center) { Glyph(glyph, 18.dp) }

/** Under an answer of Claude: its time and Copy; the newest one can also be read aloud and shared. */
@Composable
private fun AnswerFoot(ts: Long, text: String, speaker: ReadAloud? = null) {
    val c = LocalContext.current
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (ts > 0) Txt(clock(c, ts), T.small.copy(fontSize = 12.sp), muted = true)
        if (text.isNotBlank()) SmallAction("copy", "Copy") { copyText(c, text) }
        if (speaker != null) {
            SmallAction(if (speaker.speaking) "stop" else "volume", if (speaker.speaking) "Stop reading" else "Read aloud") { speaker.toggle(text) }
            SmallAction("share", "Share") { c.startActivity(android.content.Intent.createChooser(android.content.Intent(android.content.Intent.ACTION_SEND).setType("text/plain").putExtra(android.content.Intent.EXTRA_TEXT, text), null)) }
        }
    }
}

/** A message a person wrote. Press and hold copies all of it, so it needs no button. */
@OptIn(androidx.compose.foundation.ExperimentalFoundationApi::class)
@Composable
private fun PersonBubble(shape: RoundedCornerShape, copy: String, content: @Composable () -> Unit) {
    val c = LocalContext.current
    val src = remember { androidx.compose.foundation.interaction.MutableInteractionSource() }
    Box(Modifier.widthIn(max = 320.dp).clip(shape).background(softFill())
        .combinedClickable(interactionSource = src, indication = null, onLongClickLabel = "Copy message", onLongClick = { copyText(c, copy) }, onClick = {})
        .padding(horizontal = 14.dp, vertical = 11.dp)) { androidx.compose.foundation.text.selection.DisableSelection { content() } }
}

/** Claude's plan before it builds: read it, then approve it (Claude starts working) or just reply to change it. */
@Composable
private fun PlanCard(plan: String, active: Boolean, onApprove: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    Column(Modifier.fillMaxWidth().clip(Rounded(18.dp)).background(cs.surfaceVariant).border(1.dp, cs.outline, Rounded(18.dp)).padding(16.dp)) {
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

/** One step of Claude: what it does in words; tap it for the exact command and what came out. */
/** The lines an edit took away and put in, with a sign in front as well as a colour. */
@Composable
private fun ChangeLines(change: String, max: Int) {
    val l = change.lines()
    Column(Modifier.fillMaxWidth().clip(Rounded(if (Fx.m3) 14.dp else 10.dp)).background(Color(0xFF1A1816)).horizontalScroll(rememberScrollState()).padding(vertical = 8.dp).width(IntrinsicSize.Max)) {
        l.take(max).forEach { x ->
            val plus = x.startsWith("+"); val minus = x.startsWith("-")
            Text((if (plus) "+ " else if (minus) "− " else "  ") + x.drop(1).replace("\t", "  "), style = T.small.copy(fontFamily = FontFamily.Monospace, fontSize = 12.sp, lineHeight = 18.sp, letterSpacing = 0.sp), softWrap = false,
                color = if (plus) Code.Plus else if (minus) Code.Minus else Code.Ink, modifier = Modifier.fillMaxWidth().background(if (plus) Code.PlusBack else if (minus) Code.MinusBack else Color.Transparent).padding(horizontal = 12.dp))
        }
    }
    if (l.size > max) Txt("${l.size - max} more lines, tap to see them", T.small.copy(fontSize = 12.sp), muted = true, modifier = Modifier.padding(top = 4.dp))
}

@Composable
private fun ToolCard(title: String, name: String, detail: String, result: String?, err: Boolean, at: Long = 0, change: String = "") {
    val c = LocalContext.current
    var open by remember { mutableStateOf(false) }
    val cs = MaterialTheme.colorScheme
    val shape = Rounded(if (Fx.m3) 20.dp else 12.dp)
    Column(Modifier.fillMaxWidth().clip(shape).background(cs.surfaceVariant).then(if (Fx.m3) Modifier else Modifier.border(1.dp, cs.outline, shape))
        .clickable(onClickLabel = if (open) "Show less" else "Show everything") { open = !open }.heightIn(min = 48.dp).padding(horizontal = if (Fx.m3) 16.dp else 12.dp, vertical = 9.dp), verticalArrangement = Arrangement.Center) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(title, style = T.small.copy(fontWeight = FontWeight.Medium), color = cs.onSurface, maxLines = if (open) Int.MAX_VALUE else 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f))
            Spacer(Modifier.width(8.dp))
            if (change.isNotEmpty()) { Txt(Code.counts(change), T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.primary); Spacer(Modifier.width(8.dp)) }
            else if (at > 0) { Txt(clock(c, at), T.small.copy(fontSize = 12.sp), muted = true); Spacer(Modifier.width(8.dp)) }
            Txt(if (result == null) "…" else if (err) "Failed" else "✓", T.small, color = if (err) cs.error else cs.onSurfaceVariant)
        }
        if (change.isNotEmpty()) { Spacer(Modifier.height(6.dp)); ChangeLines(change, if (open) Int.MAX_VALUE else 6); Spacer(Modifier.height(3.dp)) }   // what it changed, right here
        if (open) {
            val mono = T.small.copy(fontFamily = FontFamily.Monospace, fontSize = 12.sp, lineHeight = 17.sp)
            Spacer(Modifier.height(6.dp)); Txt(Ask.toolName(name).ifEmpty { "Tool" }, T.small.copy(fontSize = 12.sp, fontWeight = FontWeight.SemiBold), muted = true)
            if (detail.isNotEmpty()) { Spacer(Modifier.height(4.dp)); Txt(detail, mono) }
            if (!result.isNullOrEmpty() && (change.isEmpty() || err)) { Spacer(Modifier.height(6.dp)); Txt(result.take(1500), mono, color = cs.onSurfaceVariant) }
        }
    }
}

/** What stays behind in the chat after an approval: "You allowed: npm install …  08:41". */
@Composable
private fun DecisionLine(d: Decision) {
    val c = LocalContext.current
    val what = d.text.substringAfter(": ", Ask.toolName(d.text)).replace(Regex("\\s+"), " ").trim().let { if (it.startsWith("/") && !it.contains(' ')) short(it) else it }.let { if (it.length > 60) it.take(60).trimEnd() + " …" else it }
    val said = when (d.result) { "allowed by you" -> "You allowed"; "denied by you" -> "You did not allow"; else -> "No answer in time, so not allowed" }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Glyph(if (d.result == "allowed by you") "check" else "x", 14.dp)
        Spacer(Modifier.width(6.dp))
        Txt("$said: $what  ${clock(c, d.at)}", T.small.copy(fontSize = 12.sp, lineHeight = 17.sp), muted = true, modifier = Modifier.weight(1f))
    }
}

/** Where each decision belongs: after the message with this number. [live]: when the steps of the run that goes on now began; those come after all messages (Int.MAX_VALUE). -1: older than what is shown. */
private fun decisionSpots(msgs: List<Msg>, all: List<Decision>, live: Long?): Map<Int, List<Decision>> = if (all.isEmpty()) emptyMap() else all.groupBy { d ->
    if (live != null && d.at >= live - 2_000) Int.MAX_VALUE
    else if (msgs.none { it.ts > 0 }) msgs.size - 1
    else msgs.indexOfLast { it.ts in 1L..d.at }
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
    LaunchedEffect(Ui.startNew) { if (Ui.startNew) { Ui.startNew = false; view = freshChat(machines, c) } }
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
        is View.Home -> Home(machines, guests, { machines = it; Store.saveMachines(c, it); CallService.sync(c) }, { view = freshChat(machines, c) }, { m -> view = View.Chat(m, Sess("", "New talk", "", 0, false, kind = "talk")) }, { joinOpen = true }) { m, s -> view = View.Chat(m, s) }
        is View.New -> NewSession(machines, { view = View.Home }) { m, path, kind, asRoot -> view = View.Chat(m, Sess("", if (kind == "talk") "New talk" else "New chat", path, 0, false, kind = kind, root = asRoot)) }
        is View.Chat -> Chat(v.m, v.s, v.voice, onPlace = { view = View.New }, onClear = { view = View.Chat(v.m, Sess("", "New chat", v.s.cwd, 0, false, kind = v.s.kind, root = v.s.root)) }) { view = View.Home }
    }
    }
}

@Composable
private fun Home(machines: List<Machine>, guests: List<Machine>, save: (List<Machine>) -> Unit, newSession: () -> Unit, talk: (Machine) -> Unit, join: () -> Unit, open: (Machine, Sess) -> Unit) {
    val c = LocalContext.current
    // the last known lists show at once (also when you come back from a chat or open the app); the fresh ones replace them
    val lists = remember { mutableStateMapOf<String, List<Sess>?>().apply { putAll(SessCache.all(c)) } }
    val errs = remember { mutableStateMapOf<String, String>() }
    val waiting = remember { mutableStateMapOf<String, Set<String>>() }   // per computer: the chats where a permission or a question waits for you
    val online = rememberPhoneOnline()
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
    LaunchedEffect(machines, guests, refreshTick, online) {   // the phone is back on a network: ask at once
        while (true) {
            // every computer is asked at the same time and shows up as soon as it answers; a computer that is off must not hold the others back
            (machines + guests).map { mm -> launch { val k = mm.host + "|" + mm.token.take(8); runCatching { withContext(Dispatchers.IO) { Relay.sessions(mm) } }.onSuccess { SessCache.put(c, k, it) }.onSuccess { errs.remove(k) }.onFailure { errs[k] = friendlyError(it, mm.name).replace(" Your message is back in the box.", "").replace(" Your message is back in the box: try again in a moment.", " Try again in a moment.").replace(" Your message is back in the box: try again.", "") }
                .fold({ lists[k] = it }, { e -> if ((e is ApiException && e.code in listOf(401, 403, 404)) || !lists.containsKey(k)) lists[k] = null }) } }.forEach { it.join() }   // no connection: the last known list stays, so you can still read
            machines.forEach { mm -> launch { val k = mm.host + "|" + mm.token.take(8); runCatching { withContext(Dispatchers.IO) { CallApi.pending(mm) } }
                .onSuccess { l -> waiting[k] = l.filter { it.session.isNotEmpty() && (it.kind == "permission" || it.kind == "question" || (it.kind == "request" && it.forMember.isEmpty())) }.map { it.session }.toSet() }.onFailure { waiting.remove(k) } } }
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
    var onlyNeeds by remember { mutableStateOf(false) }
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
                Box(Modifier.size(48.dp).clip(Rounded(50)).background(if (Fx.m3) MaterialTheme.colorScheme.surfaceContainerHigh else MaterialTheme.colorScheme.surfaceVariant).border(1.dp, if (Fx.m3) Color.Transparent else MaterialTheme.colorScheme.outline, Rounded(50))
                    .clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "Talk") { talk(machines.firstOrNull { it.secure } ?: machines.first()) }, contentAlignment = Alignment.Center) { Glyph("mic", 22.dp) }
                if (!Fx.m3) Box(Modifier.size(48.dp).tourTarget("new").clip(Rounded(50)).background(MaterialTheme.colorScheme.primary).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "New chat") { newSession() }.semantics { contentDescription = "New chat" }, contentAlignment = Alignment.Center) {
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
                    if (own) TextAction("Delete", danger = true) { delChat = mm to sx; actChat = null }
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
            confirmButton = { TextAction("Delete", danger = true) { delChat = null; scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(mm, "/sessions/${sx.id}/delete", JSONObject()) } }.onSuccess { MsgCache.drop(c, sx.id); val k = mm.host + "|" + mm.token.take(8); lists[k] = lists[k]?.filter { it.id != sx.id } }.onFailure { delErr = it.message ?: "Couldn't delete it" } } } },
            dismissButton = { TextAction("Cancel") { delChat = null } }) }
        delErr?.let { Txt(it, T.small, color = MaterialTheme.colorScheme.error) }
        fun key(mm: Machine) = mm.host + "|" + mm.token.take(8)
        // the server holds every chat, so its list is the list (same as on the desktop app); other computers only fill in what it lacks
        val hub = machines.firstOrNull { it.secure && lists[key(it)] != null }
        val merged = (machines + guests).flatMap { mm -> (lists[key(mm)] ?: emptyList()).map { mm to it } }
            .groupBy { (mm, s) -> if (mm.guest) mm.share + ":" + s.id else s.id }.values.map { g ->
                g.firstOrNull { (mm, _) -> mm === hub } ?: g.reduce { a, b -> if (a.second.running != b.second.running) (if (a.second.running) a else b) else if (b.second.mtime > a.second.mtime + 2500) b else a }
            }.sortedByDescending { (_, s) -> s.mtime }
            .map { (mm, s) -> mm to (Store.chatName(c, s.id).takeIf { it.isNotBlank() }?.let { n -> s.copy(title = n) } ?: s) }
        val needIds = waiting.values.flatten().toSet()
        fun needs(mm: Machine, s: Sess) = !mm.guest && s.id in needIds
        val needCount = merged.count { (mm, s) -> needs(mm, s) }
        LaunchedEffect(needCount) { if (needCount == 0) onlyNeeds = false }   // everything answered: back to all chats
        val needsOn = onlyNeeds && needCount > 0
        ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp), scroll = true) {
            Chip("All", !onlyWorking && !onlyShared && !needsOn) { onlyWorking = false; onlyShared = false; onlyNeeds = false }
            if (needCount > 0) Chip("Needs you ($needCount)", needsOn) { onlyNeeds = true; onlyWorking = false; onlyShared = false }
            Chip("Working", onlyWorking) { onlyWorking = true; onlyShared = false; onlyNeeds = false }
            Chip("Shared", onlyShared) { onlyShared = true; onlyWorking = false; onlyNeeds = false }
        }
        val offline = machines.filter { errs.containsKey(key(it)) }
        val cachedAt = (if (online) offline else machines).maxOfOrNull { SessCache.at(key(it)) } ?: 0L
        val from = if (cachedAt > 0 && lists.values.any { !it.isNullOrEmpty() }) " These are the chats from ${clock(c, cachedAt)}." else ""
        if (!online) Txt("Your phone is offline.$from", T.small)
        else {   // a computer that is off is normal: one quiet line; only the server (which holds every chat) gets the full explanation and a restart button
            val offPcs = offline.filter { !it.secure }; val offSrv = offline.filter { it.secure }
            if (offPcs.isNotEmpty()) Txt("Can't reach " + offPcs.joinToString { it.name } + ". It may be off." + (if (offSrv.isEmpty()) from else ""), T.small, muted = true)
            if (offSrv.isNotEmpty()) {
                val why = offSrv.mapNotNull { errs[key(it)] }.firstOrNull { !it.startsWith("Can't reach") }
                Txt("Can't reach " + offSrv.joinToString { it.name } + " right now" + (if (why != null) " ($why)" else "") + ".$from It tries again by itself.", T.small, muted = true)
                val srv = offSrv.first()
                TextAction("Restart ${srv.name}") { scope.launch { delErr = (Updates.restartServer(srv, false) ?: "Restarting… it is back in a few seconds.") } }
            }
        }
        val all = merged.filter { (mm, s) -> (if (needsOn) needs(mm, s) else if (onlyShared) (mm.guest || s.shared > 0) else onlyWorking || needs(mm, s) || !(mm.guest || s.shared > 0)) && (!onlyWorking || s.running || s.busy) && (query.isBlank() || (s.title + " " + folder(s.cwd)).contains(query.trim(), ignoreCase = true)) }
        if (all.isEmpty() && lists.size < machines.size + guests.size && query.isBlank()) { Skeleton(76.dp); Skeleton(76.dp); Skeleton(76.dp) }   // the list has its shape while it loads
        if (all.isEmpty() && hits.isEmpty() && offline.size < machines.size && lists.size == machines.size + guests.size) EmptyState(if (query.isNotBlank()) "No chat matches" else if (onlyWorking) "Nothing is running" else if (onlyShared) "No shared chats yet" else "No chats yet", if (query.isNotBlank() || onlyWorking || onlyShared) null else "Tap the plus to start one.")
        if (onlyShared && query.isBlank()) androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterStart) { TextAction("Join a shared chat") { join() } }
        val inText = hits.filter { h -> all.none { it.second.id == h.second.id } }   // a chat already in the list by its title is not shown twice
        if (inText.isNotEmpty()) { Label("In messages"); inText.forEach { (mm, s, snip) -> Card(Modifier.pressable { open(mm, s) }) { androidx.compose.foundation.text.selection.DisableSelection { Txt(Store.chatName(c, s.id).ifBlank { s.title }, T.body.copy(fontWeight = FontWeight.SemiBold)); Spacer(Modifier.height(2.dp)); Txt(snip, T.small, muted = true) } } } }
        // what waits for you comes first, then the same as the desktop: "Pinned", then Today / Yesterday / This week / Older
        val needPart = all.filter { (mm, s) -> needs(mm, s) }
        val pinnedPart = all.filter { (mm, s) -> !needs(mm, s) && prefsRev >= 0 && Store.pinned(c, s.id) }
        val restPart = all.filter { (mm, s) -> !needs(mm, s) && !(prefsRev >= 0 && Store.pinned(c, s.id)) }.take(60)
        val day0 = java.util.Calendar.getInstance().apply { set(java.util.Calendar.HOUR_OF_DAY, 0); set(java.util.Calendar.MINUTE, 0); set(java.util.Calendar.SECOND, 0); set(java.util.Calendar.MILLISECOND, 0) }.timeInMillis
        fun dayHead(t: Long) = if (t >= day0) "Today" else if (t >= day0 - 86_400_000L) "Yesterday" else if (t >= day0 - 6 * 86_400_000L) "This week" else "Older"
        val heads = query.isBlank()
        val rows = needPart.map { "Needs you" to it } + pinnedPart.map { "Pinned" to it } + restPart.map { (if (heads) dayHead(it.second.mtime) else "") to it }
        // one group per heading: the rows of a group sit close together, round outside and tight inside
        rows.map { if (heads) it.first else "" }.distinct().forEachIndexed { gi, hd ->
            val part = if (heads) rows.filter { it.first == hd } else rows
            androidx.compose.runtime.key("group:" + hd) { Column(verticalArrangement = Arrangement.spacedBy(if (Fx.m3) GROUP_GAP else 14.dp)) {
                if (heads) Label(hd, Modifier.padding(start = 6.dp, top = if (gi == 0) 2.dp else 10.dp, bottom = if (Fx.m3) 6.dp else 0.dp))
                part.forEachIndexed { i, (_, ms) -> val (mm, s) = ms; val need = needs(mm, s); val isPinned = prefsRev >= 0 && Store.pinned(c, s.id)
                    val shape = groupShape(i, part.size)
                    androidx.compose.runtime.key(if (mm.guest) mm.share + ":" + s.id else s.id) { Box((if (gi == 0 && i == 0) Modifier.tourTarget("list") else Modifier).glide()) { val own = !(mm.guest || s.shared > 0)
                    SwipeRow(   // Material 3: swipe right to pin, left to delete (it still asks first)
                        start = SwipeAction("pin", if (isPinned) "Unpin" else "Pin", { MaterialTheme.colorScheme.secondaryContainer }, { MaterialTheme.colorScheme.onSecondaryContainer }) { setPin(s.id, !isPinned) },
                        end = if (own) SwipeAction("trash", "Delete", { MaterialTheme.colorScheme.errorContainer }, { MaterialTheme.colorScheme.onErrorContainer }) { delChat = mm to s } else null,
                        shape = shape) { SessionCard(s, if (mm.guest) "shared by " + mm.label else if (s.shared > 0) "shared with ${s.shared}" else s.elsewhere.ifBlank { null }?.let { "only on $it" }, now, onLong = { actChat = mm to s }, pinned = isPinned, needsYou = need, shape = shape) { open(mm, s) } } } } }
            } }
        }
    }
    }
    }
}

@Composable
private fun SessionCard(s: Sess, machine: String?, now: Long, onLong: (() -> Unit)? = null, pinned: Boolean = false, needsYou: Boolean = false, shape: androidx.compose.ui.graphics.Shape = Rounded(20.dp), onClick: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    val working = s.running || s.busy
    val dark = cs.background.luminance() < .5f
    Row(Modifier.fillMaxWidth().pressable(onLong, shape = shape, onClick = onClick).panel(shape).padding(14.dp), verticalAlignment = Alignment.CenterVertically) { androidx.compose.foundation.text.selection.DisableSelection {   // a long press here is for deleting, not for selecting text
        val name = if (s.kind == "talk") "Talk" else folder(s.cwd)
        val tint = if (systemColors()) cs.primary else listOf(Color(0xFFB04D2A), Color(0xFF3A86E8), Color(0xFF2E9A4E), Color(0xFF8E3FA8), Color(0xFF5E7A92), Color(0xFFB8821F))[Math.floorMod(name.lowercase().hashCode(), 6)]   // every project has its own color, so the list reads at a glance
        Box(Modifier.size(44.dp).clip(Rounded(if (Fx.m3) 22.dp else 14.dp)).background(tint.copy(alpha = if (dark) .26f else .16f)), contentAlignment = Alignment.Center) {
            Txt(name.take(1).uppercase(), T.title.copy(fontSize = 20.sp), color = androidx.compose.ui.graphics.lerp(tint, if (dark) Color.White else Color.Black, if (dark) .5f else .25f))
        }
        Spacer(Modifier.width(14.dp))
        Column(Modifier.weight(1f)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                if (pinned) { Glyph("pin", 14.dp, cs.primary.copy(alpha = .75f), desc = "Pinned"); Spacer(Modifier.width(6.dp)) }
                Text(s.title, style = T.body.copy(fontSize = 16.sp, fontWeight = FontWeight.SemiBold), color = cs.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
            }
            // the state in words, and only when it matters. "Failed" is what the server knows for sure: the run broke off before it was saved
            val state = if (needsYou) "Needs you" else if (working) "Working" else if (s.interrupted) "Failed" else null
            Row(Modifier.padding(top = 2.dp), verticalAlignment = Alignment.CenterVertically) {
                if (needsYou) {
                    Box(Modifier.clip(Rounded(50)).background(cs.primary).padding(horizontal = 8.dp, vertical = 2.dp)) { Txt("Needs you", T.small.copy(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.SemiBold), color = cs.onPrimary, maxLines = 1) }
                    Spacer(Modifier.width(8.dp))
                } else if (state != null) {
                    if (working) { Box(Modifier.size(6.dp).clip(Rounded(50)).background(cs.primary)); Spacer(Modifier.width(6.dp)) }
                    Txt(state, T.small.copy(fontSize = 12.sp, fontWeight = FontWeight.SemiBold), color = if (working) cs.primary else cs.error, maxLines = 1)
                    Spacer(Modifier.width(6.dp))
                }
                Txt((if (state != null && !needsYou) "· " else "") + listOfNotNull(if (state == "Failed") "tap to see your message" else null, name, machine, if (working) null else age(now - s.mtime)).joinToString(" · "),
                    T.small.copy(fontSize = 12.sp), muted = true, modifier = Modifier.weight(1f))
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
    var dropPc by remember { mutableStateOf<Machine?>(null) }
    dropPc?.let { mm -> androidx.compose.material3.AlertDialog(onDismissRequest = { dropPc = null }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Remove ${mm.name}?", T.h2) }, text = { Txt("This phone forgets it. The chats stay on that computer, and you can connect it again later.", T.body) },
        confirmButton = { TextAction("Remove", danger = true) { dropPc = null; commit(machines - mm) } }, dismissButton = { TextAction("Cancel") { dropPc = null } }) }
    Card(Modifier.tourTarget("computers")) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Head("server", "Computers and servers", "The computers and servers this phone talks to. Chats run on whichever you pick. Add one by tapping Connect next to a computer on your Wi-Fi, or with a server address and 6-digit code.", Modifier.weight(1f))
        }
        val how = remember { mutableStateMapOf<String, String>() }   // is it there, and can Claude work on it
        LaunchedEffect(machines) { machines.forEach { mm -> launch { how[mm.host + mm.port] = withContext(Dispatchers.IO) { runCatching { when (org.json.JSONObject(Relay.getJson(mm, "/claude/login")).optString("need")) { "login" -> "Online, but Claude is not logged in there"; "install" -> "Online, but Claude Code is not installed there"; else -> "Online" } }.getOrElse { e -> if (e is ApiException && e.code in listOf(403, 404)) "Online" else "Not reachable now" } } } } }
        machines.forEach { mm ->
            Spacer(Modifier.height(10.dp))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f)) { Txt(mm.name, T.body); Txt(if (mm.secure) "Server · ${mm.host}" else "Computer · ${mm.host}", T.small, muted = true); how[mm.host + mm.port]?.let { h -> Txt(h, T.small, color = if (h == "Online") Color.Unspecified else MaterialTheme.colorScheme.error) } }
                androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterEnd) { TextAction("Remove", danger = true) { dropPc = mm } }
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
            } else ActionRow { TextAction("Enter the address myself") { manual = true }; TextAction("Cancel") { adding = false } }
        } else androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterStart) { TextAction("Add") { adding = true } }
    }
}

/** Your own computers come first; a server is only preselected if it is the only thing connected. */
private fun defaultMachine(machines: List<Machine>, c: android.content.Context): Machine {
    val last = Store.lastMachine(c)
    return machines.firstOrNull { it.host == last && !it.secure } ?: machines.firstOrNull { !it.secure } ?: machines.first()
}

/** The plus: straight to the text box, in the project you worked in last. Only without one you first pick a project. */
private fun freshChat(machines: List<Machine>, c: android.content.Context): View {
    if (machines.isEmpty()) return View.New
    val lists = SessCache.all(c)
    val last = machines.flatMap { mm -> (lists[mm.host + "|" + mm.token.take(8)] ?: emptyList()).filter { it.kind != "talk" && it.cwd.isNotBlank() && !it.root && it.elsewhere.isBlank() && ".hearth-worktrees" !in it.cwd }.map { mm to it } }.maxByOrNull { it.second.mtime } ?: return View.New
    Ui.newWorktree = null; Ui.newRun = "vps"
    return View.Chat(last.first, Sess("", "New chat", last.second.cwd, 0, false, kind = "code"))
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
    LaunchedEffect(Unit) { Ui.newFrom = null }   // a chat you start yourself does not go on from another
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
        confirmButton = { TextAction("Delete", danger = true) {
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
        Header("Which project?") { TextAction("Back", back) }
        ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Chip("Coding", !talk) { talk = false }
            Chip("Talk", talk) { talk = true }
        }
        if (machines.size > 1) {
            Label("Where should it run?")
            Spacer(Modifier.height(8.dp))
            ChipRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                machines.sortedBy { it.secure }.forEach { mm -> Chip(mm.name, mm == m) { sel = mm } }
            }
            if (m.secure) {
                var pcs by remember(m) { mutableStateOf<List<Computer>>(emptyList()) }
                LaunchedEffect(m) { Ui.newRun = "vps"; runCatching { withContext(Dispatchers.IO) { Relay.computers(m) } }.onSuccess { pcs = it.filter { x -> x.kind == "computer" } } }
                if (pcs.isNotEmpty()) {
                    Label("Which computer should work on it?")
                    Spacer(Modifier.height(8.dp))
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
        val ps = projects
        if (ps == null && err == null) Loading()
        if (delMsg.isNotEmpty()) Txt(delMsg, T.small, muted = true)
        if (ps != null && ps.isNotEmpty()) Column(verticalArrangement = Arrangement.spacedBy(if (Fx.m3) GROUP_GAP else 14.dp)) { ps.forEachIndexed { i, p ->
            Row(Modifier.fillMaxWidth().pressable({ if (root != null) delProj = p }, shape = groupShape(i, ps.size)) { pick(p.path) }.panel(groupShape(i, ps.size)).padding(horizontal = 20.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) { androidx.compose.foundation.text.selection.DisableSelection {
                Glyph("folder", 22.dp, MaterialTheme.colorScheme.primary); Spacer(Modifier.width(16.dp))
                Column { Txt(p.name, T.body.copy(fontWeight = FontWeight.SemiBold)); Txt(short(p.path), T.small, muted = true) } } }
        } }
        if (ps != null && ps.isEmpty() && root == null) Txt("No projects on ${m.name} yet. Start a chat in a folder from your computer first.", T.small, muted = true)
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
                Switch(separate, { separate = it; wtProj = null })
            }
            if (separate) { Spacer(Modifier.height(10.dp)); Field(wtBranch, { wtBranch = it }, "Branch name (optional)", mono = true) }
        }
    }
}

// ───────────────────────── chat ─────────────────────────

private class Part(val tool: Boolean, val mine: Boolean = false, val change: String = "", val text: String = "", val name: String = "", val detail: String = "", val id: String = "", val result: String? = null, val err: Boolean = false, val at: Long = System.currentTimeMillis())

private fun sess0Shared(s: Sess) = s.shared >= 0

/** A time from the server in ms: some lists give seconds. */
private fun inMs(t: Long) = if (t in 1 until 100_000_000_000L) t * 1000 else t

@Composable
private fun Chat(m: Machine, s0: Sess, startVoice: Boolean = false, onPlace: () -> Unit = {}, onClear: () -> Unit = {}, back: () -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var sess by remember { mutableStateOf(s0) }
    val msgs = remember { mutableStateListOf<Msg>().also { l -> MsgCache.get(s0.id)?.let { l.addAll(it) } } }   // a chat you looked at a moment ago opens at once, then catches up
    LaunchedEffect(Unit) { if (msgs.isEmpty() && s0.id.isNotEmpty()) withContext(Dispatchers.IO) { MsgCache.load(c, s0.id) }?.let { l -> if (msgs.isEmpty()) msgs.addAll(l) } }   // an older one comes from the phone's own copy, also without a connection
    val online = rememberPhoneOnline()
    val settled = remember { mutableIntStateOf(-1) }   // how many messages were there when the chat opened: later ones glide in
    val unsent = remember { mutableStateListOf<Pair<String, Long>>() }   // sent, but not in the computer's copy of the chat yet: they stay visible until they show up
    val parts = remember { mutableStateListOf<Part>() }
    var sending by remember { mutableStateOf(false) }
    var serverBusy by remember { mutableStateOf(false) }
    val draftKey = remember { m.host + ":" + m.port + ":" + s0.id.ifEmpty { "new:" + s0.cwd } }
    var input by remember { mutableStateOf(if (s0.id.isEmpty()) Ui.prefill.also { Ui.prefill = "" }.ifEmpty { Store.draft(c, draftKey) } else Store.draft(c, draftKey)) }
    LaunchedEffect(input) { kotlinx.coroutines.delay(400); Store.setDraft(c, draftKey, input) }   // what you are writing survives the app being closed
    val notSent = remember { mutableStateListOf<String>().also { it.addAll(Store.failedSends(c, draftKey)) } }   // never reached the server: they stay in the chat, with Try again
    LaunchedEffect(notSent.toList()) { Store.setFailedSends(c, draftKey, notSent.toList()) }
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
    var ultra by remember { mutableStateOf(Store.chatUltra(appCtx, sess.id)) }   // Ultracode stays with the chat it was turned on in: a new chat starts without it
    var delegate by remember { mutableStateOf(Store.chatDelegate(appCtx, sess.id)) }   // "Agents do the work"
    var real by remember { mutableStateOf("") }   // the model that really answered, as the server saw it
    var realStale by remember { mutableStateOf(false) }   // another model was chosen since: the next run tells
    var errNote by remember { mutableStateOf<ErrNote?>(null) }
    var touched by remember { mutableStateOf(false) }   // you changed a setting before the server's copy came in: yours wins   // why the last run stopped, kept by the server until an answer works
    // what you chose belongs to the chat: a new chat gets its choices saved under its id, and every chat comes back with its own mode, model and effort
    LaunchedEffect(sess.id) {
        if (sess.id.isEmpty()) return@LaunchedEffect
        if (Store.hasChatPrefs(appCtx, sess.id)) { mode = Store.chatMode(appCtx, sess.id); model = Store.chatModel(appCtx, sess.id); effort = Store.chatEffort(appCtx, sess.id); ultra = Store.chatUltra(appCtx, sess.id); delegate = Store.chatDelegate(appCtx, sess.id) }
        else Store.saveChatPrefs(appCtx, sess.id, mode, model, effort, ultra, delegate)
        // the server keeps the chat's settings for all your devices: what was picked on the computer or the watch wins over this phone's memory
        if (!m.guest) {
            launch { Models.load(m) }
            val got = runCatching { withContext(Dispatchers.IO) { Relay.runSettings(m, sess.id) } }.getOrNull()
            if (got != null) { real = got.real; got.lastError?.let { errNote = it } }
            if (got != null && got.any && !touched) { if (got.mode.isNotEmpty()) mode = got.mode; model = got.model; effort = got.effort; got.ultra?.let { ultra = it }; got.delegate?.let { delegate = it }; Store.saveChatPrefs(appCtx, sess.id, mode, model, effort, ultra, delegate) }
            else if (got != null && !got.any && !touched && Store.hasChatPrefs(appCtx, sess.id)) withContext(Dispatchers.IO) { runCatching { Relay.setRunSettings(m, sess.id, mode, model, effort, ultra, delegate) } }   // a chat from before: this phone's choice becomes the chat's
        }
    }
    // the prompt improver: Settings → Safety (Off / Button / Always); the button rewrites the text, you read it and send it yourself
    var improveOn by remember(m.host) { mutableStateOf(false) }
    var improving by remember { mutableStateOf(false) }
    var undoText by remember(sess.id) { mutableStateOf<String?>(null) }
    LaunchedEffect(m.host) { if (!m.guest) improveOn = withContext(Dispatchers.IO) { Relay.improveMode(m) } == "button" }
    fun pushRun() { touched = true; if (sess.id.isNotEmpty() && !m.guest) scope.launch(Dispatchers.IO) { runCatching { Relay.setRunSettings(m, sess.id, mode, model, effort, ultra && sess.kind != "talk", if (sess.kind == "talk") null else delegate) } } }
    var asks by remember { mutableStateOf<List<CallEvent>>(emptyList()) }
    val decidedHere = remember { mutableStateListOf<Decision>() }   // what you answered during this visit
    var decidedLog by remember { mutableStateOf<List<Decision>>(emptyList()) }   // the server's own log, which also knows what you answered elsewhere
    var lastModel by remember { mutableStateOf(s0.model) }   // the model of the last answer: what "Default" turned out to be
    if (changesOpen) ChangesDialog(m, sess.id, sess.cwd, onUndo = { changesOpen = false; undoAsk = true }, onClose = { changesOpen = false })
    if (undoAsk) androidx.compose.material3.AlertDialog(onDismissRequest = { undoAsk = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Undo the last run?", T.h2) },
        text = { androidx.compose.foundation.text.selection.DisableSelection { Txt("Every file of this project goes back to how it was before Claude's last run: changed files come back, new files are removed. A copy of how it is now is kept, so you can undo the undo.", T.body) } },
        confirmButton = { TextAction("Undo") { undoAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.undo(m, sess.id) } }.onSuccess { Toast.makeText(c, "Project is back to before the last run", Toast.LENGTH_LONG).show() }.onFailure { err = it.message ?: "Could not undo" } } } },
        dismissButton = { TextAction("Cancel") { undoAsk = false } })
    if (delAsk) androidx.compose.material3.AlertDialog(onDismissRequest = { delAsk = false }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Delete this chat?", T.h2) },
        text = { androidx.compose.foundation.text.selection.DisableSelection { Txt("\"${sess.title}\" goes to the trash on the server for 30 days. You can restore it from the desktop app.", T.body) } },
        confirmButton = { TextAction("Delete", danger = true) { delAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/delete", JSONObject()) } }.onSuccess { MsgCache.drop(c, sess.id); back() }.onFailure { err = it.message ?: "Couldn't delete it" } } } },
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
                Row(verticalAlignment = Alignment.CenterVertically) { Switch(dropBranch, { dropBranch = it }); Spacer(Modifier.width(10.dp)); Txt("Delete the branch too", T.small) }
            } } },
            confirmButton = { TextAction(if (w.dirty) "Remove and discard" else "Remove", danger = true) { removeAsk = false; scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.removeWorktree(m, sess.cwd, w.path, dropBranch, w.dirty) } }.onSuccess { wtMsg = if (it.optBoolean("branchDeleted")) "Removed the folder and the branch ${w.branch}." else "Removed the folder. The branch ${w.branch} is kept."; wt = null }.onFailure { wtMsg = friendlyError(it, m.name) } } } },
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

    var behind by remember { mutableStateOf<List<String>>(emptyList()) }; var inMind by remember { mutableStateOf(0L) }; var full by remember { mutableStateOf(0) }   // what still runs in the background, and how much Claude has in mind
    fun standing(st: Relay.State) { behind = st.bg; inMind = st.ctx; full = if (st.room > 0) (st.ctx * 100 / st.room).toInt().coerceAtMost(100) else 0 }
    var tail by remember(s0.id) { mutableStateOf(80) }   // a long chat comes in from its end
    suspend fun reload() {
        if (sess.id.isEmpty()) return
        runCatching { withContext(Dispatchers.IO) { chatMessages(m, sess.id, tail) } }
            .onSuccess { raw ->
                val norm = { t: String -> t.replace(Regex("\\s+"), " ").trim() }
                val seen = raw.filter { x -> x.role == "user" }.takeLast(40).map { x -> norm(x.text) }
                unsent.removeAll { u -> val t = norm(u.first); System.currentTimeMillis() - u.second > 30 * 60_000 || seen.any { x -> x == t || (t.length > 24 && (x.contains(t) || (t.contains(x) && x.length > 24))) } }
                val it = raw + unsent.map { u -> Msg("user", u.first) }
                if (input.isBlank() && raw.any { x -> x.role == "meta" && x.text.contains("interrupted before it could be saved") }) raw.firstOrNull { x -> x.role == "user" }?.let { x -> input = x.text }   // an interrupted run: the prompt is already in the box, one tap sends it again
                MsgCache.put(sess.id, raw); val sid = sess.id; scope.launch(Dispatchers.IO) { MsgCache.save(c, sid) }
                if (it.size != msgs.size || it.lastOrNull()?.text != msgs.lastOrNull()?.text || it.lastOrNull()?.result != msgs.lastOrNull()?.result) { msgs.clear(); msgs.addAll(it) }; if (settled.intValue < 0) settled.intValue = msgs.size; err = null }
            .onFailure { if (!sending) err = if (!phoneOnline(c)) null else friendlyError(it, m.name).replace(" Your message is back in the box.", "").replace(" Your message is back in the box: try again in a moment.", " Try again in a moment.").replace(" Your message is back in the box: try again.", "") }   // while Claude is running, a failed look at the chat is not an error: the run itself says when it is over
    }
    LaunchedEffect(sess.id) {
        // the messages come first and on their own: the small extras load beside them instead of in front of them
        if (sess.id.isNotEmpty()) {
            launch { runCatching { withContext(Dispatchers.IO) { Relay.prefs(m, sess.id) } }.onSuccess { call = it } }
            launch { runCatching { withContext(Dispatchers.IO) { Relay.runPref(m, sess.id) } }.onSuccess { run = it } }
        }
        var round = 0
        while (sess.id.isNotEmpty()) {
            launch { runCatching { withContext(Dispatchers.IO) { CallApi.pending(m) } }.onSuccess { l -> asks = l.filter { it.session == sess.id && (it.kind == "question" || it.kind == "permission" || it.kind == "request" || it.kind == "limit") } } }
            launch {
                val st = withContext(Dispatchers.IO) { Relay.state(m, sess.id) }; val w = st?.busy
                if (st != null) { standing(st) }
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
    // the end stays in view while Claude writes, but not when you scrolled up to read something
    var follow by remember { mutableStateOf(true) }
    LaunchedEffect(list) {   // only your own finger decides
        var mine = false
        launch { list.interactionSource.interactions.collect { if (it is androidx.compose.foundation.interaction.DragInteraction.Start) mine = true } }
        snapshotFlow { list.isScrollInProgress }.collect { moving -> if (!moving && mine) { mine = false; follow = !list.canScrollForward } }
    }
    // a note that comes in at the end (the run's error, a message that was not sent) is scrolled into view like a new message
    LaunchedEffect(errNote, notSent.size) { if ((errNote != null || notSent.isNotEmpty()) && follow) { delay(120); if (!list.isScrollInProgress) list.animateScrollToItem(maxOf(0, list.layoutInfo.totalItemsCount - 1)) } }
    LaunchedEffect(total, parts.lastOrNull()?.text?.length) { if (total > 0 && follow && !list.isScrollInProgress) list.scrollToItem(maxOf(total, list.layoutInfo.totalItemsCount - 1)) }

    val side = remember { mutableStateListOf<Triple<String, String, Boolean>>() }   // side questions (like /btw): question, answer, failed. They answer while Claude keeps working and are not part of the chat
    val saying = remember { mutableStateListOf<String>() }   // said while Claude works, not read by Claude yet
    var status by remember { mutableStateOf("") }   // why it takes long, in the words of the server
    val queued = remember { mutableStateListOf<String>() }   // messages written while Claude is busy: they go out one by one when it is free
    var doneErr by remember { mutableStateOf<String?>(null) }   // the error the run itself ended with: the lasting note says it better
    /** One event of a run, the same for a message you sent and for one the server sends again. */
    fun runEvent(t: String, tx: String, e: Boolean) {
        when (t) {
                    "status" -> status = tx
                    "user" -> { saying.remove(tx); parts.add(Part(false, mine = true, text = tx)) }   // Claude reads it now: this is its place
                    "prefs" -> call = tx
                    "queued" -> err = if (tx.startsWith("approval:")) "Sent to ${tx.substringAfter(":")}. They have to approve it first, and may change it." else if (tx.startsWith("auto:")) "It runs at once: ${tx.substringAfter(":")} gave you full permission." else if (tx == "now") "Sent to your laptop. It runs there now. Progress appears here in a few seconds." else "Queued. It runs on your laptop as soon as it is online."
                    "delta" -> { status = ""; val l = parts.lastOrNull(); if (l != null && !l.tool && !l.mine) parts[parts.size - 1] = Part(false, text = l.text + tx, at = l.at) else parts.add(Part(false, text = tx)) }
                    "tool" -> { status = ""; val f = tx.split('\u0000'); parts.add(Part(true, name = f.getOrElse(0) { "" }, detail = f.getOrElse(1) { "" }, id = f.getOrElse(2) { "" }, text = f.getOrElse(3) { "" }, change = f.getOrElse(4) { "" })) }
                    "result" -> { val f = tx.split('\u0000', limit = 2); val i = parts.indexOfFirst { it.tool && it.id == f[0] }
                        if (i >= 0) parts[i] = Part(true, change = parts[i].change, text = parts[i].text, name = parts[i].name, detail = parts[i].detail, id = parts[i].id, result = f.getOrElse(1) { "" }, err = e, at = parts[i].at) }
                    "done" -> if (e) { err = tx.ifBlank { "Claude reported an error." }; doneErr = err }
        }
    }
    /** The server sends the failed message again (Try again): the chat follows that run like one you started here. */
    fun followRun() {
        if (sess.id.isEmpty()) return
        sending = true; parts.clear(); err = null; follow = true; errNote = null
        scope.launch {
            runCatching { withContext(Dispatchers.IO) { Relay.follow(m, sess.id) { t, tx, e -> runEvent(t, tx, e) } } }.onFailure { err = friendlyError(it, m.name) }
            parts.clear(); saying.clear(); status = ""; sending = false; reload()
        }
    }
    fun doSend(text: String) {
        sending = true; parts.clear(); err = null; follow = true; errNote = null; notSent.remove(text)
        var reached = false   // the server took it: from then on it is in the chat there, whatever happens to the connection
        if (!guest) { msgs.add(Msg("user", text)); unsent.add(text to System.currentTimeMillis()) }   // a friend's prompt only shows once the host runs it
        val isNew = sess.id.isEmpty(); val sentAt = System.currentTimeMillis()
        scope.launch {
            runCatching {
                withContext(Dispatchers.IO) {
                    var attempt = 0; var gotEvent = false   // a proxy that says 502/503/504 while the server restarts: try again a few times before giving up
                    while (true) { try {
                    val cat = Models.catalog(m); val talk = sess.kind == "talk"
                    Relay.send(m, sess.id, text, mode, cwd = if (isNew) sess.cwd else null, kind = if (isNew && talk) "talk" else null, model = model, effort = Models.wireEffort(m, effort, ultra && !talk), run = if (isNew && m.secure && Ui.newRun != "vps") Ui.newRun else null, root = isNew && sess.root, worktree = if (isNew && !talk) Ui.newWorktree else null, from = if (isNew) Ui.newFrom?.first.orEmpty() else "",
                        ultra = if (cat.ultra && !talk) ultra else null, delegate = if (cat.delegate && !talk) delegate else null) { t, tx, e ->
                        gotEvent = true; reached = true
                        if (t == "session") { if (isNew && tx.isNotEmpty()) { sess = sess.copy(id = tx, title = text.take(60)); Ui.newWorktree = null; Ui.newFrom = null } }
                        else runEvent(t, tx, e)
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
                    else if (!reached && !guest) {   // it never reached the server: it stays in the chat as "Not sent", with Try again
                        unsent.removeAll { u -> u.first == text }; val ix = msgs.indexOfLast { x -> x.role == "user" && x.text == text }; if (ix >= 0) msgs.removeAt(ix)
                        if (text !in notSent) notSent.add(text)
                        err = friendlyError(it, m.name).replace(" Your message is back in the box: try again in a moment.", " Try again in a moment.").replace(" Your message is back in the box: try again.", "").replace(" Your message is back in the box.", "")
                    }
                    else { err = friendlyError(it, m.name); if (input.isBlank()) input = text }   // whatever went wrong, what you wrote is back in the box
                }
            }
            parts.clear(); saying.clear(); status = ""; sending = false; reload()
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
        if (!sending && !serverBusy) { doSend(text); return }
        if (guest || sess.id.isEmpty()) { queued.add(text); return }
        saying.add(text)   // Claude is told right away; when that cannot be, it waits its turn like before
        scope.launch { if (!withContext(Dispatchers.IO) { runCatching { Relay.steer(m, sess.id, text) }.isSuccess }) { if (saying.remove(text)) queued.add(text) } }
    }
    // a friend you gave "always run" for: their request to use your Claude runs without a question
    val handledInc = remember { mutableSetOf<String>() }
    LaunchedEffect(gInfo?.incoming?.map { it.id + it.status }) {
        val gi = gInfo ?: return@LaunchedEffect
        if (guest) gi.incoming.filter { it.status == "pending" && it.id !in handledInc }.forEach { q -> Shares.autoMode(c, gi.shareId, q.from)?.let { md -> handledInc.add(q.id); runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/requests/${q.id}", JSONObject().put("decision", "approve").put("text", q.text).put("mode", md)) } }.onSuccess { runOwnShared(q.text, q.fromName, q.id, md) } } }
    }
    LaunchedEffect(serverBusy, sending, msgs.size) { if (saying.isNotEmpty()) { if (!serverBusy && !sending) saying.clear() else if (!sending) saying.removeAll { t -> msgs.takeLast(30).any { it.role == "user" && it.text.trim() == t } } } }
    // while you type, Claude gets ready (again after four minutes, or when you pick another model)
    LaunchedEffect(input.isNotBlank(), sess.id, model, effort, ultra, delegate) { if (input.isNotBlank() && !sending && !serverBusy && !guest && !sharedChat && !sess.root && Ui.newWorktree == null) while (true) { val cat = Models.catalog(m); val talk = sess.kind == "talk"; withContext(Dispatchers.IO) { Relay.ready(m, sess.id, sess.cwd, sess.kind, mode, model, Models.wireEffort(m, effort, ultra && !talk), if (sess.id.isEmpty() && m.secure) Ui.newRun else null, if (cat.ultra && !talk) ultra else null, if (cat.delegate && !talk) delegate else null) }; delay(240_000) } }
    LaunchedEffect(serverBusy, sending, queued.size) { if (!serverBusy && !sending && queued.isNotEmpty()) doSend(queued.removeAt(0)) }
    fun setCall(v: String) { val nv = if (call == v) "off" else v; call = nv; if (sess.id.isNotEmpty()) scope.launch(Dispatchers.IO) { runCatching { Relay.setPrefs(m, sess.id, nv) } } }

    fun answered(a: CallEvent, b: String?) {   // null: someone else had already answered it
        asks = asks.filter { it.req != a.req }
        if (b != null) decidedHere.add(Decision(System.currentTimeMillis(), a.text, if (b == "deny") "denied by you" else "allowed by you"))
    }
    LaunchedEffect(sess.id, asks.size, sending || serverBusy) { if (sess.id.isNotEmpty() && !guest) runCatching { withContext(Dispatchers.IO) { chatDecisions(m, sess.id) } }.onSuccess { decidedLog = it } }
    if (voice && sess.id.isNotEmpty()) {
        val p = asks.firstOrNull { it.kind == "permission" }   // an approval that comes in during the call is asked right there
        Column(Modifier.fillMaxSize()) {
            Box(Modifier.weight(1f)) { CallScreen(m, sess, mode, compact = p != null) { voice = false; scope.launch { reload() } } }
            if (p != null) { PermDock(m, p, true) { b -> answered(p, b) }; Spacer(Modifier.height(12.dp)) }
        }
        return
    }
    val working = sending || serverBusy
    var ranHere by remember { mutableStateOf(false) }
    // a new answer (from this phone or any other device): the server may have cleared the error note, and knows which model answered
    val answers = msgs.count { it.role == "assistant" }
    LaunchedEffect(sess.id, answers) { if (sess.id.isNotEmpty() && !guest && answers > 0 && !working) runCatching { withContext(Dispatchers.IO) { Relay.runSettings(m, sess.id) } }.getOrNull()?.let { p -> if (p.real.isNotBlank()) real = p.real; errNote = p.lastError } }
    LaunchedEffect(sess.id, working) {   // after a run (or when the list did not say): which model answered
        if (working) { ranHere = true; realStale = false }
        else if (sess.id.isNotEmpty() && !guest && (ranHere || lastModel.isEmpty())) {
            if (ranHere) runCatching { withContext(Dispatchers.IO) { Relay.runSettings(m, sess.id) } }.getOrNull()?.let { p -> if (p.real.isNotBlank()) real = p.real; errNote = p.lastError }   // after a run: the model that really answered, and the error note if it stopped
            ranHere = false; runCatching { withContext(Dispatchers.IO) { Relay.sessions(m) } }.getOrNull()?.firstOrNull { it.id == sess.id }?.model?.takeIf { it.isNotBlank() }?.let { lastModel = it } }
    }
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
                    if (working) { Box(Modifier.size(6.dp).clip(Rounded(50)).background(cs.primary)); Spacer(Modifier.width(6.dp)) }
                Txt(listOf(if (guest) "Shared by ${m.label}" else if (sess.kind == "talk") "Talk" else folder(sess.cwd), if (guest) null else m.name, if (sess.root) "root" else null, if (call != "off") "will call you" else null, if (working) (if (asks.isNotEmpty()) "waiting for your OK" else "working") else if (full >= 50) "$full% full" else null).filterNotNull().joinToString(" · "), T.small.copy(fontSize = 12.sp), muted = true, modifier = Modifier.weight(1f, fill = false), maxLines = 1)
                }
            }
            if (sess.id.isNotEmpty() && sharedChat) { IconAction("people", "Shared chat settings", Alignment.CenterEnd, 40.dp) { optionsOpen = true } }
            if (sess.id.isNotEmpty() && !guest) { IconAction("call", "Talk", Alignment.CenterEnd, 40.dp) { voice = true } }
            // the model pill above the typing bar opens the same options; this button only stands in while an approval card hides that pill
            if (!guest && asks.any { it.kind == "permission" || (it.kind == "request" && it.forMember.isEmpty()) }) { IconAction("sliders", "Options", Alignment.CenterEnd, 40.dp) { options = true } }
        }
        // model, effort and the chat's other options live in one sheet, opened from the chip above the typing bar or the sliders button
        if (options) ModelSheet(m, model, effort, showModel = sess.kind != "talk", last = lastModel, ultra = ultra, real = if (realStale) "" else real,
            onModel = { v -> if (v != model) realStale = true; model = v; Store.setChatModel(appCtx, sess.id, v); pushRun() },
            onEffort = { v -> effort = if (v == "ultracode") "xhigh" else v; if (v == "ultracode") ultra = true; Store.setChatEffort(appCtx, sess.id, v); pushRun() },
            onUltra = { v -> ultra = v; Store.setChatUltra(appCtx, sess.id, v); pushRun() },
            onDismiss = { options = false },
            top = {
                Pick("Permissions", listOf("Auto" to "auto", "Edits" to "acceptEdits", "Plan only" to "plan", "Ask me" to "manual", "Full auto" to "bypassPermissions"), mode) { v -> mode = v; Store.setChatMode(appCtx, sess.id, v); pushRun(); if (sess.id.isNotEmpty()) scope.launch(Dispatchers.IO) { runCatching { Relay.setAuto(m, sess.id, v == "bypassPermissions") }.onFailure { err = it.message ?: "Couldn't change Full auto" } } }
                Txt(when (mode) { "acceptEdits" -> "Changes files by itself, asks before it runs a command."; "plan" -> "Only reads and makes a plan, changes nothing."; "manual" -> "Asks you before every change and command."; "bypassPermissions" -> "Full auto: no questions asked."; else -> "Works by itself and asks you when something looks risky." },
                    T.small, muted = mode != "bypassPermissions", color = if (mode == "bypassPermissions") cs.primary else Color.Unspecified, modifier = Modifier.padding(horizontal = 4.dp))
            }) {
            ProjectLine(m, sess.cwd)
            if (m.secure) {
                var pcs by remember { mutableStateOf<List<Computer>>(emptyList()) }
                LaunchedEffect(options) { runCatching { withContext(Dispatchers.IO) { Relay.computers(m) } }.onSuccess { pcs = it.filter { x -> x.kind == "computer" } } }
                Pick("Runs on", listOf("Auto" to "auto", "Server" to "vps") + pcs.map { (if (it.online) "● " else "○ ") + it.name to it.id }, run) { v -> run = v; scope.launch(Dispatchers.IO) { runCatching { Relay.setRun(m, sess.id, v) } } }
            }
            if (sess.kind != "talk" && !guest && Models.catalog(m).delegate) Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(horizontal = 4.dp, vertical = 4.dp)) {
                Column(Modifier.weight(1f)) {
                    Label("Agents do the work")
                    Txt("Claude leads: agents do the work, so Claude stays free to talk with you and passes on what you say.", T.small, muted = true)
                }
                Spacer(Modifier.width(10.dp))
                Switch(delegate, { delegate = it; Store.setChatDelegate(appCtx, sess.id, it); pushRun() })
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
                    TextAction("Remove branch…", danger = true) { options = false; removeAsk = true }
                }
                TextAction("Delete this chat…", danger = true) { options = false; delAsk = true }   // far from the send button and asks first, so it cannot happen by accident
                }
            }
        }
        if (!online) { val at = MsgCache.at(sess.id)
            Txt("Your phone is offline." + (if (msgs.isNotEmpty() && at > 0) " These are the messages from ${clock(c, at)}." else if (msgs.isEmpty() && sess.id.isNotEmpty()) " This chat is not saved on your phone yet." else ""), T.small, modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp)) }
        val decided = decidedLog + decidedHere.filter { h -> decidedLog.none { it.text == h.text && it.result == h.result && kotlin.math.abs(it.at - h.at) < 120_000 } }
        val spots = decisionSpots(msgs, decided, parts.firstOrNull()?.at)
        androidx.compose.foundation.text.selection.SelectionContainer(Modifier.weight(1f).clipToBounds()) {   // press and hold on any text to select and copy it
        LazyColumn(Modifier.fillMaxSize().padding(horizontal = 20.dp), state = list, verticalArrangement = Arrangement.spacedBy(10.dp), contentPadding = PaddingValues(vertical = 12.dp)) {
            if (msgs.isEmpty() && parts.isEmpty() && sess.id.isEmpty()) item { Column(Modifier.padding(top = 24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
                Txt(if (sess.kind == "talk") "What's on your mind?" else "What should Claude do?", T.title)
                if (sess.kind != "talk" && !guest) Row(Modifier.clip(Rounded(50)).background(softFill()).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "Pick another project") { Ui.prefill = input; onPlace() }.heightIn(min = 48.dp).padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                    Glyph("folder", 20.dp, cs.primary); Spacer(Modifier.width(10.dp))
                    Txt("in " + folder(sess.cwd) + (if (Ui.newWorktree != null) " · own branch" else ""), T.body.copy(fontWeight = FontWeight.SemiBold)); Spacer(Modifier.width(8.dp)); Glyph("chevd", 18.dp)
                }
            } }
            if (msgs.isEmpty() && parts.isEmpty() && sess.id.isEmpty() && !guest && sess.kind != "talk") item { StartIdeas(input, code = sess.cwd.isNotBlank()) { input = it } }
            if (msgs.size >= tail && tail < 5000) item("earlier") { Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { TextAction("Show earlier messages") { scope.launch {
                follow = false; val before = msgs.size; val at = list.firstVisibleItemIndex; val off = list.firstVisibleItemScrollOffset; tail = minOf(5000, tail * 4); reload()
                if (msgs.size > before) list.scrollToItem(at + msgs.size - before, off)   // what you were reading stays where it is
            } } } }
            itemsIndexed(msgs) { idx, msg ->
              Column((if (settled.intValue in 0..idx) Modifier.appear() else Modifier).animateItem(), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                when (msg.role) {
                    "user" -> if (msg.own) Column(Modifier.fillMaxWidth()) { Txt(msg.name, T.small.copy(fontSize = 12.sp), muted = true); PersonBubble(Rounded(18.dp), msg.text) { Txt(msg.text, T.body) }; if (msg.ts > 0) Txt(clock(c, msg.ts), T.small.copy(fontSize = 12.sp), muted = true, modifier = Modifier.padding(top = 2.dp, start = 4.dp)) } else Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) {
                        Column(horizontalAlignment = Alignment.End) {
                        val (said, att) = splitAttachments(msg.text)
                        PersonBubble(Rounded(18.dp, 18.dp, 4.dp, 18.dp), said.ifBlank { msg.text }) { Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { AttachedRow(att); if (said.isNotBlank()) Txt(said, T.body) } }
                        if (msg.ts > 0) Txt(clock(c, msg.ts), T.small.copy(fontSize = 12.sp), muted = true, modifier = Modifier.padding(top = 2.dp, end = 4.dp))
                        }
                    }
                    "tool" -> if (msg.name == "ExitPlanMode" && msg.detail.isNotBlank()) PlanCard(msg.detail, active = msgs.drop(idx + 1).none { it.role == "user" || it.role == "assistant" } && !working && !guest) {
                        mode = "acceptEdits"; Store.setChatMode(appCtx, sess.id, "acceptEdits"); pushRun(); doSend("The plan is approved. Go ahead and build it.")
                    } else if (!Store.simpleView(c) && !planTool(msg.name, msg.detail + msg.text)) ToolCard(msg.text, msg.name, msg.detail, msg.result, msg.err, msg.ts, msg.change)
                    "meta" -> if (msg.text.startsWith("Hearth guard")) Row(verticalAlignment = Alignment.Top) { Box(Modifier.padding(top = 2.dp)) { Glyph("shield", 16.dp, cs.primary) }; Spacer(Modifier.width(8.dp)); Txt(msg.text, T.small, color = cs.primary) }   // the guard caught text that tried to give Claude orders
                        else if (!Regex("^[0-9.,]+k? output").containsMatchIn(msg.text)) Txt(msg.text, T.small, muted = true)   // token counts after each reply are for the computer view, not the phone
                    "error" -> if (idx != msgs.lastIndex || errNote != null) Txt("Claude stopped: " + msg.text, T.small, muted = true)   // an error note the server kept in the chat; the newest one is the card at the end
                    else -> if (msg.own) Column { Txt(msg.name + " · own account", T.small.copy(fontSize = 12.sp), muted = true); MarkdownText(msg.text); AnswerFoot(0, msg.text) } else Column {
                        val newest = idx == msgs.indexOfLast { it.role == "assistant" } && !working
                        MarkdownText(msg.text); AnswerFoot(msg.ts, msg.text, if (newest) speaker else null)
                    }
                }
                spots[idx]?.forEach { DecisionLine(it) }
              }
            }
            itemsIndexed(parts) { _, p -> if (p.tool) { if (!Store.simpleView(c) && !planTool(p.name, p.detail)) ToolCard(p.text.ifBlank { Ask.byTool(p.name, p.detail) }, p.name, p.detail, p.result, p.err, p.at, p.change) } else if (p.mine) Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.CenterEnd) { PersonBubble(Rounded(18.dp, 18.dp, 4.dp, 18.dp), p.text) { Txt(p.text, T.body) } } else Column { MarkdownText(p.text); Txt(clock(c, p.at), T.small.copy(fontSize = 12.sp), muted = true) } }
            spots[Int.MAX_VALUE]?.let { l -> item("decided") { Column(verticalArrangement = Arrangement.spacedBy(6.dp)) { l.forEach { DecisionLine(it) } } } }
            saying.forEachIndexed { i, q -> item("say$i") { Column(Modifier.fillMaxWidth().then(Modifier.graphicsLayer { alpha = .65f }), horizontalAlignment = Alignment.End) { PersonBubble(Rounded(18.dp, 18.dp, 4.dp, 18.dp), q) { Txt(q, T.body) }; Txt("Claude reads it after this step", T.small, muted = true) } } }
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
            notSent.toList().forEach { t -> item("ns" + t.hashCode()) { Column(Modifier.fillMaxWidth().animateItem(), horizontalAlignment = Alignment.End) {   // never reached the server: it stays here until it is sent
                Box(Modifier.graphicsLayer { alpha = .65f }) { PersonBubble(Rounded(18.dp, 18.dp, 4.dp, 18.dp), t) { Txt(t, T.body) } }
                Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(2.dp)) {
                    Txt("Not sent", T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.primary, modifier = Modifier.padding(end = 6.dp))
                    TextAction("Try again") { if (!sending && !serverBusy) doSend(t) else { notSent.remove(t); queued.add(t) } }
                    TextAction("Edit") { notSent.remove(t); if (input.isBlank()) input = t else input = input + "\n" + t }
                }
            } } }
            // the run ended in an error: the note stays at the end until an answer works, with Try again (a newer server keeps it with the chat)
            val lastErr = errNote ?: msgs.lastOrNull()?.takeIf { it.role == "error" }?.let { ErrNote(it.text, it.detail, inMs(it.ts), 0, msgs.lastOrNull { x -> x.role == "user" }?.text.orEmpty()) }
            if (lastErr != null && !working && msgs.none { it.role == "assistant" && lastErr.at > 0 && inMs(it.ts) > lastErr.at }) item("errnote") { Box(Modifier.animateItem()) {
                var retrying by remember(lastErr) { mutableStateOf(false) }
                ErrorNote(lastErr, retrying, onRetry = {
                    retrying = true
                    scope.launch {
                        val ok = runCatching { withContext(Dispatchers.IO) { Relay.retry(m, sess.id) } }
                        val code = (ok.exceptionOrNull() as? ApiException)?.code
                        if (ok.isSuccess || code == 409) { retrying = false; followRun() }   // it runs again (409: it already does): follow it like a message sent from here
                        else if (code == 404 && lastErr.prompt.isNotBlank()) { errNote = null; doSend(lastErr.prompt) }   // nothing to retry there (an older server, or it was cleared): send it again from here
                        else err = friendlyError(ok.exceptionOrNull()!!, m.name).replace(" Your message is back in the box: try again in a moment.", " Try again in a moment.").replace(" Your message is back in the box: try again.", "").replace(" Your message is back in the box.", "")
                        retrying = false
                    }
                })
            } }
            if (working) item { if (asks.isNotEmpty()) Txt("Claude waits for your answer below.", T.small, muted = true) else Column { WorkingIndicator(); if (status.isNotBlank()) Txt(status, T.small, muted = true) } }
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
        err?.takeIf { e -> !(e == doneErr && errNote != null) }?.let { e ->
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
                    androidx.compose.foundation.Image(th.asImageBitmap(), f.first, Modifier.matchParentSize().clip(Rounded(12.dp)), contentScale = androidx.compose.ui.layout.ContentScale.Crop)
                    Box(Modifier.align(Alignment.TopEnd).size(24.dp).clip(Rounded(50)).background(androidx.compose.ui.graphics.Color(0xB3000000)).pressable { files.remove(f) }, contentAlignment = Alignment.Center) { Glyph("x", 14.dp, androidx.compose.ui.graphics.Color.White) }
                } else Chip("${f.first.takeLast(24)}  ×", true) { files.remove(f) }
            }
            if (uploading) Txt("Uploading…", T.small, muted = true, modifier = Modifier.padding(vertical = 8.dp))
        }
        if (sess.id.isNotEmpty() && !guest) PlanDock(m, sess.id, working)
        if (sess.id.isNotEmpty() && !guest && sess.kind != "talk") AgentsDock(m, sess.id, working)
        // a chat left alone for a while loses its cache on Claude's side: the next message reads the whole conversation again, which can use a big piece of the session at once
        run {
            var gone by remember(sess.id) { mutableStateOf(false) }
            val idle = sess.mtime > 0 && System.currentTimeMillis() - sess.mtime > 3_600_000L
            androidx.compose.animation.AnimatedVisibility(!gone && !working && idle && !guest && behind.isEmpty() && inMind >= 80_000) {
                Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp).clip(Rounded(20.dp)).background(raisedFill()).padding(horizontal = 16.dp, vertical = 12.dp)) {
                    Txt("This is a long chat that has been quiet for a while. With your next message Claude reads all of it again (${inMind / 1000}k tokens), which uses a lot of your limit at once.", T.small)
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        if (sess.kind != "talk" && !sharedChat) TextAction("Go on in a fresh chat") { Ui.newFrom = sess.id to sess.title; Ui.prefill = input; onClear() }
                        TextAction("Stay here") { gone = true }
                    }
                }
            }
            if (behind.isNotEmpty() && !guest) Row(Modifier.fillMaxWidth().padding(start = 22.dp, end = 14.dp), verticalAlignment = Alignment.CenterVertically) {   // a dev server or something else Claude started
                Box(Modifier.size(8.dp).clip(Rounded(50)).background(cs.primary)); Spacer(Modifier.width(10.dp))
                Txt("Still running: " + behind.joinToString(), T.small, muted = true, maxLines = 1, modifier = Modifier.weight(1f))
                TextAction("Stop") { scope.launch { if (withContext(Dispatchers.IO) { runCatching { Relay.stop(m, sess.id) }.isSuccess }) behind = emptyList() } }
            }
            if (sess.id.isEmpty()) Ui.newFrom?.let { f -> Row(Modifier.fillMaxWidth().padding(start = 22.dp, end = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                Txt("Goes on from “${f.second.take(40)}”. Claude gets a short account of it.", T.small, muted = true, modifier = Modifier.weight(1f)); TextAction("Without it") { Ui.newFrom = null }
            } }
        }
        if (!follow && msgs.isNotEmpty()) Box(Modifier.fillMaxWidth().height(0.dp), contentAlignment = Alignment.BottomCenter) {
            Row(Modifier.wrapContentHeight(Alignment.Bottom, unbounded = true).padding(bottom = 8.dp).clip(Rounded(50)).background(cs.secondaryContainer).clickable(role = androidx.compose.ui.semantics.Role.Button) { follow = true; scope.launch { list.scrollToItem(maxOf(0, list.layoutInfo.totalItemsCount - 1)) } }.heightIn(min = 48.dp).padding(horizontal = 18.dp), verticalAlignment = Alignment.CenterVertically) {
                Glyph("chevd", 18.dp, cs.onSecondaryContainer); Spacer(Modifier.width(8.dp)); Txt(if (working) "To what Claude writes" else "To the end", T.small.copy(fontWeight = FontWeight.SemiBold), color = cs.onSecondaryContainer)
            }
        }
        if (!guest) ClaudeCard(m, err)
        val perm = asks.firstOrNull { it.kind == "permission" }
        val reqAsk = asks.firstOrNull { it.kind == "request" && it.forMember.isEmpty() }
        val incoming = if (guest) gInfo?.incoming?.firstOrNull { it.status == "pending" && it.id !in handledInc } else null
        if (perm != null) PermDock(m, perm, input.isBlank()) { b -> answered(perm, b) }   // the approval sits right on top of the message box, like in a terminal agent
        else if (reqAsk != null) RequestDock(m, reqAsk) { asks = asks - reqAsk }   // a friend wants to use your Claude
        else if (incoming != null) IncomingDock(gInfo!!, incoming, onDeny = { scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/requests/${incoming.id}", JSONObject().put("decision", "deny")) } } } }) { text, mode, always ->
            handledInc.add(incoming.id); if (always) Shares.setAuto(c, gInfo!!.shareId, incoming.from, mode)
            scope.launch { runCatching { withContext(Dispatchers.IO) { Shares.postJson(m, "/sessions/${sess.id}/requests/${incoming.id}", JSONObject().put("decision", "approve").put("text", text).put("mode", mode)) } }.onSuccess { runOwnShared(text, incoming.fromName, incoming.id, mode) }.onFailure { err = it.message } }
        }   // a person asks to use your Claude here
        // the chat's model, effort and permission mode at a glance ("Opus 5.6 · High · Edits"); a tap opens the sheet with every model and the other options
        if (!guest && perm == null && reqAsk == null && incoming == null) {
            LaunchedEffect(m.host, m.port) { Models.load(m) }
            Row(Modifier.fillMaxWidth().background(cs.background).padding(start = 16.dp, end = 14.dp, top = 4.dp)) { ModelChip(if (sess.kind == "talk") "Options" else Models.label(m, model, effort, mode, real.ifBlank { lastModel }, ultra, if (realStale) "" else real)) { options = true } }
        }
        val boxR = if (Fx.m3) 28.dp else 24.dp
        val boxShape = if (perm != null || reqAsk != null || incoming != null) Rounded(0.dp, 0.dp, boxR, boxR) else Rounded(boxR)
        Box(Modifier.fillMaxWidth().background(cs.background).padding(start = 14.dp, end = 14.dp, bottom = 12.dp, top = if (perm != null || reqAsk != null || incoming != null) 0.dp else 8.dp)) {
            Row(Modifier.fillMaxWidth().clip(boxShape).background(if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant).let { if (Fx.m3) it else it.border(1.dp, cs.outline, boxShape) }.padding(start = 4.dp, top = 4.dp, bottom = 4.dp, end = 6.dp),
                verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                if (!guest) IconAction("clip", "Attach", Alignment.Center) { pick.launch("*/*") }
                if (!guest) IconAction("camera", "Take a photo", Alignment.Center) { runCatching { val f = java.io.File(ctx.cacheDir, "shots").also { it.mkdirs() }.let { d -> java.io.File(d, "photo-" + System.currentTimeMillis() + ".jpg") }; val u = androidx.core.content.FileProvider.getUriForFile(ctx, ctx.packageName + ".files", f); photoUri = u; camera.launch(u) }.onFailure { err = "The camera could not be opened." } }
                if (guest) Spacer(Modifier.width(12.dp))
                Box(Modifier.weight(1f)) { Field(input, { input = it }, if (guest) "Ask ${m.label}'s Claude… they approve it first" else if (sess.id.isEmpty() && sess.kind != "talk") "Describe your idea" else "Message Claude", singleLine = false, bare = true) }
val canStop = working && sess.id.isNotEmpty()
                // while Claude works: what you type goes to Claude right away, and Stop sits beside it
                val stop = canStop && input.isBlank()
                if (!guest && improveOn && input.isNotBlank() && !working) IconAction("sparkle", if (undoText != null) "Undo the improvement" else "Improve my prompt", Alignment.Center) {
                    val back = undoText
                    if (back != null) { input = back; undoText = null }
                    else if (!improving) { improving = true; val orig = input
                        scope.launch { runCatching { withContext(Dispatchers.IO) { Relay.improve(m, orig) } }.onSuccess { input = it; undoText = orig }.onFailure { err = it.message ?: "Couldn't improve it" }; improving = false } }
                }
                if (!guest && !working && input.isBlank()) IconAction("mic", "Speak your message", Alignment.Center) { runCatching { dictate.launch(android.content.Intent(android.speech.RecognizerIntent.ACTION_RECOGNIZE_SPEECH).putExtra(android.speech.RecognizerIntent.EXTRA_LANGUAGE_MODEL, android.speech.RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)) }.onFailure { err = "This phone has no speech input." } }
                if (canStop && !stop) Box(Modifier.size(40.dp).semantics { contentDescription = "Stop"; role = androidx.compose.ui.semantics.Role.Button }.pressable { scope.launch(Dispatchers.IO) { runCatching { Relay.stop(m, sess.id) }.onFailure { err = "Couldn't stop: " + (it.message ?: "no connection") } } }.clip(Rounded(50)).background(if (Fx.m3 || systemColors()) cs.surfaceContainerHighest else cs.outline), contentAlignment = Alignment.Center) { MorphGlyph("stop", 20.dp, cs.onSurface) }
                Box(Modifier.size(40.dp).semantics { contentDescription = if (stop) "Stop" else if (canStop) "Tell Claude now" else if (sending) "Sending" else "Send"; role = androidx.compose.ui.semantics.Role.Button }.pressable { if (stop) scope.launch(Dispatchers.IO) { runCatching { Relay.stop(m, sess.id) }.onFailure { err = "Couldn't stop: " + (it.message ?: "no connection") } } else send() }.clip(Rounded(50)).background(cs.primary), contentAlignment = Alignment.Center) {
                    if (sending && !canStop) androidx.compose.material3.CircularProgressIndicator(Modifier.size(20.dp), color = cs.onPrimary, strokeWidth = 2.dp) else MorphGlyph(if (stop) "stop" else "send", 22.dp, cs.onPrimary)
                }
            }
        }
    }
}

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
        Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp).clip(Rounded(20.dp)).background(raisedFill())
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
internal fun PlanStep(text: String, status: String) {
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

/** The approval card, joined to the top of the message box: what Claude wants to do in a plain sentence, the exact command, the folder, then your answer. */
@Composable
private fun PermDock(m: Machine, a: CallEvent, hideKeyboard: Boolean, done: (String?) -> Unit) {
    val scope = rememberCoroutineScope()
    val cs = MaterialTheme.colorScheme
    var busy by remember(a.req) { mutableStateOf(false) }
    var err by remember(a.req) { mutableStateOf<String?>(null) }
    val cameAt = remember(a.req) { System.currentTimeMillis() }
    val keyboard = androidx.compose.ui.platform.LocalSoftwareKeyboardController.current
    LaunchedEffect(a.req) { if (hideKeyboard) keyboard?.hide() }   // room for the command; not while you are writing something
    val typing = WindowInsets.ime.getBottom(androidx.compose.ui.platform.LocalDensity.current) > 0
    val tall = androidx.compose.ui.platform.LocalConfiguration.current.screenHeightDp
    fun decide(b: String) {
        if (busy || System.currentTimeMillis() - cameAt < 500) return   // a tap that was meant for what was here a moment ago is not an answer
        busy = true; err = null
        scope.launch { runCatching { withContext(Dispatchers.IO) { CallApi.decide(m, a.req, b) } }.onSuccess { ok -> done(if (ok) b else null) }.onFailure { busy = false; err = Ask.failed(it, m.name) } }
    }
    val shape = Rounded(topStart = 22.dp, topEnd = 22.dp)
    Column(Modifier.fillMaxWidth().background(cs.background).padding(start = 14.dp, end = 14.dp, top = 8.dp)) {
        Column(Modifier.fillMaxWidth().clip(shape).background(cs.surfaceVariant).border(1.dp, cs.primary, shape).padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            PermissionBody(a, if (typing) 88.dp else (tall * 0.24f).dp)
            err?.let { Txt(it, T.small, color = cs.error) }
            DecisionButtons(!busy, Ask.always(a), risky = Ask.risk(a) != null, onAlways = { decide("allow_always") }, onDeny = { decide("deny") }) { decide("allow") }
        }
    }
}

/** Claude waiting on you: a question with options and a free answer, or a usage limit that was reached. */
@Composable
private fun AskCard(m: Machine, a: CallEvent, done: () -> Unit) {
    val scope = rememberCoroutineScope()
    val cs = MaterialTheme.colorScheme
    var text by remember(a.req) { mutableStateOf("") }
    val picked = remember(a.req) { mutableStateListOf<String>() }
    var err by remember(a.req) { mutableStateOf<String?>(null) }
    fun give(what: () -> Unit) { scope.launch { runCatching { withContext(Dispatchers.IO) { what() } }.onSuccess { done() }.onFailure { err = Ask.failed(it, m.name) } } }   // an answer that did not arrive stays on the screen
    fun send(answer: String) = give { Relay.answer(m, a.req, answer) }
    fun decide(b: String) = give { CallApi.decide(m, a.req, b) }
    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 6.dp).clip(Rounded(14.dp)).background(cs.surfaceVariant).border(1.dp, cs.primary, Rounded(14.dp)).padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (a.kind == "limit") {
            Label("Usage limit reached")
            Txt(a.text, T.small, muted = true)
            Button("Continue when it's back", Modifier.fillMaxWidth()) { decide("continue") }
            TextAction("Not now") { decide("skip") }
        } else {
            Label("Claude asks")
            Txt(a.question.ifEmpty { a.text }, T.body)
            Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                a.options.forEach { o -> Chip(o, o in picked) { if (a.multi) { if (o in picked) picked.remove(o) else picked.add(o) } else send(o) } }
            }
            Field(text, { text = it }, "Or type your own answer")
            Button(if (a.multi) "Send choices" else "Send", Modifier.fillMaxWidth()) { val r = (picked + text.trim()).filter { it.isNotBlank() }.joinToString(", "); if (r.isNotBlank()) send(r) }
        }
        err?.let { Txt(it, T.small, color = cs.error) }
    }
}
