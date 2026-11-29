package com.sciark.android.data

import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.NetworkInterface
import java.net.SocketException
import java.net.SocketTimeoutException
import java.util.Collections

/** 一条 UDP 数据报；host 是发送方地址的字符串形式。 */
class LanDatagram(val payload: ByteArray, val host: String)

/**
 * 发现通道抽象。生产实现是 [AndroidLanUdpTransport]；测试用内存假实现，
 * 这样 3 秒广播、15 秒过期、忽略自己都能在 JVM 上确定性验证。
 */
interface LanUdpTransport {
    fun open(): LanUdpChannel
}

interface LanUdpChannel {
    /** 阻塞最多 [timeoutMs] 毫秒；超时返回 null。 */
    fun receive(timeoutMs: Int): LanDatagram?

    /** 广播一条公告；返回成功发出的目标数。 */
    fun broadcast(payload: ByteArray): Int

    fun close()
}

/**
 * 基于 `DatagramSocket` 的发现通道：绑定 47899 接收广播，同时向
 * `255.255.255.255` 与每个网卡的子网广播地址发送公告。
 *
 * 模拟器/多层 NAT 下广播可能只能收到部分网段，这是网络环境事实，不改变协议。
 */
class AndroidLanUdpTransport(
    private val port: Int = LanContract.DISCOVERY_PORT,
    private val broadcastTargets: () -> List<InetAddress> = { defaultBroadcastTargets() },
) : LanUdpTransport {

    override fun open(): LanUdpChannel {
        val listenPort = port
        val socket = DatagramSocket(null).apply {
            reuseAddress = true
            broadcast = true
            // 注意：apply 里的 `port` 会解析成 DatagramSocket.port（未绑定为 -1），必须用外层变量。
            bind(InetSocketAddress(listenPort))
        }
        return Channel(socket)
    }

    private inner class Channel(private val socket: DatagramSocket) : LanUdpChannel {
        private var closed = false

        override fun receive(timeoutMs: Int): LanDatagram? {
            socket.soTimeout = timeoutMs
            val buffer = ByteArray(LanContract.MAX_BEACON_BYTES + 128)
            val packet = DatagramPacket(buffer, buffer.size)
            return try {
                socket.receive(packet)
                LanDatagram(
                    payload = packet.data.copyOfRange(packet.offset, packet.offset + packet.length),
                    host = packet.address?.hostAddress ?: "",
                )
            } catch (_: SocketTimeoutException) {
                null
            } catch (error: SocketException) {
                if (closed) null else throw error
            }
        }

        override fun broadcast(payload: ByteArray): Int {
            var sent = 0
            for (target in broadcastTargets()) {
                try {
                    socket.send(DatagramPacket(payload, payload.size, target, port))
                    sent++
                } catch (_: Exception) {
                    // 某个网卡不支持广播时继续发其它目标。
                }
            }
            return sent
        }

        override fun close() {
            closed = true
            socket.close()
        }
    }

    private companion object {
        fun defaultBroadcastTargets(): List<InetAddress> {
            val targets = LinkedHashSet<InetAddress>()
            runCatching { InetAddress.getByName("255.255.255.255") }.getOrNull()?.let(targets::add)
            runCatching {
                for (network in Collections.list(NetworkInterface.getNetworkInterfaces())) {
                    if (!network.isUp || network.isLoopback) continue
                    for (address in network.interfaceAddresses) {
                        address.broadcast?.let(targets::add)
                    }
                }
            }
            return targets.toList()
        }
    }
}

/**
 * 发现控制器：3 秒广播一次公告、1 秒清理一次过期项、后台接收并解析。
 *
 * 只在前台协作页打开时运行（由 UI 的 DisposableEffect 控制 start/stop），
 * 生命周期与其它模块一致；离开页面即停发、停收。
 */
class LanDiscoveryController(
    private val scope: CoroutineScope,
    private val registry: LanPeerRegistry,
    private val beaconProvider: () -> LanBeacon?,
    private val onPeers: (List<LanPeer>) -> Unit,
    private val onWarning: (String) -> Unit = {},
    private val transport: LanUdpTransport = AndroidLanUdpTransport(),
    private val clock: () -> Long = { System.currentTimeMillis() },
    private val tickMs: Long = 1_000,
) {
    private var running = false
    private var lastBroadcastAt = 0L
    private var receiveJob: Job? = null
    private var tickJob: Job? = null
    private var channel: LanUdpChannel? = null

    val isRunning: Boolean get() = running

    /** 开始广播与监听；已在运行时是幂等操作。返回是否成功拿到 socket。 */
    @Synchronized
    fun start(): Boolean {
        if (running) return true
        val opened = try {
            transport.open()
        } catch (error: Exception) {
            onWarning("无法打开局域网发现端口 ${LanContract.DISCOVERY_PORT}：${error.message ?: error.javaClass.simpleName}")
            return false
        }
        channel = opened
        running = true
        lastBroadcastAt = 0L
        // 阻塞的 receive/send 必须离开主线程：viewModelScope 默认是 Dispatchers.Main。
        receiveJob = scope.launch(Dispatchers.IO) {
            while (isActive) {
                val datagram = try {
                    opened.receive(1_000)
                } catch (error: Exception) {
                    if (running) onWarning("局域网发现接收中断：${error.message ?: error.javaClass.simpleName}")
                    null
                } ?: continue
                handleIncoming(datagram.payload, datagram.host, clock())
            }
        }
        tickJob = scope.launch(Dispatchers.IO) {
            while (isActive) {
                tick(clock())
                delay(tickMs)
            }
        }
        return true
    }

    @Synchronized
    fun stop() {
        if (!running) return
        running = false
        receiveJob?.cancel()
        tickJob?.cancel()
        receiveJob = null
        tickJob = null
        channel?.close()
        channel = null
    }

    /** 更新本机公告内容（例如用户改了设备名/邮箱）。 */
    fun refreshPeers() {
        onPeers(registry.snapshot(clock()))
    }

    /** 用户点“重新扫描”：立即广播一帧并推送当前对端快照。 */
    fun refreshNow() {
        if (!running) return
        lastBroadcastAt = 0L
        tick(clock())
    }

    /** 处理一条收到的公告；返回是否接受为新对端。 */
    fun handleIncoming(payload: ByteArray, host: String, now: Long = clock()): Boolean {
        val beacon = LanBeaconCodec.parse(payload) ?: return false
        if (!registry.observe(beacon, host, now)) return false
        onPeers(registry.snapshot(now))
        return true
    }

    /** 单次节拍：按 3 秒节流广播、清理 15 秒未见的对端、推送快照。 */
    fun tick(now: Long = clock()) {
        if (!running) return
        if (now - lastBroadcastAt >= LanContract.BEACON_INTERVAL_MS) {
            val beacon = beaconProvider()
            if (beacon != null) {
                val payload = runCatching { LanBeaconCodec.encode(beacon) }.getOrNull()
                if (payload != null) {
                    val sent = channel?.broadcast(payload) ?: 0
                    if (sent == 0) onWarning("没有可用的广播地址，局域网设备可能发现不到本机。")
                }
            }
            lastBroadcastAt = now
        }
        registry.expire(now)
        onPeers(registry.snapshot(now))
    }
}
