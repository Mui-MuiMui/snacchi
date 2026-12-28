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

/** 続けて失敗している間、最初の 1 回だけ知らせる */
class SaveFailures {
    var failing = false
        private set

    /** 保存の結果を受け取る。利用者に知らせるなら true */
    fun report(saved: Boolean): Boolean {
        val first = !saved && !failing
        failing = !saved
        return first
    }
}

/** 一時ファイルに書いてから置き換える。途中で落ちても壊れない */
internal fun writeAtomically(file: File, text: String) = writeAtomically(file, text.toByteArray())

internal fun writeAtomically(file: File, bytes: ByteArray) {
    val tmp = File(file.path + ".tmp")
    FileOutputStream(tmp).use {
        it.write(bytes)
        it.fd.sync()
    }
    Files.move(tmp.toPath(), file.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
}

/** 読めなかったファイルを `.broken` などへ移す。上書きして中身を失わないため */
internal fun setAside(file: File): Boolean =
    file.renameTo(generateSequence(0) { it + 1 }.map { File(file.path + ".broken" + if (it == 0) "" else it) }.first { !it.exists() })

/** `workspace.json` の読み書き */
class Store(private val file: File) {
    /** ファイルがなければ空。壊れていれば例外（上書きして消さないため、呼ぶ側で退避する） */
    fun load(): Workspace = if (file.exists()) workspaceFrom(Json.parseToJsonElement(file.readText())) else Workspace()

    fun save(ws: Workspace) = writeAtomically(file, WorkspaceJson.encodeToString(ws.toFile()))

    /** 読めなかったファイルを残しておき、代わりに使う空のものを返す */
    fun setAside(): Workspace {
        val text = runCatching { file.readText() }.getOrDefault("")
        val moved = setAside(file)
        // 次に起動したときも、番号を続きから使えるように、すぐ保存する
        return emptyWorkspaceAfter(text).also { if (moved) runCatching { save(it) } }
    }

    /** 読めなかったファイルを残してあるか。中のプロファイルのログイン情報は、まだ要るかもしれない */
    val hasSetAside: Boolean get() = File(file.path + ".broken").exists()
}
