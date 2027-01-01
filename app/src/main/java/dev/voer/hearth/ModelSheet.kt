package dev.voer.hearth

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray

data class ModelOpt(val id: String, val name: String, val note: String = "")
data class ModelFamily(val family: String, val name: String, val note: String, val models: List<ModelOpt>)
/** What a computer offers: the "latest" aliases, every exact model per family, the effort levels, and other ids seen there. [exact] is false on servers from before /models: they only take the aliases. */
/** One of Claude Code's own choices (its `initialize` list): [value] is what you pick ("opus", "default"), [resolved] the exact model behind it. */
data class CliModel(val value: String, val resolved: String, val name: String, val note: String, val efforts: List<String>)
/** What a computer offers: the "latest" aliases, every exact model per family, the effort levels, and other ids seen there. [exact] is false on servers from before /models: they only take the aliases.
 *  Newer servers also say what they can do: [ultra] the Ultracode switch, [agents] the agents view, [delegate] "Agents do the work", [guard] the guard against hidden orders; [cli] is Claude Code's own model list. */
data class ModelCatalog(val aliases: List<ModelOpt>, val families: List<ModelFamily>, val efforts: List<ModelOpt>, val extra: List<ModelOpt>, val exact: Boolean,
    val ultra: Boolean = false, val agents: Boolean = false, val delegate: Boolean = false, val guard: Boolean = false, val cli: List<CliModel> = emptyList()) {
    /** A server from 1.63.0: Ultracode is one of its effort levels instead of a switch. */
    val ultraLevel get() = !ultra && efforts.any { it.id == "ultracode" }
}

/** The model list per computer, fetched once and kept in memory. Before it arrives (or when it cannot) the built-in copy is used. */
object Models {
    private val ALIASES = listOf(ModelOpt("", "Default", "What Claude Code uses"), ModelOpt("opus", "Opus (latest)"), ModelOpt("sonnet", "Sonnet (latest)"), ModelOpt("haiku", "Haiku (latest)"), ModelOpt("fable", "Fable (latest)"))
    private val EFFORTS = listOf(ModelOpt("", "Default"), ModelOpt("low", "Low", "Quick answers, least usage"), ModelOpt("medium", "Medium"), ModelOpt("high", "High"), ModelOpt("xhigh", "Extra high", "Best for most coding"), ModelOpt("max", "Max", "Hardest problems, most usage"))
    val BUILT_IN = ModelCatalog(ALIASES, listOf(
        ModelFamily("fable", "Fable", "Most capable, slowest, most usage", listOf(ModelOpt("claude-fable-5-2", "Fable 5.2"), ModelOpt("claude-fable-5-1", "Fable 5.1"), ModelOpt("claude-fable-5", "Fable 5"))),
        ModelFamily("opus", "Opus", "Strong all-rounder for hard work", listOf(ModelOpt("claude-opus-5-6", "Opus 5.6"), ModelOpt("claude-opus-5-5", "Opus 5.5"), ModelOpt("claude-opus-5", "Opus 5"), ModelOpt("claude-opus-4-8", "Opus 4.8"), ModelOpt("claude-opus-4-7", "Opus 4.7"), ModelOpt("claude-opus-4-6", "Opus 4.6"), ModelOpt("claude-opus-4-5", "Opus 4.5", "Retires Jan 2027"))),
        ModelFamily("sonnet", "Sonnet", "Fast, good for everyday coding", listOf(ModelOpt("claude-sonnet-5-6", "Sonnet 5.6"), ModelOpt("claude-sonnet-5-5", "Sonnet 5.5"), ModelOpt("claude-sonnet-5", "Sonnet 5"), ModelOpt("claude-sonnet-4-6", "Sonnet 4.6"))),
        ModelFamily("haiku", "Haiku", "Fastest and lightest", listOf(ModelOpt("claude-haiku-5-5", "Haiku 5.5"), ModelOpt("claude-haiku-4-5", "Haiku 4.5"))),
    ), EFFORTS, emptyList(), true)
    private val LEGACY = ModelCatalog(ALIASES, emptyList(), EFFORTS, emptyList(), false)
    private val cache = androidx.compose.runtime.mutableStateMapOf<String, ModelCatalog>()   // state, so the chip's name updates when the list arrives
    private fun key(m: Machine) = m.host + ":" + m.port

