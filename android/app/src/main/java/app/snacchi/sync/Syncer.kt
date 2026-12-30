package app.snacchi.sync

import android.Manifest
import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.util.Log
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import app.snacchi.BuildConfig
import app.snacchi.tr
import app.snacchi.update.Version
import app.snacchi.workspace.ReadLater
import app.snacchi.workspace.writeAtomically
import java.io.File
import java.io.IOException
import java.net.DatagramSocket
import java.net.Inet4Address
import java.util.concurrent.Executors
import kotlin.math.abs
import kotlinx.serialization.json.Json

/** 一覧の持ち主（`AppState`）に頼むこと。どれもメインスレッドで呼ぶ */
interface LaterList {
    val readLater: ReadLater

    /** 合わせた一覧に変えて保存する。`saved` は、書けたかどうかを、別のスレッドで受け取る */
    fun replaceLater(next: ReadLater, saved: (Boolean) -> Unit)
    fun keepSyncedThumb(url: String, jpeg: ByteArray)
    fun laterThumb(name: String): File
    fun tell(message: String)

    /** できたことの知らせ。自動で消える */
    fun tellDone(message: String)
}

/**
 * 「あとで見る」を、同じ Wi-Fi にいる PC とそろえる（docs/architecture.md §4.11）。メインスレッドで使う。
 * PC を探すのは、アプリか一覧を開いたとき、一覧を変えたとき、「今すぐ同期」を押したときだけ。タイマーや Wi-Fi の変化では動かさない
 */
class Syncer(private val app: Application, private val list: LaterList) {
    private val file = File(app.filesDir, "sync.json")
    private val worker = Executors.newSingleThreadExecutor()
    private val main = Handler(Looper.getMainLooper())

    /** つないだ PC。なければ、同期は使っていない */
    var pairing by mutableStateOf(load())
        private set
    var running by mutableStateOf(false)
        private set

    /** 前の同期がうまくいかなかった理由 */
    var problem by mutableStateOf<String?>(null)
        private set

    /** PC とバージョンが違うときに、どちらを更新すればよいか */
    val versionGap: String? get() = pairing?.pcVersion?.let { versionGap(it, CURRENT) }

    /** 同期している間に、一覧が変わった */
    private var changedMeanwhile = false

    val connected: Boolean get() = pairing != null

    /** Android 17 から、同じ Wi-Fi の端末と通信するのに許可が要る */
    val allowed: Boolean
        get() = Build.VERSION.SDK_INT < 37 || app.checkSelfPermission(Manifest.permission.ACCESS_LOCAL_NETWORK) == PackageManager.PERMISSION_GRANTED

    private fun load(): Pairing? = try {
        if (file.exists()) Json.decodeFromString<Pairing>(file.readText()) else null
    } catch (e: Exception) {
        Log.w("snacchi", "sync.json", e)
        null
    }

    private fun keep(next: Pairing?) {
        pairing = next
        try {
            if (next == null) file.delete() else writeAtomically(file, Json.encodeToString(next))
        } catch (e: IOException) {
            Log.w("snacchi", "sync.json", e)
        }
    }

    /** アプリか一覧を開いた */
    fun opened() = auto()

    /** 利用者が一覧を変えた */
    fun changed() {
        if (running) changedMeanwhile = true else auto()
    }

    private fun auto() {
        val p = pairing ?: return
        if (!running && allowed && p.mayLook(now())) start(p, asked = false, new = false)
    }

    fun syncNow() {
        val p = pairing ?: return
        if (!running) start(p, asked = true, new = false)
    }

    /** QR コードを読み取った。最初の同期ができたら、つないだことにする */
    fun connect(code: String) {
        val p = Pairing.parse(code) ?: return list.tell(tr("snacchi の QR コードではありません", "That isn’t a snacchi QR code"))
        if (!running) start(p, asked = true, new = true)
    }

    fun disconnect() {
        keep(null)
        problem = null
        list.replaceLater(list.readLater.forgetDeleted()) {}
    }

    private fun start(p: Pairing, asked: Boolean, new: Boolean) {
        val lan = wifi()
        if (lan == null) {
            // 何も送っていないので、Wi-Fi につないで開き直したときは、すぐ探してよい
            if (asked) list.tell(tr("Wi-Fi につながっていません", "You’re not connected to Wi-Fi"))
            return
        }
        running = true
        changedMeanwhile = false
        val before = list.readLater.forgetOld(now())
        worker.execute {
            val result = try {
                sync(SyncClient(lan, p), before)
            } catch (e: Unreadable) {
                Log.w("snacchi", "sync", e)
                Result.Unreadable(e.pcVersion)
            } catch (e: IOException) {
                Log.w("snacchi", "sync", e)
                Result.Failed
            } catch (e: SecurityException) {
                Log.w("snacchi", "sync", e)
                Result.Failed
            }
            main.post { finished(p, result, asked, new) }
        }
    }

