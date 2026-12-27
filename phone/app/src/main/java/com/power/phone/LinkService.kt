package com.power.phone

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.AudioTrack
import android.media.MediaRecorder
import android.media.audiofx.AcousticEchoCanceler
import android.net.ConnectivityManager
import android.net.Network
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.util.Locale
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.Semaphore
import java.util.concurrent.TimeUnit
import kotlin.concurrent.thread
import kotlin.math.min
import kotlin.math.sqrt

/** Something the app says, in the language set in Power on the PC. */
class Words(private val english: String, private val indonesian: String) {
    override fun toString() = if (Screen.indonesian) indonesian else english
}

/** What the screen shows; only ever changed on the main thread. The hologram reads it from its own. */
object Screen {
    @Volatile var running = false
    @Volatile var connected = false
    val off = Words("Not connected", "Belum tersambung")
    var status = off
    /** The phone's own language until a PC has sent Power's. */
    @Volatile var indonesian = Locale.getDefault().language in listOf("in", "id")
    @Volatile var state = 0 // idle, listening, thinking, speaking
    @Volatile var heard = ""
    var said = ""
    @Volatile var tint = Prefs.GOLD

    /** How loud the microphone is, and Power's voice when it plays here (else below 0): 0 to 1. */
    @Volatile var level = 0f
    @Volatile var voice = -1f
    var changed: (() -> Unit)? = null

    private val main = Handler(Looper.getMainLooper())
    fun update(change: Screen.() -> Unit) = main.post { change(); changed?.invoke() }.let {}
}

/** Keeps the link, the microphone and the speaker going while the screen is off. */
class LinkService : Service() {
    @Volatile private var wanted = false
    @Volatile private var link: Link? = null
    private var worker: Thread? = null
    private var wake: PowerManager.WakeLock? = null
    private var wifi: WifiManager.WifiLock? = null

    /** Given when a network appears, so that a retry need not wait. */
    private val retry = Semaphore(0)

