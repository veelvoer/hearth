package dev.voer.hearth

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.buildAnnotatedString
import org.json.JSONObject

/** Colours for code: words of the language, text in quotes, numbers and comments. Small on purpose: one pass, the same for every language. */
object Code {
    private val WORDS = ("abstract and as async await break case catch class const continue def default defer del do elif else enum export extends false final finally fn for from fun func function if impl implements import in " +
        "interface is let match mod module mut new nil none null None not object of or override package pass private protected pub public raise return self static struct super switch this throw trait True False true try type " +
        "undefined use val var void when where while with yield int string bool boolean float double long char echo then fi done esac select insert update delete create table").split(' ').toSet()
    private val HASH = setOf("py", "python", "sh", "bash", "zsh", "shell", "yaml", "yml", "toml", "rb", "ruby", "dockerfile", "makefile", "ini", "conf", "r", "perl")
    private val SLASH = Regex("//[^\\n]*|/\\*[\\s\\S]*?\\*/|\"(?:\\\\.|[^\"\\\\\\n])*\"|'(?:\\\\.|[^'\\\\\\n])*'|`(?:\\\\.|[^`\\\\])*`|\\b\\d[\\d_.]*\\w*\\b|\\b[A-Za-z_]\\w*\\b")
    private val SHARP = Regex("(?<![\\w\$&])#[^\\n]*|\"(?:\\\\.|[^\"\\\\\\n])*\"|'(?:\\\\.|[^'\\\\\\n])*'|\\b\\d[\\d_.]*\\w*\\b|\\b[A-Za-z_]\\w*\\b")
    private val PLAIN = setOf("text", "txt", "plain", "output", "log", "console", "md", "markdown", "diff")

    val Ink = Color(0xFFEDE8E2)
    private val Word = Color(0xFFFFA98C); private val Str = Color(0xFFB9D8A0); private val Num = Color(0xFFE3C67A); private val Note = Color(0xFFA39B94)
    val Plus = Color(0xFFA9DCA0); val Minus = Color(0xFFFFB4AB); val PlusBack = Color(0x2E6FCF6B); val MinusBack = Color(0x33FF6B5E)

    fun paint(code: String, lang: String): AnnotatedString {
        val l = lang.trim().lowercase()
        if (l in PLAIN || code.length > 20_000) return AnnotatedString(code)
        return buildAnnotatedString {
            append(code)
            for (m in (if (l in HASH) SHARP else SLASH).findAll(code)) {
                val t = m.value
                val c = when {
                    t.startsWith("//") || t.startsWith("/*") || t.startsWith("#") -> Note
                    t[0] == '"' || t[0] == '\'' || t[0] == '`' -> Str
                    t[0].isDigit() -> Num
                    t in WORDS -> Word
                    else -> null
                }
                if (c != null) addStyle(SpanStyle(color = c), m.range.first, m.range.last + 1)
            }
        }
    }

    /** What an Edit or Write changed, as lines that start with "-", "+" or a space. Lines that stayed the same around it are left out. */
    fun change(name: String, input: JSONObject?): String {
        if (input == null) return ""
        fun one(old: String, new: String): String {
            val a = old.lines(); val b = new.lines()
            var s = 0; while (s < a.size && s < b.size && a[s] == b[s]) s++
            var e = 0; while (e < a.size - s && e < b.size - s && a[a.size - 1 - e] == b[b.size - 1 - e]) e++
            val before = a.subList(maxOf(0, s - 1), s).map { " $it" }; val after = a.subList(a.size - e, minOf(a.size, a.size - e + 1)).map { " $it" }
            return (before + a.subList(s, a.size - e).map { "-$it" } + b.subList(s, b.size - e).map { "+$it" } + after).joinToString("\n")
        }
        return when (name) {
            "Edit", "NotebookEdit" -> one(input.optString("old_string"), input.optString("new_string"))
            "MultiEdit" -> input.optJSONArray("edits")?.let { l -> List(l.length()) { i -> l.getJSONObject(i).let { x -> one(x.optString("old_string"), x.optString("new_string")) } }.joinToString("\n") }.orEmpty()
            "Write" -> input.optString("content").takeIf { it.isNotEmpty() }?.lines()?.joinToString("\n") { "+$it" }.orEmpty()
            else -> ""
        }
    }

    /** "+3 −1" for a change. */
    fun counts(change: String): String {
        val l = change.lines(); val p = l.count { it.startsWith("+") }; val m = l.count { it.startsWith("-") }
        return listOfNotNull(if (p > 0) "+$p" else null, if (m > 0) "−$m" else null).joinToString(" ")
    }
}
