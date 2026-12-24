package julesgrc0.sandfight.game

import android.content.Intent
import android.view.KeyEvent
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class GameActivityTest {
    private val view = Intent.ACTION_VIEW
    private val link = "sf://join/K7Q2PX"

    @Test
    fun anInvitationLinkIsKept() {
        assertEquals(link, linkFrom(view, link, 0))
    }

    @Test
    fun otherIntentsAreIgnored() {
        assertNull(linkFrom(Intent.ACTION_MAIN, link, 0))
        assertNull(linkFrom(view, "https://example.org/play#join=K7Q2PX", 0))
        assertNull(linkFrom(view, null, 0))
    }

    @Test
    fun aLinkReplayedFromTheRecentAppsIsIgnored() {
        assertNull(linkFrom(view, link, Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY))
    }

    @Test
    fun anOverlongLinkIsIgnored() {
        assertNull(linkFrom(view, "sf://join/" + "A".repeat(600), 0))
    }

    @Test
    fun backNeverClosesTheApplication() {
        val down = KeyEvent.ACTION_DOWN
        val up = KeyEvent.ACTION_UP
        assertEquals(KeyUse.CONSUME, keyUse(KeyEvent.KEYCODE_BACK, down, false))
        assertEquals(KeyUse.CONSUME, keyUse(KeyEvent.KEYCODE_BACK, up, false))
        assertEquals(KeyUse.CONSUME, keyUse(KeyEvent.KEYCODE_BACK, down, true))
        assertEquals(KeyUse.DISMISS, keyUse(KeyEvent.KEYCODE_BACK, up, true))
        assertEquals(KeyUse.DISMISS, keyUse(KeyEvent.KEYCODE_ESCAPE, up, true))
    }

    @Test
    fun navigationKeysDoNotFocusAFieldButEditOne() {
        val down = KeyEvent.ACTION_DOWN
        for (code in listOf(KeyEvent.KEYCODE_TAB, KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_ENTER)) {
            assertEquals(KeyUse.CONSUME, keyUse(code, down, false))
            assertEquals(KeyUse.PASS, keyUse(code, down, true))
        }
        assertEquals(KeyUse.PASS, keyUse(KeyEvent.KEYCODE_VOLUME_UP, down, false))
    }

    @Test
    fun aFlatScreenHasNoMargins() {
        assertSides(
            floatArrayOf(0f, 0f, 0f, 0f),
            safeSides(Sides(0, 0, 0, 0), Corners(0, 0, 0, 0), 0, 2.75f)
        )
    }

    @Test
    fun theCutoutAndTheGestureBarAreGivenInLogicalPixels() {
        assertSides(
            floatArrayOf(48f, 0f, 0f, 24f),
            safeSides(Sides(132, 0, 0, 0), Corners(0, 0, 0, 0), 66, 2.75f)
        )
        assertSides(
            floatArrayOf(0f, 0f, 48f, 0f),
            safeSides(Sides(0, 0, 132, 0), Corners(0, 0, 0, 0), 0, 2.75f)
        )
    }

    @Test
    fun aRoundedCornerKeepsItsArcClear() {
        assertSides(
            floatArrayOf(29.29f, 29.29f, 29.29f, 29.29f),
            safeSides(Sides(0, 0, 0, 0), Corners(100, 100, 100, 100), 0, 1f)
        )
        assertSides(
            floatArrayOf(40f, 29.29f, 0f, 0f),
            safeSides(Sides(40, 0, 0, 0), Corners(100, 0, 0, 0), 0, 1f)
        )
    }

    @Test
    fun anUnusableDensityIsReadAsOne() {
        assertSides(
            floatArrayOf(10f, 0f, 0f, 0f),
            safeSides(Sides(10, 0, 0, 0), Corners(0, 0, 0, 0), 0, 0f)
        )
    }

    private fun assertSides(expected: FloatArray, actual: FloatArray) {
        assertArrayEquals(expected, actual, 0.01f)
    }
}

