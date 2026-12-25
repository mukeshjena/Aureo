package PKG

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.SystemClock
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URL
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.security.MessageDigest
import kotlin.concurrent.thread

/** Of one voice, how far its files are. */
enum class AureoVoiceState { READY, NONE, LOADING, ASK, WAIT, FAILED, SPACE }

/**
 * A file to fetch. `fix`: a small file of the app that turns what was fetched into what the speech
 * library can open, `fixed` bytes long; see `AureoVoiceStore.fix`.
 */
class AureoVoicePart(val name: String, val url: String, val size: Long, val sum: String, val fix: String? = null, val fixed: Long = size)

/**
 * The files of one voice. They are too big for the app, so they are fetched once, one by one
 * and unpacked already, from the projects that make them. Each is of a fixed version and is
 * checked against its SHA-256; a break goes on where it stopped.
 */
open class AureoVoiceStore(private val folder: String, private val parts: List<AureoVoicePart>) {
    private val all = parts.sumOf { it.size }

    @Volatile private var state = AureoVoiceState.NONE
    @Volatile private var ready = false
    @Volatile private var running = false
    @Volatile private var got = 0L
    @Volatile private var failedAt = 0L
    private var told = -1
    private var watching = false

    /** Hears of every change, on some thread. */
    @Volatile var onChange: (() -> Unit)? = null

    // Not in the phone's backup: it is too big for that and can be fetched again.
    private fun dir(c: Context) = File(c.noBackupFilesDir, folder)
    private fun prefs(c: Context) = c.getSharedPreferences("aureo_voice", 0)
    fun path(c: Context, name: String): String = File(dir(c), name).absolutePath

    fun ready(c: Context): Boolean {
        if (ready) return true
        val d = dir(c)
        ready = File(d, "checked").exists() && parts.all { File(d, it.name).length() == it.fixed }
        if (ready) state = AureoVoiceState.READY
        return ready
    }

    fun state(c: Context): AureoVoiceState = if (ready(c)) AureoVoiceState.READY else state
    fun percent(): Int = (got * 100 / all).toInt().coerceIn(0, 100)

    /** Leave to use a network that may cost money; it holds for this download. */
    fun allow(c: Context) {
        prefs(c).edit().putBoolean("metered", true).apply()
        again(c)
    }

    /** The person asks for it, also right after it failed. */
    fun again(c: Context) {
        failedAt = 0L
        want(c)
    }

    /** Fetches what is missing, by itself only where it costs nothing. Returns at once. */
    fun want(c: Context) {
        val app = c.applicationContext
        synchronized(this) {
            if (running || ready(app)) return
            // After a failure it rests, unless the person asks again.
            if (state == AureoVoiceState.FAILED && failedAt != 0L && SystemClock.elapsedRealtime() - failedAt < 10 * 60_000L) return
            watch(app)
            state = mayLoad(app)
            if (state != AureoVoiceState.LOADING) {
                tell(true)
                return
            }
            running = true
        }
        tell(true)
        thread(name = "aureo-voice-files", isDaemon = true) {
            val end = try {
                fetch(app)
            } catch (e: Exception) {
                AureoVoiceState.FAILED
            }
            synchronized(this) {
                state = end
                if (end == AureoVoiceState.FAILED) failedAt = SystemClock.elapsedRealtime()
                running = false
            }
            tell(true)
        }
    }

