package julesgrc0.sandfight.game

import org.junit.Assert.assertEquals
import org.junit.Test

class TextFieldsTest {
    @Test
    fun theValueIsCutOnACharacterBoundary() {
        assertEquals("ab\u00e9", limitBytes("ab\u00e9t\u00e9", 4))
        assertEquals("ab", limitBytes("ab\u00e9t\u00e9", 3))
        assertEquals("abc", limitBytes("abc", 8))
        assertEquals("", limitBytes("abc", -1))
        assertEquals("a", limitBytes("a\ud83d\ude00", 4))
        assertEquals("a\ud83d\ude00", limitBytes("a\ud83d\ude00", 5))
    }

    @Test
    fun gamePixelsBecomeViewPixels() {
        assertEquals(
            FieldBox(200, 80, 400, 60),
            boxInView(FieldBox(100, 40, 200, 30), 1600, 800, 800, 400)
        )
    }

    @Test
    fun onlyAHiddenFieldIsMoved() {
        assertEquals(100, shownTop(100, 60, 500, 8))
        assertEquals(8, shownTop(480, 60, 500, 8))
    }

    @Test
    fun theKeyboardHidesTheBottomOfTheScreen() {
        assertEquals(600, visibleBottom(1000, 400, false))
        assertEquals(450, visibleBottom(1000, 0, false))
        assertEquals(1000, visibleBottom(1000, 0, true))
    }
}
