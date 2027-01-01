package dev.voer.hearth

import android.content.Context
import android.content.SharedPreferences
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

private object Crypto {
    private const val ALIAS = "hearth.tokens"
    private fun key(): SecretKey {
        val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (ks.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val spec = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).build()
        return KeyGenerator.getInstance("AES", "AndroidKeyStore").apply { init(spec) }.generateKey()
    }

    fun enc(s: String): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key()) }
        val ct = c.doFinal(s.toByteArray())
        return Base64.encodeToString(c.iv, Base64.NO_WRAP) + ":" + Base64.encodeToString(ct, Base64.NO_WRAP)
    }

    fun dec(s: String): String {
        val (iv, ct) = s.split(":")
        val c = Cipher.getInstance("AES/GCM/NoPadding")
            .apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, Base64.decode(iv, Base64.NO_WRAP))) }
        return String(c.doFinal(Base64.decode(ct, Base64.NO_WRAP)))
    }
}

data class Tokens(val access: String, val refresh: String, val expiresAt: Long)
data class Sample(val t: Long, val s: Double, val w: Double)

object Store {
    /** What you were writing in a chat, kept when the app is closed or killed (encrypted like the rest). */
    fun draft(c: Context, key: String): String = sp(c).getString("draft_" + key, null)?.let { runCatching { Crypto.dec(it) }.getOrNull() } ?: ""
    fun setDraft(c: Context, key: String, text: String) { if (text.isBlank()) sp(c).edit().remove("draft_" + key).apply() else sp(c).edit().putString("draft_" + key, Crypto.enc(text.take(20_000))).apply() }
    private fun sp(c: Context): SharedPreferences = c.applicationContext.getSharedPreferences("cm", 0)

    /** "Set up" now means: at least one computer or server is connected. */
    /** Older versions stored a Claude sign-in; this app no longer handles one, so forget it. */
    fun purgeOldLogin(c: Context) = sp(c).edit().remove("tok").remove("pv").remove("ps").remove("p_email").remove("p_plan").apply()

    fun signedIn(c: Context) = machines(c).isNotEmpty()
    /** The first-run tutorial: people who already connected a computer before it existed don't see it. */
    fun onboarded(c: Context) = sp(c).getBoolean("onboarded", machines(c).isNotEmpty())
    fun setOnboarded(c: Context, v: Boolean) = sp(c).edit().putBoolean("onboarded", v).apply()

    fun machines(c: Context): List<Machine> = runCatching {
        val a = JSONArray(Crypto.dec(sp(c).getString("machines", null)!!))
        List(a.length()) { val o = a.getJSONObject(it); Machine(o.getString("n"), o.getString("h"), o.getInt("p"), o.getString("t"), o.optBoolean("s")) }
    }.getOrDefault(emptyList())

    fun saveMachines(c: Context, l: List<Machine>) {
        val had = machines(c).map { it.host to it.port }
        if (l.any { (it.host to it.port) !in had } && !sp(c).getBoolean("lock_asked", false)) sp(c).edit().putBoolean("lock_offer", true).apply()   // a new pairing: offer the app lock once
        val a = JSONArray()
        l.forEach { a.put(JSONObject().put("n", it.name).put("h", it.host).put("p", it.port).put("t", it.token).put("s", it.secure)) }
        sp(c).edit().putString("machines", Crypto.enc(a.toString())).apply()
    }

    /** App lock: fingerprint or screen lock before Hearth shows anything. Off unless the person turns it on. */
    fun appLock(c: Context) = sp(c).getBoolean("app_lock", false)
    fun setAppLock(c: Context, v: Boolean) = sp(c).edit().putBoolean("app_lock", v).putBoolean("lock_asked", true).remove("lock_offer").apply()
    /** The one-time "Protect Hearth?" card after a pairing. */
    fun lockOfferDue(c: Context) = sp(c).getBoolean("lock_offer", false) && !sp(c).getBoolean("lock_asked", false) && !appLock(c)
    fun setLockAsked(c: Context) = sp(c).edit().putBoolean("lock_asked", true).remove("lock_offer").apply()

    fun usage(c: Context): Usage? = runCatching { Usage.from(JSONObject(sp(c).getString("usage", null)!!)) }.getOrNull()
    fun saveUsage(c: Context, u: Usage) = sp(c).edit().putString("usage", u.toJson().toString()).apply()

    fun profile(c: Context): Profile? = sp(c).let {
        val e = it.getString("p_email", null) ?: return null
        Profile(e, it.getString("p_plan", "") ?: "")
    }

