package dev.voer.hearth

import android.os.Build
import androidx.compose.foundation.focusable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.*
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.layer.GraphicsLayer
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.key.*
import androidx.compose.ui.input.pointer.changedToUp
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.*
import kotlinx.coroutines.flow.first
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/*
 * Liquid glass. The page draws itself into a layer (see backdropSource); everything here is made from that picture, in one drawing pass, so nothing can lag behind:
 *   the page, a little blurred  →  the bar (its edges bend the picture)  →  the places  →  the lens over the chosen place.
 * The lens shows the same page and a second row of places, the chosen look of them, a bit larger; its edge bends them. So an icon changes exactly where the lens passes over it.
 * Android 13 bends (a shader), Android 12 only blurs and enlarges, older phones get a plain tint: the shape and the movement are the same everywhere.
 */

private const val BEND = """
uniform shader img; uniform float2 size; uniform float radius; uniform float zoom; uniform float band; uniform float bend;
float edge(float2 p, float2 b, float r) { float2 q = abs(p) - b + r; return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r; }
half4 main(float2 c) {
    float2 h = size * 0.5; float2 p = c - h; float d = edge(p, h, radius);
    float2 n = float2(edge(p + float2(1, 0), h, radius) - edge(p - float2(1, 0), h, radius), edge(p + float2(0, 1), h, radius) - edge(p - float2(0, 1), h, radius));
    n = n / max(length(n), 0.001);
    float t = clamp(1.0 + d / band, 0.0, 1.0);
    float2 s = p / zoom - n * t * t * bend;   // with bend at most half of band this only stretches the picture at the edge; more would fold it back and show pieces of letters twice
    return img.eval(clamp(s + h, float2(0.5), size - 0.5)) * half(clamp(0.5 - d, 0.0, 1.0));
}"""

private val canBend = Build.VERSION.SDK_INT >= 33
private val canBlur = Build.VERSION.SDK_INT >= 31

/** One piece of glass: gives what is drawn into it bent edges and a clean outline. */
private class Bender {
    private val shader = if (canBend) android.graphics.RuntimeShader(BEND) else null
    fun effect(size: Size, radius: Float, zoom: Float, band: Float, bend: Float): RenderEffect? {
        if (Build.VERSION.SDK_INT < 33 || shader == null) return null
        shader.setFloatUniform("size", size.width, size.height); shader.setFloatUniform("radius", radius); shader.setFloatUniform("zoom", zoom); shader.setFloatUniform("band", band); shader.setFloatUniform("bend", bend)
        return android.graphics.RenderEffect.createRuntimeShaderEffect(shader, "img").asComposeRenderEffect()
    }
}

private fun pill(r: Rect, radius: Float) = Path().apply { addRoundRect(RoundRect(r, CornerRadius(radius))) }

/** The glass is made of the app's own colours: the surface of the dock in Material 3, that of a card in the Hearth look (whose scheme has no container shades: those would be Android's purple greys). */
@Composable
private fun glassTint(dark: Boolean): Color { val cs = MaterialTheme.colorScheme; return if (!Fx.m3) cs.surfaceVariant else if (dark) cs.surfaceContainerHigh else cs.surfaceContainerLow }

/** The light on the edge of the glass: a glint at the top left and the bottom right. In between it is as faint as the edge of a card: gone in Material 3, a hairline in the Hearth look. */
private fun DrawScope.rim(r: Rect, radius: Float, dark: Boolean, a: Float) {
    if (a <= 0f) return
    val w = 1.dp.toPx(); val i = r.deflate(w / 2)
    val hi = Color.White.copy(alpha = (if (dark) (if (Fx.m3) .20f else .26f) else .90f) * a); val lo = Color.White.copy(alpha = (if (dark) (if (Fx.m3) .02f else .10f) else .40f) * a)
    if (!dark) drawRoundRect(Color.Black.copy(alpha = .05f * a), r.topLeft, r.size, CornerRadius(radius), style = Stroke(w))   // on a white page white light alone cannot be seen
    drawRoundRect(Brush.linearGradient(0f to hi, .32f to lo, .68f to lo, 1f to hi.copy(alpha = hi.alpha * .85f), start = r.topLeft, end = r.bottomRight), i.topLeft, i.size, CornerRadius(radius - w / 2), style = Stroke(w))
}

