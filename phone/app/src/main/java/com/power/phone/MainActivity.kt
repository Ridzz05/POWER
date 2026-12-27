package com.power.phone

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.os.Build
import android.os.Bundle
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.widget.EditText
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import com.google.zxing.integration.android.IntentIntegrator

class MainActivity : Activity() {
    private val states = listOf("READY", "LISTENING", "THINKING", "SPEAKING")
    private val pale = Color.rgb(232, 238, 245)
    private val dim = Color.rgb(130, 138, 150)

    private lateinit var title: TextView
    private lateinit var chip: TextView
    private lateinit var word: TextView
    private lateinit var heard: TextView
    private lateinit var said: TextView
    private lateinit var pairing: TextView
    private lateinit var mic: Round
    private lateinit var link: Round
    private lateinit var speaker: Round
    /** The colour the screen is painted in now. */
    private var painted = 0

    private fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()

    private fun text(size: Float, colour: Int, spacing: Float = 0f) = TextView(this).apply {
        textSize = size
        setTextColor(colour)
        gravity = Gravity.CENTER
        letterSpacing = spacing
    }

    /** A round button with its name under it. */
    private inner class Round(icon: Int, name: String, size: Int, action: () -> Unit) {
        val button = ImageView(this@MainActivity).apply {
            setImageResource(icon)
            scaleType = ImageView.ScaleType.CENTER_INSIDE
            val inset = dp(size / 3 - 1)
            setPadding(inset, inset, inset, inset)
            isClickable = true
            isFocusable = true
            contentDescription = name
            setOnClickListener { action() }
        }
        private val label = text(11f, dim, 0.12f).apply {
            text = name.uppercase()
            setPadding(0, dp(8), 0, 0)
        }
        val view = LinearLayout(this@MainActivity).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            addView(button, dp(size), dp(size))
            addView(label)
        }