    fun catalog(m: Machine): ModelCatalog = cache[key(m)] ?: BUILT_IN

    /** Call from the main thread (a LaunchedEffect); the network part runs on IO. */
    suspend fun load(m: Machine): ModelCatalog {
        cache[key(m)]?.let { return it }
        if (m.guest) return BUILT_IN
        val got = withContext(Dispatchers.IO) {
            try { parse(Relay.models(m)) } catch (e: ApiException) { if (e.code == 404) LEGACY else null } catch (e: Exception) { null }
        }
        if (got != null) cache[key(m)] = got
        return got ?: BUILT_IN
    }

    private fun opts(a: JSONArray?): List<ModelOpt> = if (a == null) emptyList() else List(a.length()) { i -> val o = a.getJSONObject(i); ModelOpt(o.optString("id"), o.optString("name").ifBlank { pretty(o.optString("id")) }, o.optString("note")) }
    private fun parse(o: org.json.JSONObject): ModelCatalog {
        val fa = o.optJSONArray("families")
        val fams = if (fa == null) emptyList() else List(fa.length()) { i -> val f = fa.getJSONObject(i); ModelFamily(f.optString("family"), f.optString("name"), f.optString("note"), opts(f.optJSONArray("models"))) }
        val ca = o.optJSONArray("cli")
        val cli = if (ca == null) emptyList() else List(ca.length()) { i -> val x = ca.optJSONObject(i) ?: org.json.JSONObject(); val ef = x.optJSONArray("efforts") ?: x.optJSONArray("supportedEffortLevels")
            CliModel(x.optString("value"), x.optString("resolvedModel"), x.optString("displayName").ifBlank { pretty(x.optString("value")) }, x.optString("description"), if (ef == null) emptyList() else List(ef.length()) { ef.optString(it) }) }.filter { it.value.isNotBlank() }
        val ultra = o.optBoolean("ultra")
        return ModelCatalog(opts(o.optJSONArray("aliases")).ifEmpty { ALIASES }, fams, opts(o.optJSONArray("efforts")).ifEmpty { EFFORTS }.filter { !ultra || it.id != "ultracode" }, opts(o.optJSONArray("extra")), true,
            ultra = ultra, agents = o.optBoolean("agents"), delegate = o.optBoolean("delegate"), guard = o.optBoolean("guard"), cli = cli)
    }

    /** Claude Code calls its own default "default"; Hearth says "" for it. */
    fun cliId(v: String) = if (v == "default") "" else v

    /** The exact model a choice stands for: an alias through Claude Code's own list, an exact id as it is. "" when it cannot be known. */
    fun resolve(cat: ModelCatalog, id: String): String =
        cat.cli.firstOrNull { cliId(it.value) == id }?.resolved?.takeIf { it.isNotBlank() } ?: if (id.isNotEmpty() && cat.aliases.none { it.id == id } && cat.cli.none { it.value == id }) id else ""

    /** Two model ids are the same model: "claude-haiku-4-5-20251001" is "claude-haiku-4-5", "opus[1m]" is "opus". */
    fun same(a: String, b: String): Boolean { val n = { x: String -> x.substringBefore('[').replace(Regex("-\\d{8}\$"), "") }; return n(a) == n(b) }

    /** The model that really answered is another than the one chosen (a warm Claude on the old model, a switch that failed). */
    fun differs(cat: ModelCatalog, chosen: String, real: String): Boolean { val r = resolve(cat, chosen); return real.isNotBlank() && r.isNotBlank() && !same(r, real) }

    /** "claude-opus-5-5" → "Opus 5.5", for ids the list does not name. */
    fun pretty(id: String): String {
        val p = id.removePrefix("claude-").split("-").filter { it.isNotEmpty() }
        if (p.isEmpty()) return id
        val nums = p.drop(1).takeWhile { s -> s.all { it.isDigit() } && s.length <= 2 }
        return (p[0].replaceFirstChar { it.uppercase() } + if (nums.isNotEmpty()) " " + nums.joinToString(".") else "").ifBlank { id }
    }

