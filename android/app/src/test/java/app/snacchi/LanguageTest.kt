package app.snacchi

import app.snacchi.workspace.Command
import app.snacchi.workspace.Language
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceJson
import app.snacchi.workspace.apply
import app.snacchi.workspace.toFile
import app.snacchi.workspace.workspaceFrom
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** 言語の設定。決まりは Windows 版の `lang.rs` と同じ */
class LanguageTest {
    @After fun back() = Langs.follow(Language.System)

    private val ws = Workspace()
    private fun choose(language: Language) = ws.apply(Command.UpdateSettings(ws.settings.copy(language = language)))

    @Test fun aLanguageAddedByANewerVersionReadsAsSystem() {
        val read = { id: String -> WorkspaceJson.decodeFromString(Language.serializer(), "\"$id\"") }
        assertEquals(listOf(Language.System, Language.En, Language.Ja), listOf(read("fr"), read("en"), read("ja")))
        val file = choose(Language.En).toFile()
        val settings = JsonObject(file.getValue("settings").jsonObject + ("language" to JsonPrimitive("fr")))
        assertEquals(Language.System, workspaceFrom(JsonObject(file + ("settings" to settings))).settings.language)
    }

    /** 0.2.0 までの版は、知らない項目があると全体を読めない */
    @Test fun savedOnlyWhenChosen() {
        assertFalse("language" in ws.toFile().getValue("settings").jsonObject)
        val saved = choose(Language.En).toFile()
        assertEquals(JsonPrimitive("en"), saved.getValue("settings").jsonObject["language"])
        assertEquals(Language.En, workspaceFrom(saved).settings.language)
    }

    /** 「Set 1」を利用者が付けた名前とみなして書くと、使っていないセットが保存ファイルに残る */
    @Test fun theOnlySetIsNamedInTheChosenLanguageAndStillNotSaved() {
        val english = choose(Language.En)
        assertEquals("Set 1", english.sets.single().name)
        assertFalse("sets" in english.toFile())
        assertEquals(english, workspaceFrom(english.toFile()))
    }

    @Test fun messagesFollowTheSetting() {
        Langs.follow(Language.En)
        assertEquals("Cancel", tr("キャンセル", "Cancel"))
        assertEquals(listOf("1 column", "2 columns"), listOf(plural(1, "column"), plural(2, "column")))
        Langs.follow(Language.Ja)
        assertTrue(tr("キャンセル", "Cancel") == "キャンセル")
    }
}
