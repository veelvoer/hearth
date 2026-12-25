package dev.voer.hearth

import android.os.Build
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/** The app lock: Hearth can run commands on your server, so a phone left unlocked or taken must not open it. Fingerprint, face or the screen lock (PIN, pattern, password). */
object AppLock {
    var locked by mutableStateOf(false)
    var rev by mutableIntStateOf(0)        // counts every new lock, so the prompt shows by itself once per lock
    var note by mutableStateOf("")         // why the last try did not unlock
    @Volatile var prompting = false        // the prompt itself pauses the app: that must not count as leaving it
    private var started = false
    private var leftAt = 0L
    const val AWAY_MS = 60_000L

    fun canLock(c: android.content.Context) = (c.getSystemService(android.content.Context.KEYGUARD_SERVICE) as android.app.KeyguardManager).isDeviceSecure

    fun lock() { if (!locked) { locked = true; note = ""; rev++ } }

    /** First start of the process: locked when the setting is on. */
    fun onCreate(c: android.content.Context) { if (!started) { started = true; if (Store.appLock(c)) lock() } }
    fun onStop() { if (!prompting) leftAt = System.currentTimeMillis() }
    /** Back after more than a minute away: lock again. Called before the first frame is drawn. */
    fun onStart(c: android.content.Context) {
        if (Store.appLock(c) && leftAt > 0 && System.currentTimeMillis() - leftAt > AWAY_MS) lock()
        leftAt = 0
        if (locked && !Store.appLock(c)) locked = false
    }

    private var asking: android.os.CancellationSignal? = null   // the prompt that is open now; a newer one replaces it, so an old one can never keep the button dead

    /** Shows the system prompt (framework BiometricPrompt). [ok] runs after a fingerprint, face or the screen lock was accepted. */
    fun prompt(a: android.app.Activity, title: String = "Unlock Hearth", ok: () -> Unit) {
        if (!canLock(a)) { note = "This phone has no screen lock."; return }
        val mine = android.os.CancellationSignal(); val before = asking; asking = mine; runCatching { before?.cancel() }
        prompting = true; note = ""
        fun over(why: String) { if (asking === mine) { asking = null; prompting = false; note = why } }
        runCatching {
            val b = android.hardware.biometrics.BiometricPrompt.Builder(a).setTitle(title).setSubtitle("Hearth can control your server")
            if (Build.VERSION.SDK_INT >= 30) b.setAllowedAuthenticators(android.hardware.biometrics.BiometricManager.Authenticators.BIOMETRIC_STRONG or android.hardware.biometrics.BiometricManager.Authenticators.DEVICE_CREDENTIAL)
            else @Suppress("DEPRECATION") b.setDeviceCredentialAllowed(true)
            b.build().authenticate(mine, a.mainExecutor, object : android.hardware.biometrics.BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: android.hardware.biometrics.BiometricPrompt.AuthenticationResult?) { if (asking === mine) { over(""); ok() } }
                override fun onAuthenticationError(errorCode: Int, errString: CharSequence?) { over(errString?.toString().orEmpty().ifBlank { "That did not work. Try again." }) }
            })
        }.onFailure { over(it.message ?: "Could not show the unlock prompt.") }
    }

    fun unlock(a: android.app.Activity) {
        if (!canLock(a)) { locked = false; return }   // the screen lock was removed after the app lock was turned on: there is nothing to check against (and nobody else could have removed it)
        prompt(a) { locked = false }
    }

    /** The phone's own PIN, pattern or password screen: the other way in when the fingerprint prompt does not come or does not work on this phone. */
    fun screenLock(a: MainActivity) {
        if (!canLock(a)) { locked = false; return }
        val k = a.getSystemService(android.content.Context.KEYGUARD_SERVICE) as android.app.KeyguardManager
        @Suppress("DEPRECATION") val i = k.createConfirmDeviceCredentialIntent("Unlock Hearth", "Hearth can control your server") ?: run { note = "The screen lock could not be shown."; return }
        val before = asking; asking = null; runCatching { before?.cancel() }; prompting = true; note = ""
        runCatching { a.confirmLock.launch(i) }.onFailure { prompting = false; note = it.message ?: "The screen lock could not be shown." }
    }
    /** What the PIN screen said. */
    fun screenLockSaid(ok: Boolean) { prompting = false; if (ok) { note = ""; locked = false } else note = "Not unlocked. Try again." }

    /** Turning it on: only with a screen lock, and only after it was used once (so nobody locks themselves out). */
    fun turnOn(a: android.app.Activity, done: (String) -> Unit) {
        if (!canLock(a)) { done("This phone has no screen lock. Set a PIN, pattern, password or fingerprint in the phone's settings first."); return }
        prompt(a, "Turn on the Hearth lock") { Store.setAppLock(a, true); done("") }
    }
}