    /** A connection stays with the network it was made on: when that one goes, only silence would tell. */
    private val network = object : ConnectivityManager.NetworkCallback() {
        private var used: Network? = null

        override fun onAvailable(network: Network) {
            if (used != null && used != network) link?.close()
            used = network
            retry.release()
        }

        override fun onLost(network: Network) {
            if (used == network) link?.close()
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val pairing = Pairing.parse(Prefs.code(this))
        if (intent?.action == STOP || pairing == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (intent?.action == SWITCH) {
            thread { runCatching { link?.let { tell(it) } } }
            return START_NOT_STICKY
        }
        if (!wanted) {
            wanted = true
            Screen.indonesian = Prefs.indonesian(this)
            foreground()
            hold()
            getSystemService(ConnectivityManager::class.java).registerDefaultNetworkCallback(network)
            Screen.update { running = true; status = Words("Connecting…", "Menyambungkan…") }
            worker = thread { keepConnected(pairing) }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        wanted = false
        link?.close()
        worker?.interrupt()
        // Never registered when the service stopped before it began.
        runCatching { getSystemService(ConnectivityManager::class.java).unregisterNetworkCallback(network) }
        wake?.takeIf { it.isHeld }?.release()
        wifi?.takeIf { it.isHeld }?.release()
        Screen.update { running = false; connected = false; status = off; state = 0; level = 0f }
    }

    private fun foreground() = startForeground(
        1, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK,
    )

    private fun notification(): Notification {
        val connection = Words("Connection", "Sambungan").toString()
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel(CHANNEL, connection, NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 1, Intent(this, LinkService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        return Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("${Words("Power is linked", "Power tersambung")}")
            .setContentText("${Words("Your phone is its microphone and speaker.", "HP ini menjadi mikrofon dan speakernya.")}")
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, "${Words("Disconnect", "Putuskan")}", stop).build())
            .setOngoing(true)
            .build()
    }

    // From Android 14 on, no lock keeps the radio awake with the screen off: this one then counts only while the app is shown.
    // What helps there is being exempt from battery saving, which MainActivity asks for.
    @Suppress("DEPRECATION")
    private fun hold() {
        wake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "power:link").apply { acquire() }
        wifi = applicationContext.getSystemService(WifiManager::class.java)
            .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "power:link").apply { acquire() }
    }

    private fun keepConnected(pairing: Pairing) {
        while (wanted) {
            retry.drainPermits()
            try {
                val link = Link.open(pairing)
                this.link = link
                if (!wanted) {
                    link.close()
                    return
                }
                Screen.update { connected = true; status = Words("Connected", "Tersambung") }
                run(link)
            } catch (e: Exception) {
                if (wanted) Screen.update { connected = false; state = 0; status = retrying(e.message ?: "lost the PC") }
            }
            link?.close()
            link = null
            try {
                retry.tryAcquire(3, TimeUnit.SECONDS)
            } catch (_: InterruptedException) {
                return
            }
        }
    }

    private fun retrying(why: String) = Words(
        "Retrying: $why",
        "Mencoba lagi: " + when {
            "refused this phone" in why -> "PC menolak HP ini, pasangkan ulang"
            "not the paired PC" in why -> "ini bukan PC yang dipasangkan"
            else -> "PC tidak terjangkau"
        },
    )

    private fun tell(link: Link) {
        link.switch(Link.MIC, Prefs.mic(this))
        link.switch(Link.SPEAKER, Prefs.speaker(this))
    }

    /** Until the connection fails. */
    private fun run(link: Link) {
        tell(link)
        val voice = Speaker()
        val microphone = thread { record(link) }
        try {
            while (wanted) {
                val frame = link.read()
                when (frame.kind) {
                    Link.VOICE -> voice.play(frame.body)
                    Link.FLUSH -> voice.flush()
                    Link.HEARD -> String(frame.body).let { text -> Screen.update { heard = text; said = "" } }
                    Link.SAID -> String(frame.body).let { text -> Screen.update { said = text } }
                    Link.TINT -> if (frame.body.size == 3) {
                        val (r, g, b) = frame.body.map { it.toInt() and 0xff }
                        val colour = android.graphics.Color.rgb(r, g, b)
                        Prefs.tint(this, colour)
                        Screen.update { tint = colour }
                    }
                    Link.LANGUAGE -> {
                        val indonesian = String(frame.body) == "id"
                        Prefs.indonesian(this, indonesian)
                        Screen.update {
                            this.indonesian = indonesian
                            if (wanted) getSystemService(NotificationManager::class.java).notify(1, notification())
                        }
                    }
                    Link.STATE -> frame.body.firstOrNull()?.toInt()?.let { new -> Screen.update { state = new } }
                }
            }
        } finally {
            link.close()
            microphone.interrupt()
            microphone.join(1000)
            voice.release()
        }
    }

    /** Sends the microphone, and pings, so that each side knows the other is there. */
    @SuppressLint("MissingPermission") // asked for before the service is started
    private fun record(link: Link) {
        var recorder: AudioRecord? = null
        var echo: AcousticEchoCanceler? = null
        val buffer = ByteArray(1280) // 40 ms
        var pinged = 0L
        fun close() {
            echo?.release()
            recorder?.release()
            recorder = null
        }
        try {
            while (wanted && !Thread.currentThread().isInterrupted) {
                if (System.currentTimeMillis() - pinged > 3000) {
                    link.send(Link.PING, ByteArray(0))
                    pinged = System.currentTimeMillis()
                }
                if (!Prefs.mic(this)) {
                    close()
                    Screen.level = 0f
                    Thread.sleep(200)
                    continue
                }
                // Tuned for calls, a phone hushes whoever is across the room; and Whisper hears worse without the noise than with it.
                val open = recorder ?: AudioRecord(
                    MediaRecorder.AudioSource.VOICE_RECOGNITION, 16_000, AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT, 16_000,
                ).also {
                    recorder = it
                    echo = AcousticEchoCanceler.create(it.audioSessionId)?.apply { enabled = true }
                    it.startRecording()
                }
                val read = open.read(buffer, 0, buffer.size)
                if (read <= 0) throw java.io.IOException("the microphone stopped ($read)")
                link.send(Link.AUDIO, buffer, read)
                Screen.level = loudness(buffer, 0, read)
            }
        } catch (_: InterruptedException) {
        } catch (e: Exception) {
            link.close() // the reader notices and connects again
            if (wanted) Screen.update { status = Words("Microphone: ${e.message}", "Mikrofon: ${e.message}") }
        } finally {
            close()
        }
    }

    /** Power's voice as it arrives. Playing blocks, so it has its own thread. */
    private class Speaker {
        private val queue = LinkedBlockingQueue<ByteArray>()
        private val main = Handler(Looper.getMainLooper())
        private val silent = Runnable { Screen.voice = if (Screen.state == 3) 0f else -1f }
        @Volatile private var track: AudioTrack? = null
        private var rate = 0

        private val player = thread {
            try {
                while (true) {
                    val body = queue.take()
                    if (body.size < 4) continue
                    val wanted = java.nio.ByteBuffer.wrap(body).int
                    if (wanted !in 8_000..96_000) continue
                    if (wanted != rate || track == null) {
                        track?.release()
                        rate = wanted
                        written = 0
                        track = open(wanted).also { it.play() }
                    }
                    // In short pieces, so that the hologram can follow the voice.
                    for (from in 4 until body.size step wanted / 25 * 2) write(body, from, min(wanted / 25 * 2, body.size - from))
                }
            } catch (_: InterruptedException) {
            }
            track?.release()
        }

        private var written = 0

        private fun write(body: ByteArray, from: Int, size: Int) {
            val track = track ?: return
            // Written now, heard when all that was written before it has played.
            val wait = (written - track.playbackHeadPosition).coerceIn(0, rate) * 1000L / rate
            val loud = loudness(body, from, size)
            main.postDelayed({ Screen.voice = loud }, wait)
            main.removeCallbacks(silent)
            main.postDelayed(silent, wait + 200)
            written += track.write(body, from, size).coerceAtLeast(0) / 2
        }

        private fun open(rate: Int) = AudioTrack.Builder()
            .setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build())
            .setAudioFormat(AudioFormat.Builder().setSampleRate(rate).setEncoding(AudioFormat.ENCODING_PCM_16BIT).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).build())
            .setBufferSizeInBytes(rate) // half a second
            .build()

