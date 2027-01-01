package dev.voer.hearth

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.composed
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.drawOutline
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.delay

/** Finding a setting: what you searched, and the part of the page that lights up when you get there. */
object Spot {
    var find by mutableStateOf("")
    var target by mutableStateOf<String?>(null)
}

/** One part of a settings page: the title it has there, and other words people use for it. */
class SPart(val page: String, val title: String, val words: String)

val PARTS = listOf(
    SPart("notifications", "Notifications and calls", "messages push ring"), SPart("notifications", "Stay connected to Claude", "call me notify done finished background always on"),
    SPart("notifications", "Live usage in the status bar", "icon percent"), SPart("notifications", "Alerts", "warning threshold usage limit percent"), SPart("notifications", "Session reset", "new session fresh limit"),
    SPart("notifications", "Live notification", "pinned progress bar"), SPart("notifications", "Background refresh", "battery interval update often"),
    SPart("look", "Appearance", "design theme look style dark light mode color colour colors wallpaper system"), SPart("look", "Style", "design material 3 you hearth look theme"),
    SPart("look", "Glass bar", "liquid frosted blur transparent dock navigation bar bottom see-through"), SPart("look", "Animations", "motion movement slow lag fast"), SPart("look", "Simple view in chats", "hide tools commands details plain"),
    SPart("look", "Full dashboard on Home", "statistics stats totals models projects"), SPart("look", "Widgets", "home screen"), SPart("look", "Voice", "language speech speak microphone spoken call dutch english"),
    SPart("mods", "Mod maker (AI)", "design create own custom change make"), SPart("routines", "Add a routine", "schedule automatic every day timer cron"),
    SPart("safety", "Lock Hearth", "fingerprint pin face biometric password security"), SPart("safety", "Plain language", "simple words easy explain"), SPart("safety", "A plan with every task", "steps checklist"),
    SPart("safety", "Improve my prompts", "rewrite prompt better"), SPart("safety", "Guard against hidden orders", "prompt injection attack web page protect security instructions"), SPart("safety", "Run Claude on my API key", "money pay billing"), SPart("safety", "Snapshot before every run", "undo restore back"),
    SPart("safety", "Limit per day", "budget cost money spend cap"), SPart("safety", "Limit per chat", "budget cost money spend cap"), SPart("safety", "Nightly backup of the chats", "save restore copy"),
    SPart("safety", "Devices with access", "phones computers remove revoke who"), SPart("safety", "Never allow", "block forbid rules command deny"),
    SPart("server", "Sync", "computers folders files projects same"), SPart("server", "Server memory", "ram slow limit"), SPart("server", "When your usage runs out", "continue limit reached resume wait"), SPart("server", "Health check", "doctor problem broken test diagnose secrets"),
    SPart("tools", "Skills", "abilities"), SPart("tools", "Add a tool for Claude", "github calendar mail catalog mcp"), SPart("tools", "Your own MCP servers", "custom connect url"), SPart("tools", "Make an MCP server", "build create"),
    SPart("keys", "Limited keys", "guest share access restrict"), SPart("keys", "API keys", "anthropic token secret"), SPart("keys", "Server permissions", "root bypass full auto folder"),
    SPart("help", "Help", "tour tutorial explain setup start again"), SPart("help", "Support", "contact email bug question idea problem"),
)

/** How well a name and its words fit what was typed (0 is best, null is not at all). Every word has to fit; a typing mistake is forgiven. */
fun fits(typed: String, title: String, words: String): Int? {
    val ask = typed.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }; if (ask.isEmpty()) return null
    fun parts(s: String) = s.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }
    val t = parts(title); val w = parts(words); var sum = 0
    for (a in ask) sum += when {
        t.firstOrNull()?.startsWith(a) == true -> 0
        t.any { it.startsWith(a) } -> 1
        w.any { it.startsWith(a) } -> 2
        a.length >= 3 && (t + w).any { a in it } -> 3
        a.length >= 4 && (t + w).any { off(a, it.take(a.length + 1)) <= a.length / 4 } -> 5
        else -> return null
    }
    return sum
}
/** In how many letters two words differ; the longer one may go on. */
private fun off(a: String, b: String): Int {
    var row = IntArray(b.length + 1) { it }
    for (i in 1..a.length) { val n = IntArray(b.length + 1); n[0] = i; for (j in 1..b.length) n[j] = minOf(n[j - 1] + 1, row[j] + 1, row[j - 1] + if (a[i - 1] == b[j - 1]) 0 else 1); row = n }
    return row.minOrNull() ?: 99
}

/** The card a heading stands in: then the whole card lights up, not only its heading. */
val LocalCardLit = compositionLocalOf<MutableState<Boolean>?> { null }

private fun wanted(title: String) = Spot.target?.let { title.startsWith(it, true) } == true

/** The part you searched for: it scrolls into view and lights up for a moment. */
@OptIn(ExperimentalFoundationApi::class)
fun Modifier.spot(title: String, shape: Shape, card: MutableState<Boolean>? = null, out: Boolean = false, onHit: () -> Unit = {}): Modifier = composed {
    var lit by remember { mutableStateOf(false) }; val into = remember { BringIntoViewRequester() }; var size by remember { mutableStateOf(IntSize.Zero) }
    val want = wanted(title)
    LaunchedEffect(want) {
        if (!want) return@LaunchedEffect
        onHit(); delay(350)
        into.bringIntoView(Rect(0f, -size.height.coerceAtMost(200) * 1f, size.width.toFloat(), size.height + 500f))   // with room around it, not stuck to an edge
        if (card != null) card.value = true else lit = true
        delay(400); Spot.target = null
    }
    LaunchedEffect(lit) { if (lit) { delay(2400); lit = false } }
    this.bringIntoViewRequester(into).onSizeChanged { size = it }.glow(lit, shape, if (out) 8f else 0f)
}

/** A soft light over something, that fades away again. */
fun Modifier.glow(on: Boolean, shape: Shape, out: Float = 0f): Modifier = composed {
    val a = remember { Animatable(0f) }; val c = MaterialTheme.colorScheme.primary
    LaunchedEffect(on) { if (Fx.motion) a.animateTo(if (on) 1f else 0f, tween(if (on) 250 else 900)) else a.snapTo(if (on) 1f else 0f) }
    drawWithContent { drawContent(); if (a.value > 0f) { val x = out.dp.toPx(); val o = shape.createOutline(androidx.compose.ui.geometry.Size(size.width + 2 * x, size.height), layoutDirection, this)   // [out]: a row in a card, the light stands a little wider than its words
        translate(left = -x) { drawOutline(o, c.copy(alpha = .16f * a.value)); drawOutline(o, c.copy(alpha = a.value), style = Stroke(2.dp.toPx())) } } }
}
