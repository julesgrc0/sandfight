package julesgrc0.sandfight.game

import android.Manifest
import android.annotation.SuppressLint
import android.app.Activity
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothGattDescriptor
import android.bluetooth.BluetoothGattServer
import android.bluetooth.BluetoothGattServerCallback
import android.bluetooth.BluetoothGattService
import android.bluetooth.BluetoothManager
import android.bluetooth.BluetoothProfile
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.bluetooth.le.BluetoothLeAdvertiser
import android.bluetooth.le.BluetoothLeScanner
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanFilter
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.ParcelUuid
import android.provider.Settings
import android.os.SystemClock
import java.io.ByteArrayOutputStream
import java.nio.BufferUnderflowException
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

private fun gameUuid(number: String): UUID =
    UUID.fromString("5af1d$number-7c2e-4b6a-9d3e-2f0c8a51b601")

private val SERVICE = gameUuid("000")
private val CARD = gameUuid("001")
private val SEAT = gameUuid("002")
private val UP = gameUuid("003")
private val DOWN = listOf(gameUuid("010"), gameUuid("011"), gameUuid("012"))
private val SUBSCRIPTION: UUID = UUID.fromString("00002902-0000-1000-8000-00805f9b34fb")

private const val OFF = "Activez le Bluetooth"
private const val NO_LOCATION = "Activez la localisation"
private const val FORBIDDEN = "Autorisez le Bluetooth dans les réglages"
private const val UNAVAILABLE = "Bluetooth indisponible"
private const val CANNOT_HOST = "Cet appareil ne peut pas héberger en Bluetooth"

internal const val SEATS = 3
internal const val QUEUE_FRAMES = 64
private const val NO_SEAT = 255

private const val PREFERRED_MTU = 517
private const val DEFAULT_MTU = 23
private const val WRITE_HEADER = 3
private const val LONGEST_VALUE = 512
private const val NOTIFY_SHORTFALL = 2
private const val MIN_ROOM = 20
private const val MAX_ROOM = 512

private const val SEARCH_SPACING_MS = 6_000L
private const val PROBE_PATIENCE_MS = 8_000L
private const val PROBE_RETRY_MS = 5_000L
private const val CONNECT_PATIENCE_MS = 12_000L
private const val CONNECT_RETRY_MS = 600L
private const val CONNECT_RETRIES = 2
private const val SEND_PATIENCE_MS = 500L
private const val LAST_WRITES_PAUSE_MS = 100L
private const val LEAVE_PATIENCE_MS = 500L
private const val FLUSH_PATIENCE_MS = 300L
private const val SHUT_PATIENCE_MS = 1_000L

private const val PERMISSION_REQUEST = 0x5af1
private const val ENABLE_REQUEST = 0x5af2

internal sealed class RadioCommand {
    class Host(val card: ByteArray) : RadioCommand()
    object StopHosting : RadioCommand()
    object Scan : RadioCommand()
    object StopScan : RadioCommand()
    class Connect(val link: Int, val place: String) : RadioCommand()
    class Send(val link: Int, val frame: ByteArray) : RadioCommand()
    class Close(val link: Int) : RadioCommand()
}

internal sealed class RadioEvent {
    class Seen(val place: String) : RadioEvent()
    class Found(val place: String, val card: ByteArray) : RadioEvent()
    class Opened(val link: Int, val room: Int) : RadioEvent()
    class Frame(val link: Int, val frame: ByteArray) : RadioEvent()
    class Full(val link: Int) : RadioEvent()
    class Closed(val link: Int) : RadioEvent()
    class Failed(val reason: String) : RadioEvent()
}

private fun ByteBuffer.take(length: Int): ByteArray {
    if (length < 0 || length > remaining()) throw BufferUnderflowException()
    return ByteArray(length).also { get(it) }
}

private fun ByteBuffer.field(): ByteArray = take(short.toInt() and 0xffff)

private fun ByteBuffer.text(): String = field().toString(Charsets.UTF_8)

private fun decodeCommand(record: ByteBuffer): RadioCommand? =
    try {
        when (record.get().toInt()) {
            0 -> RadioCommand.Host(record.field())
            1 -> RadioCommand.StopHosting
            2 -> RadioCommand.Scan
            3 -> RadioCommand.StopScan
            4 -> RadioCommand.Connect(record.int, record.text())
            5 -> RadioCommand.Send(record.int, record.field())
            6 -> RadioCommand.Close(record.int)
            else -> null
        }
    } catch (_: BufferUnderflowException) {
        null
    }

internal fun decodeCommands(bytes: ByteArray): List<RadioCommand> {
    val records = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val commands = mutableListOf<RadioCommand>()
    while (records.remaining() >= Int.SIZE_BYTES) {
        val length = records.int
        if (length < 0 || length > records.remaining()) break
        val record = ByteBuffer.wrap(records.take(length)).order(ByteOrder.LITTLE_ENDIAN)
        decodeCommand(record)?.let(commands::add)
    }
    return commands
}