    fun modelName(cat: ModelCatalog, id: String): String =
        if (id.isEmpty()) "Default"
        else cat.aliases.firstOrNull { it.id == id }?.name ?: cat.cli.firstOrNull { it.value == id }?.name ?: cat.families.flatMap { it.models }.firstOrNull { it.id == id }?.name ?: cat.extra.firstOrNull { it.id == id }?.name ?: pretty(id)

    fun effortName(cat: ModelCatalog, id: String): String = cat.efforts.firstOrNull { it.id == id }?.name ?: id.replaceFirstChar { it.uppercase() }

    /** The exact model behind "Opus (latest)": the newest one of that family. */
    fun latestName(cat: ModelCatalog, alias: String): String = cat.cli.firstOrNull { it.value == alias }?.resolved?.takeIf { it.isNotBlank() }?.let { modelName(cat, it) } ?: cat.families.firstOrNull { it.family == alias }?.models?.firstOrNull()?.name ?: modelName(cat, alias).removeSuffix(" (latest)")

    fun modeName(mode: String): String = when (mode) { "acceptEdits" -> "Edits"; "plan" -> "Plan only"; "manual" -> "Ask me"; "bypassPermissions" -> "Full auto"; else -> "Auto" }

    /** What the pill in the typing bar says, always all three: "Opus 5.5 · High · Ultracode · Edits". [last] is the model of the last answer: that is what "Default" turned out to be.
     *  [real]: the model that really answered since this choice; when it is another one, the pill says so. */
    fun label(m: Machine, model: String, effort: String, mode: String, last: String, ultra: Boolean = false, real: String = ""): String {
        val cat = catalog(m)
        val picked = if (cat.aliases.any { it.id == model } || cat.cli.any { it.value == model && it.resolved.isNotBlank() }) latestName(cat, model) else modelName(cat, model)
        val name = if (model.isEmpty()) (if (last.isBlank()) "Default model" else modelName(cat, last)) else if (differs(cat, model, real)) modelName(cat, real) + " (chose " + picked + ")" else picked
        val ultraOn = ultra || effort == "ultracode"
        return listOfNotNull(name, if (effort == "ultracode") effortName(cat, "xhigh") else if (effort.isEmpty()) "Default effort" else effortName(cat, effort), if (ultraOn) "Ultracode" else null, modeName(mode)).joinToString(" · ")
    }

    /** The effort as the server takes it: a 1.63.0 server has Ultracode as a level of its own. */
    fun wireEffort(m: Machine, effort: String, ultra: Boolean): String { val cat = catalog(m); return if (ultra && cat.ultraLevel) "ultracode" else if (effort == "ultracode" && cat.ultra) "xhigh" else effort }
}

/** A quiet raised surface in the app's own colours. The Hearth look has no Material 3 container colours of its own (they would come out purple). */
@Composable
fun raisedFill(): Color = if (Fx.m3 || systemColors()) MaterialTheme.colorScheme.surfaceContainerHigh else MaterialTheme.colorScheme.surfaceVariant

/** The compact chip above the typing bar that opens the model sheet. */
@Composable
fun ModelChip(text: String, onClick: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    val shape = Rounded(22.dp)
    Row(Modifier.heightIn(min = 44.dp).clip(shape).background(raisedFill()).let { if (Fx.m3) it else it.border(1.dp, cs.outline, shape) }.clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = "Change model and options", onClick = onClick).padding(horizontal = 14.dp, vertical = 6.dp),
        verticalAlignment = Alignment.CenterVertically) {
        Glyph("sliders", 16.dp, cs.primary)
        Spacer(Modifier.width(8.dp))
        Text(text, style = T.small.copy(fontWeight = FontWeight.Medium), color = cs.onSurface, maxLines = 2, overflow = TextOverflow.Ellipsis, modifier = Modifier.weight(1f, fill = false))
        Spacer(Modifier.width(4.dp))
        Glyph("chevd", 14.dp, cs.onSurfaceVariant)
    }
}

@Composable
private fun FamilyHead(name: String, note: String) {
    Column(Modifier.fillMaxWidth().padding(start = 4.dp, top = 16.dp, bottom = 2.dp)) {
        Txt(name, T.body.copy(fontWeight = FontWeight.SemiBold), color = MaterialTheme.colorScheme.primary)
        if (note.isNotBlank()) Txt(note, T.small, muted = true)
    }
}

