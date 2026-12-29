package julesgrc0.sandfight.game

import android.Manifest
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private fun bytes(vararg values: Int): ByteArray = ByteArray(values.size) { values[it].toByte() }

private fun describe(command: RadioCommand): String = when (command) {
    is RadioCommand.Host -> "Host ${command.card.toList()}"
    RadioCommand.StopHosting -> "StopHosting"
    RadioCommand.Scan -> "Scan"
    RadioCommand.StopScan -> "StopScan"
    is RadioCommand.Connect -> "Connect ${command.link} ${command.place}"
    is RadioCommand.Send -> "Send ${command.link} ${command.frame.toList()}"
    is RadioCommand.Close -> "Close ${command.link}"
}

class BluetoothTest {
    private val commands = listOf(
        bytes(6, 0, 0, 0, 0, 3, 0, 1, 0x5a, 0x6f) to "Host [1, 90, 111]",
        bytes(1, 0, 0, 0, 1) to "StopHosting",
        bytes(1, 0, 0, 0, 2) to "Scan",
        bytes(1, 0, 0, 0, 3) to "StopScan",
        bytes(9, 0, 0, 0, 4, 4, 3, 2, 1, 2, 0, 0xc3, 0xa9) to "Connect 16909060 é",
        bytes(9, 0, 0, 0, 5, 1, 0, 0, 0, 2, 0, 0, 255) to "Send 1 [0, -1]",
        bytes(5, 0, 0, 0, 6, 7, 0, 0, 0) to "Close 7"
    )

    private val events = listOf(
        RadioEvent.Seen("a") to bytes(4, 0, 0, 0, 0, 1, 0, 0x61),
        RadioEvent.Found("a", bytes(1, 0x42)) to bytes(8, 0, 0, 0, 1, 1, 0, 0x61, 2, 0, 1, 0x42),
        RadioEvent.Opened(2, 512) to bytes(7, 0, 0, 0, 2, 2, 0, 0, 0, 0, 2),
        RadioEvent.Frame(2, bytes(9)) to bytes(8, 0, 0, 0, 3, 2, 0, 0, 0, 1, 0, 9),
        RadioEvent.Full(1) to bytes(5, 0, 0, 0, 4, 1, 0, 0, 0),
        RadioEvent.Closed(-1) to bytes(5, 0, 0, 0, 5, 255, 255, 255, 255),
        RadioEvent.Failed("é") to bytes(5, 0, 0, 0, 6, 2, 0, 0xc3, 0xa9)
    )

    @Test
    fun everyCommandWrittenByRustIsReadBack() {
        val joined = commands.fold(ByteArray(0)) { all, (record, _) -> all + record }
        assertEquals(commands.map { it.second }, decodeCommands(joined).map(::describe))
    }

    @Test
    fun everyEventMatchesTheBytesRustReads() {
        for ((event, expected) in events) {
            assertArrayEquals(event.toString(), expected, encodeEvent(event))
        }
    }

    @Test
    fun damagedRecordsAreSkippedWithoutFailure() {
        val scan = commands[2].first
        for (length in 0 until scan.size) {
            assertEquals(0, decodeCommands(scan.copyOf(length)).size)
        }
        val damaged = bytes(1, 0, 0, 0, 99, 0, 0, 0, 0, 2, 0, 0, 0, 4, 1) + scan
        assertEquals(listOf("Scan"), decodeCommands(damaged).map(::describe))
        assertEquals(0, decodeCommands(bytes(255, 255, 255, 255, 2)).size)
    }

    @Test
    fun threeDevicesSitAndAFourthIsRefused() {
        val seats = Seats<String>()
        val taken = listOf("a", "b", "c").map { seats.claim(it).taken }
        assertEquals(listOf(Seat(0, 1), Seat(1, 2), Seat(2, 3)), taken)
        val refused = seats.claim("d")
        assertNull(refused.taken)
        assertNull(refused.replaced)
        assertNull(seats.linkOf("d"))
        assertEquals(2, seats.linkOf("b"))
    }

