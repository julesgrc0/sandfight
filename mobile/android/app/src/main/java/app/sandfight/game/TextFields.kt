package app.sandfight.game

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.os.Build
import android.text.Editable
import android.text.InputFilter
import android.text.InputType
import android.text.Spanned
import android.text.TextWatcher
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import org.json.JSONArray
import org.json.JSONObject

private const val ASSUMED_KEYBOARD_PERCENT = 55
private const val MARGIN_DP = 8

internal data class FieldBox(val left: Int, val top: Int, val width: Int, val height: Int)

internal data class FieldSpec(
    val box: FieldBox,
    val label: String,
    val value: String,
    val maxBytes: Int
)

private fun utf8Length(codePoint: Int): Int = when {
    codePoint < 0x80 -> 1
    codePoint < 0x800 -> 2
    codePoint < 0x10000 -> 3
    else -> 4
}

internal fun limitBytes(value: CharSequence, maxBytes: Int): String {
    var used = 0
    var end = 0
    while (end < value.length) {
        val codePoint = Character.codePointAt(value, end)
        used += utf8Length(codePoint)
        if (used > maxBytes) break
        end += Character.charCount(codePoint)
    }
    return value.substring(0, end)
}

internal fun boxInView(
    field: FieldBox,
    viewWidth: Int,
    viewHeight: Int,
    gameWidth: Int,
    gameHeight: Int
): FieldBox {
    val horizontal = viewWidth.toFloat() / gameWidth.coerceAtLeast(1)
    val vertical = viewHeight.toFloat() / gameHeight.coerceAtLeast(1)
    return FieldBox(
        (field.left * horizontal).toInt(),
        (field.top * vertical).toInt(),
        (field.width * horizontal).toInt(),
        (field.height * vertical).toInt()
    )
}

internal fun shownTop(top: Int, height: Int, visibleBottom: Int, margin: Int): Int =
    if (top + height <= visibleBottom) top else margin

internal fun visibleBottom(viewHeight: Int, keyboardInset: Int, hardwareKeyboard: Boolean): Int =
    when {
        keyboardInset > 0 -> viewHeight - keyboardInset
        hardwareKeyboard -> viewHeight
        else -> viewHeight * (100 - ASSUMED_KEYBOARD_PERCENT) / 100
    }

private class ByteLimit(private val maxBytes: Int) : InputFilter {
    override fun filter(
        source: CharSequence,
        start: Int,
        end: Int,
        dest: Spanned,
        dstart: Int,
        dend: Int
    ): CharSequence? {
        val kept = dest.substring(0, dstart) + dest.substring(dend)
        val incoming = source.subSequence(start, end)
        val allowed = limitBytes(incoming, maxBytes - kept.toByteArray().size)
        return if (allowed.length == incoming.length) null else allowed
    }
}

internal class TextFields(private val activity: Activity, private val hardware: Hardware) {
    private val lock = Any()
    private val values = ArrayList<String>()
    private var submitted = false

    @Volatile
    private var focusedIndex = -1

    private val inputs = ArrayList<EditText>()
    private var specs = emptyList<FieldSpec>()
    private var gameWidth = 0
    private var gameHeight = 0
    private var keyboardInset = 0
    private var root: FrameLayout? = null

    val focused: Boolean
        get() = focusedIndex >= 0

    fun attach(surface: View): View {
        val layer = object : FrameLayout(activity) {
            override fun dispatchTouchEvent(event: MotionEvent): Boolean {
                if (event.actionMasked == MotionEvent.ACTION_DOWN && !onField(event)) dismiss()
                return super.dispatchTouchEvent(event)
            }

            override fun onSizeChanged(width: Int, height: Int, oldWidth: Int, oldHeight: Int) {
                super.onSizeChanged(width, height, oldWidth, oldHeight)
                post { place() }
            }
        }
        layer.isFocusable = true
        layer.isFocusableInTouchMode = true
        layer.defaultFocusHighlightEnabled = false
        layer.descendantFocusability = ViewGroup.FOCUS_BEFORE_DESCENDANTS
        layer.addView(
            surface,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        layer.setOnApplyWindowInsetsListener { _, insets ->
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                keyboardInset = insets.getInsets(WindowInsets.Type.ime()).bottom
                place()
            }
            insets
        }
        root = layer
        return layer
    }

