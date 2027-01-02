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
    Search("M2.500 7a4.500 4.500 0 1 0 9 0a4.500 4.500 0 1 0 -9 0M10.300 10.300l3.200 3.200"),
    Paste("M5.5 3H4a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1V4a1 1 0 0 0-1-1h-1.5M6 1.8h4v2.4H6zM5.8 9.2h4.4M8.3 7.2l2 2-2 2", 1.4f),
    Back("M10 3L5 8l5 5"),
    Forward("M6 3l5 5-5 5"),
    Up("M3 10l5-5 5 5"),
    Down("M3 6l5 5 5-5"),
    Reload("M13 8a5 5 0 1 1-1.600-3.700M13 2.500v3h-3"),
    Close("M4 4l8 8M12 4l-8 8"),
    Check("M3 8.500l3.200 3L13 4.500"),
    Warn("M8 5v4M8 11.200v.2M8 1.800l6.300 11.700H1.700z"),
    Clock("M8 4.500V8l2.500 1.500M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0"),
    Link("M7 9a3 3 0 0 0 4.200 0l2-2a3 3 0 0 0-4.200-4.200L8 3.800M9 7a3 3 0 0 0-4.200 0l-2 2a3 3 0 0 0 4.200 4.200L8 12.200", 1.4f),
    Bookmark("M4 2.500h8v11L8 10.500l-4 3z", 1.4f),
    Pencil("M11 2.500L13.500 5L5.500 13l-3.200.7.7-3.200zM9.500 4L12 6.500", 1.4f),
    Grip("M3 5h10M3 8h10M3 11h10", 1.4f),
    Copy("M6.500 5.500h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1M10.500 5.500v-2a1 1 0 0 0-1-1h-6a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2", 1.4f),
    SelectText("M5.500 2.500H7a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H5.500M10.500 2.500H9a1 1 0 0 0-1 1v9a1 1 0 0 0 1 1h1.500M5.500 5h-4v6h4M10.500 5h4v6h-4", 1.4f),
    Image("M3 2.500h10a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1M2.300 12.500L6 8.500l2.500 2.700l2-2l3.200 3.300M10.500 5.800h.1", 1.4f),
    Images("M5 2.500h8.500a1 1 0 0 1 1 1V10a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V3.500a1 1 0 0 1 1-1M4.300 10l3-3.200l2 2.200l1.500-1.500l3.300 3M1.500 5.500v7a1 1 0 0 0 1 1h9", 1.4f),
    Video("M3 3h10a1 1 0 0 1 1 1v8a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1M6.700 5.700v4.600l3.800-2.300z", 1.4f),
    Home("M2.500 7.500L8 2.800l5.500 4.700M4 6.500v6.700h8V6.500M6.700 13.200V9.500h2.600v3.700", 1.4f),
    Bell("M4 11V7a4 4 0 0 1 8 0v4l1.200 1H2.800zM6.700 13.800h2.600", 1.4f),
    Heart("M8 13.200L3 8.300a3 3 0 0 1 4.300-4.200l.7.7.7-.7A3 3 0 0 1 13 8.300z", 1.4f),
    Zoom("M2.500 7a4.500 4.500 0 1 0 9 0a4.500 4.500 0 1 0 -9 0M10.300 10.300l3.200 3.200M7 5.200v3.600M5.200 7h3.600", 1.4f),
    Flag("M4 14V2.500h8.500L10.500 5.700l2 3.300H4", 1.4f),
    Swap("M2 5.500h11M10.500 3L13 5.500 10.500 8M14 11H3M5.500 8.500L3 11l2.500 2.500", 1.4f),
    Layers("M8 2.500l6 3-6 3-6-3zM2 8.500l6 3 6-3M2 11.200l6 3 6-3", 1.4f),
    Save("M8 2.500v7.500M4.800 7L8 10.200 11.200 7M2.800 13.300h10.400", 1.4f),
    Person("M5.300 5.500a2.700 2.700 0 1 0 5.400 0a2.700 2.700 0 1 0 -5.400 0M2.800 13.500a5.200 4.500 0 0 1 10.400 0", 1.4f),
    Globe("M2 8a6 6 0 1 0 12 0a6 6 0 1 0 -12 0M2 8h12M8 2c-4 4-4 8 0 12c4-4 4-8 0-12", 1.4f),
    Computer("M2.500 3h11a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1M8 11v2.500M5.500 13.500h5", 1.4f),
    Trash("M3 4.500h10M6 4.500V2.800h4v1.700M4.300 4.500l.6 9h6.200l.6-9", 1.4f),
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
