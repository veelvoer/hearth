package dev.voer.hearth

import androidx.compose.foundation.layout.*
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Computers on this Wi-Fi, found by themselves. Tap one: it asks the person at the computer to accept. */
@Composable
fun FindComputers(flat: Boolean = false, onConnected: (List<Machine>) -> Unit) {
    val scope = rememberCoroutineScope()
    val appC = androidx.compose.ui.platform.LocalContext.current
    var found by remember { mutableStateOf<List<Machine>?>(null) }
    var scanning by remember { mutableStateOf(false) }
    var waiting by remember { mutableStateOf<Machine?>(null) }
    var msg by remember { mutableStateOf("") }
    fun scan() { scope.launch { scanning = true; msg = ""; found = withContext(Dispatchers.IO) { Relay.discover(appC, thorough = true) }; scanning = false } }
    LaunchedEffect(Unit) { scan() }
    // Wi-Fi that comes on (or changes) while this screen is open: look again by itself
    DisposableEffect(Unit) {
        val cm = appC.getSystemService(android.net.ConnectivityManager::class.java)
        fun wifi(n: android.net.Network) = cm.getNetworkCapabilities(n)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) == true
        @Suppress("DEPRECATION") val had = runCatching { cm.allNetworks.filter { wifi(it) }.toSet() }.getOrDefault(emptySet())
        val cb = object : android.net.ConnectivityManager.NetworkCallback() {
            override fun onAvailable(network: android.net.Network) {
                if (network in had) return
                scope.launch { kotlinx.coroutines.delay(800); while (scanning) kotlinx.coroutines.delay(200); if (found.isNullOrEmpty()) scan() }
            }
        }
        runCatching { cm.registerNetworkCallback(android.net.NetworkRequest.Builder().addTransportType(android.net.NetworkCapabilities.TRANSPORT_WIFI).build(), cb) }
        onDispose { runCatching { cm.unregisterNetworkCallback(cb) } }
    }
    fun ask(m: Machine) {
        scope.launch {
            waiting = m; msg = ""
            val device = (android.os.Build.MANUFACTURER.replaceFirstChar { it.uppercase() } + " " + android.os.Build.MODEL).trim()
            val r = withContext(Dispatchers.IO) {
                runCatching {
                    val id = Relay.askToConnect(m, device)
                    var out = JSONObject().put("status", "expired"); var fails = 0
                    for (i in 0 until 80) {
                        delay(1500)
                        val st = try { Relay.askStatus(m, id) } catch (e: ApiException) { throw e } catch (e: java.io.IOException) { fails++; if (fails >= 5) throw e; continue }   // one Wi-Fi hiccup must not end the wait: the request is still open on the computer
                        fails = 0
                        if (st.optString("status") != "pending") { out = st; break }
                    }
                    out
                }
            }
            waiting = null
            r.onSuccess { st ->
                when (st.optString("status")) {
                    "accepted" -> {
                        val list = mutableListOf(Machine(st.optString("name", m.name), m.host, m.port, st.getString("token")))
                        st.optJSONObject("server")?.let { s -> parseMachine(s.getString("url"), s.optString("name", "Server"), s.getString("token"))?.let { list.add(it) } }
                        onConnected(list)
                    }
                    "declined" -> msg = "${m.name} said no. You can try again."
                    else -> msg = "Nobody answered on ${m.name}. Open Hearth on the computer, then try again."
                }
            }.onFailure { msg = if (it is ApiException && it.message?.isNotBlank() == true) it.message!! else friendlyError(it, m.name) }
        }
    }
    Card(flat = flat) {
        Label("Computers on this Wi-Fi")
        Spacer(Modifier.height(8.dp))
        val w = waiting
        when {
            w != null -> Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp, color = MaterialTheme.colorScheme.primary)
                Spacer(Modifier.width(12.dp))
                Txt("Waiting for ${w.name}… press Accept on the computer.", T.body)
            }
            found == null || (scanning && found.isNullOrEmpty()) -> Row(verticalAlignment = Alignment.CenterVertically) {
                CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp, color = MaterialTheme.colorScheme.primary)
                Spacer(Modifier.width(12.dp)); Txt("Looking…", T.body, muted = true)
            }
            found.isNullOrEmpty() -> Txt(if (onWifi(appC)) "No computer found. Is Hearth open on your computer, and are both on the same Wi-Fi? If so, the firewall of the computer may hold it back: allow Hearth there, or scan the QR code." else "Your phone is not on Wi-Fi. Turn Wi-Fi on; Hearth then looks by itself.", T.small, muted = true)
            else -> found!!.forEach { m ->
                Row(Modifier.fillMaxWidth().padding(vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f).padding(end = 16.dp)) { Txt(m.name, T.body); Txt("On this Wi-Fi", T.small, muted = true) }
                    Button("Connect", Modifier) { ask(m) }
                }
            }
        }
        if (msg.isNotBlank()) { Spacer(Modifier.height(6.dp)); Txt(msg, T.small, color = MaterialTheme.colorScheme.primary) }
        if (waiting == null && !scanning) { Spacer(Modifier.height(8.dp)); TextAction("Look again") { scan() } }
    }
}