/** A soft shadow that falls only outside the glass (through the glass you would see it as dirt). */
private fun DrawScope.fall(r: Rect, radius: Float, dark: Boolean, a: Float) {
    if (a <= 0f) return
    val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { color = android.graphics.Color.BLACK; setShadowLayer(16.dp.toPx(), 0f, 6.dp.toPx(), Color.Black.copy(alpha = (if (dark) .42f else .20f) * a).toArgb()) }
    clipPath(pill(r, radius), ClipOp.Difference) { drawContext.canvas.nativeCanvas.drawRoundRect(r.left, r.top, r.right, r.bottom, radius, radius, p) }
}

private val VIVID = Paint().apply { colorFilter = ColorFilter.colorMatrix(ColorMatrix().apply { setToSaturation(1.2f) }) }

/** The page behind this piece of glass (and [m] px around it), blurred. */
private fun DrawScope.behind(into: GraphicsLayer, b: Backdrop?, me: LayoutCoordinates?, m: Float, page: Color, blur: Float) {
    val src = b?.coords; val l = b?.layer; val see = canBlur && src != null && l != null && me != null && src.isAttached && me.isAttached
    val at = if (see) src!!.localPositionOf(me!!, Offset.Zero) else Offset.Zero
    val full = IntSize((size.width + 2 * m).roundToInt(), (size.height + 2 * m).roundToInt())
    into.record(size = full) {
        drawRect(page)
        if (see) { val c = drawContext.canvas; c.saveLayer(Rect(Offset.Zero, size), VIVID); c.translate(m - at.x, m - at.y); drawLayer(l!!); c.restore() }
    }
    into.renderEffect = if (see) BlurEffect(blur, blur, TileMode.Clamp) else null
}

/** What the glass itself adds: a thin veil in the colour of the surface, so words on it can always be read. [solid] 1 = no glass, just the surface. */
private fun DrawScope.veil(tint: Color, dark: Boolean, solid: Float) {
    fun a(glass: Float, full: Float) = glass + (full - glass) * solid
    drawRect(Brush.verticalGradient(listOf(tint.copy(alpha = a(if (dark) .68f else .72f, .95f)), tint.copy(alpha = a(if (dark) .58f else .62f, .92f)))))
}

/** The page ends a little under the floating bar: it fades away behind the bar, or a line of words would stick out below it, cut through its letters. The glass still sees the whole page. */
fun Modifier.fadeUnderBar(): Modifier = this.then(Modifier.graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen)).drawWithContent {
    drawContent(); val h = 68.dp.toPx(); drawRect(Brush.verticalGradient(0f to Color.Black, .8f to Color.Transparent, startY = size.height - h, endY = size.height), Offset(0f, size.height - h), Size(size.width, h), blendMode = BlendMode.DstIn)
}

/** A round button of the same glass (New chat). */
@Composable
fun LiquidButton(tint: Color, modifier: Modifier = Modifier, motion: () -> Float = { 0f }, solid: Float = 0f) {
    val b = LocalBackdrop.current; val cs = MaterialTheme.colorScheme; val dark = cs.surface.luminance() < .5f; val page = cs.background
    val back = rememberGraphicsLayer(); val glass = rememberGraphicsLayer(); val bender = remember { Bender() }
    var me by remember { mutableStateOf<LayoutCoordinates?>(null) }
    Box(modifier.onPlaced { me = it }.drawBehind {
        b?.tick?.intValue; motion()
        val m = 24.dp.toPx(); val r = Rect(Offset.Zero, size); val rad = size.minDimension / 2 * PhoneMods.roundness.coerceAtMost(1f)
        behind(back, b, me, m, page, 9.dp.toPx())
        glass.record { translate(-m, -m) { drawLayer(back) }; veil(tint, dark, max(solid, if (canBlur) .7f else 1f)) }
        glass.renderEffect = bender.effect(size, rad, 1f, 14.dp.toPx(), 6.5f.dp.toPx())
        fall(r, rad, dark, 1f)
        if (canBend) drawLayer(glass) else clipPath(pill(r, rad)) { drawLayer(glass) }
        rim(r, rad, dark, 1f)
    })
}

