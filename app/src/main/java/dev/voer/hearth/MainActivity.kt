package dev.voer.hearth

import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.border
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.luminance
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItem
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.animation.togetherWith
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

class MainActivity : ComponentActivity() {
    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {   // a foldable that opens becomes a tablet: let it turn
        super.onConfigurationChanged(newConfig)
        requestedOrientation = if (newConfig.smallestScreenWidthDp >= 600) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
    }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // phones stay upright; tablets and unfolded foldables may turn (the content is capped to a readable width there)
        requestedOrientation = if (resources.configuration.smallestScreenWidthDp >= 600) android.content.pm.ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED else android.content.pm.ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
        val app = applicationContext
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { t, e ->   // the stack of a crash is kept, so the next start can offer to send it
            runCatching { Store.setCrash(app, (e.javaClass.name + ": " + e.message + "\n" + e.stackTrace.take(14).joinToString("\n") { "  at $it" }).take(3500)) }
            previous?.uncaughtException(t, e)
        }
        enableEdgeToEdge()
        Store.purgeOldLogin(this)
        Ui.load(this)
        AppLock.onCreate(this)
        handle(intent)
        setContent { ClaudeTheme { Root() } }
    }

    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        handle(intent)
    }

    /** The phone's PIN screen, for the app lock. */
    val confirmLock = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.StartActivityForResult()) { AppLock.screenLockSaid(it.resultCode == RESULT_OK) }
    private val notifPerm = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) {}
    private var askedNotif = false

    fun askNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED) { askedNotif = true; notifPerm.launch(android.Manifest.permission.POST_NOTIFICATIONS) }
    }

    private fun handle(i: android.content.Intent?) {
        val link = i?.data
        if (link != null && link.scheme == "hearth" && link.host == "share") { Ui.pendingJoin = link.toString(); Ui.tab = 0; Ui.shareRev++; return }
        if (link != null && link.scheme == "hearth") {   // pairing link: only asks, the server is added after the person confirms (see PairConfirm)
            offerPair(link.toString())
            return
        }
        if (i?.action == android.content.Intent.ACTION_SEND) {   // "Share" from another app: the text or the pictures start a new chat
            Ui.prefill = listOfNotNull(i.getStringExtra(android.content.Intent.EXTRA_SUBJECT), i.getStringExtra(android.content.Intent.EXTRA_TEXT)).joinToString("\n")
            Ui.prefillUris.clear()
            @Suppress("DEPRECATION") (i.getParcelableExtra<android.net.Uri>(android.content.Intent.EXTRA_STREAM))?.let { Ui.prefillUris.add(it) }
            Ui.startNew = true; Ui.tab = 0; return
        }
        if (i?.action == "dev.voer.hearth.NEW_CHAT") { Ui.startNew = true; Ui.tab = 0; return }
        val host = i?.getStringExtra("open_host") ?: return
        Ui.pendingOpen = PendingOpen(host, i.getStringExtra("open_session") ?: return, i.getStringExtra("open_title") ?: "Session", i.getStringExtra("open_cwd") ?: "", i.getBooleanExtra("open_voice", false))
        Ui.tab = 0
    }

    private var liveJob: kotlinx.coroutines.Job? = null

    override fun onStart() { super.onStart(); AppLock.onStart(this) }   // before the first frame: away over a minute shows the lock, not the chats
    override fun onStop() { AppLock.onStop(); super.onStop() }

    override fun onPause() { Visible.now = false; liveJob?.cancel(); super.onPause() }

    /** While the app is open the numbers follow the computer: read them every 20 s, and when they are over 5 minutes old ask the computer to read the limits again (at most every 5 minutes). */
    private fun keepUsageLive() {
        liveJob?.cancel()
        liveJob = lifecycleScope.launch {
            var asked = 0L
            while (true) {
                if (Store.signedIn(this@MainActivity)) {
                    val now = System.currentTimeMillis()
                    val stale = (Store.usage(this@MainActivity)?.at ?: 0L) < now - 5 * 60_000L
                    val ask = stale && now - asked > 5 * 60_000L
                    if (ask) asked = now
                    Ui.refresh(this@MainActivity, ask = ask)
                }
                kotlinx.coroutines.delay(20_000)
            }
        }
    }

    override fun onResume() {
        super.onResume(); Visible.now = true; Ui.resumes++; WearSync.push(this)
        Ui.load(this)
        lifecycleScope.launch(kotlinx.coroutines.Dispatchers.IO) { runCatching { PhoneMods.refresh(this@MainActivity) } }   // mods of the server: the phone part
        keepUsageLive()
        if (Build.VERSION.SDK_INT >= 33 && !askedNotif && Store.signedIn(this) &&
            checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED) { askedNotif = true; notifPerm.launch(android.Manifest.permission.POST_NOTIFICATIONS) }
        if (Store.signedIn(this)) {
            Sched.ensure(this)
            CallService.sync(this)
            if (System.currentTimeMillis() - Updates.checkedAt > 6 * 3600_000L) lifecycleScope.launch { Updates.check(this@MainActivity) }
        }
    }
}

