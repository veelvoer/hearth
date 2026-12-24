package dev.voer.hearth

import android.widget.Toast
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** The first-run tutorial. Every step can be skipped; the same steps are reachable later from Settings. */
@Composable
fun Welcome(finish: (Boolean) -> Unit) {
    val c = LocalContext.current
    val scope = rememberCoroutineScope()
    var step by remember { mutableIntStateOf(0) }
    var connected by remember(Ui.machinesRev) { mutableStateOf(Store.machines(c).isNotEmpty()) }   // a scanned QR is saved by PairConfirm, which bumps machinesRev
    val last = 4
    Column(Modifier.fillMaxSize().systemBarsPadding().padding(20.dp)) {
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp, Alignment.CenterHorizontally)) {
            repeat(last + 1) { i ->
                Box(Modifier.height(6.dp).width(if (i == step) 22.dp else 6.dp).clip(RoundedCornerShape(50))
                    .background(if (i <= step) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outline))
            }
        }
        Spacer(Modifier.height(24.dp))
        androidx.compose.animation.AnimatedContent(step, Modifier.weight(1f), transitionSpec = {
            val dir = if (targetState > initialState) 1 else -1
            androidx.compose.animation.ContentTransform(
                targetContentEnter = androidx.compose.animation.slideInHorizontally(androidx.compose.animation.core.tween(320)) { it / 5 * dir } + androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(320)),
                initialContentExit = androidx.compose.animation.slideOutHorizontally(androidx.compose.animation.core.tween(220)) { -it / 5 * dir } + androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(160)),
            )
        }, label = "step") { step -> Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            when (step) {
                0 -> {
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Spark(84.dp) }
                    Spacer(Modifier.height(20.dp))
                    Txt("Welcome to Hearth", T.title)
                    Spacer(Modifier.height(10.dp))
                    Txt("Talk to Claude Code from your phone. Your chats and projects stay the same on your computer and your phone.", T.body, muted = true)
                    Spacer(Modifier.height(16.dp))
                    listOf("Start and continue chats from anywhere", "Get a message, or a call, when Claude is done or needs you", "See how much of your Claude limit is left, also as a widget").forEach {
                        Row { Txt("•", T.body); Spacer(Modifier.width(10.dp)); Txt(it, T.body, modifier = Modifier.weight(1f)) }; Spacer(Modifier.height(6.dp))
                    }
                }
                1 -> {
                    Txt("Connect to your computer", T.title)
                    Spacer(Modifier.height(10.dp))
                    Txt("Claude works on your computer; this phone talks to it. Open Hearth on your computer first, then connect in one of these two ways.", T.body, muted = true)
                    Spacer(Modifier.height(16.dp))
                    if (connected) {
                        Card { Txt("✓ Connected: ${Store.machines(c).joinToString { it.name }}", T.body) }
                    } else {
                        ScanQrButton()
                        Spacer(Modifier.height(8.dp))
                        Txt("On the computer, choose “Connect your phone”. It shows the code to scan.", T.small, muted = true)
                        Spacer(Modifier.height(24.dp))
                        FindComputers { list ->
                            val had = Store.machines(c)
                            Store.saveMachines(c, had.filter { h -> list.none { it.host == h.host } } + list)
                            if (had.isEmpty()) Store.setCallMe(c, true)
                            CallService.sync(c); Ui.machinesRev++; connected = true
                            Toast.makeText(c, "Connected to ${list.first().name}", Toast.LENGTH_SHORT).show()
                        }
                        Spacer(Modifier.height(16.dp))
                        Fold("link", "Other ways to connect") {
                            Txt("Use a server", T.body.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold))
                            Spacer(Modifier.height(4.dp))
                            Txt("A server is a computer that is always on, so Claude can keep working when your own computer is off. Paste this line in a terminal on the server and press Enter. It shows an address and a 6-digit code; type them below.", T.small, muted = true)
                            Spacer(Modifier.height(8.dp))
                            val cmd = "curl -fsSL https://raw.githubusercontent.com/veelvoer/hearth/main/install.sh | bash"
                            Txt(cmd, T.small.copy(fontFamily = androidx.compose.ui.text.font.FontFamily.Monospace))
                            TextAction("Copy the line") {
                                (c.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager).setPrimaryClip(android.content.ClipData.newPlainText("Hearth", cmd))
                                Toast.makeText(c, "Copied. Paste it on your server.", Toast.LENGTH_SHORT).show()
                            }
                            Spacer(Modifier.height(16.dp))
                            AddComputer(null, flat = true, scan = false) { m ->
                                if (m != null) {
                                    val had = Store.machines(c)
                                    Store.saveMachines(c, had.filter { !(it.host == m.host && it.port == m.port) } + m)
                                    if (had.isEmpty()) Store.setCallMe(c, true)
                                    CallService.sync(c); Ui.machinesRev++; connected = true
                                    Toast.makeText(c, "Connected to ${m.name}", Toast.LENGTH_SHORT).show()
                                }
                            }
                        }
                    }
                }
                2 -> {
                    var plain by remember { mutableStateOf(Store.plainWanted(c)) }
                    fun choose(v: Boolean) { plain = v; Store.setPlainWanted(c, v); scope.launch { PlainTalk.push(c) } }
                    Txt("How should Claude talk to you?", T.title)
                    Spacer(Modifier.height(16.dp))
                    Choice("Plain words", "Everyday language, no jargon, and no code unless you ask for it.", plain == true) { choose(true) }
                    Spacer(Modifier.height(16.dp))
                    Choice("Technical", "The way a developer likes it: file names, commands and code.", plain == false) { choose(false) }
                    Spacer(Modifier.height(16.dp))
                    Txt("You can change this later in Settings, Server, “Plain language”.", T.small, muted = true)
                }
                3 -> {
                    Txt("Stay in the loop", T.title)
                    Spacer(Modifier.height(10.dp))
                    Txt("Allow notifications so Hearth can tell you when Claude is finished or waiting for you. You can also get a phone call for the important moments; choose that per chat, inside the chat.", T.body, muted = true)
                    Spacer(Modifier.height(14.dp))
                    Txt("Hearth will ask Android for permission when you finish this tutorial.", T.small, muted = true)
                }
                else -> {
                    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Spark(84.dp) }
                    Spacer(Modifier.height(20.dp))
                    Txt("You're all set", T.title)
                    Spacer(Modifier.height(10.dp))
                    listOf("Tap the plus in Chats, pick a project and say what you want.", "A project you start here is made on your server. If your laptop is off, Hearth offers to install it there the next time you open it.", "Choose Coding to build things, or Talk for a simple conversation.", "Use the options inside a chat to change the model or how much effort Claude puts in.", "You can replay this tutorial from Settings.").forEach {
                        Row { Txt("•", T.body); Spacer(Modifier.width(10.dp)); Txt(it, T.body, modifier = Modifier.weight(1f)) }; Spacer(Modifier.height(6.dp))
                    }
                    Spacer(Modifier.height(8.dp))
                    Txt("Hearth is an independent app and is not made by or affiliated with Anthropic. “Claude” is a trademark of Anthropic.", T.small, muted = true)
                }
            }
        } }
        Spacer(Modifier.height(12.dp))
        ActionRow(Modifier.fillMaxWidth(), spread = true) {
            if (step in 1 until last) TextAction("Back") { step -= 1 }
            if (step < last) TextAction("Skip tutorial") { finish(false) } else TextAction("Skip the tour") { finish(false) }
            Button(when (step) { 0 -> "Get started"; last -> "Show me around"; 1 -> if (connected) "Continue" else "Later"; else -> "Continue" }) { if (step == last) finish(true) else step += 1 }
        }
    }
}