@Composable
private fun ModelRow(o: ModelOpt, sel: Boolean, onClick: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clip(Rounded(12.dp)).background(if (sel) softFill() else Color.Transparent)
        .semantics { selected = sel }.clickable(role = androidx.compose.ui.semantics.Role.RadioButton, onClick = onClick).padding(start = 8.dp, end = 12.dp), verticalAlignment = Alignment.CenterVertically) {
        androidx.compose.material3.RadioButton(sel, null, colors = androidx.compose.material3.RadioButtonDefaults.colors(selectedColor = cs.primary, unselectedColor = cs.onSurfaceVariant))
        Spacer(Modifier.width(12.dp))
        Column(Modifier.weight(1f).padding(vertical = 6.dp)) {
            Txt(o.name, T.body.copy(fontWeight = if (sel) FontWeight.Medium else FontWeight.Normal))
            if (o.note.isNotBlank()) Txt(o.note, T.small, muted = true)
        }
    }
}

/** Fast, Balanced or Smartest: a big card with one plain line; the chosen one has a coloured edge and says so. */
@Composable
private fun BigChoice(i: Int, n: Int, name: String, line: String, sel: Boolean, onClick: () -> Unit) {
    val cs = MaterialTheme.colorScheme
    val shape = if (sel && Fx.m3) Rounded(36.dp) else groupShape(i, n)   // the chosen one is rounder and has the accent colour
    Row(Modifier.fillMaxWidth().heightIn(min = 72.dp).clip(shape).background(if (sel) cs.primaryContainer else if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant)
        .semantics { selected = sel }.clickable(role = androidx.compose.ui.semantics.Role.RadioButton, onClick = onClick).padding(horizontal = 16.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Txt(name, T.body.copy(fontWeight = FontWeight.SemiBold))
            if (line.isNotBlank()) Txt(line, T.small, muted = true)
        }
        if (sel) { Spacer(Modifier.width(12.dp)); Glyph("check", 20.dp, cs.primary); Spacer(Modifier.width(4.dp)); Txt("Chosen", T.small.copy(fontWeight = FontWeight.Medium), color = cs.primary) }
    }
}

