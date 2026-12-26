package app.snacchi

import app.snacchi.workspace.Command
import app.snacchi.workspace.SiteId
import app.snacchi.workspace.Workspace
import app.snacchi.workspace.WorkspaceException
import app.snacchi.workspace.apply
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

    @Test fun copiesOfAColumnNotifyOnlyOnce() {
        fun Workspace.who() = columns.filter(::notifies).map { it.id }
        val one = Workspace().run(Command.CreateProfile(SiteId.X, "本アカ"), column, Command.SetNotify("c1", true), Command.AddSet("コピー", true))
        assertEquals(listOf("c1"), one.who())
        val sooner = one.run(Command.SetAutoRefresh("c2", 60))
        assertEquals(listOf("c2"), sooner.who())
        assertEquals(listOf("c1"), sooner.run(Command.RemoveColumn("c2")).who())
        // 一覧の投稿を数えるサイトでは、ページが違えば別の新着
        val pages = Workspace().run(Command.CreateProfile(SiteId.Pommu, "a"), Command.AddColumn(SiteId.Pommu, "p1"), Command.SetNotify("c1", true), Command.SetAutoRefresh("c1", 60), Command.AddSet("コピー", true))
        assertEquals(listOf("c1"), pages.who())
        assertEquals(listOf("c1", "c2"), pages.copy(columns = pages.columns.map { if (it.id == "c2") it.copy(url = it.url + "2") else it }).who())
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