private fun ByteArrayOutputStream.number(value: Int, size: Int) {
    repeat(size) { write(value ushr (8 * it)) }
}

private fun ByteArrayOutputStream.field(bytes: ByteArray) {
    val length = minOf(bytes.size, 0xffff)
    number(length, 2)
    write(bytes, 0, length)
}

private fun ByteArrayOutputStream.text(text: String) = field(text.toByteArray(Charsets.UTF_8))

internal fun encodeEvent(event: RadioEvent): ByteArray {
    val body = ByteArrayOutputStream()
    when (event) {
        is RadioEvent.Seen -> {
            body.write(0)
            body.text(event.place)
        }
        is RadioEvent.Found -> {
            body.write(1)
            body.text(event.place)
            body.field(event.card)
        }
        is RadioEvent.Opened -> {
            body.write(2)
            body.number(event.link, 4)
            body.number(event.room, 2)
        }
        is RadioEvent.Frame -> {
            body.write(3)
            body.number(event.link, 4)
            body.field(event.frame)
        }
        is RadioEvent.Full -> {
            body.write(4)
            body.number(event.link, 4)
        }
        is RadioEvent.Closed -> {
            body.write(5)
            body.number(event.link, 4)
        }
        is RadioEvent.Failed -> {
            body.write(6)
            body.text(event.reason)
        }
    }
    val record = ByteArrayOutputStream()
    record.number(body.size(), 4)
    body.writeTo(record)
    return record.toByteArray()
}

internal data class Seat(val index: Int, val link: Int)

internal class Claim(val replaced: Int?, val taken: Seat?)

internal class Seats<D : Any> {
    private val holders = MutableList<Pair<D, Int>?>(SEATS) { null }
    private var last = 0

    fun claim(device: D): Claim {
        val held = holders.indexOfFirst { it?.first == device }
        val replaced = linkAt(held)
        val index = if (held >= 0) held else holders.indexOfFirst { it == null }
        if (index < 0) return Claim(replaced, null)
        last += 1
        holders[index] = device to last
        return Claim(replaced, Seat(index, last))
    }

    fun linkOf(device: D): Int? = holders.firstOrNull { it?.first == device }?.second

    fun linkAt(index: Int): Int? = holders.getOrNull(index)?.second

    fun deviceAt(index: Int): D? = holders.getOrNull(index)?.first

    fun seatOf(link: Int): Int? = holders.indexOfFirst { it?.second == link }.takeIf { it >= 0 }

    fun reassigned(index: Int, link: Int): Boolean = linkAt(index).let { it != null && it != link }

    fun links(): List<Int> = holders.mapNotNull { it?.second }

    fun isEmpty(): Boolean = holders.all { it == null }

    fun release(link: Int): Boolean {
        val index = seatOf(link) ?: return false
        holders[index] = null
        return true
    }

    fun clear() {
        holders.fill(null)
    }
}

internal class FrameQueue<T : Any> {
    private val frames = ArrayDeque<T>()

    fun push(frame: T) {
        if (frames.size < QUEUE_FRAMES) frames.addLast(frame)
    }

    fun take(): T? = frames.removeFirstOrNull()
}

internal fun roomFor(mtu: Int): Int =
    (minOf(mtu - WRITE_HEADER, LONGEST_VALUE) - NOTIFY_SHORTFALL).coerceIn(MIN_ROOM, MAX_ROOM)

internal fun searchDelay(lastStartMs: Long?, nowMs: Long): Long =
    if (lastStartMs == null) 0L else maxOf(lastStartMs + SEARCH_SPACING_MS - nowMs, 0L)

internal fun permissionsFor(sdk: Int): Array<String> =
    if (sdk >= Build.VERSION_CODES.S) {
        arrayOf(
            Manifest.permission.BLUETOOTH_SCAN,
            Manifest.permission.BLUETOOTH_ADVERTISE,
            Manifest.permission.BLUETOOTH_CONNECT
        )
    } else {
        arrayOf(Manifest.permission.ACCESS_FINE_LOCATION)
    }

internal fun searchIsBlind(sdk: Int, locationOn: Boolean): Boolean =
    sdk <= Build.VERSION_CODES.R && !locationOn

internal fun triesAgain(established: Boolean, retries: Int, elapsedMs: Long): Boolean =
    !established &&
        retries < CONNECT_RETRIES &&
        elapsedMs + CONNECT_RETRY_MS < CONNECT_PATIENCE_MS

internal fun supportOf(lowEnergy: Boolean, enabled: Boolean, advertises: Boolean): Boolean =
    lowEnergy && (!enabled || advertises)

internal fun radioSupported(context: Context): Boolean = runCatching {
    val lowEnergy = context.packageManager.hasSystemFeature(PackageManager.FEATURE_BLUETOOTH_LE)
    val adapter = context.getSystemService(BluetoothManager::class.java)?.adapter
    adapter != null && runCatching {
        val enabled = adapter.isEnabled
        supportOf(lowEnergy, enabled, enabled && adapter.isMultipleAdvertisementSupported)
    }.getOrDefault(lowEnergy)
}.getOrDefault(false)