/** Where the lens is and how it moves: two ends on springs, the front one quicker, so it stretches while it travels; and how far it is lifted off the bar. */
private class Lens {
    var front by mutableFloatStateOf(0f); var tail by mutableFloatStateOf(0f); var lift by mutableFloatStateOf(0f)
    var ready = false
    private var vf = 0f; private var vt = 0f; private var vl = 0f
    fun snap(x: Float) { front = x; tail = x; lift = 0f; vf = 0f; vt = 0f; vl = 0f; ready = true }
    /** One step of [dt] seconds towards [goal]; true when everything stands still. */
    fun step(dt: Float, goal: Float, held: Boolean, finger: Boolean, cell: Float): Boolean {
        val far = max(abs(front - goal), abs(tail - goal)); val up = held || far > cell * .16f
        var left = dt
        while (left > 0f) { val h = min(left, .004f); left -= h
            fun pull(x: Float, v: Float, to: Float, w: Float, z: Float) = v + (w * w * (to - x) - 2 * z * w * v) * h
            vf = pull(front, vf, goal, if (finger) 42f else 25f, if (finger) 1f else .86f); front += vf * h
            vt = pull(tail, vt, goal, if (finger) 24f else 17f, 1f); tail += vt * h
            vl = pull(lift, vl, if (up) 1f else 0f, if (up) 30f else 17f, if (up) 1f else .80f); lift += vl * h
        }
        val still = !held && far < .4f && abs(vf) < 6f && abs(vt) < 6f && abs(lift) < .004f && abs(vl) < .04f
        if (still) snap(goal)
        return still
    }
}