@Composable
private fun EffortRow(efforts: List<ModelOpt>, value: String, onPick: (String) -> Unit) {
    val cs = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().height(48.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {   // connected buttons: round outside, tight inside, the chosen one fully round
        efforts.forEachIndexed { i, e ->
            val sel = e.id == value
            val l by androidx.compose.animation.core.animateDpAsState(if (sel || i == 0) 24.dp else 6.dp, Spr.fast(), label = "effL"); val r by androidx.compose.animation.core.animateDpAsState(if (sel || i == efforts.lastIndex) 24.dp else 6.dp, Spr.fast(), label = "effR")
            Box(Modifier.weight(1f).fillMaxHeight().clip(Rounded(topStart = l, bottomStart = l, topEnd = r, bottomEnd = r)).background(if (sel) cs.primary else if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant)
                .semantics { contentDescription = "Effort " + e.name; selected = sel }
                .clickable(role = androidx.compose.ui.semantics.Role.RadioButton) { onPick(e.id) }.padding(horizontal = 2.dp), contentAlignment = Alignment.Center) {
                Text(if (e.id == "xhigh") "X-High" else e.name, style = T.label, color = if (sel) cs.onPrimary else cs.onSurfaceVariant, maxLines = 1, overflow = TextOverflow.Clip)
            }
        }
    }
}

/** Ultracode on a 1.63.0 server: a button of its own under the levels (seven do not fit next to each other). Off goes back to Extra high, the level it works at. */
@Composable
private fun UltraRow(on: Boolean, onPick: (Boolean) -> Unit) {
    val cs = MaterialTheme.colorScheme
    Box(Modifier.padding(top = 6.dp).fillMaxWidth().height(48.dp).clip(Rounded(24.dp)).background(if (on) cs.primary else if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant)
        .semantics { contentDescription = "Effort Ultracode"; selected = on }
        .clickable(role = androidx.compose.ui.semantics.Role.Switch) { onPick(!on) }, contentAlignment = Alignment.Center) {
        Text("Ultracode", style = T.label, color = if (on) cs.onPrimary else cs.onSurfaceVariant, maxLines = 1)
    }
}

/** Ultracode, a switch of its own under the levels: it works at any level, and it stays with this chat. */
@Composable
private fun UltraSwitch(on: Boolean, onPick: (Boolean) -> Unit) {
    val cs = MaterialTheme.colorScheme
    val fill by androidx.compose.animation.animateColorAsState(if (on) cs.primaryContainer else if (Fx.m3) cs.surfaceContainerHigh else cs.surfaceVariant, Spr.fade(), label = "ultra")
    Row(Modifier.padding(top = 10.dp).fillMaxWidth().heightIn(min = 64.dp).clip(Rounded(20.dp)).background(fill)
        .toggleable(on, role = androidx.compose.ui.semantics.Role.Switch, onValueChange = onPick).semantics { contentDescription = "Ultracode" }
        .padding(start = 16.dp, end = 12.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Txt("Ultracode", T.body.copy(fontWeight = FontWeight.SemiBold), color = if (on) cs.onPrimaryContainer else cs.onSurface)
            Txt(if (on) "On for this chat: several Claudes plan, build and check it together. Uses a lot more." else "Several Claudes work on it together. Uses a lot more. Only this chat.", T.small, color = if (on) cs.onPrimaryContainer else cs.onSurfaceVariant)
        }
        Spacer(Modifier.width(12.dp))
        Switch(on, null)
    }
}

/** One sheet for the permission mode ([top]), model, effort and the chat's other options ([more]); the same in a chat and in a new chat. [showModel] is false for talk chats (they have no model choice). [last]: the model of the last answer. */
@OptIn(androidx.compose.material3.ExperimentalMaterial3Api::class)
@Composable
fun ModelSheet(m: Machine, model: String, effort: String, showModel: Boolean, last: String = "", ultra: Boolean = false, real: String = "", onModel: (String) -> Unit, onEffort: (String) -> Unit, onUltra: (Boolean) -> Unit = {}, onDismiss: () -> Unit, top: @Composable ColumnScope.() -> Unit = {}, more: @Composable ColumnScope.() -> Unit = {}) {
    val cs = MaterialTheme.colorScheme
    LaunchedEffect(m.host, m.port) { Models.load(m) }
    val cat = Models.catalog(m)
    val state = androidx.compose.material3.rememberModalBottomSheetState(skipPartiallyExpanded = true)
    androidx.compose.material3.ModalBottomSheet(onDismissRequest = onDismiss, sheetState = state, containerColor = cs.surfaceVariant, contentColor = cs.onSurface) {
        Column(Modifier.fillMaxWidth().verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp)) {
            Txt("Chat options", T.h2, color = cs.onSurface, modifier = Modifier.padding(start = 4.dp, bottom = 6.dp))
            top()
            if (showModel) {
                Txt("Model", T.h2, color = cs.onSurface, modifier = Modifier.padding(start = 4.dp, top = 20.dp, bottom = 10.dp))
                // the model that really answered, when it is not the one chosen: said plainly, the next message asks for the chosen one again
                if (model.isNotEmpty() && Models.differs(cat, model, real)) Txt("The last answer came from ${Models.modelName(cat, real)}, not the model you chose. Hearth asks for yours again with the next message.", T.small, color = cs.primary, modifier = Modifier.padding(start = 4.dp, bottom = 10.dp))
                val big = if (cat.cli.isNotEmpty()) cat.cli.map { Triple(Models.cliId(it.value), it.name, it.note) }   // Claude Code's own choices, as it names them
                    else listOf(Triple("haiku", "Fast", "Quick answers, least usage"), Triple("sonnet", "Balanced", "Good for everyday work"), Triple("opus", "Smartest", "Best for hard work, uses more")).map { (id, name, line) -> Triple(id, name, Models.latestName(cat, id) + ". " + line) }
                Column(verticalArrangement = Arrangement.spacedBy(GROUP_GAP)) { big.forEachIndexed { i, (id, name, line) -> BigChoice(i, big.size, name, if (id.isEmpty() && last.isNotBlank()) (if (line.isBlank()) "" else line.trimEnd('.') + ". ") + "The last answer came from ${Models.modelName(cat, last)}" else line, model == id) { onModel(id) } } }
                Spacer(Modifier.height(8.dp))
                if (big.none { it.first.isEmpty() }) ModelRow(ModelOpt("", "Default", "What Claude Code uses" + if (last.isNotBlank()) ". The last answer came from ${Models.modelName(cat, last)}" else ""), model.isEmpty()) { onModel("") }
                val exact = model.isNotEmpty() && big.none { it.first == model }
                var all by remember { mutableStateOf(exact) }   // an exact model is chosen: its list is open, so you see it
                Row(Modifier.fillMaxWidth().heightIn(min = 48.dp).clip(Rounded(12.dp)).clickable(role = androidx.compose.ui.semantics.Role.Button, onClickLabel = if (all) "Fold the list" else "Show every model") { all = !all }.padding(horizontal = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                    Txt("All models", T.body.copy(fontWeight = FontWeight.Medium), modifier = Modifier.weight(1f))
                    if (exact) { Txt(Models.modelName(cat, model), T.small.copy(fontWeight = FontWeight.Medium), color = cs.primary); Spacer(Modifier.width(8.dp)) }
                    Glyph(if (all) "chevu" else "chevd", 20.dp)
                }
                if (all) {
                    if (!cat.exact) Txt("Update the server to pick exact models.", T.small, muted = true, modifier = Modifier.padding(start = 4.dp, top = 6.dp))
                    cat.aliases.filter { a -> a.id.isNotEmpty() && big.none { it.first == a.id } }.forEach { a -> ModelRow(a, model == a.id) { onModel(a.id) } }
                    cat.families.forEach { f ->
                        FamilyHead(f.name, f.note)
                        f.models.forEach { o -> ModelRow(o, model == o.id) { onModel(o.id) } }
                    }
                    // other ids this computer has seen, plus the chat's own model when the list does not know it
                    val known = (cat.aliases + cat.families.flatMap { it.models }).map { it.id }.toSet()
                    val others = ((if (cat.exact) cat.extra else emptyList()) + (if (model !in known) listOf(ModelOpt(model, Models.pretty(model))) else emptyList())).filter { it.id !in known }.distinctBy { it.id }
                    if (others.isNotEmpty()) {
                        FamilyHead("Other", "Seen on this computer")
                        others.forEach { o -> ModelRow(o, model == o.id) { onModel(o.id) } }
                    }
                }
                Txt("Effort", T.h2, color = cs.onSurface, modifier = Modifier.padding(start = 4.dp, top = 24.dp, bottom = 10.dp))
                val legacyOn = cat.ultraLevel && (ultra || effort == "ultracode")   // a 1.63.0 server: Ultracode is a level there, so no other level is chosen with it
                EffortRow(cat.efforts.filter { it.id != "ultracode" }, if (legacyOn) "ultracode" else if (effort == "ultracode") "xhigh" else effort) { v -> onEffort(v); if (cat.ultraLevel && ultra) onUltra(false) }
                if (cat.ultra) UltraSwitch(ultra || effort == "ultracode", onUltra)   // only when the computer knows it
                else if (cat.ultraLevel) UltraRow(legacyOn) { on -> onUltra(on); if (on) onEffort("xhigh") }
                val e = cat.efforts.firstOrNull { it.id == (if (legacyOn) "ultracode" else effort) }
                Txt(if (e == null) effort else if (e.note.isNotBlank()) e.name + ": " + e.note else e.name, T.small, muted = true, modifier = Modifier.padding(start = 4.dp, top = 6.dp))
                Spacer(Modifier.height(20.dp))
                if (!Fx.m3) androidx.compose.material3.HorizontalDivider(color = cs.outlineVariant)
                Spacer(Modifier.height(12.dp))
            }
            if (!showModel) Spacer(Modifier.height(12.dp)) else Txt("Other options", T.h2, color = cs.onSurface, modifier = Modifier.padding(start = 4.dp, bottom = 6.dp))
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) { more() }
        }
    }
}
