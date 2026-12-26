package app.snacchi.ui

import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.unit.dp

/** 線のアイコン。Windows 版（desktop/src/components/Icons.tsx）と同じ絵。16x16 の座標で描く */
enum class Glyph(path: String, width: Float = 1.6f) {
    More("M3.4 8h.2M7.9 8h.2M12.4 8h.2", 2.6f),
    Plus("M8 3v10M3 8h10"),
    Settings("M2 5h2.2M7.8 5H14M2 11h6.2M11.800 11H14M4.200 5a1.800 1.800 0 1 0 3.600 0a1.800 1.800 0 1 0 -3.600 0M8.200 11a1.800 1.800 0 1 0 3.600 0a1.800 1.800 0 1 0 -3.600 0"),
    Paste("M5.5 3H4a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V4a1 1 0 0 0-1-1h-1.5M6 1.8h4v2.4H6zM5.8 9.2h4.4M8.3 7.2l2 2-2 2", 1.4f),
    Back("M10 3L5 8l5 5"),
    Forward("M6 3l5 5-5 5"),
    Reload("M13 8a5 5 0 1 1-1.600-3.700M13 2.500v3h-3"),
    Update("M8 2.5v7M5 6.8l3 3 3-3M3 13h10"),
    Close("M4 4l8 8M12 4l-8 8"),
    Check("M3 8.500l3.200 3L13 4.500"),
    Warn("M8 5v4M8 11.200v.2M8 1.800l6.300 11.700H1.700z"),
    Clock("M8 4.500V8l2.500 1.500M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0"),
    ;

    val vector: ImageVector = ImageVector.Builder(name, 24.dp, 24.dp, 16f, 16f).addPath(
        pathData = addPathNodes(path),
        stroke = SolidColor(Color.Black),
        strokeLineWidth = width,
        strokeLineCap = StrokeCap.Round,
        strokeLineJoin = StrokeJoin.Round,
    ).build()
}

@Composable
fun GlyphIcon(glyph: Glyph, description: String?, modifier: Modifier = Modifier, tint: Color = LocalPalette.current.text) =
    Icon(glyph.vector, description, modifier, tint)
