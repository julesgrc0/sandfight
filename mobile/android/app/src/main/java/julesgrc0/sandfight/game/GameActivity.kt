package julesgrc0.sandfight.game

import android.app.NativeActivity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.res.Configuration
import android.hardware.display.DisplayManager
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.util.DisplayMetrics
import android.view.KeyEvent
import android.view.RoundedCorner
import android.view.SurfaceView
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import org.json.JSONArray
import java.util.concurrent.atomic.AtomicReference

private const val LINK_PREFIX = "sf://"
private const val LINK_LIMIT = 512

private const val CORNER_MARGIN = 0.29289323f

enum class KeyUse { PASS, CONSUME, DISMISS }

internal data class Sides(val left: Int, val top: Int, val right: Int, val bottom: Int)

internal data class Corners(
    val topLeft: Int,
    val topRight: Int,
    val bottomRight: Int,
    val bottomLeft: Int
)

internal fun safeSides(
    cutout: Sides,
    corners: Corners,
    gestureBottom: Int,
    density: Float
): FloatArray {
    val scale = if (density > 0f) density else 1f
    fun side(covered: Int, first: Int, second: Int): Float =
        maxOf(covered.toFloat(), maxOf(first, second) * CORNER_MARGIN, 0f) / scale
    return floatArrayOf(
        side(cutout.left, corners.topLeft, corners.bottomLeft),
        side(cutout.top, corners.topLeft, corners.topRight),
        side(cutout.right, corners.topRight, corners.bottomRight),
        side(maxOf(cutout.bottom, gestureBottom), corners.bottomLeft, corners.bottomRight)
    )
}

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
    private val radio = lazy { BluetoothRadio(this) }
    private val insets = AtomicReference(FloatArray(4))
    private val rotation = object : DisplayManager.DisplayListener {
        override fun onDisplayAdded(displayId: Int) = Unit

        override fun onDisplayRemoved(displayId: Int) = Unit

        override fun onDisplayChanged(displayId: Int) {
            window.decorView.requestApplyInsets()
        }
    }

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
        watchInsets()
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
        getSystemService(DisplayManager::class.java)?.unregisterDisplayListener(rotation)
        hardware.stop()
        if (radio.isInitialized()) radio.value.close()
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

    fun safeInsets(): FloatArray = insets.get()

    fun radioSupported(): Boolean = radioSupported(this)

    fun radioExecute(commands: ByteArray) {
        runCatching { radio.value.execute(commands) }
    }

    fun radioPoll(): ByteArray =
        if (radio.isInitialized()) radio.value.poll() else ByteArray(0)

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (radio.isInitialized()) radio.value.permissionAnswered(requestCode)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (radio.isInitialized()) radio.value.enableAnswered(requestCode)
    }

    private fun watchInsets() {
        window.decorView.setOnApplyWindowInsetsListener { view, applied ->
            measure(applied)
            view.onApplyWindowInsets(applied)
        }
        getSystemService(DisplayManager::class.java)?.registerDisplayListener(rotation, null)
        window.decorView.requestApplyInsets()
    }

    private fun measure(applied: WindowInsets) {
        insets.set(
            safeSides(
                cutoutOf(applied),
                cornersOf(applied),
                gestureBottomOf(applied),
                resources.displayMetrics.density
            )
        )
    }

    private fun cutoutOf(applied: WindowInsets): Sides {
        val none = Sides(0, 0, 0, 0)
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.P) return none
        val cutout = applied.displayCutout ?: return none
        return Sides(
            cutout.safeInsetLeft,
            cutout.safeInsetTop,
            cutout.safeInsetRight,
            cutout.safeInsetBottom
        )
    }

    private fun cornersOf(applied: WindowInsets): Corners {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.S) return Corners(0, 0, 0, 0)
        fun radius(position: Int): Int = applied.getRoundedCorner(position)?.radius ?: 0
        return Corners(
            radius(RoundedCorner.POSITION_TOP_LEFT),
            radius(RoundedCorner.POSITION_TOP_RIGHT),
            radius(RoundedCorner.POSITION_BOTTOM_RIGHT),
            radius(RoundedCorner.POSITION_BOTTOM_LEFT)
        )
    }

    private fun gestureBottomOf(applied: WindowInsets): Int = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.R ->
            applied.getInsets(WindowInsets.Type.mandatorySystemGestures()).bottom
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q ->
            @Suppress("DEPRECATION")
            applied.mandatorySystemGestureInsets.bottom
        else -> 0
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