    fun saveProfile(c: Context, p: Profile?) = sp(c).edit().apply {
        if (p == null) { remove("p_email"); remove("p_plan") } else { putString("p_email", p.email); putString("p_plan", p.plan) }
    }.apply()

    var Context.error: String?
        get() = sp(this).getString("err", null)
        set(v) { sp(this).edit().putString("err", v).apply() }

    // settings
    fun thresholds(c: Context): Set<Int> =
        (sp(c).getString("thr", "75,90,100") ?: "").split(",").mapNotNull { it.toIntOrNull() }.toSet()
    fun setThresholds(c: Context, s: Set<Int>) = sp(c).edit().putString("thr", s.sorted().joinToString(",")).apply()
    fun interval(c: Context) = sp(c).getInt("interval", 15)
    fun setInterval(c: Context, m: Int) = sp(c).edit().putInt("interval", m).apply()
    fun notifyReset(c: Context) = sp(c).getBoolean("nreset", true)
    fun setNotifyReset(c: Context, v: Boolean) = sp(c).edit().putBoolean("nreset", v).apply()
    /** Whether Hearth's notifications may put their icon in the status bar (top bar). Off by default: they only show in the notification shade. */
    fun statusIcon(c: Context) = sp(c).getBoolean("statusicon", false)
    fun setStatusIcon(c: Context, v: Boolean) = sp(c).edit().putBoolean("statusicon", v).apply()
    fun callMe(c: Context) = sp(c).getBoolean("callme", false)
    fun setCallMe(c: Context, v: Boolean) = sp(c).edit().putBoolean("callme", v).apply()
    fun supportToken(c: Context): String? = sp(c).getString("support_t", null)?.let { runCatching { Crypto.dec(it) }.getOrNull() }
    fun supportEmail(c: Context): String? = sp(c).getString("support_e", null)
    fun setSupport(c: Context, token: String?, email: String?) = sp(c).edit().apply { if (token == null) { remove("support_t"); remove("support_e") } else { putString("support_t", Crypto.enc(token)); putString("support_e", email) } }.apply()
    fun lastMachine(c: Context): String? = sp(c).getString("lastm", null)
    fun setLastMachine(c: Context, host: String) = sp(c).edit().putString("lastm", host).apply()
    /** Language the call is held in: "en" or "nl". Replies are still spoken in the language they are written in. */
    fun voiceLang(c: Context): String = sp(c).getString("vlang", null) ?: if (java.util.Locale.getDefault().language == "nl") "nl" else "en"
    fun setVoiceLang(c: Context, v: String) = sp(c).edit().putString("vlang", v).apply()
    // Extras: the Home dashboard in full, and the beta features that are unlocked in About.
    fun fullDashboard(c: Context) = sp(c).getBoolean("fulldash", false)
    fun setFullDashboard(c: Context, v: Boolean) = sp(c).edit().putBoolean("fulldash", v).apply()
    fun holidayShown(c: Context): String = sp(c).getString("holshown", "") ?: ""
    fun setHolidayShown(c: Context, v: String) = sp(c).edit().putString("holshown", v).apply()
    fun recapClosed(c: Context): Int = sp(c).getInt("recapclosed", 0)
    fun setRecapClosed(c: Context, w: Int) = sp(c).edit().putInt("recapclosed", w).apply()
    /** The answer given in the setup to "How should Claude talk to you?" (null = not asked yet), and whether a server still has to hear it. */
    fun plainWanted(c: Context): Boolean? = if (sp(c).contains("plain_want")) sp(c).getBoolean("plain_want", false) else null
    fun setPlainWanted(c: Context, v: Boolean) = sp(c).edit().putBoolean("plain_want", v).putBoolean("plain_pending", true).apply()
    fun plainPending(c: Context) = sp(c).getBoolean("plain_pending", false)
    fun plainSent(c: Context) = sp(c).edit().putBoolean("plain_pending", false).apply()
    fun simpleView(c: Context) = sp(c).getBoolean("simpleview", false)
    fun setSimpleView(c: Context, v: Boolean) = sp(c).edit().putBoolean("simpleview", v).apply()
    fun crash(c: Context): String = sp(c).getString("crash", "") ?: ""
    fun setCrash(c: Context, v: String) = sp(c).edit().putString("crash", v).commit().let { }
    fun betaUnlocked(c: Context) = sp(c).getBoolean("beta", false)
    fun setBetaUnlocked(c: Context, v: Boolean) = sp(c).edit().putBoolean("beta", v).apply()
    /** The one period for every card on Home: 1, 7, 14, 30, 90 days, or 0 for all time. */
    fun homeRange(c: Context) = sp(c).getInt("homerange", 30)
    fun setHomeRange(c: Context, v: Int) = sp(c).edit().putInt("homerange", v).apply()
    fun betaOn(c: Context, id: String) = sp(c).getBoolean("beta_$id", false)
    fun setBetaOn(c: Context, id: String, v: Boolean) = sp(c).edit().putBoolean("beta_$id", v).apply()
    // Pinned chats stay on top of the list; a chosen name replaces the title. Both are kept on this phone.
    fun pinned(c: Context, sid: String): Boolean = sp(c).getBoolean("pin_$sid", false)
    fun setPinned(c: Context, sid: String, v: Boolean) { val e = sp(c).edit(); if (v) e.putBoolean("pin_$sid", true) else e.remove("pin_$sid"); e.apply() }
    fun chatName(c: Context, sid: String): String = sp(c).getString("cname_$sid", null).orEmpty()
    fun setChatName(c: Context, sid: String, v: String) { val e = sp(c).edit(); if (v.isBlank()) e.remove("cname_$sid") else e.putString("cname_$sid", v.trim()); e.apply() }
    fun localTags(c: Context): Map<String, Pair<Boolean, String>> { val all = sp(c).all; return all.keys.filter { it.startsWith("pin_") || it.startsWith("cname_") }.map { it.substringAfter('_') }.toSet().associateWith { id -> ((all["pin_$id"] as? Boolean) ?: false) to ((all["cname_$id"] as? String) ?: "") } }
    fun tagsSynced(c: Context): Boolean = sp(c).getBoolean("tags_synced", false)
    fun markTagsSynced(c: Context) = sp(c).edit().putBoolean("tags_synced", true).apply()
    /** The server's pins and names replace the ones kept here. True when something changed. */
    fun replaceTags(c: Context, t: org.json.JSONObject): Boolean {
        val before = localTags(c); val e = sp(c).edit()
        before.keys.forEach { e.remove("pin_$it"); e.remove("cname_$it") }
        val keys = t.keys()
        while (keys.hasNext()) { val id = keys.next(); val o = t.optJSONObject(id) ?: continue; if (o.optBoolean("pin")) e.putBoolean("pin_$id", true); val n = o.optString("name"); if (n.isNotBlank()) e.putString("cname_$id", n) }
        e.apply(); return localTags(c) != before
    }
    // Mode, model and effort belong to a chat. The last choice also becomes the start for the next new chat.
    private fun chatKey(name: String, sid: String) = if (sid.isEmpty()) name else name + "_" + sid
    private fun chatGet(c: Context, name: String, sid: String): String = sp(c).getString(chatKey(name, sid), null) ?: sp(c).getString(name, "") ?: ""
    private fun chatPut(c: Context, name: String, sid: String, v: String) { val e = sp(c).edit().putString(name, v); if (sid.isNotEmpty()) e.putString(chatKey(name, sid), v); e.apply() }
    fun chatMode(c: Context, sid: String): String = chatGet(c, "cmode", sid)
    fun setChatMode(c: Context, sid: String, v: String) = chatPut(c, "cmode", sid, v)
    fun chatModel(c: Context, sid: String): String = chatGet(c, "cmodel", sid)
    fun setChatModel(c: Context, sid: String, v: String) = chatPut(c, "cmodel", sid, v)
    /** 1.63.0 kept Ultracode as an effort level: it is Extra high with the Ultracode switch on now (see [chatUltra]). */
    fun chatEffort(c: Context, sid: String): String = chatGet(c, "ceffort", sid).let { if (it == "ultracode") "xhigh" else it }
    fun setChatEffort(c: Context, sid: String, v: String) { if (sid.isNotEmpty() && sp(c).getString(chatKey("ceffort", sid), null) == "ultracode") setChatUltra(c, sid, true); if (v == "ultracode") { chatPut(c, "ceffort", sid, "xhigh"); setChatUltra(c, sid, true) } else chatPut(c, "ceffort", sid, v) }
    /** Ultracode uses a lot more, so it stays with the chat you chose it for: it is never the start for a new chat. */
    fun chatUltra(c: Context, sid: String): Boolean = sid.isNotEmpty() && (sp(c).getBoolean("cultra_$sid", false) || sp(c).getString(chatKey("ceffort", sid), null) == "ultracode")
    fun setChatUltra(c: Context, sid: String, v: Boolean) { if (sid.isEmpty()) return; val e = sp(c).edit(); if (v) e.putBoolean("cultra_$sid", true) else e.remove("cultra_$sid"); listOf("ceffort", chatKey("ceffort", sid)).forEach { k -> if (sp(c).getString(k, null) == "ultracode") e.putString(k, "xhigh") }; e.apply() }
    /** "Agents do the work": on unless you turned it off for this chat; your last choice is the start for the next new chat. */
    fun chatDelegate(c: Context, sid: String): Boolean = sp(c).getBoolean(chatKey("cdeleg", sid), sp(c).getBoolean("cdeleg", true))
    fun setChatDelegate(c: Context, sid: String, v: Boolean) { val e = sp(c).edit().putBoolean("cdeleg", v); if (sid.isNotEmpty()) e.putBoolean(chatKey("cdeleg", sid), v); e.apply() }
    fun hasChatPrefs(c: Context, sid: String) = sp(c).contains(chatKey("cmode", sid))
    fun saveChatPrefs(c: Context, sid: String, mode: String, model: String, effort: String, ultra: Boolean = chatUltra(c, sid), delegate: Boolean = chatDelegate(c, sid)) { setChatMode(c, sid, mode); setChatModel(c, sid, model); setChatEffort(c, sid, effort); setChatUltra(c, sid, ultra || effort == "ultracode"); setChatDelegate(c, sid, delegate) }
    /** Messages that never reached the server: they stay in their chat as "Not sent" until you send them again or let them go. */
    fun failedSends(c: Context, key: String): List<String> = runCatching { val a = JSONArray(sp(c).getString("failed_$key", "[]")); List(a.length()) { a.getString(it) } }.getOrDefault(emptyList())
    fun setFailedSends(c: Context, key: String, l: List<String>) { val e = sp(c).edit(); if (l.isEmpty()) e.remove("failed_$key") else e.putString("failed_$key", JSONArray(l).toString()); e.apply() }
    fun themeSystem(c: Context) = sp(c).getBoolean("themesys", false)
    fun setThemeSystem(c: Context, v: Boolean) = sp(c).edit().putBoolean("themesys", v).apply()
    fun voiceBrief(c: Context) = sp(c).getBoolean("vbrief", false)
    fun setVoiceBrief(c: Context, v: Boolean) = sp(c).edit().putBoolean("vbrief", v).apply()
    fun voiceEngine(c: Context) = sp(c).getString("voice", "auto") ?: "auto"
    fun setVoiceEngine(c: Context, v: String) = sp(c).edit().putString("voice", v).apply()
    fun m3(c: Context) = sp(c).getBoolean("m3", true)   // Material 3 Expressive unless you chose the Hearth look yourself
    fun setM3(c: Context, v: Boolean) = sp(c).edit().putBoolean("m3", v).apply()
    fun glass(c: Context) = sp(c).getBoolean("glass", false)
    fun setGlass(c: Context, v: Boolean) = sp(c).edit().putBoolean("glass", v).apply()
    fun motion(c: Context) = sp(c).getBoolean("motion", true)
    fun setMotion(c: Context, v: Boolean) = sp(c).edit().putBoolean("motion", v).apply()
    fun live(c: Context) = sp(c).getBoolean("live", false)
    fun setLive(c: Context, v: Boolean) = sp(c).edit().putBoolean("live", v).apply()
    fun lastNotified(c: Context, k: String): String? = sp(c).getString("ln_$k", null)
    fun setLastNotified(c: Context, k: String, v: String) = sp(c).edit().putString("ln_$k", v).apply()