@Composable
private fun Root() {
    val c = androidx.compose.ui.platform.LocalContext.current
    var tour by remember { mutableStateOf(!Store.onboarded(c)) }
    val seenTour = remember { Ui.tourRev }   // "Show tutorial" in Settings counts up; a new screen must not replay an old press
    LaunchedEffect(Ui.tourRev) { if (Ui.tourRev != seenTour) tour = true }
    LaunchedEffect(tour) { if (tour) Store.setOnboarded(c, true) }   // the tutorial shows once; closing the app halfway must not bring it back
    var news by remember { mutableStateOf<List<Pair<String, List<String>>>>(emptyList()) }
    val wasOnboarded = remember { Store.onboarded(c) }   // read before the tutorial marks it
    LaunchedEffect(Unit) { news = Updates.whatsNew(c, wasOnboarded) }
    LaunchedEffect(Ui.machinesRev, Ui.resumes) { PlainTalk.push(c) }   // the answer from the setup, as soon as there is a server to tell
    if (news.isNotEmpty() && !AppLock.locked) {
        androidx.compose.material3.AlertDialog(
        containerColor = MaterialTheme.colorScheme.surfaceVariant,
            onDismissRequest = { news = emptyList() },
            title = { Txt("Updated to Hearth ${Updates.current(c)}", T.h2) },
            text = {
                Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Txt(if (news.size > 1) "Everything that changed since the version you had." else "What changed in this version.", T.small, muted = true)
                    news.forEach { (v, lines) -> Spacer(Modifier.height(8.dp)); Txt("Hearth $v", T.body.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.Bold)); lines.forEach { l -> Txt(l, T.small) } }
                }
            },
            confirmButton = { TextAction("Got it") { news = emptyList() } },
        )
    }
    Box(Modifier.fillMaxSize().glow()) {
        // the app stays alive under the lock (open chat and drafts survive); the lock is its own full-screen window, so it covers any open dialog too
        if (tour) Welcome { Store.setOnboarded(c, true); tour = false; (c.activity() as? MainActivity)?.askNotifications(); if (it) Tour.start() } else Main()
        TourOverlay()
        if (!AppLock.locked) Ui.pendingPair?.let { PairConfirm(it, Ui.pendingPairCode) { Ui.pendingPair = null; Ui.pendingPairCode = null } }   // also over the first-run setup, where a QR can be scanned
        if (AppLock.locked) androidx.compose.ui.window.Dialog(onDismissRequest = {}, properties = androidx.compose.ui.window.DialogProperties(dismissOnBackPress = false, dismissOnClickOutside = false, usePlatformDefaultWidth = false, decorFitsSystemWindows = false)) { LockScreen() }
    }
}

