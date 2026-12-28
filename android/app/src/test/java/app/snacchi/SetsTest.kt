package app.snacchi

import app.snacchi.site.Announcements
import app.snacchi.workspace.Column
import app.snacchi.workspace.Command
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceException
import app.snacchi.workspace.apply
import app.snacchi.workspace.searchDefaults
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** カラムのセット。決まりは Windows 版の `apply.rs` と同じ */
class SetsTest {
    private fun Workspace.run(vararg cmds: Command) = cmds.fold(this) { ws, cmd -> ws.apply(cmd) }
    private fun Workspace.refuses(cmd: Command) = assertTrue("$cmd", runCatching { apply(cmd) }.exceptionOrNull() is WorkspaceException)
    private val column = Command.AddColumn(SiteId.X, "p1")

    /** セット 1 に c1、交流用に c2、またセット 1 に c3 と c4 */
    private val two = Workspace().run(Command.CreateProfile(SiteId.X, "本アカ"), column, Command.AddSet(" 交流用 ", false), column, Command.SwitchSet("s1"), column, column)
    private fun Workspace.ids() = shown.map { it.id }

    @Test fun columnsBelongToTheSetTheyWereAddedTo() {
        assertEquals(listOf("セット 1", "交流用"), two.sets.map { it.name })
        assertEquals(listOf("c1", "c3", "c4"), two.ids())
        assertEquals(listOf("c2"), two.run(Command.SwitchSet("s2")).ids())
        two.refuses(Command.SwitchSet("s9"))
    }

    @Test fun columnsAndClosedAccountsCanBeReusedInAnotherSet() {
        val ws = two.run(Command.CreateProfile(SiteId.Bluesky, "趣味"), Command.CreateProfile(SiteId.Web, "example.org"))
        val offered = ws.reusable("s2").map { (set, items) -> set?.id to items.map { it.key } }
        assertEquals(listOf("s1" to listOf("c1", "c3", "c4"), null to listOf("p2")), offered)
        val added = ws.run(Command.AddColumn(SiteId.Bluesky, "p2", "s2"))
        assertEquals("s1", added.currentSet)
        assertEquals("s2", added.columns.last().set)
        assertEquals(listOf("s1"), added.reusable("s2").map { it.first?.id })
        ws.refuses(Command.AddColumn(SiteId.Bluesky, "p2", "s9"))
    }

    @Test fun searchStartsWithOneColumnForEachAccount() {
        val ws = Workspace().run(Command.CreateProfile(SiteId.X, "本アカ"), Command.CreateProfile(SiteId.X, "趣味"), column, column, Command.AddColumn(SiteId.X, "p2"))
        assertEquals(setOf("c1", "c3"), searchDefaults(ws.shown))
        val searched = ws.shown.map { if (it.id == "c2") it.copy(url = "https://x.com/search?q=cat") else it }
        assertEquals(setOf("c2", "c3"), searchDefaults(searched))
    }

    @Test fun columnsMoveWithinTheirOwnSet() {
        assertEquals(listOf("c3", "c1", "c4"), two.run(Command.MoveColumn("c1", 1)).ids())
        assertEquals(listOf("c4", "c1", "c3"), two.run(Command.MoveColumn("c4", 0)).ids())
        assertEquals(listOf("c3", "c4", "c1"), two.run(Command.MoveColumn("c1", 2)).ids())
        two.refuses(Command.MoveColumn("c1", 3))
        two.refuses(Command.MoveColumn("c2", 1))
    }

    @Test fun columnsMoveAndCopyBetweenSets() {
        val moved = two.run(Command.MoveColumnToSet("c1", "s2"))
        assertEquals(listOf("c3", "c4"), moved.ids())
        assertEquals(listOf("c2", "c1"), moved.run(Command.SwitchSet("s2")).ids())
        assertEquals(two, two.run(Command.MoveColumnToSet("c1", "s1")))
        val copied = two.run(Command.SetColumnZoom("c1", 150), Command.CopyColumnToSet("c1", "s2")).columns.last()
        assertEquals(listOf("c5", "s2", "p1", 150), listOf(copied.id, copied.set, copied.profile, copied.zoomPercent))
        assertEquals(listOf("c5", "c6", "c7"), two.run(Command.AddSet("コピー", true)).ids())
        two.refuses(Command.CopyColumnToSet("c1", "s9"))
    }

    @Test fun copiesOfAColumnAnnounceTheSameNewsOnce() {
        val told = Announcements()
        val a = Column("a", SiteId.X, "p1", "https://x.com/home", autoRefreshSecs = 60, notify = true)
        val copy = a.copy(id = "copy")
        val got = listOf(told.admit(a, 3, 0), told.admit(copy, 3, 10_000), told.admit(copy, 4, 20_000), told.admit(a, 4, 30_000), told.admit(a, 5, 40_000), told.admit(copy, 1, 340_000))
        assertEquals(listOf(true, false, true, false, true, true), got)
        val list = a.copy(site = SiteId.Pommu, url = "https://ch.dlsite.com/pommu/")
        val listCopy = list.copy(id = "copy")
        val pages = Announcements()
        assertTrue(pages.admit(list, 1, 0))
        assertEquals(false, pages.admit(listCopy, 5, 59_000))
        assertTrue(pages.admit(listCopy.copy(url = listCopy.url + "tag"), 1, 59_000))
        assertTrue(pages.admit(listCopy, 5, 120_000))
    }

    @Test fun deletingASetClosesItsColumnsAndShowsANeighbor() {
        val left = two.run(Command.DeleteSet("s1"))
        assertEquals(listOf("c2"), left.columns.map { it.id })
        assertEquals("s2", left.currentSet)
        assertEquals(1, left.profiles.size)
        left.refuses(Command.DeleteSet("s2"))
    }

    @Test fun setsAreRenamedAndReordered() {
        assertEquals(listOf("交流用", "絵を見る用"), two.run(Command.RenameSet("s1", "絵を見る用"), Command.MoveSet("s2", 0)).sets.map { it.name })
        two.refuses(Command.RenameSet("s1", "交流用"))
        two.refuses(Command.RenameSet("s1", " "))
        two.refuses(Command.AddSet("交流用", false))
    }
}
