package app.snacchi.workspace

import java.io.File
import java.io.FileOutputStream
import java.nio.file.Files
import java.nio.file.StandardCopyOption
import kotlinx.serialization.json.Json

val WorkspaceJson = Json {
    prettyPrint = true
    encodeDefaults = true
    classDiscriminator = "type"
}

/** `workspace.json` の読み書き。一時ファイルに書いてから置き換えるので、途中で落ちても壊れない */
class Store(private val file: File) {
    /** ファイルがなければ空。壊れていれば例外（上書きして消さないため、呼ぶ側で退避する） */
    fun load(): Workspace = if (file.exists()) WorkspaceJson.decodeFromString<Workspace>(file.readText()).checked() else Workspace()

    fun save(ws: Workspace) {
        val tmp = File(file.path + ".tmp")
        FileOutputStream(tmp).use {
            it.write(WorkspaceJson.encodeToString(Workspace.serializer(), ws).toByteArray())
            it.fd.sync()
        }
        Files.move(tmp.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
    }

    /** 読めなかったファイルを残しておく */
    fun setAside() {
        file.renameTo(File(file.path + ".broken"))
    }
}