@SuppressLint("MissingPermission")
internal class BluetoothRadio(private val activity: Activity) {
    private val thread = HandlerThread("sf-radio").apply { start() }
    private val handler = Handler(thread.looper)
    private val manager = activity.getSystemService(BluetoothManager::class.java)
    private val outbox = ByteArrayOutputStream()
    private val host = Host()
    private val guest = Guest()
    private var asking = false
    private var hostPending = false
    private var scanPending = false

    private val adapterWatch = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            val state = intent.getIntExtra(BluetoothAdapter.EXTRA_STATE, BluetoothAdapter.ERROR)
            if (state == BluetoothAdapter.STATE_TURNING_OFF || state == BluetoothAdapter.STATE_OFF) {
                switchedOff()
            }
        }
    }

    init {
        onRadio {
            activity.registerReceiver(
                adapterWatch,
                IntentFilter(BluetoothAdapter.ACTION_STATE_CHANGED),
                null,
                handler
            )
        }
    }

    fun execute(bytes: ByteArray) {
        for (command in decodeCommands(bytes)) onRadio { apply(command) }
    }

    fun poll(): ByteArray = synchronized(outbox) {
        outbox.toByteArray().also { outbox.reset() }
    }

    fun permissionAnswered(request: Int) {
        if (request != PERMISSION_REQUEST) return
        onRadio {
            asking = false
            if (!pending()) return@onRadio
            if (granted()) proceed() else fail(FORBIDDEN)
        }
    }

    fun enableAnswered(request: Int) {
        if (request != ENABLE_REQUEST) return
        onRadio {
            asking = false
            if (!pending()) return@onRadio
            if (manager?.adapter?.isEnabled == true) proceed() else fail(OFF)
        }
    }

    fun close() {
        val done = CountDownLatch(1)
        handler.post {
            runCatching { activity.unregisterReceiver(adapterWatch) }
            runCatching { guest.shut() }
            runCatching { host.shut() }
            done.countDown()
            thread.quitSafely()
        }
        runCatching { done.await(SHUT_PATIENCE_MS, TimeUnit.MILLISECONDS) }
    }

    private fun guarded(action: () -> Unit) {
        try {
            action()
        } catch (_: SecurityException) {
            fail(FORBIDDEN)
        } catch (_: RuntimeException) {
            fail(UNAVAILABLE)
        }
    }

    private fun onRadio(action: () -> Unit) {
        handler.post { guarded(action) }
    }

    private fun later(delayMs: Long, action: () -> Unit): Runnable {
        val task = Runnable { guarded(action) }
        handler.postDelayed(task, delayMs)
        return task
    }

    private fun cancel(task: Runnable?) {
        if (task != null) handler.removeCallbacks(task)
    }

    private fun emit(event: RadioEvent) {
        val record = encodeEvent(event)
        synchronized(outbox) { outbox.write(record, 0, record.size) }
    }

    private fun fail(reason: String) {
        hostPending = false
        scanPending = false
        emit(RadioEvent.Failed(reason))
    }

    private fun apply(command: RadioCommand) {
        when (command) {
            is RadioCommand.Host -> {
                guest.leave()
                host.card = command.card
                hostPending = true
                proceed()
            }
            RadioCommand.StopHosting -> {
                hostPending = false
                host.closeDoors()
            }
            RadioCommand.Scan -> {
                guest.stopSearch()
                scanPending = true
                proceed()
            }
            RadioCommand.StopScan -> {
                scanPending = false
                guest.stopSearch()
            }
            is RadioCommand.Connect -> guest.connect(command.link, command.place)
            is RadioCommand.Send ->
                if (guest.owns(command.link)) {
                    guest.send(command.frame)
                } else {
                    host.send(command.link, command.frame)
                }
            is RadioCommand.Close ->
                if (guest.owns(command.link)) guest.leave() else host.release(command.link)
        }
    }

    private fun granted(): Boolean = permissionsFor(Build.VERSION.SDK_INT).all {
        activity.checkSelfPermission(it) == PackageManager.PERMISSION_GRANTED
    }

    private fun enabledAdapter(): BluetoothAdapter? {
        if (!granted()) {
            fail(FORBIDDEN)
            return null
        }
        val adapter = manager?.adapter
        if (adapter?.isEnabled != true) {
            fail(if (adapter == null) UNAVAILABLE else OFF)
            return null
        }
        return adapter
    }

    private fun pending(): Boolean = hostPending || scanPending

    private fun proceed() {
        if (asking || !pending()) return
        if (!granted()) {
            ask { activity.requestPermissions(permissionsFor(Build.VERSION.SDK_INT), PERMISSION_REQUEST) }
            return
        }
        val adapter = manager?.adapter ?: return fail(UNAVAILABLE)
        if (!adapter.isEnabled) {
            ask {
                activity.startActivityForResult(
                    Intent(BluetoothAdapter.ACTION_REQUEST_ENABLE),
                    ENABLE_REQUEST
                )
            }
            return
        }
        if (hostPending) {
            hostPending = false
            host.start(adapter)
        }
        if (scanPending) {
            scanPending = false
            if (searchIsBlind(Build.VERSION.SDK_INT, locationOn())) {
                emit(RadioEvent.Failed(NO_LOCATION))
            } else {
                guest.search(adapter)
            }
        }
    }

    private fun locationOn(): Boolean =
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            activity.getSystemService(LocationManager::class.java)?.isLocationEnabled == true
        } else {
            @Suppress("DEPRECATION")
            Settings.Secure.getInt(
                activity.contentResolver,
                Settings.Secure.LOCATION_MODE,
                Settings.Secure.LOCATION_MODE_OFF
            ) != Settings.Secure.LOCATION_MODE_OFF
        }

    private fun ask(request: () -> Unit) {
        asking = true
        activity.runOnUiThread {
            try {
                request()
            } catch (_: RuntimeException) {
                onRadio {
                    asking = false
                    fail(UNAVAILABLE)
                }
            }
        }
    }

    private fun switchedOff() {
        val busy = host.open || guest.searching
        host.links().forEach { emit(RadioEvent.Closed(it)) }
        guest.lose()
        guarded { guest.stopSearch() }
        guarded { host.shut() }
        if (busy) fail(OFF)
    }

    private inner class Host {
        var card = ByteArray(0)
        var open = false
            private set
        private var server: BluetoothGattServer? = null
        private var published = false
        private var advertiser: BluetoothLeAdvertiser? = null
        private var advertisement: AdvertiseCallback? = null
        private var retirement: Runnable? = null
        private val seats = Seats<BluetoothDevice>()
        private val subscribed = arrayOfNulls<BluetoothDevice>(SEATS)
        private val queues = List(SEATS) { FrameQueue<Pair<Int, ByteArray>>() }
        private val inFlight = arrayOfNulls<Runnable>(SEATS)

        fun links(): List<Int> = seats.links()

        fun start(adapter: BluetoothAdapter) {
            cancel(retirement)
            stopAdvertising()
            if (published) {
                open = true
                advertise(adapter)
            } else {
                shut()
                open = true
                publish()
            }
        }

        fun closeDoors() {
            open = false
            stopAdvertising()
            retireWhenEmpty()
        }

        fun release(link: Int) {
            seats.release(link)
            retireWhenEmpty()
        }

        fun send(link: Int, frame: ByteArray) {
            val seat = seats.seatOf(link) ?: return
            queues[seat].push(link to frame)
            pump(seat)
        }

        fun shut() {
            cancel(retirement)
            open = false
            stopAdvertising()
            val closing = server
            server = null
            published = false
            for (seat in 0 until SEATS) {
                cancel(inFlight[seat])
                inFlight[seat] = null
                while (queues[seat].take() != null) continue
            }
            val devices = subscribed.filterNotNull()
            subscribed.fill(null)
            seats.clear()
            if (closing != null) {
                runCatching { devices.forEach(closing::cancelConnection) }
                runCatching { closing.close() }
            }
        }

        private fun retireWhenEmpty() {
            cancel(retirement)
            if (!open && seats.isEmpty()) retirement = later(FLUSH_PATIENCE_MS) { shut() }
        }

        private fun refuse(reason: String) {
            shut()
            fail(reason)
        }

        private fun publish() {
            val opened = manager?.openGattServer(activity, callback) ?: return refuse(CANNOT_HOST)
            server = opened
            val service = BluetoothGattService(SERVICE, BluetoothGattService.SERVICE_TYPE_PRIMARY)
            service.addCharacteristic(
                BluetoothGattCharacteristic(
                    CARD,
                    BluetoothGattCharacteristic.PROPERTY_READ,
                    BluetoothGattCharacteristic.PERMISSION_READ
                )
            )
            service.addCharacteristic(
                BluetoothGattCharacteristic(
                    SEAT,
                    BluetoothGattCharacteristic.PROPERTY_READ,
                    BluetoothGattCharacteristic.PERMISSION_READ
                )
            )
            service.addCharacteristic(
                BluetoothGattCharacteristic(
                    UP,
                    BluetoothGattCharacteristic.PROPERTY_WRITE_NO_RESPONSE,
                    BluetoothGattCharacteristic.PERMISSION_WRITE
                )
            )
            for (uuid in DOWN) {
                val down = BluetoothGattCharacteristic(
                    uuid,
                    BluetoothGattCharacteristic.PROPERTY_NOTIFY,
                    BluetoothGattCharacteristic.PERMISSION_READ
                )
                down.addDescriptor(
                    BluetoothGattDescriptor(
                        SUBSCRIPTION,
                        BluetoothGattDescriptor.PERMISSION_READ or
                            BluetoothGattDescriptor.PERMISSION_WRITE
                    )
                )
                service.addCharacteristic(down)
            }
            if (!opened.addService(service)) refuse(CANNOT_HOST)
        }

        private fun advertise(adapter: BluetoothAdapter) {
            val found = adapter.bluetoothLeAdvertiser ?: return refuse(CANNOT_HOST)
            val started = object : AdvertiseCallback() {
                override fun onStartFailure(errorCode: Int) {
                    val failed = this
                    onRadio {
                        if (advertisement === failed) {
                            advertisement = null
                            closeDoors()
                            fail(CANNOT_HOST)
                        }
                    }
                }
            }
            advertiser = found
            advertisement = started
            found.startAdvertising(
                AdvertiseSettings.Builder()
                    .setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_LOW_LATENCY)
                    .setTxPowerLevel(AdvertiseSettings.ADVERTISE_TX_POWER_HIGH)
                    .setConnectable(true)
                    .setTimeout(0)
                    .build(),
                AdvertiseData.Builder()
                    .setIncludeDeviceName(false)
                    .addServiceUuid(ParcelUuid(SERVICE))
                    .build(),
                started
            )
        }

        private fun stopAdvertising() {
            val started = advertisement ?: return
            advertisement = null
            runCatching { advertiser?.stopAdvertising(started) }
        }

        private fun claim(device: BluetoothDevice): Int {
            if (!open) return NO_SEAT
            val claim = seats.claim(device)
            claim.replaced?.let { emit(RadioEvent.Closed(it)) }
            val seat = claim.taken ?: return NO_SEAT
            emit(RadioEvent.Opened(seat.link, MIN_ROOM))
            return seat.index
        }

        private fun departed(device: BluetoothDevice) {
            for (seat in 0 until SEATS) {
                if (subscribed[seat] == device) {
                    subscribed[seat] = null
                    sent(seat)
                }
            }
            val link = seats.linkOf(device) ?: return
            seats.release(link)
            emit(RadioEvent.Closed(link))
            retireWhenEmpty()
        }

        private fun pump(seat: Int) {
            val current = server ?: return
            while (inFlight[seat] == null) {
                val (link, frame) = queues[seat].take() ?: return
                val device = subscribed[seat]
                if (device == null || seats.reassigned(seat, link)) continue
                val characteristic =
                    current.getService(SERVICE)?.getCharacteristic(DOWN[seat]) ?: return
                if (notify(current, device, characteristic, frame)) {
                    inFlight[seat] = later(SEND_PATIENCE_MS) { sent(seat) }
                }
            }
        }

        private fun sent(seat: Int) {
            cancel(inFlight[seat])
            inFlight[seat] = null
            pump(seat)
        }

        @Suppress("DEPRECATION")
        private fun notify(
            current: BluetoothGattServer,
            device: BluetoothDevice,
            characteristic: BluetoothGattCharacteristic,
            frame: ByteArray
        ): Boolean =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                current.notifyCharacteristicChanged(device, characteristic, false, frame) ==
                    BluetoothGatt.GATT_SUCCESS
            } else {
                characteristic.value = frame
                current.notifyCharacteristicChanged(device, characteristic, false)
            }

        private fun answer(
            device: BluetoothDevice,
            request: Int,
            offset: Int,
            value: ByteArray?
        ) {
            val part = value?.takeIf { offset in 0..it.size }
            server?.sendResponse(
                device,
                request,
                if (part == null) BluetoothGatt.GATT_INVALID_OFFSET else BluetoothGatt.GATT_SUCCESS,
                offset,
                part?.copyOfRange(offset, part.size)
            )
        }

        private fun subscription(device: BluetoothDevice, seat: Int): ByteArray =
            if (subscribed[seat] == device) {
                BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
            } else {
                BluetoothGattDescriptor.DISABLE_NOTIFICATION_VALUE
            }

        private fun subscribe(device: BluetoothDevice, seat: Int, wanted: Boolean) {
            if (!wanted) {
                if (subscribed[seat] == device) departed(device)
            } else if (seats.deviceAt(seat) == device) {
                subscribed[seat] = device
                pump(seat)
            }
        }

        private val callback = object : BluetoothGattServerCallback() {
            override fun onServiceAdded(status: Int, service: BluetoothGattService) {
                onRadio {
                    if (server == null) return@onRadio
                    if (status != BluetoothGatt.GATT_SUCCESS) return@onRadio refuse(CANNOT_HOST)
                    published = true
                    val adapter = manager?.adapter
                    if (open && adapter != null) advertise(adapter)
                }
            }

            override fun onConnectionStateChange(
                device: BluetoothDevice,
                status: Int,
                newState: Int
            ) {
                if (newState != BluetoothProfile.STATE_DISCONNECTED) return
                onRadio { departed(device) }
            }

            override fun onCharacteristicReadRequest(
                device: BluetoothDevice,
                requestId: Int,
                offset: Int,
                characteristic: BluetoothGattCharacteristic
            ) {
                onRadio {
                    val value = when (characteristic.uuid) {
                        CARD -> card
                        SEAT -> if (offset == 0) byteArrayOf(claim(device).toByte()) else null
                        else -> null
                    }
                    answer(device, requestId, offset, value)
                }
            }

            override fun onCharacteristicWriteRequest(
                device: BluetoothDevice,
                requestId: Int,
                characteristic: BluetoothGattCharacteristic,
                preparedWrite: Boolean,
                responseNeeded: Boolean,
                offset: Int,
                value: ByteArray?
            ) {
                val frame = value?.copyOf() ?: ByteArray(0)
                onRadio {
                    if (characteristic.uuid == UP && !preparedWrite) {
                        seats.linkOf(device)?.let { emit(RadioEvent.Frame(it, frame)) }
                    }
                    if (responseNeeded) answer(device, requestId, 0, ByteArray(0))
                }
            }

            override fun onDescriptorReadRequest(
                device: BluetoothDevice,
                requestId: Int,
                offset: Int,
                descriptor: BluetoothGattDescriptor
            ) {
                onRadio {
                    val seat = DOWN.indexOf(descriptor.characteristic.uuid)
                    val value = if (seat >= 0) subscription(device, seat) else null
                    answer(device, requestId, offset, value)
                }
            }

            override fun onDescriptorWriteRequest(
                device: BluetoothDevice,
                requestId: Int,
                descriptor: BluetoothGattDescriptor,
                preparedWrite: Boolean,
                responseNeeded: Boolean,
                offset: Int,
                value: ByteArray?
            ) {
                val wanted =
                    value?.contentEquals(BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE) == true
                onRadio {
                    val seat = DOWN.indexOf(descriptor.characteristic.uuid)
                    if (responseNeeded) answer(device, requestId, 0, ByteArray(0))
                    if (seat >= 0) subscribe(device, seat, wanted)
                }
            }

            override fun onNotificationSent(device: BluetoothDevice, status: Int) {
                onRadio {
                    val seat = subscribed.indexOf(device)
                    if (seat >= 0) sent(seat)
                }
            }
        }
    }

    private abstract inner class Connection : BluetoothGattCallback() {
        protected var gatt: BluetoothGatt? = null
        private var closed = false

        fun open(device: BluetoothDevice) {
            gatt = device.connectGatt(activity, false, this, BluetoothDevice.TRANSPORT_LE)
            if (gatt == null) lost()
        }

        open fun shut() {
            closed = true
            drop()
        }

        protected fun drop() {
            val current = gatt ?: return
            gatt = null
            runCatching { current.disconnect() }
            runCatching { current.close() }
        }

        protected abstract fun connected(current: BluetoothGatt)

        protected abstract fun lost()

        protected abstract fun discovered(current: BluetoothGatt, service: BluetoothGattService?)

        protected abstract fun wasRead(current: BluetoothGatt, uuid: UUID, value: ByteArray)

        protected open fun negotiated(current: BluetoothGatt, mtu: Int) = Unit

        protected open fun described(current: BluetoothGatt, success: Boolean) = Unit

        protected open fun written() = Unit

        protected open fun notified(value: ByteArray) = Unit

        private fun handle(from: BluetoothGatt, action: (BluetoothGatt) -> Unit) {
            onRadio {
                if (!closed && from === gatt) action(from)
            }
        }

        override fun onConnectionStateChange(gatt: BluetoothGatt, status: Int, newState: Int) {
            handle(gatt) {
                if (status == BluetoothGatt.GATT_SUCCESS &&
                    newState == BluetoothProfile.STATE_CONNECTED
                ) {
                    connected(it)
                } else {
                    lost()
                }
            }
        }

        override fun onMtuChanged(gatt: BluetoothGatt, mtu: Int, status: Int) {
            handle(gatt) {
                negotiated(it, if (status == BluetoothGatt.GATT_SUCCESS) mtu else DEFAULT_MTU)
            }
        }

        override fun onServicesDiscovered(gatt: BluetoothGatt, status: Int) {
            handle(gatt) {
                if (status == BluetoothGatt.GATT_SUCCESS) {
                    discovered(it, it.getService(SERVICE))
                } else {
                    lost()
                }
            }
        }

        @Deprecated("Deprecated in Java")
        @Suppress("DEPRECATION")
        override fun onCharacteristicRead(
            gatt: BluetoothGatt,
            characteristic: BluetoothGattCharacteristic,
            status: Int
        ) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return
            val value = characteristic.value?.copyOf() ?: ByteArray(0)
            onCharacteristicRead(gatt, characteristic, value, status)
        }

        override fun onCharacteristicRead(
            gatt: BluetoothGatt,
            characteristic: BluetoothGattCharacteristic,
            value: ByteArray,
            status: Int
        ) {
            val copy = value.copyOf()
            handle(gatt) {
                if (status == BluetoothGatt.GATT_SUCCESS) {
                    wasRead(it, characteristic.uuid, copy)
                } else {
                    lost()
                }
            }
        }

        override fun onDescriptorWrite(
            gatt: BluetoothGatt,
            descriptor: BluetoothGattDescriptor,
            status: Int
        ) {
            handle(gatt) { described(it, status == BluetoothGatt.GATT_SUCCESS) }
        }

        override fun onCharacteristicWrite(
            gatt: BluetoothGatt,
            characteristic: BluetoothGattCharacteristic,
            status: Int
        ) {
            handle(gatt) { written() }
        }

        @Deprecated("Deprecated in Java")
        @Suppress("DEPRECATION")
        override fun onCharacteristicChanged(
            gatt: BluetoothGatt,
            characteristic: BluetoothGattCharacteristic
        ) {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) return
            val value = characteristic.value?.copyOf() ?: return
            onCharacteristicChanged(gatt, characteristic, value)
        }

        override fun onCharacteristicChanged(
            gatt: BluetoothGatt,
            characteristic: BluetoothGattCharacteristic,
            value: ByteArray
        ) {
            val copy = value.copyOf()
            handle(gatt) { notified(copy) }
        }
    }

    private inner class Probe(val place: String) : Connection() {
        private var patience: Runnable? = null

        fun start(device: BluetoothDevice) {
            patience = later(PROBE_PATIENCE_MS) { guest.probed(this, null) }
            open(device)
        }

        override fun shut() {
            cancel(patience)
            super.shut()
        }

        override fun connected(current: BluetoothGatt) {
            if (!current.discoverServices()) lost()
        }

        override fun lost() = guest.probed(this, null)

        override fun discovered(current: BluetoothGatt, service: BluetoothGattService?) {
            val card = service?.getCharacteristic(CARD)
            if (card == null || !current.readCharacteristic(card)) lost()
        }

        override fun wasRead(current: BluetoothGatt, uuid: UUID, value: ByteArray) {
            guest.probed(this, value)
        }
    }

    private inner class Joined(val link: Int) : Connection() {
        private val frames = FrameQueue<ByteArray>()
        private var target: BluetoothDevice? = null
        private var alive = true
        private var ready = false
        private var leaving = false
        private var mtu = DEFAULT_MTU
        private var discovering = false
        private var established = false
        private var retries = 0
        private var startedMs = 0L
        private var retrying: Runnable? = null
        private var seat = NO_SEAT
        private var patience: Runnable? = null
        private var writing: Runnable? = null
        private var departure: Runnable? = null

        fun start(device: BluetoothDevice) {
            target = device
            startedMs = SystemClock.elapsedRealtime()
            patience = later(CONNECT_PATIENCE_MS) { lost() }
            open(device)
        }

        fun send(frame: ByteArray) {
            if (!alive) return
            frames.push(frame)
            pump()
        }

        fun leave() {
            alive = false
            leaving = true
            if (!ready) return finish()
            departure = later(LEAVE_PATIENCE_MS) { finish() }
            pump()
        }

        override fun shut() {
            alive = false
            cancel(patience)
            cancel(writing)
            cancel(departure)
            cancel(retrying)
            super.shut()
        }

        private fun finish() {
            shut()
            guest.gone(this)
        }

        private fun end(event: RadioEvent) {
            if (alive) emit(event)
            finish()
        }

        override fun lost() {
            val device = target
            val elapsed = SystemClock.elapsedRealtime() - startedMs
            if (device == null || !triesAgain(established, retries, elapsed)) {
                return end(RadioEvent.Closed(link))
            }
            retries += 1
            drop()
            cancel(retrying)
            retrying = later(CONNECT_RETRY_MS) { open(device) }
        }

        override fun connected(current: BluetoothGatt) {
            established = true
            current.requestConnectionPriority(BluetoothGatt.CONNECTION_PRIORITY_HIGH)
            if (!current.requestMtu(PREFERRED_MTU)) negotiated(current, DEFAULT_MTU)
        }

        override fun negotiated(current: BluetoothGatt, mtu: Int) {
            this.mtu = mtu
            if (discovering) return
            discovering = true
            if (!current.discoverServices()) lost()
        }

        override fun discovered(current: BluetoothGatt, service: BluetoothGattService?) {
            val place = service?.getCharacteristic(SEAT)
            if (place == null || !current.readCharacteristic(place)) lost()
        }

        @Suppress("DEPRECATION")
        override fun wasRead(current: BluetoothGatt, uuid: UUID, value: ByteArray) {
            if (uuid != SEAT || value.isEmpty()) return lost()
            val taken = value[0].toInt() and 0xff
            if (taken == NO_SEAT) return end(RadioEvent.Full(link))
            val down = DOWN.getOrNull(taken)
                ?.let { current.getService(SERVICE)?.getCharacteristic(it) }
            val subscription = down?.getDescriptor(SUBSCRIPTION)
            if (down == null || subscription == null) return lost()
            seat = taken
            if (!current.setCharacteristicNotification(down, true)) return lost()
            val accepted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                current.writeDescriptor(
                    subscription,
                    BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                ) == BluetoothGatt.GATT_SUCCESS
            } else {
                subscription.value = BluetoothGattDescriptor.ENABLE_NOTIFICATION_VALUE
                current.writeDescriptor(subscription)
            }
            if (!accepted) lost()
        }

        override fun described(current: BluetoothGatt, success: Boolean) {
            if (!success) return lost()
            cancel(patience)
            ready = true
            if (alive) emit(RadioEvent.Opened(link, roomFor(mtu)))
            pump()
        }

        override fun notified(value: ByteArray) {
            if (alive) emit(RadioEvent.Frame(link, value))
        }

        override fun written() {
            cancel(writing)
            writing = null
            pump()
        }

        @Suppress("DEPRECATION")
        private fun pump() {
            val current = gatt ?: return
            if (!ready || writing != null) return
            val up = current.getService(SERVICE)?.getCharacteristic(UP) ?: return
            while (writing == null) {
                val frame = frames.take() ?: break
                val kind = BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
                val accepted = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    current.writeCharacteristic(up, frame, kind) == BluetoothGatt.GATT_SUCCESS
                } else {
                    up.writeType = kind
                    up.value = frame
                    current.writeCharacteristic(up)
                }
                if (accepted) writing = later(SEND_PATIENCE_MS) { written() }
            }
            if (leaving && writing == null) {
                leaving = false
                cancel(departure)
                departure = later(LAST_WRITES_PAUSE_MS) { finish() }
            }
        }
    }

    private inner class Guest {
        private val places = HashMap<String, BluetoothDevice>()
        private var scanner: BluetoothLeScanner? = null
        private var scan: ScanCallback? = null
        private var starting: Runnable? = null
        private var lastStartMs: Long? = null
        private val read = HashSet<String>()
        private val queued = HashSet<String>()
        private val waiting = ArrayDeque<String>()
        private val retryAt = HashMap<String, Long>()
        private var probe: Probe? = null
        private var joined: Joined? = null
        private val leaving = mutableListOf<Joined>()

        val searching: Boolean
            get() = starting != null || scan != null

        fun search(adapter: BluetoothAdapter) {
            stopSearch()
            val delay = searchDelay(lastStartMs, SystemClock.elapsedRealtime())
            starting = later(delay) {
                starting = null
                listen(adapter)
            }
        }

        private fun listen(adapter: BluetoothAdapter) {
            val found = adapter.bluetoothLeScanner ?: return fail(OFF)
            val callback = object : ScanCallback() {
                override fun onScanResult(callbackType: Int, result: ScanResult) {
                    val from = this
                    onRadio {
                        if (scan === from) advertised(result.device)
                    }
                }

                override fun onScanFailed(errorCode: Int) {
                    val from = this
                    onRadio {
                        if (scan === from && errorCode != SCAN_FAILED_ALREADY_STARTED) {
                            stopSearch()
                            fail(UNAVAILABLE)
                        }
                    }
                }
            }
            scanner = found
            scan = callback
            lastStartMs = SystemClock.elapsedRealtime()
            found.startScan(
                listOf(ScanFilter.Builder().setServiceUuid(ParcelUuid(SERVICE)).build()),
                ScanSettings.Builder().setScanMode(ScanSettings.SCAN_MODE_LOW_LATENCY).build(),
                callback
            )
        }

        fun stopSearch() {
            cancel(starting)
            starting = null
            val callback = scan
            scan = null
            if (callback != null) runCatching { scanner?.stopScan(callback) }
            probe?.shut()
            probe = null
            read.clear()
            queued.clear()
            waiting.clear()
            retryAt.clear()
        }

        private fun advertised(device: BluetoothDevice) {
            val place = device.address
            places[place] = device
            emit(RadioEvent.Seen(place))
            val due = SystemClock.elapsedRealtime() >= (retryAt[place] ?: 0L)
            if (place !in read && due && queued.add(place)) waiting.addLast(place)
            probeNext()
        }

        private fun probeNext() {
            if (probe != null || scan == null) return
            val place = waiting.removeFirstOrNull() ?: return
            val device = places[place] ?: return
            val next = Probe(place)
            probe = next
            next.start(device)
        }

        fun probed(done: Probe, card: ByteArray?) {
            if (probe !== done) return
            done.shut()
            probe = null
            queued.remove(done.place)
            if (card == null) {
                retryAt[done.place] = SystemClock.elapsedRealtime() + PROBE_RETRY_MS
            } else {
                read.add(done.place)
                emit(RadioEvent.Found(done.place, card))
            }
            probeNext()
        }

        fun connect(link: Int, place: String) {
            stopSearch()
            leave()
            val device = places[place]
            if (device == null) {
                emit(RadioEvent.Closed(link))
                return
            }
            if (enabledAdapter() == null) return
            val next = Joined(link)
            joined = next
            next.start(device)
        }

        fun owns(link: Int): Boolean = joined?.link == link

        fun send(frame: ByteArray) {
            joined?.send(frame)
        }

        fun leave() {
            val current = joined ?: return
            joined = null
            leaving.add(current)
            current.leave()
        }

        fun lose() {
            val current = joined ?: return
            joined = null
            emit(RadioEvent.Closed(current.link))
            current.shut()
        }

        fun gone(connection: Joined) {
            if (joined === connection) joined = null
            leaving.remove(connection)
        }

        fun shut() {
            stopSearch()
            joined?.shut()
            joined = null
            leaving.forEach { it.shut() }
            leaving.clear()
        }
    }
}
