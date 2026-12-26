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
    private val two = Workspace().run(Command.CreateProfile(SiteId.X, "本アカ"), column, Command.AddSet(" 交流用 "), column, Command.SwitchSet("s1"), column, column)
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
        two.refuses(Command.AddSet("交流用"))
    }
}