    @Test
    fun readingTheSeatAgainReplacesTheLink() {
        val seats = Seats<String>()
        listOf("a", "b", "c").forEach { seats.claim(it) }
        val again = seats.claim("b")
        assertEquals(2, again.replaced)
        assertEquals(Seat(1, 4), again.taken)
        assertNull(seats.seatOf(2))
        assertFalse(seats.release(2))
        assertEquals(4, seats.linkOf("b"))
    }

    @Test
    fun aReleasedSeatGoesToTheNextDevice() {
        val seats = Seats<String>()
        listOf("a", "b", "c").forEach { seats.claim(it) }
        assertFalse(seats.reassigned(0, 1))
        assertTrue(seats.release(1))
        assertFalse(seats.release(1))
        assertFalse(seats.reassigned(0, 1))
        assertEquals(Seat(0, 4), seats.claim("d").taken)
        assertTrue(seats.reassigned(0, 1))
        seats.clear()
        assertTrue(seats.isEmpty())
        assertEquals(Seat(0, 5), seats.claim("e").taken)
    }

    @Test
    fun aFullQueueDropsTheFrame() {
        val queue = FrameQueue<Int>()
        repeat(QUEUE_FRAMES + 3) { queue.push(it) }
        val received = generateSequence { queue.take() }.toList()
        assertEquals((0 until QUEUE_FRAMES).toList(), received)
    }

    @Test
    fun theRoomIsTwoBytesUnderTheLongestWrite() {
        assertEquals(20, roomFor(23))
        assertEquals(180, roomFor(185))
        assertEquals(242, roomFor(247))
        assertEquals(510, roomFor(517))
        assertEquals(510, roomFor(600))
    }

    @Test
    fun searchesStartAtLeastSixSecondsApart() {
        assertEquals(0L, searchDelay(null, 100L))
        assertEquals(6_000L, searchDelay(100L, 100L))
        assertEquals(1_000L, searchDelay(100L, 5_100L))
        assertEquals(0L, searchDelay(100L, 6_100L))
        assertEquals(0L, searchDelay(100L, 60_000L))
    }

    @Test
    fun thePermissionsFollowTheAndroidVersion() {
        assertEquals(listOf(Manifest.permission.ACCESS_FINE_LOCATION), permissionsFor(30).toList())
        assertEquals(
            listOf(
                Manifest.permission.BLUETOOTH_SCAN,
                Manifest.permission.BLUETOOTH_ADVERTISE,
                Manifest.permission.BLUETOOTH_CONNECT
            ),
            permissionsFor(31).toList()
        )
    }

    @Test
    fun aSwitchedOffAdapterDoesNotHideTheButton() {
        assertFalse(supportOf(false, true, true))
        assertTrue(supportOf(true, false, false))
        assertTrue(supportOf(true, true, true))
        assertFalse(supportOf(true, true, false))
    }

    @Test
    fun aSearchNeedsTheSystemLocationUpToAndroidEleven() {
        assertTrue(searchIsBlind(26, false))
        assertTrue(searchIsBlind(30, false))
        assertFalse(searchIsBlind(30, true))
        assertFalse(searchIsBlind(31, false))
        assertFalse(searchIsBlind(36, false))
    }

    @Test
    fun aConnectionNeverEstablishedIsTriedTwiceMore() {
        assertTrue(triesAgain(false, 0, 100L))
        assertTrue(triesAgain(false, 1, 5_000L))
        assertFalse(triesAgain(false, 2, 5_000L))
        assertFalse(triesAgain(true, 0, 100L))
        assertTrue(triesAgain(false, 0, 11_399L))
        assertFalse(triesAgain(false, 0, 11_400L))
        assertFalse(triesAgain(false, 0, 12_000L))
    }
}