    private fun mayLoad(c: Context): AureoVoiceState {
        val net = c.getSystemService(ConnectivityManager::class.java)
        val now = net.activeNetwork?.let { net.getNetworkCapabilities(it) }
        if (now == null || !now.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)) return AureoVoiceState.WAIT
        val free = !net.isActiveNetworkMetered
        return if (free || prefs(c).getBoolean("metered", false)) AureoVoiceState.LOADING else AureoVoiceState.ASK
    }

    /** Goes on by itself when the internet or Wi-Fi is back. */
    private fun watch(c: Context) {
        if (watching) return
        watching = true
        try {
            c.getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
                override fun onCapabilitiesChanged(network: Network, now: NetworkCapabilities) {
                    if (state == AureoVoiceState.WAIT || (state == AureoVoiceState.ASK && now.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED))) want(c)
                }
            })
        } catch (e: RuntimeException) {
            watching = false
        }
    }

    private fun tell(now: Boolean) {
        val p = percent()
        if (!now && p == told) return
        told = p
        onChange?.invoke()
    }

    private fun fetch(c: Context): AureoVoiceState {
        val d = dir(c)
        count(d)
        d.mkdirs()
        if (d.usableSpace < all - got + 100_000_000L) return AureoVoiceState.SPACE
        for (part in parts) {
            val file = File(d, part.name)
            if (file.length() == part.fixed) continue
            file.delete()
            file.parentFile?.mkdirs()
            var wrong = 0
            var tries = 0
            while (true) {
                count(d)
                val before = half(d, part).length()
                try {
                    when (val now = mayLoad(c)) {
                        AureoVoiceState.LOADING -> {}
                        AureoVoiceState.ASK -> return now
                        else -> throw IOException("no network")
                    }
                    load(c, d, part)
                    if (sum(half(d, part)) == part.sum) break
                    // Damaged on the way: once more from the start, then it is given up.
                    half(d, part).delete()
                    if (++wrong >= 2) return AureoVoiceState.FAILED
                } catch (e: Stopped) {
                    return e.why
                } catch (e: IOException) {
                    tries = if (half(d, part).length() > before) 0 else tries + 1
                    if (tries >= 6) return if (mayLoad(c) == AureoVoiceState.WAIT) AureoVoiceState.WAIT else AureoVoiceState.FAILED
                    Thread.sleep(2_000L * (1 shl tries).coerceAtMost(16))
                }
            }
            val made = if (part.fix == null) half(d, part) else fix(c, half(d, part), part.fix)
            if (!made.renameTo(file)) return AureoVoiceState.FAILED
            half(d, part).delete()
        }
        File(d, "checked").writeText("1")
        prefs(c).edit().remove("metered").apply()
        return if (ready(c)) AureoVoiceState.READY else AureoVoiceState.FAILED
    }

    /**
     * The file made anew: pieces of the old one, each as a 0, its length and its place, and new bytes
     * between them, each as a 1, their length and the bytes.
     */
    private fun fix(c: Context, old: File, name: String): File {
        val how = ByteBuffer.wrap(c.assets.open("aureo/$name").use { it.readBytes() }).order(ByteOrder.LITTLE_ENDIAN)
        val new = File(old.path + ".new")
        RandomAccessFile(old, "r").use { from ->
            FileOutputStream(new).use { to ->
                val some = ByteArray(256 * 1024)
                while (how.hasRemaining()) {
                    val fresh = how.get().toInt() == 1
                    var left = how.getInt()
                    if (!fresh) from.seek(how.getInt().toLong())
                    while (left > 0) {
                        val n = minOf(left, some.size)
                        if (fresh) how.get(some, 0, n) else from.readFully(some, 0, n)
                        to.write(some, 0, n)
                        left -= n
                    }
                }
                to.fd.sync()
            }
        }
        return new
    }

    private fun count(d: File) {
        got = parts.sumOf { if (File(d, it.name).length() == it.fixed) it.size else minOf(it.size, half(d, it).length()) }
    }

    private class Stopped(val why: AureoVoiceState) : RuntimeException()

    private fun half(d: File, part: AureoVoicePart) = File(d, part.name + ".part")

    private fun load(c: Context, d: File, part: AureoVoicePart) {
        val file = half(d, part)
        if (file.length() > part.size) file.delete()
        if (file.length() == part.size) return
        val have = file.length()
        val link = URL(part.url).openConnection() as HttpURLConnection
        try {
            link.connectTimeout = 20_000
            link.readTimeout = 30_000
            // The bytes as they are, or the size and the place to go on from would not fit.
            link.setRequestProperty("Accept-Encoding", "identity")
            if (have > 0) link.setRequestProperty("Range", "bytes=$have-")
            val code = link.responseCode
            if (code == 416) file.delete()
            if (code != 200 && code != 206) throw IOException("answer $code")
            val on = code == 206 && have > 0
            var size = if (on) have else 0L
            if (!on) got -= have
            var asked = size
            link.inputStream.use { from ->
                FileOutputStream(file, on).use { to ->
                    val some = ByteArray(64 * 1024)
                    while (true) {
                        val n = from.read(some)
                        if (n < 0) break
                        size += n
                        if (size > part.size) throw IOException("too long")
                        to.write(some, 0, n)
                        got += n
                        tell(false)
                        // Wi-Fi may be gone meanwhile.
                        if (size - asked > 1_000_000) {
                            asked = size
                            if (mayLoad(c) == AureoVoiceState.ASK) throw Stopped(AureoVoiceState.ASK)
                        }
                    }
                    to.fd.sync()
                }
            }
            if (size != part.size) throw IOException("cut off")
        } finally {
            link.disconnect()
        }
    }

    private fun sum(file: File): String {
        val md = MessageDigest.getInstance("SHA-256")
        RandomAccessFile(file, "r").use { f ->
            val some = ByteArray(256 * 1024)
            while (true) {
                val n = f.read(some)
                if (n < 0) break
                md.update(some, 0, n)
            }
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }
}
