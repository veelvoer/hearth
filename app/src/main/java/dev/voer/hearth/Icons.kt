package dev.voer.hearth

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Fill
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private val GLYPH_PATHS = HashMap<String, Path>()   // parsed once, drawn many times

/** Line icons from Lucide (lucide.dev, ISC license), drawn from their path data so the app needs no icon library. */
@Composable
fun Glyph(name: String, size: Dp = 20.dp, color: Color = MaterialTheme.colorScheme.onSurfaceVariant, desc: String? = null) {
    Canvas(Modifier.size(size).let { m -> if (desc != null) m.semantics { contentDescription = desc } else m }) {
        val u = this.size.width / 24f
        fun svg(d: String) = withTransform({ scale(u, u, Offset.Zero) }) {
            drawPath(GLYPH_PATHS.getOrPut(d) { PathParser().parsePathString(d).toPath() }, color, style = Stroke(2f, cap = StrokeCap.Round, join = androidx.compose.ui.graphics.StrokeJoin.Round))
        }
        if (name == "stop") { drawRoundRect(color, Offset(7 * u, 7 * u), Size(10 * u, 10 * u), CornerRadius(2f * u)); return@Canvas }   // the stop button is a solid square
        svg(LUCIDE[name] ?: LUCIDE.getValue("circle"))
    }
}

/** Where the picture sits inside a 48dp icon button: a button at the right edge of a row hugs that edge, one at the left edge hugs the left, so every picture lines up with the text above and below it. */
val LocalIconAlign = androidx.compose.runtime.compositionLocalOf<Alignment> { Alignment.Center }

/** The little (i): tap it for the explanation instead of reading a paragraph. */
@Composable
fun InfoDot(title: String, text: String) {
    var open by remember { mutableStateOf(false) }
    Box(Modifier.size(48.dp).clip(Rounded(50)).clickable { open = true }, contentAlignment = LocalIconAlign.current) { Glyph("info", 20.dp) }
    if (open) AlertDialog(onDismissRequest = { open = false }, confirmButton = { TextAction("Got it") { open = false } }, title = { Txt(title, T.h2) }, text = { Txt(text, T.body) },
        containerColor = MaterialTheme.colorScheme.surfaceVariant)
}

/** A card heading: icon, title and the (i). */
@Composable
fun Head(icon: String, title: String, tip: String? = null, modifier: Modifier = Modifier, trailing: @Composable RowScope.() -> Unit = {}) =
    Row(modifier.fillMaxWidth().spot(title, Rounded(8.dp), LocalCardLit.current).heightIn(min = 40.dp), verticalAlignment = Alignment.CenterVertically) {   // at least 40dp, so the text under a heading never touches it
        if (Fx.m3) { Glyph(icon, 22.dp, MaterialTheme.colorScheme.primary); Spacer(Modifier.width(14.dp)); Txt(title, T.body.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold), modifier = Modifier.weight(1f)) } else { Glyph(icon, 18.dp); Spacer(Modifier.width(8.dp)); Label(title, Modifier.weight(1f)) }
        androidx.compose.runtime.CompositionLocalProvider(LocalIconAlign provides Alignment.CenterEnd) {   // everything at the right end hugs the right edge
            if (tip != null) { InfoDot(title, tip); Spacer(Modifier.width(8.dp)) }
            trailing()
        }
    }

/** A button that is only an icon: just for back, close, send, attach, microphone and the like; everything else says what it does ([TextAction]). */
@Composable
fun IconAction(glyph: String, desc: String, align: Alignment = LocalIconAlign.current, size: Dp = 48.dp, onClick: () -> Unit) =
    Box(Modifier.size(size).clip(Rounded(50)).clickable(onClick = onClick, role = androidx.compose.ui.semantics.Role.Button, onClickLabel = desc).semantics { contentDescription = desc }, contentAlignment = align) { MorphGlyph(glyph, 24.dp, MaterialTheme.colorScheme.primary) }

/** The icon in front of a button's words, only where everybody knows it. The words are always there. */
val ACTION_ICONS = mapOf(
    "Add" to "plus", "Remove" to "trash", "Delete" to "trash", "Remove step" to "trash", "Remove done" to "trash", "Remove key" to "trash", "Delete this chat…" to "trash",
    "Copy" to "copy", "Copy link" to "copy", "Copy the line" to "copy", "Share" to "share", "Share link" to "share", "Share this chat" to "share", "Make invite link" to "link",
    "Pin" to "pin", "Pin to top" to "pin", "Unpin" to "pin", "Rename" to "edit", "Edit" to "edit",
    "Refresh" to "sync", "Check for updates" to "sync", "Check again" to "sync", "Look again" to "sync", "Try again" to "sync", "Restart" to "sync",
    "Update" to "download", "Install" to "download", "Back up now" to "download", "Open Updates" to "download",
    "What changed" to "history", "See what changed" to "file", "Undo" to "history", "Undo this run" to "history", "Undo the last run" to "history", "Restore the last backup" to "history",
    "Test call" to "call", "Talk" to "mic", "Read" to "volume", "Stop reading" to "stop", "Attach" to "clip", "Open folder" to "folder",
    "Write an email" to "mail", "Contact" to "mail", "Report" to "mail", "Details" to "info", "Options" to "sliders", "Set up a workflow" to "sliders",
    "Join" to "people", "Join a shared chat" to "people", "Enter the address myself" to "link", "Run now" to "play", "Tour" to "tour", "Allow" to "check", "Add to tasks" to "check", "Fix with Claude" to "sparkle", "Background access" to "clock")
