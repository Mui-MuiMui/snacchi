package app.snacchi

import android.content.res.Resources
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.snacchi.workspace.Language

enum class Lang {
    Ja, En;

    fun either(ja: String, en: String): String = if (this == Ja) ja else en
}

/**
 * 画面に出す文の言語。Windows 版（`lang.rs`）と同じで、日本語と英語を必ず `tr` に並べて書く（`scripts/wording/pairs.mjs` が、並べていない文を見つける）。
 * 文字列リソースを使わないのは、設定で選んだ言語が、Android 12 とダイアログの中では効かないため（docs/architecture.md §6）
 */
object Langs {
    // テストでは `readOs` を呼ばないので、どの PC でも日本語になる
    private var os = Lang.Ja

    /** 画面が読むと、変わったときに描き直される */
    var now by mutableStateOf(Lang.Ja)
        private set

    /** 日本語でなければ英語 */
    fun readOs() {
        os = if (Resources.getSystem().configuration.locales[0].language == "ja") Lang.Ja else Lang.En
    }

    fun resolve(setting: Language): Lang = when (setting) {
        Language.Ja -> Lang.Ja
        Language.En -> Lang.En
        Language.System -> os
    }

    fun follow(setting: Language) {
        now = resolve(setting)
    }
}

fun tr(ja: String, en: String): String = Langs.now.either(ja, en)

/** 英語の数。`plural(2, "column")` は `2 columns` */
fun plural(n: Int, one: String): String = "$n $one" + if (n == 1) "" else "s"
