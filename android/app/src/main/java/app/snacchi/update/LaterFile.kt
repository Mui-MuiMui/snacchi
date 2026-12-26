package app.snacchi.update

import java.io.File
import java.io.IOException

/** 「あとで」を押した版の覚え書き。0.2.0 までの版は、設定（`workspace.json`）に知らない項目があると読めないので、別のファイルに置く */
class LaterFile(private val file: File) {
    /** ないときと読めないときは、何も後回しにしていない */
    fun read(): Version? = try {
        Version.parse(file.readText().trim())
    } catch (_: IOException) {
        null
    }

    fun write(version: Version) {
        try {
            file.writeText(version.toString())
        } catch (_: IOException) {
            // 書けなければ、次の起動でまた出るだけ
        }
    }
}