// Inside a dialog or a sheet the context is a wrapper around the activity: a plain cast gives nothing there, and then the lock could never be opened. So: activity().
/** Covers everything while locked. The prompt shows by itself once per lock; the button asks again. */
@Composable
fun LockScreen() {
    val a = LocalContext.current.activity()
    LaunchedEffect(AppLock.rev) { kotlinx.coroutines.delay(300); if (AppLock.locked && a != null) AppLock.unlock(a) }
    androidx.activity.compose.BackHandler { a?.moveTaskToBack(true) }
    var pressed by remember(AppLock.rev) { mutableStateOf(false) }
    Column(Modifier.fillMaxSize().background(MaterialTheme.colorScheme.background).clickable(remember { MutableInteractionSource() }, null) {}.systemBarsPadding().padding(32.dp),
        verticalArrangement = Arrangement.Center, horizontalAlignment = Alignment.CenterHorizontally) {
        Spark(56.dp)
        Spacer(Modifier.height(20.dp))
        Txt("Hearth is locked", T.title)
        Spacer(Modifier.height(8.dp))
        Txt("Use your fingerprint or screen lock to open it.", T.body, muted = true)
        if (AppLock.note.isNotBlank()) { Spacer(Modifier.height(8.dp)); Txt(AppLock.note, T.small, color = MaterialTheme.colorScheme.error) }
        Spacer(Modifier.height(28.dp))
        Button("Unlock", Modifier.fillMaxWidth()) { pressed = true; if (a != null) AppLock.unlock(a) else AppLock.note = "The unlock prompt could not be shown. Close Hearth and open it again." }
        if ((pressed || AppLock.note.isNotBlank()) && a is MainActivity) { Spacer(Modifier.height(8.dp)); TextAction("Use PIN, pattern or password") { AppLock.screenLock(a) } }
    }
}

/** Once after a pairing: offer the lock. */
@Composable
fun LockOfferCard() {
    val c = LocalContext.current
    var due by remember { mutableStateOf(Store.lockOfferDue(c)) }
    LaunchedEffect(Ui.resumes, Ui.machinesRev) { due = Store.lockOfferDue(c) }
    var err by remember { mutableStateOf("") }
    if (!due) return
    Card(Modifier.padding(horizontal = 16.dp, vertical = 8.dp)) {
        Head("lock", "Protect Hearth")
        Txt("Protect Hearth with your fingerprint or screen lock?", T.body)
        Spacer(Modifier.height(8.dp))
        Txt("Hearth can run commands on your server. With the lock, someone who picks up your phone cannot open it.", T.small, muted = true)
        if (err.isNotBlank()) Txt(err, T.small, color = MaterialTheme.colorScheme.error, modifier = Modifier.padding(top = 8.dp))
        Spacer(Modifier.height(8.dp))
        ActionRow {
            TextAction("Turn on") { val a = c.activity() ?: return@TextAction; AppLock.turnOn(a) { e -> if (e.isBlank()) due = false else err = e } }
            TextAction("Not now") { Store.setLockAsked(c); due = false }
        }
    }
}

/** Settings: the switch. */
@Composable
fun AppLockCard() {
    val c = LocalContext.current
    var on by remember { mutableStateOf(Store.appLock(c)) }
    var err by remember { mutableStateOf("") }
    Card {
        Head("lock", "Lock Hearth", "Ask for your fingerprint or screen lock when Hearth opens, and when you come back after more than a minute away. Hearth can run commands on your server, so this keeps it safe if your phone is left unlocked or taken. Allow in a notification then opens Hearth first; Deny still works right away.") {
            Switch(on, { want ->
                err = ""
                if (want) { val a = c.activity() ?: return@Switch; AppLock.turnOn(a) { e -> if (e.isBlank()) on = true else err = e } }
                else { Store.setAppLock(c, false); on = false }
            })
        }
        if (err.isNotBlank()) Txt(err, T.small, color = MaterialTheme.colorScheme.error)
    }
}
