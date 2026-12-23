package app.sandfight.game

import android.content.Intent
import android.view.KeyEvent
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
}