/** The glass bar: the places on a pill of glass, and a lens over the one you are at. Tap a place, or put your finger on the bar and slide. */
@Composable
fun LiquidBar(items: List<Pair<String, String>>, selected: Int, onSelect: (Int) -> Unit, itemW: Dp, nameSize: TextUnit, modifier: Modifier = Modifier, motion: () -> Float = { 0f }, solid: Float = 0f) {
    val b = LocalBackdrop.current; val cs = MaterialTheme.colorScheme; val dark = cs.surface.luminance() < .5f; val page = cs.background
    val tint = glassTint(dark); val mark = softFill()   // the lens at rest is the app's own colour for what is chosen
    val hap = LocalHapticFeedback.current; val density = LocalDensity.current
    val back = rememberGraphicsLayer(); val bar = rememberGraphicsLayer(); val chosen = rememberGraphicsLayer(); val drop = rememberGraphicsLayer(); val ink = rememberGraphicsLayer()
    val barBend = remember { Bender() }; val dropBend = remember { Bender() }; val inkBend = remember { Bender() }
    var me by remember { mutableStateOf<LayoutCoordinates?>(null) }
    val cell = with(density) { itemW.toPx() }; val pad = with(density) { 4.dp.toPx() }; val n = items.size
    val at by rememberUpdatedState(selected); val pick by rememberUpdatedState(onSelect)
    var finger by remember { mutableStateOf<Float?>(null) }; var held by remember { mutableStateOf(false) }
    var going by remember { mutableStateOf<Int?>(null) }   // chosen here, the app has not turned the page yet
    LaunchedEffect(selected, going) { if (going == selected) going = null }
    fun middle(i: Int) = pad + cell * (i + .5f)
    fun placeAt(x: Float) = ((x - pad) / cell).toInt().coerceIn(0, n - 1)
    val lens = remember { Lens() }
    LaunchedEffect(cell, n) {
        fun goal() = finger?.coerceIn(middle(0), middle(n - 1)) ?: middle(going ?: at)
        lens.snap(goal())
        while (true) {
            snapshotFlow { goal() != lens.front || held }.first { it }
            if (!Fx.motion) { lens.snap(goal()); if (held) snapshotFlow { goal() != lens.front || !held }.first { it }; continue }
            var last = 0L
            do { var still = false
                withFrameNanos { t -> if (last != 0L) still = lens.step(((t - last) / 1e9f).coerceIn(.001f, .034f), goal(), held, finger != null, cell); last = t }
            } while (!still)
        }
    }
    fun choose(i: Int) { going = i; pick(i) }

    @Composable fun places(on: Boolean, m: Modifier) = Row(m.fillMaxSize().padding(horizontal = 4.dp), verticalAlignment = Alignment.CenterVertically) {
        items.forEachIndexed { i, (label, glyph) ->
            val tone = if (on) cs.primary else cs.onSurface.copy(alpha = .86f)
            Column(Modifier.width(itemW).fillMaxHeight().then(if (on) Modifier else Modifier
                .onKeyEvent { if (it.type == KeyEventType.KeyUp && (it.key == Key.Enter || it.key == Key.DirectionCenter || it.key == Key.Spacebar)) { choose(i); true } else false }.focusable()
                .semantics(mergeDescendants = true) { contentDescription = label; this.selected = selected == i; role = Role.Tab; onClick { choose(i); true } }),
                horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.Center) {
                if (on) SolidGlyph(glyph, 24.dp, tone) else Glyph(glyph, 24.dp, tone)
                Spacer(Modifier.height(1.dp))
                Txt(label, T.small.copy(fontSize = nameSize, lineHeight = nameSize * 1.25f, fontWeight = if (on) FontWeight.SemiBold else FontWeight.Medium), color = tone, maxLines = 1)
            }
        }
    }

    Box(modifier.onPlaced { me = it }
        .pointerInput(n, cell) {
            awaitEachGesture {
                val d = awaitFirstDown(); held = true; var x = d.position.x; var slides = false; var up = false
                val slop = viewConfiguration.touchSlop
                try {
                    while (true) {
                        // a finger that stays down picks the lens up, like one that starts to slide
                        val e = if (slides) awaitPointerEvent() else withTimeoutOrNull(260) { awaitPointerEvent() }
                        if (e == null) { slides = true; finger = x; hap.performHapticFeedback(HapticFeedbackType.TextHandleMove); continue }
                        val c = e.changes.firstOrNull { it.id == d.id } ?: break
                        if (c.isConsumed || abs(c.position.y - size.height / 2f) > size.height * 2.2f) break   // the finger went somewhere else: nothing is chosen
                        if (!slides && abs(c.position.x - d.position.x) > slop) { slides = true; hap.performHapticFeedback(HapticFeedbackType.TextHandleMove) }
                        if (slides) { if (placeAt(c.position.x) != placeAt(x)) hap.performHapticFeedback(HapticFeedbackType.TextHandleMove); finger = c.position.x }
                        x = c.position.x; c.consume()
                        if (c.changedToUp() || !c.pressed) { up = true; break }
                    }
                    if (up) { val i = placeAt(x); if (i != at) hap.performHapticFeedback(HapticFeedbackType.TextHandleMove); choose(i) }
                } finally { finger = null; held = false }
            }
        }
        .drawWithContent {
            b?.tick?.intValue; motion()
            val m = 28.dp.toPx(); val r = Rect(Offset.Zero, size); val round = PhoneMods.roundness.coerceAtMost(1f); val rad = size.height / 2 * round; val full = max(solid, if (canBlur) 0f else 1f)
            behind(back, b, me, m, page, 9.dp.toPx())
            bar.record { translate(-m, -m) { drawLayer(back) }; veil(tint, dark, full) }
            bar.renderEffect = barBend.effect(size, rad, 1f, 16.dp.toPx(), 7.5f.dp.toPx())
            fall(r, rad, dark, 1f)
            if (canBend) drawLayer(bar) else clipPath(pill(r, rad)) { drawLayer(bar) }
            rim(r, rad, dark, 1f)
            drawContent()   // the places; the chosen look of them only fills its layer here
            if (!lens.ready) return@drawWithContent
            // the lens: at rest a pill just inside the bar, lifted a little taller than the bar
            val lift = lens.lift.coerceIn(0f, 1.15f); val lead = lens.front; val follow = lens.tail.coerceIn(lead - cell * .5f, lead + cell * .5f)
            val half = cell / 2 * (1f + .10f * lift); val h = (size.height - 10.dp.toPx()) + 15.dp.toPx() * lift
            val box = Rect(max(min(lead, follow) - half, -3.dp.toPx()), size.height / 2 - h / 2, min(max(lead, follow) + half, size.width + 3.dp.toPx()), size.height / 2 + h / 2)
            val lr = min(box.width, box.height) / 2 * round; val zoom = 1.03f + .11f * lift
            val whole = IntSize(box.width.roundToInt().coerceAtLeast(1), box.height.roundToInt().coerceAtLeast(1)); val span = Size(whole.width.toFloat(), whole.height.toFloat())
            fun zoomed(d: DrawScope, what: DrawScope.() -> Unit) = if (canBend) d.what() else d.withTransform({ scale(zoom, zoom, Offset(d.size.width / 2, d.size.height / 2)) }) { what() }
            drop.record(size = whole) { zoomed(this) { translate(-box.left - m, -box.top - m) { drawLayer(back) } }; veil(tint, dark, full); drawRect(mark.copy(alpha = .85f - .45f * lift.coerceAtMost(1f))) }
            drop.renderEffect = dropBend.effect(span, lr, zoom, 15.dp.toPx(), 7.dp.toPx())
            // the icons and words bend only a little, and only while the lens is lifted: strongly bent letters look torn, and at rest they have to be sharp
            ink.record(size = whole) { zoomed(this) { translate(-box.left, -box.top) { drawLayer(chosen) } } }
            ink.renderEffect = inkBend.effect(span, lr, zoom, 12.dp.toPx(), 2.4f.dp.toPx() * lift.coerceAtMost(1f))
            fall(box, lr, dark, .55f * lift.coerceAtMost(1f))
            translate(box.left, box.top) { if (canBend) { drawLayer(drop); drawLayer(ink) } else clipPath(pill(Rect(Offset.Zero, box.size), lr)) { drawLayer(drop); drawLayer(ink) } }
            rim(box, lr, dark, max(lift.coerceIn(0f, 1f), if (dark && !Fx.m3) .8f else 0f))   // lifted it is a drop of glass; at rest a quiet mark without a line (dark Hearth look: the hairline of a card, or it cannot be seen)
        }) {
        places(false, Modifier)
        places(true, Modifier.clearAndSetSemantics {}.drawWithContent { chosen.record { this@drawWithContent.drawContent() } })
    }
}

