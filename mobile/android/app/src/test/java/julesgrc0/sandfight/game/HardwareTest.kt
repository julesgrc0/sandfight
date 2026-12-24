package julesgrc0.sandfight.game

import android.content.res.Configuration
import android.view.InputDevice
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HardwareTest {
    @Test
    fun aRealGamepadOrJoystickIsSeen() {
        assertTrue(isGamepad(InputDevice.SOURCE_GAMEPAD, false))
        assertTrue(isGamepad(InputDevice.SOURCE_JOYSTICK, false))
        assertFalse(isGamepad(InputDevice.SOURCE_GAMEPAD, true))
        assertFalse(isGamepad(InputDevice.SOURCE_KEYBOARD, false))
        assertFalse(isGamepad(InputDevice.SOURCE_TOUCHSCREEN, false))
    }

    @Test
    fun aKeyboardCountsOnlyWhenItIsOpen() {
        val qwerty = Configuration.KEYBOARD_QWERTY
        assertTrue(hasKeyboard(qwerty, Configuration.HARDKEYBOARDHIDDEN_NO))
        assertFalse(hasKeyboard(qwerty, Configuration.HARDKEYBOARDHIDDEN_YES))
        assertFalse(hasKeyboard(Configuration.KEYBOARD_NOKEYS, Configuration.HARDKEYBOARDHIDDEN_NO))
    }

    @Test
    fun theBitsMatchTheOnesRustReads() {
        assertEquals(0, hardwareBitsOf(false, false))
        assertEquals(1, hardwareBitsOf(true, false))
        assertEquals(2, hardwareBitsOf(false, true))
        assertEquals(3, hardwareBitsOf(true, true))
    }
}