    // widget configs
    fun widget(c: Context, id: Int): WCfg =
        (sp(c).getString("w$id", null) ?: sp(c).getString("w0", null))?.let { WCfg.from(it) } ?: WCfg()
    fun saveWidget(c: Context, id: Int, w: WCfg) = sp(c).edit().putString("w$id", w.toJson()).apply()
    fun dropWidget(c: Context, id: Int) = sp(c).edit().remove("w$id").apply()

    // history
    private fun hf(c: Context) = File(c.applicationContext.filesDir, "history.json")

    @Synchronized
    fun history(c: Context): List<Sample> = runCatching {
        val a = JSONArray(hf(c).readText())
        List(a.length()) { val r = a.getJSONArray(it); Sample(r.getLong(0), r.getDouble(1), r.getDouble(2)) }
    }.getOrDefault(emptyList())

    @Synchronized
    fun appendHistory(c: Context, u: Usage) {
        val cutoff = u.at - 30L * 24 * 3600_000
        val list = history(c).filter { it.t >= cutoff }.toMutableList()
        val s = u.session?.at(u.at) ?: 0.0
        val w = u.week?.at(u.at) ?: 0.0
        val last = list.lastOrNull()
        if (last == null || u.at - last.t > 4 * 60_000 || last.s != s || last.w != w) list += Sample(u.at, s, w)
        val a = JSONArray()
        list.forEach { a.put(JSONArray().put(it.t).put(it.s).put(it.w)) }
        hf(c).writeText(a.toString())
    }
}
