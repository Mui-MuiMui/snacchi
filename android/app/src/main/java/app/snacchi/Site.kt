package app.snacchi

/** 対象のサイト。値は `desktop/src-tauri/src/workspace/site.rs` と同じ */
enum class Site(val id: String, val label: String, val mono: String, val color: Long, val home: String, val host: String) {
    X("x", "X", "X", 0xFF1B1B19, "https://x.com/home", "x.com"),
    Pommu("pommu", "Pommu", "P", 0xFFC2255C, "https://ch.dlsite.com/pommu/", "ch.dlsite.com"),
    Chiact("chiact", "Chiact", "C", 0xFF1864AB, "https://chiact.net/home", "chiact.net"),
}

/** 1 カラム。`profile` が違えば、同じサイトでもログインを分ける */
data class Column(val id: String, val site: Site, val profile: String, val name: String)
