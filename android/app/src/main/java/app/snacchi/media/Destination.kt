package app.snacchi.media

import android.content.ContentResolver
import android.content.ContentValues
import android.net.Uri
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.DocumentsContract.Document
import android.provider.MediaStore
import androidx.core.net.toUri
import java.io.FileNotFoundException

/** 保存先。`path` は `renderFilename` が作った、`/` 区切りの相対パス */
interface Destination {
    fun exists(path: String, video: Boolean): Boolean

    /** 空のファイルを作る。書き終わったら `finish`、失敗したら `discard` を呼ぶ */
    fun create(path: String, video: Boolean): Uri
    fun finish(file: Uri)
    fun discard(file: Uri)

    companion object {
        /** `saveRoot` は、選んだフォルダの URI。空なら `Pictures/snacchi` */
        fun of(resolver: ContentResolver, saveRoot: String): Destination =
            if (saveRoot.isEmpty()) PicturesDestination(resolver) else FolderDestination(resolver, saveRoot.toUri())
    }
}

internal fun mimeOf(name: String) = when (name.substringAfterLast('.').lowercase()) {
    "png" -> "image/png"
    "gif" -> "image/gif"
    "webp" -> "image/webp"
    "mp4" -> "video/mp4"
    else -> "image/jpeg"
}

/** `Pictures/snacchi`。許可は要らない。見えるのは自分が保存したファイルだけ */
private class PicturesDestination(private val resolver: ContentResolver) : Destination {
    private fun collection(video: Boolean) = if (video) {
        MediaStore.Video.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    } else {
        MediaStore.Images.Media.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    }

    private fun folder(path: String) =
        listOf(Environment.DIRECTORY_PICTURES, "snacchi", path.substringBeforeLast('/', "")).filter { it.isNotEmpty() }.joinToString("/") + "/"

    override fun exists(path: String, video: Boolean): Boolean {
        val where = "${MediaStore.MediaColumns.RELATIVE_PATH} = ? AND ${MediaStore.MediaColumns.DISPLAY_NAME} = ?"
        val args = arrayOf(folder(path), path.substringAfterLast('/'))
        return resolver.query(collection(video), arrayOf(MediaStore.MediaColumns._ID), where, args, null)?.use { it.moveToFirst() } ?: false
    }

    override fun create(path: String, video: Boolean): Uri {
        val name = path.substringAfterLast('/')
        val values = ContentValues().apply {
            put(MediaStore.MediaColumns.DISPLAY_NAME, name)
            put(MediaStore.MediaColumns.RELATIVE_PATH, folder(path))
            put(MediaStore.MediaColumns.MIME_TYPE, mimeOf(name))
            put(MediaStore.MediaColumns.IS_PENDING, 1)
        }
        return resolver.insert(collection(video), values) ?: throw FileNotFoundException(name)
    }

    override fun finish(file: Uri) {
        resolver.update(file, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
    }

    override fun discard(file: Uri) {
        resolver.delete(file, null, null)
    }
}

/** OS の画面で選んだフォルダ。その中だけに書ける */
private class FolderDestination(private val resolver: ContentResolver, private val tree: Uri) : Destination {
    private val root: Uri = DocumentsContract.buildDocumentUriUsingTree(tree, DocumentsContract.getTreeDocumentId(tree))

    private fun child(parent: Uri, name: String): Uri? {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, DocumentsContract.getDocumentId(parent))
        // 名前で絞る検索には対応していないので、順に見る
        return resolver.query(children, arrayOf(Document.COLUMN_DOCUMENT_ID, Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
            generateSequence { if (c.moveToNext()) c.getString(0) to c.getString(1) else null }
                .firstOrNull { it.second.equals(name, ignoreCase = true) }
                ?.let { DocumentsContract.buildDocumentUriUsingTree(tree, it.first) }
        }
    }

    override fun exists(path: String, video: Boolean): Boolean {
        val parts = path.split('/')
        val folder = parts.dropLast(1).fold(root as Uri?) { at, name -> at?.let { child(it, name) } } ?: return false
        return child(folder, parts.last()) != null
    }

    override fun create(path: String, video: Boolean): Uri {
        val parts = path.split('/')
        val folder = parts.dropLast(1).fold(root) { at, name -> child(at, name) ?: make(at, Document.MIME_TYPE_DIR, name) }
        return make(folder, mimeOf(parts.last()), parts.last())
    }

    private fun make(parent: Uri, mime: String, name: String): Uri =
        DocumentsContract.createDocument(resolver, parent, mime, name) ?: throw FileNotFoundException(name)

    override fun finish(file: Uri) = Unit

    override fun discard(file: Uri) {
        DocumentsContract.deleteDocument(resolver, file)
    }
}