/** A hearth://pair link, opened or scanned. Nothing is saved yet: PairConfirm asks first. A link with a 6-digit `code` (the QR the desktop app shows) instead of a `token` is traded for the token when the person presses Add. */
fun offerPair(s: String): Boolean {
    val t = s.trim()
    if (!t.startsWith("hearth://pair")) return false
    val u = android.net.Uri.parse(t)
    val code = u.getQueryParameter("code")?.filter { it.isDigit() }?.takeIf { it.length == 6 && u.getQueryParameter("token").isNullOrBlank() }
    val m = if (code != null) parseMachine(u.getQueryParameter("url") ?: return false, u.getQueryParameter("name") ?: "", "") else parseMachine(t, "", "")
    if (m == null) return false
    Ui.pendingPairCode = code; Ui.pendingPair = m; Ui.tab = 0
    return true
}

/** "Scan QR code": Google's code scanner (Play services) shows the camera itself, so Hearth needs no camera permission. */
@Composable
fun ScanQrButton(modifier: Modifier = Modifier) {
    val c = androidx.compose.ui.platform.LocalContext.current
    var msg by remember { mutableStateOf("") }
    Column(modifier) {
        Button("Scan QR code", Modifier.fillMaxWidth()) {
            msg = ""
            val gms = com.google.android.gms.common.GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(c)
            if (gms != com.google.android.gms.common.ConnectionResult.SUCCESS) {
                msg = "Scanning needs Google Play services, which this phone does not have (or has turned off). Tap Connect next to your computer, or enter the address and code instead."
                return@Button
            }
            val opts = com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions.Builder()
                .setBarcodeFormats(com.google.mlkit.vision.barcode.common.Barcode.FORMAT_QR_CODE).build()
            com.google.mlkit.vision.codescanner.GmsBarcodeScanning.getClient(c, opts).startScan()
                .addOnSuccessListener { b -> if (!offerPair(b.rawValue.orEmpty())) msg = "That QR code is not a Hearth pairing code. Open “Connect your phone” in Hearth on the computer and scan the code there." }
                .addOnFailureListener { e -> msg = "The scanner could not start${e.message?.let { ": $it" } ?: ""}. If Play services is still downloading it, try again in a minute." }
        }
        if (msg.isNotBlank()) { Spacer(Modifier.height(6.dp)); Txt(msg, T.small, color = MaterialTheme.colorScheme.error) }
    }
}

/** Is this phone on a Wi-Fi network right now? */
fun onWifi(c: android.content.Context): Boolean = runCatching { val cm = c.getSystemService(android.net.ConnectivityManager::class.java); @Suppress("DEPRECATION") cm.allNetworks.any { cm.getNetworkCapabilities(it)?.hasTransport(android.net.NetworkCapabilities.TRANSPORT_WIFI) == true } }.getOrDefault(true)