/** One of two answers to the question of the setup: a card with a clear border when it is chosen. */
@Composable
private fun Choice(title: String, about: String, on: Boolean, pick: () -> Unit) {
    val cs = MaterialTheme.colorScheme; val shape = RoundedCornerShape(16.dp)
    Row(Modifier.fillMaxWidth().clip(shape).background(cs.surfaceVariant).border(if (on) 2.dp else 1.dp, if (on) cs.primary else cs.outlineVariant, shape)
        .selectable(selected = on, role = androidx.compose.ui.semantics.Role.RadioButton, onClick = pick).padding(16.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) { Txt(title, T.body.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.SemiBold)); Spacer(Modifier.height(4.dp)); Txt(about, T.small, muted = true) }
        Spacer(Modifier.width(16.dp))
        Box(Modifier.size(24.dp)) { if (on) Glyph("check", 24.dp, cs.primary) }
    }
}

/** The answer to "How should Claude talk to you?" is the server's own "Plain language" option. It can be given before there is a server, so it waits on the phone until one took it. */
object PlainTalk {
    suspend fun push(c: android.content.Context) {
        val want = Store.plainWanted(c) ?: return
        if (!Store.plainPending(c)) return
        val hub = Store.machines(c).let { l -> l.firstOrNull { it.secure } ?: l.firstOrNull() } ?: return
        runCatching { withContext(Dispatchers.IO) { Relay.setSafety(hub, org.json.JSONObject().put("plain", want)) } }
            .onSuccess { if (Store.plainWanted(c) == want) Store.plainSent(c) }
    }
}
