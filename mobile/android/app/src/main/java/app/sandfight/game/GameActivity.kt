package app.sandfight.game

import android.app.NativeActivity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.util.DisplayMetrics
import android.view.KeyEvent
import android.view.SurfaceView
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import org.json.JSONArray
import java.util.concurrent.atomic.AtomicReference

private const val LINK_PREFIX = "sf://"
private const val LINK_LIMIT = 512

enum class KeyUse { PASS, CONSUME, DISMISS }

internal fun linkFrom(action: String?, data: String?, flags: Int): String? =
    data?.takeIf {
        action == Intent.ACTION_VIEW &&
            flags and Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY == 0 &&
            it.startsWith(LINK_PREFIX) &&
            it.length <= LINK_LIMIT
    }

private val NAVIGATION_KEYS = setOf(
    KeyEvent.KEYCODE_TAB,
    KeyEvent.KEYCODE_DPAD_UP,
    KeyEvent.KEYCODE_DPAD_DOWN,
    KeyEvent.KEYCODE_DPAD_LEFT,
    KeyEvent.KEYCODE_DPAD_RIGHT,
    KeyEvent.KEYCODE_DPAD_CENTER,
    KeyEvent.KEYCODE_ENTER,
    KeyEvent.KEYCODE_NUMPAD_ENTER,
    KeyEvent.KEYCODE_SPACE
)

internal fun keyUse(code: Int, action: Int, fieldFocused: Boolean): KeyUse = when {
    code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_ESCAPE ->
        if (fieldFocused && action == KeyEvent.ACTION_UP) KeyUse.DISMISS else KeyUse.CONSUME
    !fieldFocused && code in NAVIGATION_KEYS -> KeyUse.CONSUME
    else -> KeyUse.PASS
}

class GameActivity : NativeActivity() {
    private val hardware = Hardware(this)
    private val fields = TextFields(this, hardware)
    private val launchLink = AtomicReference<String?>(null)
    private var clipboard: ClipboardManager? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        clipboard = getSystemService(ClipboardManager::class.java)
        if (savedInstanceState == null) follow(intent)
        super.onCreate(savedInstanceState)
        window.takeSurface(null)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        window.setSoftInputMode(
            WindowManager.LayoutParams.SOFT_INPUT_ADJUST_NOTHING or
                WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_HIDDEN
        )
        drawUnderCutout()
        val surface = SurfaceView(this)
        surface.holder.addCallback(this)
        setContentView(fields.attach(surface))
        hideSystemBars()
        hardware.start()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        follow(intent)
    }

    override fun onResume() {
        super.onResume()
        hardware.refresh(resources.configuration)
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        hardware.refresh(newConfig)
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    override fun onDestroy() {
        hardware.stop()
        Process.killProcess(Process.myPid())
        super.onDestroy()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean =
        when (keyUse(event.keyCode, event.action, fields.focused)) {
            KeyUse.PASS -> super.dispatchKeyEvent(event)
            KeyUse.CONSUME -> true
            KeyUse.DISMISS -> {
                fields.dismiss()
                true
            }
        }

    fun screenMetrics(): FloatArray {
        val density = resources.displayMetrics.density
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val bounds = windowManager.maximumWindowMetrics.bounds
            floatArrayOf(bounds.width().toFloat(), bounds.height().toFloat(), density)
        } else {
            val metrics = DisplayMetrics()
            @Suppress("DEPRECATION")
            windowManager.defaultDisplay.getRealMetrics(metrics)
            floatArrayOf(metrics.widthPixels.toFloat(), metrics.heightPixels.toFloat(), density)
        }
    }

    fun showFields(json: String, gameWidth: Int, gameHeight: Int) {
        val array = JSONArray(json)
        val specs = List(array.length()) { index ->
            val field = array.getJSONObject(index)
            FieldSpec(
                FieldBox(
                    field.getInt("x"),
                    field.getInt("y"),
                    field.getInt("width"),
                    field.getInt("height")
                ),
                field.getString("label"),
                field.getString("value"),
                field.getInt("maxLength")
            )
        }
        runOnUiThread { fields.show(specs, gameWidth, gameHeight) }
    }

    fun hideFields() {
        runOnUiThread { fields.hide() }
    }

    fun readFields(): String = fields.read()

    fun fieldFocused(): Boolean = fields.focused

    fun copyText(text: String): Boolean = runCatching {
        clipboard?.setPrimaryClip(ClipData.newPlainText(getString(R.string.app_name), text))
    }.getOrNull() != null

    fun takeLaunchLink(): String? = launchLink.getAndSet(null)

    fun hardwareBits(): Int = hardware.bits

    private fun follow(intent: Intent?) {
        linkFrom(intent?.action, intent?.dataString, intent?.flags ?: 0)?.let(launchLink::set)
    }

    private fun drawUnderCutout() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) return
        val attributes = window.attributes
        attributes.layoutInDisplayCutoutMode =
            WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        window.attributes = attributes
    }

    private fun hideSystemBars() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false)
            window.insetsController?.let {
                it.systemBarsBehavior =
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
                it.hide(WindowInsets.Type.systemBars())
            }
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY or
                View.SYSTEM_UI_FLAG_FULLSCREEN or
                View.SYSTEM_UI_FLAG_HIDE_NAVIGATION or
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE or
                View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN or
                View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
        }
    }
}