        fun play(body: ByteArray) {
            queue.put(body)
        }

        fun flush() {
            queue.clear()
            runCatching { track?.run { pause(); flush(); play() } }
            written = 0 // as is the playback head
            main.removeCallbacksAndMessages(null)
            Screen.voice = -1f
        }

        fun release() {
            queue.clear()
            player.interrupt()
            main.removeCallbacksAndMessages(null)
            Screen.voice = -1f
        }
    }

    companion object {
        /** Of 16-bit samples, 0 to 1, as the desktop measures it. */
        private fun loudness(audio: ByteArray, from: Int, size: Int): Float {
            var sum = 0.0
            for (i in from until from + size - 1 step 2) {
                val sample = ((audio[i + 1].toInt() shl 8) or (audio[i].toInt() and 0xff)) / 32768.0
                sum += sample * sample
            }
            return (sqrt(sum / (size / 2).coerceAtLeast(1)) * 6).toFloat().coerceIn(0f, 1f)
        }

        const val STOP = "stop"
        const val SWITCH = "switch"
        private const val CHANNEL = "link"

        fun send(context: Context, action: String? = null) {
            val intent = Intent(context, LinkService::class.java).setAction(action)
            if (action == null) context.startForegroundService(intent) else context.startService(intent)
        }
    }
}

/** The pairing code and the two switches, private to this app. */
object Prefs {
    private fun all(context: Context) = context.getSharedPreferences("power", Context.MODE_PRIVATE)
    fun code(context: Context) = all(context).getString("code", "")!!
    fun code(context: Context, value: String) = all(context).edit().putString("code", value).apply()
    fun mic(context: Context) = all(context).getBoolean("mic", true)
    fun speaker(context: Context) = all(context).getBoolean("speaker", true)
    /** The desktop's own colour, worn until the PC sends another. */
    val GOLD = android.graphics.Color.rgb(255, 188, 71)
    fun tint(context: Context) = all(context).getInt("tint", GOLD)
    fun tint(context: Context, colour: Int) = all(context).edit().putInt("tint", colour).apply()
    fun indonesian(context: Context) = all(context).getBoolean("indonesian", Screen.indonesian)
    fun indonesian(context: Context, on: Boolean) = set(context, "indonesian", on)
    const val ASKED = "asked_to_stay_awake"
    fun askedToStayAwake(context: Context) = all(context).getBoolean(ASKED, false)
    fun set(context: Context, name: String, on: Boolean) = all(context).edit().putBoolean(name, on).apply()
}
