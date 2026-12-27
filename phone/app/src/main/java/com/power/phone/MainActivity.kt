package com.power.phone

import android.Manifest
import android.app.Activity
import android.app.AlertDialog
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.os.Build
import android.os.Bundle
import android.view.Gravity
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.Switch
import android.widget.TextView
import com.google.zxing.integration.android.IntentIntegrator

class MainActivity : Activity() {
    private lateinit var status: TextView
    private lateinit var heard: TextView
    private lateinit var said: TextView
    private lateinit var connect: Button
    private val states = listOf("Ready", "Listening", "Thinking", "Speaking")

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        val dp = resources.displayMetrics.density
        fun text(size: Float, colour: Int) = TextView(this).apply {
            textSize = size
            setTextColor(colour)
            gravity = Gravity.CENTER
            setPadding(0, (6 * dp).toInt(), 0, 0)
        }
        fun button(label: String, action: () -> Unit) = Button(this).apply {
            text = label
            setOnClickListener { action() }
        }
        fun switch(label: String, name: String, on: Boolean) = Switch(this).apply {
            text = label
            isChecked = on
            setTextColor(Color.WHITE)
            minHeight = (48 * dp).toInt()
            setOnCheckedChangeListener { _, checked ->
                Prefs.set(context, name, checked)
                if (Screen.running) LinkService.send(context, LinkService.SWITCH)
            }
        }

        val title = text(22f, Color.rgb(255, 59, 48)).apply {
            text = "P O W E R"
            typeface = Typeface.MONOSPACE
        }
        status = text(14f, Color.LTGRAY)
        heard = text(16f, Color.rgb(230, 235, 240))
        said = text(18f, Color.rgb(255, 120, 110))
        connect = button("Connect") { if (Screen.running) LinkService.send(this, LinkService.STOP) else start() }

        val page = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding((24 * dp).toInt(), (24 * dp).toInt(), (24 * dp).toInt(), (24 * dp).toInt())
            val wide = LinearLayout.LayoutParams.MATCH_PARENT
            addView(title)
            addView(OrbView(context).apply { contentDescription = "Power's orb" }, wide, (260 * dp).toInt())
            addView(status)
            addView(heard)
            addView(said)
            addView(switch("Use this phone's microphone", "mic", Prefs.mic(context)), wide, LinearLayout.LayoutParams.WRAP_CONTENT)
            addView(switch("Play Power's voice on this phone", "speaker", Prefs.speaker(context)), wide, LinearLayout.LayoutParams.WRAP_CONTENT)
            addView(connect)
            addView(button("Scan pairing code") {
                IntentIntegrator(this@MainActivity).setOrientationLocked(false).setBeepEnabled(false)
                    .setPrompt("Scan the code from: power phone pair").initiateScan()
            })
            addView(button("Paste pairing code") { paste() })
        }
        setContentView(ScrollView(this).apply {
            fitsSystemWindows = true
            addView(page)
        })
    }

    override fun onResume() {
        super.onResume()
        Screen.changed = ::show
        show()
    }

    override fun onPause() {
        Screen.changed = null
        super.onPause()
    }

    private fun show() {
        status.text = when {
            Screen.connected -> "${states.getOrElse(Screen.state) { "Ready" }} · say \"hey Power\""
            Prefs.code(this).isEmpty() -> "On your PC run: power phone pair"
            else -> Screen.status
        }
        heard.text = Screen.heard
        said.text = Screen.said
        connect.text = if (Screen.running) "Disconnect" else "Connect"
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
            paste()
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