    fun show(next: List<FieldSpec>, width: Int, height: Int) {
        val layer = root ?: return
        if (next.size != inputs.size) {
            hide()
            next.forEach { add(layer, it) }
        }
        specs = next
        gameWidth = width
        gameHeight = height
        inputs.zip(next).forEach { (input, spec) ->
            input.contentDescription = spec.label
            input.filters = arrayOf<InputFilter>(ByteLimit(spec.maxBytes))
            if (!input.isFocused && input.text.toString() != spec.value) input.setText(spec.value)
        }
        place()
    }

    fun hide() {
        dismiss()
        inputs.forEach { root?.removeView(it) }
        inputs.clear()
        specs = emptyList()
        focusedIndex = -1
        synchronized(lock) {
            values.clear()
            submitted = false
        }
    }

    fun dismiss() {
        val layer = root ?: return
        if (focusedIndex < 0) return
        layer.requestFocus()
        activity.getSystemService(InputMethodManager::class.java)
            ?.hideSoftInputFromWindow(layer.windowToken, 0)
    }

    fun read(): String = synchronized(lock) {
        if (values.isEmpty()) return@synchronized ""
        val reply = JSONObject()
            .put("focused", focusedIndex)
            .put("values", JSONArray(values))
            .put("submitted", submitted)
        submitted = false
        reply.toString()
    }

    private fun add(layer: FrameLayout, spec: FieldSpec) {
        val index = inputs.size
        val input = EditText(activity)
        synchronized(lock) { values.add(spec.value) }
        input.background = null
        input.setPadding(0, 0, 0, 0)
        input.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        input.imeOptions = EditorInfo.IME_ACTION_DONE or
            EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            EditorInfo.IME_FLAG_NO_FULLSCREEN
        input.importantForAutofill = View.IMPORTANT_FOR_AUTOFILL_NO
        input.defaultFocusHighlightEnabled = false
        input.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(text: CharSequence?, start: Int, count: Int, after: Int) = Unit

            override fun onTextChanged(text: CharSequence?, start: Int, before: Int, count: Int) = Unit

            override fun afterTextChanged(text: Editable) {
                synchronized(lock) {
                    if (index < values.size) values[index] = text.toString()
                }
            }
        })
        input.setOnFocusChangeListener { _, hasFocus ->
            if (hasFocus) {
                focusedIndex = index
            } else if (focusedIndex == index) {
                focusedIndex = -1
            }
            place()
        }
        input.setOnEditorActionListener { _, _, event ->
            if (event == null || event.action == KeyEvent.ACTION_DOWN) {
                synchronized(lock) { submitted = true }
                dismiss()
            }
            true
        }
        inputs.add(input)
        layer.addView(input)
    }

    private fun onField(event: MotionEvent): Boolean = inputs.any {
        event.x >= it.left && event.x < it.right && event.y >= it.top && event.y < it.bottom
    }

    private fun place() {
        val layer = root ?: return
        if (layer.width == 0 || gameWidth == 0) return
        val bottom = visibleBottom(layer.height, keyboardInset, hardware.keyboard)
        val margin = (MARGIN_DP * activity.resources.displayMetrics.density).toInt()
        inputs.zip(specs).forEachIndexed { index, (input, spec) ->
            val box = boxInView(spec.box, layer.width, layer.height, gameWidth, gameHeight)
            val top = if (index == focusedIndex) {
                shownTop(box.top, box.height, bottom, margin)
            } else {
                box.top
            }
            reveal(input, top != box.top)
            val params = FrameLayout.LayoutParams(box.width, box.height)
            params.leftMargin = box.left
            params.topMargin = top
            input.layoutParams = params
        }
    }

    private fun reveal(input: EditText, moved: Boolean) {
        val context: Context = input.context
        input.setTextColor(if (moved) Color.WHITE else Color.TRANSPARENT)
        input.setBackgroundColor(if (moved) context.getColor(R.color.night) else Color.TRANSPARENT)
        input.highlightColor = Color.TRANSPARENT
        input.isCursorVisible = moved
    }
}