        fun paint(tint: Int, on: Boolean) {
            val circle = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(if (on) tint and 0x00ffffff or 0x40000000 else Color.rgb(18, 20, 26))
                setStroke(dp(1), if (on) tint else Color.rgb(52, 56, 66))
            }
            button.background = RippleDrawable(ColorStateList.valueOf(tint and 0x00ffffff or 0x55000000), circle, null)
            button.imageTintList = ColorStateList.valueOf(if (on) Color.WHITE else dim)
            button.isSelected = on
        }
    }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        Screen.tint = Prefs.tint(this)
        title = text(20f, Screen.tint, 0.9f).apply {
            text = "POWER"
            typeface = Typeface.create("sans-serif-thin", Typeface.NORMAL)
        }
        chip = text(12f, dim, 0.08f).apply { setPadding(dp(14), dp(5), dp(14), dp(5)) }
        word = text(12f, dim, 0.5f)
        heard = text(15f, pale).apply {
            maxLines = 2
            ellipsize = TextUtils.TruncateAt.START
        }
        said = text(19f, Screen.tint).apply {
            maxLines = 4
            ellipsize = TextUtils.TruncateAt.END
            setPadding(0, dp(10), 0, 0)
        }
        mic = Round(R.drawable.ic_mic, "Mic", 60) { toggle("mic", !Prefs.mic(this)) }
        link = Round(R.drawable.ic_link, "Link", 80) {
            if (Screen.running) LinkService.send(this, LinkService.STOP) else start()
        }
        speaker = Round(R.drawable.ic_speaker, "Speaker", 60) { toggle("speaker", !Prefs.speaker(this)) }
        pairing = text(13f, dim, 0.1f).apply {
            text = "PAIR THIS PHONE"
            minHeight = dp(48)
            isClickable = true
            isFocusable = true
            setOnClickListener { choose() }
        }

        val wide = LinearLayout.LayoutParams.MATCH_PARENT
        val fit = LinearLayout.LayoutParams.WRAP_CONTENT
        val captions = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            minimumHeight = dp(150)
            addView(heard, wide, fit)
            addView(said, wide, fit)
        }
        val buttons = LinearLayout(this).apply {
            gravity = Gravity.CENTER
            for (round in listOf(mic, link, speaker)) {
                addView(round.view, LinearLayout.LayoutParams(0, fit, 1f))
            }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            fitsSystemWindows = true
            setBackgroundColor(Color.BLACK)
            setPadding(dp(24), dp(16), dp(24), dp(8))
            addView(title, wide, fit)
            addView(chip, LinearLayout.LayoutParams(fit, fit).apply { topMargin = dp(10) })
            addView(OrbView(context).apply { contentDescription = "Power's hologram" }, LinearLayout.LayoutParams(wide, 0, 1f))
            addView(word, wide, fit)
            addView(captions, wide, fit)
            addView(buttons, LinearLayout.LayoutParams(wide, fit).apply { topMargin = dp(8) })
            addView(pairing, wide, fit)
        })
    }

    override fun onResume() {
        super.onResume()
        Screen.changed = ::show
        painted = 0
        show()
    }

    override fun onPause() {
        Screen.changed = null
        super.onPause()
    }

    private fun toggle(name: String, on: Boolean) {
        Prefs.set(this, name, on)
        if (Screen.running) LinkService.send(this, LinkService.SWITCH)
        painted = 0
        show()
    }

    private fun show() {
        val tint = Screen.tint
        // The buttons are only redrawn when something about them changed, not for every word heard.
        val look = tint * 31 + (if (Screen.running) 1 else 0) + (if (Screen.connected) 2 else 0)
        if (look != painted) {
            painted = look
            title.setTextColor(tint)
            said.setTextColor(tint)
            chip.background = GradientDrawable().apply {
                cornerRadius = dp(20).toFloat()
                setStroke(dp(1), if (Screen.connected) tint else Color.rgb(52, 56, 66))
            }
            mic.paint(tint, Prefs.mic(this))
            link.paint(tint, Screen.running)
            speaker.paint(tint, Prefs.speaker(this))
        }
        val paired = Prefs.code(this).isNotEmpty()
        chip.text = when {
            Screen.connected -> "●  CONNECTED"
            Screen.running -> Screen.status
            paired -> "○  NOT CONNECTED"
            else -> "On your PC: power phone pair"
        }
        chip.setTextColor(if (Screen.connected) tint else dim)
        word.text = if (Screen.connected) states.getOrElse(Screen.state) { "READY" } else ""
        heard.text = Screen.heard
        said.text = when {
            Screen.said.isNotEmpty() -> Screen.said
            Screen.connected && Screen.heard.isEmpty() -> "Say \"hey Power\""
            !Screen.connected && !Screen.running && Screen.status != "Not connected" -> Screen.status
            else -> ""
        }
        pairing.visibility = if (Screen.connected) View.INVISIBLE else View.VISIBLE
    }

    private fun choose() {
        AlertDialog.Builder(this)
            .setTitle("Pair this phone")
            .setItems(arrayOf("Scan the code", "Paste the code")) { _, choice ->
                if (choice == 0) {
                    IntentIntegrator(this).setOrientationLocked(false).setBeepEnabled(false)
                        .setPrompt("Scan the code from: power phone pair").initiateScan()
                } else {
                    paste()
                }
            }
            .show()
    }

    private fun paste() {
        val field = EditText(this).apply { hint = "power://pair?…" }
        AlertDialog.Builder(this)
            .setTitle("Pairing code")
            .setView(field)
            .setPositiveButton("Pair") { _, _ -> pair(field.text.toString()) }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun pair(code: String) {
        if (Pairing.parse(code) == null) {
            Screen.update { status = "That is not a Power pairing code." }
            return
        }
        if (Screen.running) stopService(Intent(this, LinkService::class.java))
        Prefs.code(this, code.trim())
        start()
    }

    /** The microphone permission comes first: Android will not start the service without it. */
    private fun start() {
        if (Pairing.parse(Prefs.code(this)) == null) {
            choose()
            return
        }
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            val asked = mutableListOf(Manifest.permission.RECORD_AUDIO)
            if (Build.VERSION.SDK_INT >= 33) asked += Manifest.permission.POST_NOTIFICATIONS
            requestPermissions(asked.toTypedArray(), 1)
            return
        }
        LinkService.send(this)
    }

    override fun onRequestPermissionsResult(request: Int, permissions: Array<String>, results: IntArray) {
        // The scanner asks for the camera itself; only our own request comes back here.
        if (request != 1) return
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            start()
        } else {
            Screen.update { status = "Power needs the microphone permission." }
        }
    }

    @Suppress("DEPRECATION")
    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        val scanned = IntentIntegrator.parseActivityResult(request, result, data)?.contents
        if (scanned != null) pair(scanned) else super.onActivityResult(request, result, data)
    }
}
