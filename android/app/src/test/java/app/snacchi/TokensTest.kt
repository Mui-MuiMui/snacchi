package app.snacchi

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import app.snacchi.ui.*
import app.snacchi.workspace.*
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.assertEquals
import org.junit.Test

/** 色と幅が `design/tokens.json` と同じか */
class TokensTest {
    private val tokens = Json.parseToJsonElement(File("../../design/tokens.json").readText()).jsonObject
    private fun hex(c: Color) = "#%06X".format(c.toArgb() and 0xFFFFFF)

    @Test fun colors() {
        for ((mode, p) in listOf("light" to LightPalette, "dark" to DarkPalette)) {
            val got = mapOf(
                "bg" to p.bg, "surface" to p.surface, "chip" to p.chip, "border" to p.border, "border-strong" to p.borderStrong,
                "text" to p.text, "text-muted" to p.textMuted, "accent" to p.accent, "accent-soft" to p.accentSoft, "on-accent-soft" to p.onAccentSoft,
                "success-bg" to p.successBg, "danger" to p.danger, "danger-soft" to p.dangerSoft,
            ).mapValues { hex(it.value) }
            assertEquals(tokens["color"]!!.jsonObject.mapValues { it.value.jsonObject[mode]!!.jsonPrimitive.content }, got)
            for (s in SiteId.entries) {
                assertEquals(tokens["site"]!!.jsonObject[s.id]!!.jsonObject[mode]!!.jsonPrimitive.content, hex(siteColor(s, mode == "dark")))
            }
        }
    }

    @Test fun tagColors() {
        val tags = tokens["tag"]!!.jsonObject
        assertEquals(tags.keys.toList(), TAG_COLOR_NAMES)
        for (mode in listOf("light", "dark")) {
            assertEquals(tags.values.map { it.jsonObject[mode]!!.jsonPrimitive.content }, TAG_COLOR_NAMES.map { hex(tagColor(it, mode == "dark")!!) })
        }
    }

    @Test fun columnWidths() {
        val w = tokens["size"]!!.jsonObject["column-width"]!!.jsonObject.mapValues { it.value.jsonPrimitive.int }
        assertEquals(mapOf("min" to COLUMN_WIDTH_MIN, "default" to COLUMN_WIDTH_DEFAULT, "max" to COLUMN_WIDTH_MAX), w)
    }
}