@Composable
private fun Main() {
    var tab = Ui.tab
    val tabs = listOf("Chats", "Home", "History", "Settings")
    Confetti(Ui.burst)
    Column(Modifier.fillMaxSize().wrapContentWidth().widthIn(max = 840.dp).fillMaxWidth().systemBarsPadding()) {   // wide screens: one readable column in the middle
        val ctx = androidx.compose.ui.platform.LocalContext.current; val own = androidx.compose.runtime.remember(Ui.machinesRev) { Store.machines(ctx).filter { !it.guest }.map { it.host + "|" + it.token.take(8) } }
        // computers that are off are normal (a laptop asleep): only warn when none of yours can be reached at all
        val online = phoneOnline()
        if (own.isNotEmpty() && (!online || own.all { Ui.unreachable.containsKey(it) }) && !Ui.chatOpen) Txt(if (!online) "Your phone is offline. Hearth connects again by itself when there is internet." else if (own.size == 1) "Can't reach ${Ui.unreachable.values.first()} right now. Trying again by itself." else "Can't reach any of your computers right now. Trying again by itself.", T.small, color = MaterialTheme.colorScheme.onErrorContainer, modifier = Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.errorContainer).padding(horizontal = 16.dp, vertical = 6.dp))
        Updates.release?.let { r -> androidx.compose.animation.AnimatedVisibility(!Ui.chatOpen && tab != 3, enter = androidx.compose.animation.expandVertically() + androidx.compose.animation.fadeIn(), exit = androidx.compose.animation.shrinkVertically() + androidx.compose.animation.fadeOut()) { Row(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.primary).clickable { Ui.tab = 3 }.padding(horizontal = 20.dp, vertical = 10.dp)) {
            Txt("Hearth ${r.version} is ready", T.small, color = MaterialTheme.colorScheme.onPrimary, modifier = Modifier.weight(1f))
            Txt("Update", T.small.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.Bold), color = MaterialTheme.colorScheme.onPrimary)
        } } }
        if (CallSession.active && !Ui.chatOpen) Row(Modifier.fillMaxWidth().background(MaterialTheme.colorScheme.primary)
            .clickable { Ui.pendingOpen = PendingOpen(CallSession.host, CallSession.sessId, CallSession.title, "", true); Ui.tab = 0 }.padding(horizontal = 20.dp, vertical = 10.dp)) {
            Txt("Call with Claude · tap to return", T.small, color = MaterialTheme.colorScheme.onPrimary, modifier = Modifier.weight(1f))
            Txt("End", T.small.copy(fontWeight = androidx.compose.ui.text.font.FontWeight.Bold), color = MaterialTheme.colorScheme.onPrimary, modifier = Modifier.clickable { CallSession.end() })
        }
        if (!Ui.chatOpen) { LockOfferCard(); if (Ui.tab == 0) OldServerCard() }
        val backdrop = remember { Backdrop() }
        Box(Modifier.weight(1f)) { androidx.compose.runtime.CompositionLocalProvider(LocalBackdrop provides backdrop) {
            androidx.compose.animation.AnimatedContent(targetState = tab, modifier = if (Fx.m3 && Fx.glass) Modifier.fillMaxSize().backdropSource(backdrop) else Modifier, label = "tab", transitionSpec = {   // the page slides the way the tab bar moves
                if (!Fx.motion) androidx.compose.animation.EnterTransition.None togetherWith androidx.compose.animation.ExitTransition.None
                else if (Fx.m3) { val d = if (targetState > initialState) 1 else -1   // expressive: the page travels on a spring and settles; the old one sinks back as it leaves
                    (androidx.compose.animation.slideInHorizontally(Spr.slow()) { d * it / 3 } + androidx.compose.animation.fadeIn(Spr.fade()) + androidx.compose.animation.scaleIn(Spr.slow(), initialScale = .97f)) togetherWith
                        (androidx.compose.animation.slideOutHorizontally(Spr.slow()) { -d * it / 5 } + androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(140)) + androidx.compose.animation.scaleOut(Spr.slow(), targetScale = .94f)) }
                else { val d = if (targetState > initialState) 1 else -1
                    (androidx.compose.animation.slideInHorizontally(androidx.compose.animation.core.tween(320, easing = androidx.compose.animation.core.FastOutSlowInEasing)) { d * it / 6 } + androidx.compose.animation.fadeIn(androidx.compose.animation.core.tween(260))) togetherWith
                        (androidx.compose.animation.slideOutHorizontally(androidx.compose.animation.core.tween(320, easing = androidx.compose.animation.core.FastOutSlowInEasing)) { -d * it / 6 } + androidx.compose.animation.fadeOut(androidx.compose.animation.core.tween(180))) }
            }) { t -> when (t) { 0 -> SessionsScreen(); 1 -> UsageScreen(); 2 -> HistoryScreen(); else -> SettingsScreen() } }
            // a new copy of the dock after every return to the app: an animation that was frozen halfway in the background must not leave it over the message box
            if (Fx.m3) androidx.compose.runtime.key(Ui.resumes) { androidx.compose.animation.AnimatedVisibility(!Ui.chatOpen && Ui.pendingOpen == null, Modifier.align(Alignment.BottomCenter).graphicsLayer { alpha = if (Ui.chatOpen) 0f else 1f },   // never drawn over an open chat, whatever state its animation was left in
                enter = androidx.compose.animation.slideInVertically(Spr.move()) { it } + androidx.compose.animation.fadeIn(Spr.fade()),
                exit = androidx.compose.animation.slideOutVertically(Spr.move()) { it } + androidx.compose.animation.fadeOut(Spr.fade())) {
                // the floating dock: the four places, and on Chats the add button that grows out of it
                FloatingDock(tabs.mapIndexed { i, s -> s to listOf("chat", "home", "history", "gear")[i] }, listOf(Tap.Wiggle, Tap.Bounce, Tap.Rewind, Tap.Turn), tab, { Ui.tab = it },
                    showAdd = tab == 0 && Ui.hasMachines, addLabel = "New chat", onAdd = { Ui.startNew = true },
                    modifier = Modifier.fillMaxWidth().then(if (Fx.glass) Modifier else Modifier.background(androidx.compose.ui.graphics.Brush.verticalGradient(0f to MaterialTheme.colorScheme.background.copy(alpha = 0f), .3f to MaterialTheme.colorScheme.background.copy(alpha = .94f), 1f to MaterialTheme.colorScheme.background))).padding(top = 28.dp, bottom = 16.dp).tourTarget("tabs"), addModifier = Modifier.tourTarget("new"), glass = Fx.glass, settling = transition.isRunning)
            } }
        } }
        if (!Ui.chatOpen) {
            val cs = MaterialTheme.colorScheme
            if (Fx.m3) { /* the floating dock above */ } else if (false) {
                androidx.compose.material3.NavigationBar(modifier = Modifier.tourTarget("tabs"), containerColor = cs.surfaceContainer, windowInsets = androidx.compose.foundation.layout.WindowInsets(0, 0, 0, 0)) {
                    tabs.forEachIndexed { i, s ->
                        val on = tab == i
                        NavigationBarItem(selected = on, onClick = { Ui.tab = i },
                            icon = { Glyph(listOf("chat", "home", "history", "gear")[i], 24.dp, if (on) cs.onSecondaryContainer else cs.onSurfaceVariant) },
                            label = { androidx.compose.material3.Text(s, style = T.small.copy(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = androidx.compose.ui.text.font.FontWeight.Medium, letterSpacing = 0.5.sp)) },
                            colors = androidx.compose.material3.NavigationBarItemDefaults.colors(indicatorColor = cs.secondaryContainer, selectedTextColor = cs.onSurface, unselectedTextColor = cs.onSurfaceVariant))
                    }
                }
            } else
            // a standard bottom bar: full width, flat, the same four places always with their names, the current one marked with a pill behind its icon
            Column(Modifier.fillMaxWidth().background(cs.surfaceVariant).tourTarget("tabs")) {
                Box(Modifier.fillMaxWidth().height(1.dp).background(cs.outline))
                androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth().padding(horizontal = 8.dp, vertical = 6.dp)) {
                    val w = maxWidth / tabs.size
                    val nameSize = with(androidx.compose.ui.platform.LocalDensity.current) { minOf(12.sp.toPx(), (w - 4.dp).toPx() / 3.9f).toSp() }   // the names are always there and never wider than their place
                    val px by androidx.compose.animation.core.animateDpAsState(w * tab, androidx.compose.animation.core.spring(0.78f, 380f), label = "pill")   // one pill that slides to the chosen place
                    Box(Modifier.offset(x = px + (w - 60.dp) / 2, y = 2.dp).width(60.dp).height(30.dp).clip(androidx.compose.foundation.shape.RoundedCornerShape(15.dp)).background(softFill()))
                    Row(Modifier.fillMaxWidth()) {
                        tabs.forEachIndexed { i, s ->
                            val on = tab == i
                            val tint by androidx.compose.animation.animateColorAsState(if (on) cs.primary else cs.onSurfaceVariant, androidx.compose.animation.core.tween(260), label = "tint")
                            val pop by androidx.compose.animation.core.animateFloatAsState(if (on) 1.12f else 1f, androidx.compose.animation.core.spring(0.5f, 500f), label = "pop")
                            Column(Modifier.weight(1f).clip(androidx.compose.foundation.shape.RoundedCornerShape(16.dp)).clickable(role = androidx.compose.ui.semantics.Role.Tab, onClickLabel = s) { Ui.tab = i }.semantics { contentDescription = s; selected = on }.padding(vertical = 2.dp), horizontalAlignment = Alignment.CenterHorizontally) {
                                Box(Modifier.width(60.dp).height(30.dp), contentAlignment = Alignment.Center) { Box(Modifier.graphicsLayer { scaleX = pop; scaleY = pop }) { Glyph(listOf("chat", "home", "history", "gear")[i], 24.dp, tint) } }
                                androidx.compose.material3.Text(s, Modifier.padding(top = 2.dp), color = tint, maxLines = 1, softWrap = false,
                                    style = T.small.copy(fontSize = nameSize, lineHeight = 16.sp, fontWeight = if (on) androidx.compose.ui.text.font.FontWeight.SemiBold else androidx.compose.ui.text.font.FontWeight.Medium))
                            }
                        }
                    }
                }
            }
        }
    }
}

