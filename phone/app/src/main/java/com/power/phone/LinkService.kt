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
import android.media.audiofx.NoiseSuppressor
import android.net.wifi.WifiManager
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import java.util.concurrent.LinkedBlockingQueue
import kotlin.concurrent.thread
import kotlin.math.sqrt

/** What the screen shows; only ever changed on the main thread. */
object Screen {
    var running = false
    var connected = false
    var status = "Not connected"
    var state = 0 // idle, listening, thinking, speaking
    var heard = ""
    var said = ""
    var tint = Prefs.RED

    @Volatile var level = 0f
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
            foreground()
            hold()
            Screen.update { running = true; status = "Connecting…" }
            worker = thread { keepConnected(pairing) }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        wanted = false
        link?.close()
        worker?.interrupt()
        wake?.takeIf { it.isHeld }?.release()
        wifi?.takeIf { it.isHeld }?.release()
        Screen.update { running = false; connected = false; status = "Not connected"; state = 0; level = 0f }
    }

    private fun foreground() {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel(CHANNEL, "Connection", NotificationManager.IMPORTANCE_LOW))
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 1, Intent(this, LinkService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        val notification = Notification.Builder(this, CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Power is linked")
            .setContentText("Your phone is its microphone and speaker.")
            .setContentIntent(open)
            .addAction(Notification.Action.Builder(null, "Disconnect", stop).build())
            .setOngoing(true)
            .build()
        startForeground(1, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
    }

    @Suppress("DEPRECATION") // WIFI_MODE_FULL_HIGH_PERF still keeps the radio awake with the screen off
    private fun hold() {
        wake = getSystemService(PowerManager::class.java).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "power:link").apply { acquire() }
        wifi = applicationContext.getSystemService(WifiManager::class.java)
            .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "power:link").apply { acquire() }
    }

    private fun keepConnected(pairing: Pairing) {
        while (wanted) {
            try {
                val link = Link.open(pairing)
                this.link = link
                if (!wanted) {
                    link.close()
                    return
                }
                Screen.update { connected = true; status = "Connected" }
                run(link)
            } catch (e: Exception) {
                if (wanted) Screen.update { connected = false; state = 0; status = "Retrying: ${e.message ?: "lost the PC"}" }
            }
            link?.close()
            link = null
            try {
                Thread.sleep(3000)
            } catch (_: InterruptedException) {
                return
            }
        }
    }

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

    /** Sends the microphone, or a ping while it is switched off, so the PC knows the phone is there. */
    @SuppressLint("MissingPermission") // asked for before the service is started
    private fun record(link: Link) {
        var recorder: AudioRecord? = null
        var effects = listOf<android.media.audiofx.AudioEffect>()
        val buffer = ByteArray(1280) // 40 ms
        var pinged = 0L
        fun close() {
            effects.forEach { it.release() }
            recorder?.release()
            recorder = null
        }
        try {
            while (wanted && !Thread.currentThread().isInterrupted) {
                if (!Prefs.mic(this)) {
                    close()
                    Screen.level = 0f
                    if (System.currentTimeMillis() - pinged > 3000) {
                        link.send(Link.PING, ByteArray(0))
                        pinged = System.currentTimeMillis()
                    }
                    Thread.sleep(200)
                    continue
                }
                val open = recorder ?: AudioRecord(
                    MediaRecorder.AudioSource.VOICE_COMMUNICATION, 16_000, AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT, 16_000,
                ).also {
                    recorder = it
                    effects = listOfNotNull(
                        AcousticEchoCanceler.create(it.audioSessionId),
                        NoiseSuppressor.create(it.audioSessionId),
                    ).onEach { effect -> effect.enabled = true }
                    it.startRecording()
                }
                val read = open.read(buffer, 0, buffer.size)
                if (read <= 0) throw java.io.IOException("the microphone stopped ($read)")
                link.send(Link.AUDIO, buffer, read)
                var sum = 0.0
                for (i in 0 until read - 1 step 2) {
                    val sample = ((buffer[i + 1].toInt() shl 8) or (buffer[i].toInt() and 0xff)) / 32768.0
                    sum += sample * sample
                }
                Screen.level = (sqrt(sum / (read / 2)) * 6).toFloat().coerceIn(0f, 1f)
            }
        } catch (_: InterruptedException) {
        } catch (e: Exception) {
            link.close() // the reader notices and connects again
            Screen.update { status = "Microphone: ${e.message}" }
        } finally {
            close()
        }
    }

    /** Power's voice as it arrives. Playing blocks, so it has its own thread. */
    private class Speaker {
        private val queue = LinkedBlockingQueue<ByteArray>()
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
                        track = open(wanted).also { it.play() }
                    }
                    track?.write(body, 4, body.size - 4)
                }
            } catch (_: InterruptedException) {
            }
            track?.release()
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
        }

        fun release() {
            queue.clear()
            player.interrupt()
        }
    }

    companion object {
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
    val RED = android.graphics.Color.rgb(255, 59, 48)
    fun tint(context: Context) = all(context).getInt("tint", RED)
    fun tint(context: Context, colour: Int) = all(context).edit().putInt("tint", colour).apply()
    fun set(context: Context, name: String, on: Boolean) = all(context).edit().putBoolean(name, on).apply()
}
