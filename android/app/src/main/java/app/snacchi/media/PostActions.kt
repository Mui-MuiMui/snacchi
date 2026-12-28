package app.snacchi.media

import app.snacchi.site.MediaKind
import app.snacchi.site.MediaRef
import app.snacchi.site.PostRef
import app.snacchi.tr

sealed interface PostAction {
    val label: String

    data class CopyUrl(val url: String) : PostAction { override val label = tr("URL をコピー", "Copy URL") }
    data object ReadLater : PostAction { override val label get() = tr("あとで見る", "Save for later") }
    data class CopyText(val text: String) : PostAction { override val label = tr("本文をコピー", "Copy text") }
    data class SelectText(val text: String) : PostAction { override val label = tr("本文を選択してコピー", "Select text to copy") }
    data class Save(override val label: String, val media: List<MediaRef>) : PostAction

    /** このサイトでは使えないことを示すだけ。灰色で出す */
    data class Unavailable(override val label: String) : PostAction
}

/** 長押しで出す項目。使えないものは出さない。本文のほかは `desktop/src-tauri/src/site_host/menu.rs` と同じ決まり */
fun actionsFor(post: PostRef, hit: Int?, text: String?): List<PostAction> = buildList {
    val images = post.media.filter { it.kind == MediaKind.Image }
    val videos = post.media.filter { it.kind == MediaKind.Video }
    if (post.url != null) {
        add(PostAction.CopyUrl(post.url))
        add(PostAction.ReadLater)
    }
    if (text != null) {
        add(PostAction.CopyText(text))
        add(PostAction.SelectText(text))
    }
    (images.find { it.index == hit } ?: images.singleOrNull())?.let { add(PostAction.Save(tr("この画像を保存", "Save this image"), listOf(it))) }
    val unavailable = post.site.unavailableActions
    if (images.size >= 2 && unavailable.isEmpty()) add(PostAction.Save(tr("すべての画像を保存", "Save all images"), images))
    (videos.find { it.index == hit } ?: videos.firstOrNull())?.let { add(PostAction.Save(tr("動画を保存", "Save video"), listOf(it))) }
    unavailable.forEach { add(PostAction.Unavailable(it)) }
}