    private sealed interface Result {
        class Synced(val pc: String, val host: String, val pcVersion: String) : Result
        class ClockGap(val minutes: Long) : Result
        class Unreadable(val pcVersion: String) : Result
        data object NotFound : Result
        data object Failed : Result
    }

    private fun sync(client: SyncClient, before: ReadLater): Result {
        val host = client.find() ?: return Result.NotFound
        client.connect(host).use { session ->
            val answer = session.ask(Request(now(), Build.MODEL, BuildConfig.VERSION_NAME, before.shared, before.deleted))
            val reply = when (val r = answer.reply) {
                is Reply.ClockGap -> return Result.ClockGap(maxOf(1, abs(r.now - now()) / 60))
                is Reply.Merged -> r
            }
            // 通信している間に変わった分も合わせて、保存し終えるまで待つ
            val merged = onMain<ReadLater?> { done ->
                val next = list.readLater.merge(reply.posts, reply.deleted).delivered(before.deleted)
                list.replaceLater(next) { saved -> done(next.takeIf { saved }) }
            } ?: return Result.Failed
            val here = merged.posts.associateBy { it.url }
            val want = ReadLater(reply.posts).posts.filter { it.thumb != null && here[it.url]?.let { p -> p.thumb == null } == true }.map { it.url }
            session.finish(reply.want, want, { url -> here[url]?.thumb?.let { list.laterThumb(it) }?.takeIf(File::exists)?.readBytes() }) { url, jpeg ->
                main.post { list.keepSyncedThumb(url, jpeg) }
            }
            return Result.Synced(reply.name, host.hostAddress.orEmpty(), answer.pcVersion)
        }
    }

    /** メインスレッドで `run` を動かし、`done` に渡されたものを待つ */
    private fun <T> onMain(run: (done: (T) -> Unit) -> Unit): T {
        val answer = java.util.concurrent.CompletableFuture<T>()
        main.post { run(answer::complete) }
        return answer.get()
    }

    private fun finished(p: Pairing, result: Result, asked: Boolean, new: Boolean) {
        running = false
        // 同期している間に、同期をやめた
        if (!new && pairing?.key != p.key) return
        val why = when (result) {
            is Result.Synced -> null
            is Result.ClockGap -> tr("PC とスマホの時計が ${result.minutes} 分ずれているので、同期できません。時計を合わせてください", "Can’t sync because the clocks on your PC and phone are ${result.minutes} min apart. Set them to the correct time.")
            is Result.Unreadable -> tr("同期できませんでした", "Couldn’t sync")
            Result.NotFound -> tr("PC が見つかりません。PC で snacchi を起動し、同じ Wi-Fi につないでください", "Couldn’t find your PC. Open snacchi on your PC and use the same Wi-Fi.")
            Result.Failed -> tr("同期が途中で止まりました", "Syncing stopped partway")
        }
        when {
            result is Result.Synced -> keep(p.copy(pc = result.pc, hosts = listOf(result.host), syncedAt = now(), missedAt = null, pcVersion = result.pcVersion))
            !new -> keep(p.copy(missedAt = now(), pcVersion = if (result is Result.Unreadable) result.pcVersion else p.pcVersion))
        }
        problem = why.takeIf { !new }
        val gap = (result as? Result.Unreadable)?.let { versionGap(it.pcVersion, CURRENT) }
        if (asked) { if (why == null) list.tellDone(tr("同期しました", "Synced")) else list.tell(if (gap == null) why else why + tr("。", ". ") + gap) }
        if (result is Result.Synced && changedMeanwhile) auto()
    }

    private fun now() = System.currentTimeMillis() / 1000

    private companion object {
        val CURRENT = Version.parse(BuildConfig.VERSION_NAME)!!
    }

    /** いまつないでいる Wi-Fi（有線を含む）。VPN を使っていても、その外側の Wi-Fi を使う */
    private fun wifi(): Lan? {
        val manager = app.getSystemService(Context.CONNECTIVITY_SERVICE) as ConnectivityManager
        @Suppress("DEPRECATION") // 代わりの方法は、変化を待ち続けるものしかない
        for (network in manager.allNetworks) {
            val can = manager.getNetworkCapabilities(network) ?: continue
            if (!can.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)) continue
            if (!can.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) && !can.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)) continue
            val mine = manager.getLinkProperties(network)?.linkAddresses?.find { it.address is Inet4Address } ?: continue
            return Lan(
                mine.address as Inet4Address, mine.prefixLength,
                udp = { DatagramSocket().also(network::bindSocket) },
                tcp = { network.socketFactory.createSocket() },
            )
        }
        return null
    }
}
