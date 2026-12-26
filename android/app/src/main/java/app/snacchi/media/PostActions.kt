package app.snacchi.media

import app.snacchi.site.MediaKind
import app.snacchi.site.MediaRef
import app.snacchi.site.PostRef

sealed interface PostAction {
    val label: String

    data class CopyUrl(val url: String) : PostAction { override val label = "URL をコピー" }
    data class Save(override val label: String, val media: List<MediaRef>) : PostAction
}

/** 長押しで出す項目。使えないものは出さない。決まりは `desktop/src-tauri/src/site_host/menu.rs` と同じ */
fun actionsFor(post: PostRef, hit: Int?): List<PostAction> = buildList {
    val images = post.media.filter { it.kind == MediaKind.Image }
    val videos = post.media.filter { it.kind == MediaKind.Video }
    add(PostAction.CopyUrl(post.url))
    (images.find { it.index == hit } ?: images.singleOrNull())?.let { add(PostAction.Save("この画像を保存", listOf(it))) }
    if (images.size >= 2) add(PostAction.Save("すべての画像を保存", images))
    (videos.find { it.index == hit } ?: videos.firstOrNull())?.let { add(PostAction.Save("動画を保存", listOf(it))) }
}
