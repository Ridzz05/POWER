package com.power.phone

import android.Manifest
import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.ColorStateList
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.RippleDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.text.Editable
import android.text.InputType
import android.text.SpannableString
import android.text.TextUtils
import android.text.TextWatcher
import android.text.style.ForegroundColorSpan
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.animation.LinearInterpolator
import android.view.inputmethod.EditorInfo
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.google.zxing.integration.android.IntentIntegrator
import kotlin.math.min

class MainActivity : Activity() {
    private val states = listOf(
        Words("READY", "SIAP"), Words("LISTENING", "MENDENGARKAN"), Words("THINKING", "BERPIKIR"), Words("SPEAKING", "BERBICARA"),
    )
    private val how = Words("On your PC, say \u201cshow the QR code\u201d, or run: power phone pair", "Di PC, ucapkan \u201cbuka QR\u201d, atau jalankan: power phone pair")
    private val wrongCode = Words("That is not a Power pairing code.", "Itu bukan kode QR Power.")
    private val pairThis = Words("Pair this phone", "Pasangkan HP ini")
    private val pairingCode = Words("Pairing code", "Kode penyambungan")
    private val pale = Color.rgb(235, 239, 245)
    private val dim = RingButton.DIM

    private lateinit var orb: OrbView
    private lateinit var status: TextView
    private lateinit var word: TextView
    private lateinit var heard: TextView
    private lateinit var said: TextView
    private lateinit var pairing: TextView
    private lateinit var mic: RingButton
    private lateinit var link: RingButton
    private lateinit var speaker: RingButton
    private var panel: Panel? = null
    /** The buttons as they are painted now. */
    private var painted = 0
    /** Puts the names under the buttons in the language of the moment. */
    private val names = mutableListOf<() -> Unit>()
    /** What is being written out under the hologram. */
    private var telling = ""
    private var teller: ValueAnimator? = null

    private fun dp(value: Int) = (value * resources.displayMetrics.density).toInt()

    private fun text(size: Float, colour: Int, lines: Int = 1) = TextView(this).apply {
        textSize = size
        setTextColor(colour)
        gravity = Gravity.CENTER
        typeface = resources.getFont(R.font.barlow)
        maxLines = lines
        ellipsize = TextUtils.TruncateAt.END
    }