/** The filled look of the four places. */
@Composable
private fun SolidGlyph(name: String, size: Dp, color: Color) {
    val parts = remember(name) {
        fun p(d: String, evenOdd: Boolean = false) = PathParser().parsePathString(d).toPath().apply { if (evenOdd) fillType = PathFillType.EvenOdd }
        when (name) {
            "history" -> Triple(p("M3 12a9 9 0 1 0 18 0a9 9 0 1 0-18 0z"), null as Path?, p("M12 7v5l4 2"))
            "home" -> Triple(p("M3 10a2 2 0 0 1 .709-1.528l7-6a2 2 0 0 1 2.582 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"), null, p("M12 21v-6"))
            "gear" -> Triple(p(LUCIDE.getValue("gear").substringBefore(" M9 12a3") + "z"), null, p("M12 12v.01"))
            else -> Triple(p(LUCIDE.getValue(name)), null, null)
        }
    }
    androidx.compose.foundation.Canvas(Modifier.size(size).androidxOffscreen()) {
        val u = this.size.width / 24f
        withTransform({ scale(u, u, Offset.Zero) }) {
            drawPath(parts.first, color); drawPath(parts.first, color, style = Stroke(2f, cap = StrokeCap.Round, join = StrokeJoin.Round))
            // the hands, the door, the hole: cut out, so the glass shows through
            parts.third?.let { drawPath(it, Color.Black, style = Stroke(if (name == "gear") 6f else if (name == "home") 4f else 2f, cap = if (name == "home") StrokeCap.Butt else StrokeCap.Round, join = StrokeJoin.Round), blendMode = BlendMode.Clear) }
        }
    }
}
private fun Modifier.androidxOffscreen() = this.then(Modifier.graphicsLayer(compositingStrategy = CompositingStrategy.Offscreen))
