package app.snacchi.workspace

/** 一覧の絞り込みと検索の条件。`any` は、タグを「どれかを含む」にする（違えば「すべて含む」） */
data class LaterFilter(
    val query: String = "",
    val tags: Set<String> = emptySet(),
    val any: Boolean = false,
    val untagged: Boolean = false,
    val site: SiteId? = null,
)

/** 条件をすべて満たす投稿。`tagNames` は、定義のあるタグの番号と名前。`adapters/fixtures/later-view.json` で突き合わせる */
fun List<LaterPost>.matching(filter: LaterFilter, tagNames: Map<String, String>): List<LaterPost> {
    val word = filter.query.trim()
    return filter { post ->
        val tags = post.tags.filter { it in tagNames }
        (filter.site == null || post.site == filter.site) &&
            (!filter.untagged || tags.isEmpty()) &&
            (filter.tags.isEmpty() || if (filter.any) filter.tags.any { it in tags } else tags.containsAll(filter.tags)) &&
            (word.isEmpty() || (listOfNotNull(post.name, post.account?.let { "@$it" }, post.text) + tags.map { tagNames.getValue(it) }).any { it.contains(word, ignoreCase = true) })
    }
}

/** `text` の中で、検索の言葉に当たる場所 */
fun matches(text: String, query: String): List<IntRange> {
    val word = query.trim()
    if (word.isEmpty()) return emptyList()
    return generateSequence(text.indexOf(word, ignoreCase = true)) { text.indexOf(word, it + word.length, ignoreCase = true) }
        .takeWhile { it >= 0 }.map { it until it + word.length }.toList()
}