    /** A button with its name under it. */
    private fun named(button: RingButton, name: Words, size: Int) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        gravity = Gravity.CENTER_HORIZONTAL
        addView(button, dp(size), dp(size))
        addView(text(13f, dim, 2).apply {
            text = "$name"
            button.contentDescription = text
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            setPadding(0, dp(8), 0, 0)
        })
    }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        Screen.tint = Prefs.tint(this)
        Screen.indonesian = Prefs.indonesian(this)
        val waking = saved == null && ValueAnimator.areAnimatorsEnabled()
        orb = OrbView(this, waking)

        status = text(14f, dim).apply { gravity = Gravity.END }
        word = text(13f, dim)
        heard = text(16f, pale, 2).apply { ellipsize = TextUtils.TruncateAt.START }
        said = text(21f, Screen.tint, 4).apply {
            setPadding(0, dp(6), 0, 0)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        mic = RingButton(this, R.drawable.ic_mic, dp(20)) { toggle("mic", !Prefs.mic(this)) }
        link = RingButton(this, R.drawable.ic_link, dp(27)) {
            if (Screen.running) LinkService.send(this, LinkService.STOP) else start()
        }
        speaker = RingButton(this, R.drawable.ic_speaker, dp(20)) { toggle("speaker", !Prefs.speaker(this)) }
        pairing = text(15f, dim).apply {
            minHeight = dp(48)
            isClickable = true
            isFocusable = true
            setOnClickListener { choose() }
        }

        val wide = LinearLayout.LayoutParams.MATCH_PARENT
        val fit = LinearLayout.LayoutParams.WRAP_CONTENT
        val header = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(24), dp(16), dp(24), dp(8))
            addView(text(19f, pale).apply { text = "POWER"; letterSpacing = 0.12f })
            addView(status, LinearLayout.LayoutParams(0, fit, 1f).apply { marginStart = dp(16) })
        }
        val across = resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE
        val captions = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = if (across) Gravity.CENTER else Gravity.CENTER_HORIZONTAL
            if (!across) minimumHeight = dp(150)
            setPadding(dp(28), 0, dp(28), dp(8))
            addView(word, wide, fit)
            addView(heard, LinearLayout.LayoutParams(wide, fit).apply { topMargin = dp(12) })
            addView(said, wide, fit)
        }
        val buttons = LinearLayout(this).apply {
            gravity = Gravity.BOTTOM
            setPadding(dp(16), 0, dp(16), 0)
            for ((button, name, size) in listOf(
                Triple(mic, Words("Microphone", "Mikrofon"), 60), Triple(link, Words("Link", "Sambungan"), 80), Triple(speaker, Words("Speaker", "Speaker"), 60),
            )) {
                val whole = named(button, name, size)
                addView(whole, LinearLayout.LayoutParams(0, fit, 1f))
                names += { button.contentDescription = "$name"; (whole.getChildAt(1) as TextView).text = "$name" }
            }
        }
        // The room left for the hologram, which is drawn behind everything.
        val slot = View(this)
        val words = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_VERTICAL
            if (!across) addView(slot, LinearLayout.LayoutParams(wide, 0, 1f))
            if (across) {
                // Lying down with large text there is not room for everything: the words scroll, the buttons stay.
                addView(ScrollView(context).apply { isFillViewport = true; addView(captions) }, LinearLayout.LayoutParams(wide, 0, 1f))
            } else {
                addView(captions, wide, fit)
            }
            addView(buttons, wide, fit)
            addView(pairing, LinearLayout.LayoutParams(wide, fit).apply { setMargins(0, dp(4), 0, dp(8)) })
        }
        val front = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            fitsSystemWindows = true
            addView(header, wide, fit)
            addView(LinearLayout(context).apply {
                if (across) addView(slot, LinearLayout.LayoutParams(0, wide, 1f))
                addView(words, LinearLayout.LayoutParams(0, wide, 1f))
            }, LinearLayout.LayoutParams(wide, 0, 1f))
        }
        slot.addOnLayoutChangeListener { view, _, _, _, _, _, _, _, _ ->
            val (at, from) = IntArray(2).also(view::getLocationInWindow) to IntArray(2).also(orb::getLocationInWindow)
            // The arcs around it reach to 1.27 of its size, and further with a loud voice.
            orb.place = floatArrayOf(
                at[0] - from[0] + view.width / 2f, at[1] - from[1] + view.height / 2f, min(view.width, view.height) / 2f / 1.34f,
            )
        }
        setContentView(FrameLayout(this).apply {
            addView(orb)
            addView(front)
        })
        if (waking) wake(front)
    }

    /** The splash screen: Android shows a point of light, the hologram grows out of the same point, then the rest appears. */
    private fun wake(front: View) {
        front.alpha = 0f
        front.translationY = dp(16).toFloat()
        val begin = { orb.covered = false }
        orb.locked = {
            orb.performHapticFeedback(HapticFeedbackConstants.CONTEXT_CLICK)
            front.animate().alpha(1f).translationY(0f).setDuration(700).setInterpolator(RingButton.OUT).start()
        }
        orb.covered = true
        var drawn = false
        var cover: (() -> Unit)? = null
        orb.drawn = {
            drawn = true
            cover?.invoke()
            if (Build.VERSION.SDK_INT < 31) begin()
        }
        if (Build.VERSION.SDK_INT >= 31) {
            splashScreen.setOnExitAnimationListener { view ->
                cover = { view.remove(); begin() }
                if (drawn) cover?.invoke()
            }
            orb.postDelayed({ begin() }, 1200) // some ways of starting an app show no splash screen
        }
    }

    override fun onResume() {
        super.onResume()
        orb.onResume()
        Screen.changed = ::show
        painted = 0
        show()
    }

    override fun onPause() {
        Screen.changed = null
        orb.onPause()
        super.onPause()
    }

    override fun onDestroy() {
        panel?.dismiss()
        super.onDestroy()
    }

    private fun toggle(name: String, on: Boolean) {
        Prefs.set(this, name, on)
        if (Screen.running) LinkService.send(this, LinkService.SWITCH)
        painted = 0
        show()
    }

    private fun show() {
        val tint = Screen.tint
        // The buttons are only repainted when something about them changed, not for every word heard.
        val look = tint * 31 + (if (Screen.running) 1 else 0) + (if (Screen.connected) 2 else 0) + (if (Screen.indonesian) 4 else 0)
        if (look != painted) {
            painted = look
            names.forEach { it() }
            orb.contentDescription = "${Words("Power's hologram", "Hologram Power")}"
            said.setTextColor(tint)
            word.setTextColor(RingButton.blend(Color.BLACK, tint, 0.75f))
            mic.paint(tint, Prefs.mic(this))
            link.paint(tint, Screen.running, trying = Screen.running && !Screen.connected)
            speaker.paint(tint, Prefs.speaker(this))
        }
        val paired = Prefs.code(this).isNotEmpty()
        status.text = "${if (Screen.running) Screen.status else Screen.off}"
        pairing.text = "${if (paired) Words("Pair again", "Pasangkan ulang") else pairThis}"
        pairing.setTextColor(if (paired) dim else tint)
        pairing.visibility = if (Screen.connected) View.INVISIBLE else View.VISIBLE
        word.text = if (Screen.connected) "${states.getOrElse(Screen.state) { states[0] }}" else ""
        // Lying down, an empty line would take the room of a full one.
        if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) {
            word.visibility = if (word.text.isEmpty()) View.GONE else View.VISIBLE
            heard.visibility = if (Screen.heard.isEmpty()) View.GONE else View.VISIBLE
        }
        if (heard.text.toString() != Screen.heard) {
            heard.text = Screen.heard
            heard.alpha = 0f
            heard.animate().alpha(1f).setDuration(300).start()
        }
        when {
            Screen.said.isNotEmpty() -> tell(Screen.said, spoken = true)
            Screen.connected -> tell(if (Screen.heard.isEmpty()) "${Words("Say \u201chey Power\u201d", "Ucapkan \u201chalo Power\u201d")}" else "")
            // What went wrong is worth more room than the corner has.
            !Screen.running && Screen.status != Screen.off -> tell("${Screen.status}")
            !paired -> tell("$how")
            else -> tell("")
        }
    }

    /** Power's words appear one by one, at the pace of its voice, as on the desktop. */
    private fun tell(text: String, spoken: Boolean = false) {
        if (text == telling) return
        telling = text
        teller?.cancel()
        said.text = text
        if (!spoken || !ValueAnimator.areAnimatorsEnabled()) return
        val shown = SpannableString(text)
        teller = ValueAnimator.ofFloat(0f, text.length.toFloat()).apply {
            duration = text.length * 1000L / SPOKEN
            interpolator = LinearInterpolator()
            addUpdateListener {
                val reached = it.animatedValue as Float
                val start = text.lastIndexOf(' ', reached.toInt()) + 1
                val end = text.indexOf(' ', reached.toInt() + 1).let { space -> if (space < 0) text.length else space }
                for (old in shown.getSpans(0, text.length, ForegroundColorSpan::class.java)) shown.removeSpan(old)
                if (reached < text.length) {
                    val alpha = (255 * min(1f, (reached - start + 1) / 3f)).toInt()
                    shown.setSpan(ForegroundColorSpan(Screen.tint and 0xffffff or (alpha shl 24)), start, end, 0)
                    shown.setSpan(ForegroundColorSpan(Color.TRANSPARENT), end, text.length, 0)
                }
                said.text = shown
            }
            start()
        }
    }

    /** What a dialog holds: its title, then the rest under each other. */
    private fun page(title: String, vararg rest: View) = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(24), dp(24), dp(24), dp(20))
        addView(text(19f, pale, 2).apply {
            text = title
            gravity = Gravity.START
            isAccessibilityHeading = true
        })
        for (view in rest) {
            addView(view, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT))
        }
    }

    /** A button in words, outlined as on the settings page when it is the one to press. */
    private fun worded(name: String, main: Boolean, action: () -> Unit) = Button(this, null, 0).apply {
        text = name
        textSize = 16f
        typeface = resources.getFont(R.font.barlow)
        gravity = Gravity.CENTER
        setTextColor(if (main) pale else dim)
        minHeight = dp(48)
        setPadding(dp(20), 0, dp(20), 0)
        val outline = GradientDrawable().apply { if (main) setStroke(dp(1), Screen.tint) }
        background = RippleDrawable(ColorStateList.valueOf(Screen.tint and 0xffffff or 0x40000000), outline, ColorDrawable(Color.WHITE))
        setOnClickListener { action() }
    }

    private fun open(content: View) = Panel(this, content).also {
        panel?.dismiss()
        panel = it
        it.show()
    }

    private fun choose() {
        val ways = LinearLayout(this).apply {
            setPadding(0, dp(24), 0, dp(4))
            for ((icon, name, action) in listOf(
                Triple(R.drawable.ic_scan, Words("Scan the code", "Pindai kode"), ::scan),
                Triple(R.drawable.ic_paste, Words("Paste the code", "Tempel kode"), ::paste),
            )) {
                val button = RingButton(context, icon, dp(22)) { panel?.dismiss(); action() }
                button.paint(Screen.tint, false)
                addView(named(button, name, 72), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            }
        }
        val steps = text(15f, dim, 4).apply {
            text = "$how"
            gravity = Gravity.START
            setPadding(0, dp(6), 0, 0)
        }
        open(page("$pairThis", steps, ways))
    }

    private fun scan() {
        IntentIntegrator(this).setOrientationLocked(false).setBeepEnabled(false)
            .setPrompt("$how").initiateScan()
    }

    private fun paste() {
        val wrong = text(14f, Screen.tint, 3).apply {
            gravity = Gravity.START
            minHeight = dp(28)
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        val field = EditText(this).apply {
            hint = "power://pair?…"
            contentDescription = "$pairingCode"
            textSize = 16f
            typeface = resources.getFont(R.font.barlow)
            setTextColor(pale)
            setHintTextColor(dim)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI
            // One long word, shown whole: a piece missing at the end is the usual mistake.
            setHorizontallyScrolling(false)
            maxLines = 5
            backgroundTintList = ColorStateList.valueOf(Screen.tint)
            highlightColor = Screen.tint and 0xffffff or 0x50000000
            for (mark in listOf(textCursorDrawable, textSelectHandle, textSelectHandleLeft, textSelectHandleRight)) mark?.setTint(Screen.tint)
        }
        val done = {
            if (Pairing.parse(field.text.toString()) == null) {
                wrong.text = "$wrongCode"
            } else {
                panel?.dismiss()
                pair(field.text.toString())
            }
        }
        val buttons = LinearLayout(this).apply {
            gravity = Gravity.END
            setPadding(0, dp(8), 0, 0)
            addView(worded("${Words("Cancel", "Batal")}", false) { panel?.dismiss() })
            addView(worded("${Words("Pair", "Pasangkan")}", true) { done() })
        }
        field.setOnEditorActionListener { _, _, _ -> done(); true }
        val content = page("$pairingCode", field, wrong, buttons)
        // Android's line under a field starts 4 dp in; the title does not.
        (field.layoutParams as LinearLayout.LayoutParams).setMargins(-dp(4), dp(10), -dp(4), 0)
        val panel = open(content)
        field.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(text: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(text: Editable) {
                wrong.text = ""
                panel.whole = Pairing.parse(text.toString()) != null
            }
        })
        field.requestFocus()
    }

    private fun pair(code: String) {
        if (Pairing.parse(code) == null) {
            Screen.update { status = wrongCode }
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
        stayAwake()
    }

    /** Battery saving cuts the link some time after the screen goes off. Asked once: a no is a no. */
    @SuppressLint("BatteryLife") // keeping a link up is what this app is for, and it is not on the Play Store
    private fun stayAwake() {
        if (Prefs.askedToStayAwake(this) || getSystemService(PowerManager::class.java).isIgnoringBatteryOptimizations(packageName)) return
        Prefs.set(this, Prefs.ASKED, true)
        runCatching { startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))) }
    }

    override fun onRequestPermissionsResult(request: Int, permissions: Array<String>, results: IntArray) {
        // The scanner asks for the camera itself; only our own request comes back here.
        if (request != 1) return
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) {
            start()
        } else {
            Screen.update { status = Words("Power needs the microphone permission.", "Power memerlukan izin mikrofon.") }
        }
    }

    @Suppress("DEPRECATION")
    override fun onActivityResult(request: Int, result: Int, data: Intent?) {
        val scanned = IntentIntegrator.parseActivityResult(request, result, data)?.contents
        if (scanned != null) pair(scanned) else super.onActivityResult(request, result, data)
    }

    private companion object {
        /** Characters a second, as in words.rs. */
        const val SPOKEN = 15
    }
}
