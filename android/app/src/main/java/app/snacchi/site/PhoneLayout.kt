package app.snacchi.site

import android.webkit.WebSettings
import androidx.webkit.UserAgentMetadata
import androidx.webkit.WebSettingsCompat
import androidx.webkit.WebViewFeature
import app.snacchi.workspace.SiteId

/**
 * スマホ用の画面のまま出すサイトの、ページの幅の上限（CSS の px）。これより広いと、サイトがメニューを下から左に移す。
 * 決めていないサイトは null
 */
val SiteId.phoneWidth: Int?
    get() = when (this) {
        SiteId.X -> 499
        SiteId.Chiact -> 599
        else -> null
    }

/**
 * スマホとして名乗る。WebView は、大きい画面（開いた Fold など）で起動すると User-Agent から `Mobile` を外し、
 * アプリを終えるまで変えない。X はそれを見て、幅が狭くても左側にメニューを出す
 */
fun WebSettings.identifyAsPhone() {
    val phone = phoneUserAgent(userAgentString)
    if (phone == userAgentString) return
    // 文字列だけを変えると、Client Hints（`Sec-CH-UA-Mobile` など）が送られなくなるか、食い違う
    val hints = if (WebViewFeature.isFeatureSupported(WebViewFeature.USER_AGENT_METADATA)) WebSettingsCompat.getUserAgentMetadata(this) else null
    userAgentString = phone
    hints?.let { WebSettingsCompat.setUserAgentMetadata(this, UserAgentMetadata.Builder(it).setMobile(true).build()) }
}

fun phoneUserAgent(default: String): String = if (" Mobile" in default) default else default.replace(" Safari/", " Mobile Safari/")
