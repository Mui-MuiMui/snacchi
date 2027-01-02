package app.snacchi.ui

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.IconButtonColors
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.unit.dp
import app.snacchi.tr

// 色の使い分け：いちばん使う操作は Button（濃い青）、ほかの操作は SoftButton（淡い青）、
// 削除や閉じる操作は赤（確かめる画面の決定だけ DangerButton）、やめる操作は PlainButton（灰色）

@Composable
fun SoftButton(
    onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, danger: Boolean = false, glyph: Glyph? = null,
    contentPadding: PaddingValues = PaddingValues(horizontal = 18.dp, vertical = 8.dp), content: @Composable RowScope.() -> Unit,
) {
    val p = LocalPalette.current
    val colors = ButtonDefaults.buttonColors(if (danger) p.dangerSoft else p.accentSoft, if (danger) p.danger else p.onAccentSoft)
    Button(onClick, modifier, enabled, colors = colors, contentPadding = contentPadding) {
        if (glyph != null) ButtonGlyph(glyph)
        content()
    }
}

/** 取り消せない操作を、確かめる画面で決めるボタン */
@Composable
fun DangerButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) {
    val p = LocalPalette.current
    Button(onClick, modifier, enabled, colors = ButtonDefaults.buttonColors(p.danger, p.surface), content = content)
}

@Composable
fun PlainButton(onClick: () -> Unit, modifier: Modifier = Modifier, enabled: Boolean = true, content: @Composable RowScope.() -> Unit) {
    val p = LocalPalette.current
    Button(onClick, modifier, enabled, colors = ButtonDefaults.buttonColors(p.chip, p.text), content = content)
}

@Composable
private fun ButtonGlyph(glyph: Glyph) {
    GlyphIcon(glyph, null, Modifier.size(18.dp), LocalContentColor.current)
    Spacer(Modifier.width(8.dp))
}

@Composable
fun GlyphLabel(glyph: Glyph, label: String) {
    ButtonGlyph(glyph)
    Text(label)
}

/** アプリ全体の操作。色で見分けられるように、1 つずつ変える。Windows 版（`styles.css` の `sidebar-button`）と同じ色 */
enum class MainAction(val glyph: Glyph, private val tag: String?) {
    Search(Glyph.Search, "teal"), OpenCopied(Glyph.Paste, "orange"), ReadLater(Glyph.Bookmark, "purple"), Settings(Glyph.Settings, null);

    val label: String
        get() = when (this) {
            Search -> tr("まとめて検索", "Search sites")
            OpenCopied -> tr("コピーした URL を開く", "Open copied URL")
            ReadLater -> tr("あとで見る", "Saved for later")
            Settings -> tr("設定", "Settings")
        }

    val color: Color @Composable get() = tagColor(tag, LocalDark.current) ?: LocalPalette.current.textMuted
    val background: Color @Composable get() = color.copy(alpha = if (LocalDark.current) 0.20f else 0.13f).compositeOver(LocalPalette.current.surface)
}

/** 並べ替えの矢印など、絵だけのボタン */
@Composable
fun softIconColors(): IconButtonColors {
    val p = LocalPalette.current
    return IconButtonDefaults.iconButtonColors(p.accentSoft, p.onAccentSoft, p.chip, p.borderStrong)
}
