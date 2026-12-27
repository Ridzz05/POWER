package com.power.phone

import java.io.DataInputStream
import java.io.IOException
import java.io.OutputStream
import java.net.InetSocketAddress
import java.net.Socket
import java.security.MessageDigest
import java.security.cert.CertificateException
import java.security.cert.X509Certificate
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLSocket
import javax.net.ssl.X509TrustManager

/** What the pairing code from `power phone pair` carries. */
data class Pairing(val hosts: List<String>, val port: Int, val fingerprint: String, val token: ByteArray) {
    companion object {
        private val HEX = Regex("[0-9a-f]{64}")

        /** Null for anything that is not a whole, well-formed code. */
        fun parse(code: String): Pairing? {
            val query = code.trim().removePrefix("power://pair?")
            if (query == code.trim()) return null
            val values = query.split('&').associate { it.substringBefore('=') to it.substringAfter('=', "") }
            val hosts = values["h"].orEmpty().split(',').filter { it.isNotBlank() }
            val port = values["p"]?.toIntOrNull() ?: return null
            val fingerprint = values["f"].orEmpty()
            val token = values["t"].orEmpty()
            if (hosts.isEmpty() || port !in 1..65535 || !HEX.matches(fingerprint) || !HEX.matches(token)) return null
            return Pairing(hosts, port, fingerprint, token.chunked(2).map { it.toInt(16).toByte() }.toByteArray())
        }
    }
}

/**
 * The connection to Power on the PC: TLS to the certificate the pairing code names, and nothing else.
 * Frames are [kind: u8][length: u32 BE][body]; see src/phone.rs.
 */
class Link private constructor(private val socket: Socket, private val input: DataInputStream, private val output: OutputStream) {
    class Frame(val kind: Int, val body: ByteArray)

    fun read(): Frame {
        val kind = input.readUnsignedByte()
        val length = input.readInt()
        if (length < 0 || length > LONGEST) throw IOException("a message too long")
        // Only a PC that answers pings is expected to be heard from; an older one is silent for as long as Power is.
        if (kind == OK) socket.soTimeout = QUIET
        return Frame(kind, ByteArray(length).also { input.readFully(it) })
    }

    @Synchronized
    fun send(kind: Int, body: ByteArray, length: Int = body.size) {
        val frame = ByteArray(5 + length)
        frame[0] = kind.toByte()
        for (i in 0..3) frame[1 + i] = (length ushr (24 - 8 * i)).toByte()
        body.copyInto(frame, 5, 0, length)
        output.write(frame)
        output.flush()
    }

    fun switch(kind: Int, on: Boolean) = send(kind, byteArrayOf(if (on) 1 else 0))

    fun close() = runCatching { socket.close() }

    companion object {
        const val AUTH = 1
        const val AUDIO = 2
        const val SPEAKER = 3
        const val MIC = 4
        const val PING = 5

        const val OK = 1
        const val VOICE = 2
        const val FLUSH = 3
        const val HEARD = 4
        const val SAID = 5
        const val STATE = 6
        const val TINT = 7
        const val LANGUAGE = 8

        /** Several pings unanswered, in milliseconds: the PC went to sleep or left the network without a word. */
        private const val QUIET = 15_000
        private const val LONGEST = 64 * 1024

        /** Tries each of the PC's addresses in turn. */
        fun open(pairing: Pairing): Link {
            var failure: Exception? = null
            for (host in pairing.hosts) {
                val raw = Socket()
                try {
                    raw.connect(InetSocketAddress(host, pairing.port), 4000)
                    raw.soTimeout = 8000
                    raw.tcpNoDelay = true
                    val tls = context(pairing.fingerprint).socketFactory.createSocket(raw, host, pairing.port, true) as SSLSocket
                    tls.startHandshake()
                    val link = Link(tls, DataInputStream(tls.inputStream.buffered()), tls.outputStream)
                    link.send(AUTH, pairing.token)
                    if (link.read().kind != OK) throw IOException("the PC refused this phone")
                    tls.soTimeout = 0
                    return link
                } catch (e: Exception) {
                    failure = e
                    runCatching { raw.close() }
                }
            }
            throw IOException(failure?.message ?: "no address to try", failure)
        }

        private fun context(fingerprint: String): SSLContext {
            val pinned = object : X509TrustManager {
                override fun checkClientTrusted(chain: Array<X509Certificate>, authType: String) = throw CertificateException()
                override fun checkServerTrusted(chain: Array<X509Certificate>, authType: String) {
                    val digest = MessageDigest.getInstance("SHA-256").digest(chain[0].encoded)
                    if (digest.joinToString("") { "%02x".format(it) } != fingerprint) {
                        throw CertificateException("this is not the paired PC")
                    }
                }
                override fun getAcceptedIssuers() = arrayOf<X509Certificate>()
            }
            return SSLContext.getInstance("TLS").apply { init(null, arrayOf(pinned), null) }
        }
    }
}