/** Whether this phone has any network at all (Wi-Fi without internet counts: your computer may be on it). When it has none, that is what is wrong, not your server. */
@Composable
fun phoneOnline(): Boolean {
    val c = androidx.compose.ui.platform.LocalContext.current
    var on by remember { mutableStateOf(c.getSystemService(android.net.ConnectivityManager::class.java)?.let { it.activeNetwork != null } ?: true) }
    DisposableEffect(Unit) {
        val cm = c.getSystemService(android.net.ConnectivityManager::class.java)
        val cb = object : android.net.ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: android.net.Network) { on = true }
            override fun onLost(network: android.net.Network) { on = false }   // the default network went and no other took its place
        }
        runCatching { cm?.registerDefaultNetworkCallback(cb) }
        onDispose { runCatching { cm?.unregisterNetworkCallback(cb) } }
    }
    return on
}

/** A pairing link only fills this in. Nothing is saved until the person taps Add, and the server must answer with that key first. */
@Composable
private fun PairConfirm(m: Machine, code: String?, close: () -> Unit) {
    val c = androidx.compose.ui.platform.LocalContext.current; val scope = androidx.compose.runtime.rememberCoroutineScope()
    var err by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf("") }; var busy by androidx.compose.runtime.remember { androidx.compose.runtime.mutableStateOf(false) }
    val clear = !m.secure && !isLocalHost(m.host)
    val exists = Store.machines(c).any { it.host == m.host && it.port == m.port }
    androidx.compose.material3.AlertDialog(onDismissRequest = { if (!busy) close() }, containerColor = MaterialTheme.colorScheme.surfaceVariant,
        title = { Txt("Add this computer?", T.h2) },
        text = { Column { Txt("${m.name} (${m.host}:${m.port})", T.body)
            Txt("A link or a QR code asked Hearth to connect to this server. Only add it if you set it up yourself. It will be able to read the chats you open with it.", T.small, muted = true)
            if (exists) Txt("A computer at this address is already added. Its key will be replaced.", T.small, color = MaterialTheme.colorScheme.primary)
            if (clear) Txt("This address is not encrypted and not on your own network. Anyone on the way could read your messages. Ask for an https:// address instead.", T.small, color = MaterialTheme.colorScheme.error)
            if (err.isNotBlank()) Txt(err, T.small, color = MaterialTheme.colorScheme.error) } },
        confirmButton = { if (!clear) TextAction(if (busy) "Checking…" else "Add") {
            if (busy) return@TextAction; busy = true; err = ""
            scope.launch {
                runCatching { withContext(kotlinx.coroutines.Dispatchers.IO) { if (code != null) Relay.pair(m, code) else { Relay.sessions(m); m } } }
                    .onSuccess { got ->
                        val had = Store.machines(c)
                        Store.saveMachines(c, had.filter { !(it.host == got.host && it.port == got.port) } + got)
                        if (had.isEmpty()) Store.setCallMe(c, true)
                        CallService.sync(c); Ui.machinesRev++; close()
                        android.widget.Toast.makeText(c, "Connected to ${got.name}", android.widget.Toast.LENGTH_LONG).show()
                    }
                    .onFailure { busy = false; err = friendlyError(it, m.name) }
            }
        } },
        dismissButton = { TextAction("Cancel") { if (!busy) close() } })
}
