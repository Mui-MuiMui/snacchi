package app.snacchi

import java.io.File
import javax.xml.parsers.DocumentBuilderFactory
import org.junit.Assert.assertEquals
import org.junit.Test
import org.w3c.dom.Element

/** マニフェストから抜けても、ビルドと Lint は通る。画面を消している間の新着と、アプリの更新だけが黙って止まる */
class ManifestTest {
    private val doc = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/AndroidManifest.xml"))
    private fun names(tag: String) = doc.getElementsByTagName(tag).let { l -> (0 until l.length).map { (l.item(it) as Element).getAttribute("android:name") } }

    @Test fun everyReceiverAndServiceIsDeclared() {
        val declaration = Regex("""^class (\w+) : (?:BroadcastReceiver|Service)\(\)""", RegexOption.MULTILINE)
        val written = File("src/main/java").walk().filter { it.extension == "kt" }.flatMap { f ->
            val text = f.readText()
            val pkg = Regex("""^package (\S+)""").find(text)!!.groupValues[1]
            declaration.findAll(text).map { "$pkg.${it.groupValues[1]}" }
        }
        assertEquals(written.toSet(), (names("receiver") + names("service")).map { "app.snacchi$it" }.toSet())
    }

    /** ライブラリの指定は横向き固定なので、上書きが抜けると、縦に持っていても画面が回る */
    @Test fun theQrScannerDoesNotForceAnOrientation() {
        val activities = doc.getElementsByTagName("activity").let { l -> (0 until l.length).map { l.item(it) as Element } }
        val scanner = activities.single { it.getAttribute("android:name").endsWith(".CaptureActivity") }
        assertEquals("unspecified", scanner.getAttribute("android:screenOrientation"))
    }

    @Test fun permissionsLintDoesNotAskForAreDeclared() {
        val needed = listOf("WAKE_LOCK", "REQUEST_INSTALL_PACKAGES", "UPDATE_PACKAGES_WITHOUT_USER_ACTION", "ACCESS_LOCAL_NETWORK").map { "android.permission.$it" }
        assertEquals(emptyList<String>(), needed - names("uses-permission").toSet())
    }
}
