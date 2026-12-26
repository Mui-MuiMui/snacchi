package app.snacchi

import app.snacchi.update.LaterFile
import app.snacchi.update.Version
import java.io.File
import org.junit.Assert.*
import org.junit.Test

class LaterFileTest {
    private fun missing() = File.createTempFile("update-later", ".txt").apply { delete() }

    @Test fun postponedVersionIsReadBack() {
        val f = missing()
        LaterFile(f).write(Version(0, 2, 0))
        assertEquals(Version(0, 2, 0), LaterFile(f).read())
        LaterFile(f).write(Version(0, 3, 0))
        assertEquals(Version(0, 3, 0), LaterFile(f).read())
        f.delete()
    }

    @Test fun missingFilePostponesNothing() {
        assertNull(LaterFile(missing()).read())
    }

    @Test fun garbageFilePostponesNothing() {
        val f = missing()
        f.writeBytes(byteArrayOf(-1, -2, 0))
        assertNull(LaterFile(f).read())
        f.writeText("v0.2")
        assertNull(LaterFile(f).read())
        f.delete()
    }
}
