package app.snacchi.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Theme

/** 値は `design/tokens.json` と同じ（テストで突き合わせる） */
data class Palette(
    val bg: Color, val surface: Color, val chip: Color, val border: Color, val borderStrong: Color,
    val text: Color, val textMuted: Color, val accent: Color, val successBg: Color, val danger: Color,
)

val LightPalette = Palette(
    Color(0xFFEEEEEB), Color(0xFFFFFFFF), Color(0xFFF6F6F4), Color(0xFFDDDDD8), Color(0xFFB9B9B3),
    Color(0xFF1B1B19), Color(0xFF5F5F5A), Color(0xFF2F4377), Color(0xFFEDF6F0), Color(0xFFB42318),
)
val DarkPalette = Palette(
    Color(0xFF141413), Color(0xFF1C1C1B), Color(0xFF232321), Color(0xFF2E2E2B), Color(0xFF4A4A46),
    Color(0xFFEDEDE9), Color(0xFFA5A59F), Color(0xFF8295C9), Color(0xFF16261C), Color(0xFFF97066),
)

fun siteColor(site: SiteId, dark: Boolean): Color = when (site) {
    SiteId.X -> if (dark) Color(0xFFEDEDE9) else Color(0xFF1B1B19)
    SiteId.Bluesky -> Color(0xFF0560C8)
    SiteId.Pommu -> Color(0xFFC2255C)
    SiteId.Chiact -> Color(0xFF1864AB)
    SiteId.Mixi2 -> Color(0xFFB8430A)
    SiteId.Crepu -> Color(0xFF0B7285)
    SiteId.Web -> Color(0xFF5C6670)
}

val LocalPalette = staticCompositionLocalOf { LightPalette }
val LocalDark = staticCompositionLocalOf { false }

@Composable
fun isDark(theme: Theme): Boolean = when (theme) {
    Theme.Light -> false
    Theme.Dark -> true
    Theme.System -> isSystemInDarkTheme()
}

@Composable
fun SnacchiTheme(dark: Boolean, content: @Composable () -> Unit) {
    val p = if (dark) DarkPalette else LightPalette
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val scheme = base.copy(
        primary = p.accent, onPrimary = p.surface, primaryContainer = p.chip, onPrimaryContainer = p.text, secondary = p.accent, background = p.bg, onBackground = p.text,
        surface = p.surface, onSurface = p.text, surfaceVariant = p.chip, onSurfaceVariant = p.textMuted,
        surfaceContainerLowest = p.surface, surfaceContainerLow = p.surface, surfaceContainer = p.surface,
        surfaceContainerHigh = p.surface, surfaceContainerHighest = p.chip, outline = p.borderStrong, outlineVariant = p.border,
        secondaryContainer = p.accent, onSecondaryContainer = p.surface, error = p.danger,
    )
    CompositionLocalProvider(LocalPalette provides p, LocalDark provides dark, LocalContentColor provides p.text) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
