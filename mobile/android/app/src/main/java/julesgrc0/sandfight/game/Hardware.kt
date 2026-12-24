package julesgrc0.sandfight.game

import android.content.Context
import android.content.res.Configuration
import android.hardware.input.InputManager
import android.view.InputDevice

private const val GAMEPAD_BIT = 1
private const val KEYBOARD_BIT = 2

internal fun isGamepad(sources: Int, virtual: Boolean): Boolean =
    !virtual && (
        sources and InputDevice.SOURCE_GAMEPAD == InputDevice.SOURCE_GAMEPAD ||
            sources and InputDevice.SOURCE_JOYSTICK == InputDevice.SOURCE_JOYSTICK
        )

internal fun hasKeyboard(keyboard: Int, hidden: Int): Boolean =
    keyboard == Configuration.KEYBOARD_QWERTY && hidden == Configuration.HARDKEYBOARDHIDDEN_NO

internal fun hardwareBitsOf(gamepad: Boolean, keyboard: Boolean): Int =
    (if (gamepad) GAMEPAD_BIT else 0) or (if (keyboard) KEYBOARD_BIT else 0)

internal class Hardware(private val context: Context) : InputManager.InputDeviceListener {
    @Volatile
    var bits = 0
        private set

    val keyboard: Boolean
        get() = bits and KEYBOARD_BIT != 0

    fun start() {
        context.getSystemService(InputManager::class.java)?.registerInputDeviceListener(this, null)
        refresh(context.resources.configuration)
    }

    fun stop() {
        context.getSystemService(InputManager::class.java)?.unregisterInputDeviceListener(this)
    }

    fun refresh(configuration: Configuration) {
        val gamepad = InputDevice.getDeviceIds().any { id ->
            InputDevice.getDevice(id)?.let { isGamepad(it.sources, it.isVirtual) } == true
        }
        bits = hardwareBitsOf(
            gamepad,
            hasKeyboard(configuration.keyboard, configuration.hardKeyboardHidden)
        )
    }

    override fun onInputDeviceAdded(deviceId: Int) = refresh(context.resources.configuration)

    override fun onInputDeviceRemoved(deviceId: Int) = refresh(context.resources.configuration)

    override fun onInputDeviceChanged(deviceId: Int) = refresh(context.resources.configuration)
}
