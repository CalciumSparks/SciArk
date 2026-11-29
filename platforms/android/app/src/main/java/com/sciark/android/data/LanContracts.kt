package com.sciark.android.data

import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.jsonObject

/**
 * M4.3 局域网协作的常量与 wire DTO。
 *
 * 契约来源：`protocol/native-core-v1.md` 的
 * “M4.3 additions (LAN collaboration records, contract still 1)”。
 *
 * 边界（必须与 UI 文案一致）：
 * - 共享内核只保存**非机密**记录（设备身份、账号标签、邀请哈希、授权、审计）；
 * - 配对密钥只进 Android Keystore（见 [LanSecretVault]），绝不写 prefs/日志；
 * - Android 只发现、加入、读摘要；托管、生成邀请、转让所有权是桌面端专属。
 */
object LanContract {
    /** 发现报文协议标记；不是 M1 之前的旧版 `sciark-lan-v1`。 */
    const val PROTO = "sciark-lan@1"

    /** 发现报文里的应用名。 */
    const val APP_NAME = "SciArk"

    /** UDP 发现端口。 */
    const val DISCOVERY_PORT = 47899

    /** 广播间隔（契约：每 3 秒）。 */
    const val BEACON_INTERVAL_MS = 3_000L

    /** 超过该时长没再收到公告即视为离线（契约：15 秒）。 */
    const val PEER_TTL_MS = 15_000L

    /** 单个公告报文上限，超过的一律丢弃。 */
    const val MAX_BEACON_BYTES = 1200

    /** 配对与记名读取的固定路径。 */
    const val PAIR_PATH = "/sciark-lan/v1/pair"
    const val SUMMARY_PATH = "/sciark-lan/v1/summary"

    /** 签名时间戳允许的偏移（秒）。 */
    const val TIMESTAMP_WINDOW_SECONDS = 300L

    /** 邀请码字母表：没有 I、O、0、1。 */
    const val CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"
    const val CODE_LENGTH = 8

    /** 授权角色；一个项目只有一个 owner，其余都是 participant。 */
    const val ROLE_OWNER = "owner"
    const val ROLE_PARTICIPANT = "participant"

    /** 契约未规定上限的客户端侧上限，防止异常报文撑爆界面。 */
    const val MAX_DISCOVERED_PEERS = 32
    const val MAX_RECENT_DRAFTS = 50

    val JOIN_CODE_PATTERN: Regex = Regex("^[$CODE_ALPHABET]{$CODE_LENGTH}$")

    /** 供 UI 显示的角色标签。 */
    fun roleLabel(role: String): String = when (role) {
        ROLE_OWNER -> "项目所有者"
        ROLE_PARTICIPANT -> "参与者"
        else -> role.ifBlank { "未知角色" }
    }
}

/** 内核 `lan.*` 共用的 JSON 配置：与 [CoreContract.json] 保持一致。 */
internal val LanJson: Json = Json {
    ignoreUnknownKeys = true
    encodeDefaults = true
    explicitNulls = false
}

// ── 身份与账号 ────────────────────────────────────────────────────────────────

@Serializable
data class LanDevice(
    val deviceId: String = "",
    val name: String = "",
    val createdAt: String = "",
    val updatedAt: String = "",
)

@Serializable
data class LanAccount(
    val email: String = "",
    val displayName: String = "",
    val updatedAt: String = "",
)

/** `lan.identity` 的 result。 */
@Serializable
data class LanIdentityResult(
    val device: LanDevice = LanDevice(),
    val account: LanAccount? = null,
)

@Serializable
data class LanSaveIdentityParams(val name: String)

@Serializable
data class LanDeviceResult(val device: LanDevice = LanDevice())

@Serializable
data class LanSaveAccountParams(
    val email: String,
    val displayName: String = "",
)

@Serializable
data class LanAccountResult(val account: LanAccount? = null)

// ── 邀请（桌面端专属；Android 只保留 DTO 与仓库方法以对齐契约） ───────────────

@Serializable
data class LanInvite(
    val inviteId: String = "",
    val projectId: String = "",
    val role: String = LanContract.ROLE_PARTICIPANT,
    val code: String = "",
    val expiresAt: String = "",
)

@Serializable
data class LanCreateInviteParams(
    val projectId: String,
    val role: String = LanContract.ROLE_PARTICIPANT,
    val ttlMinutes: Int = 10,
)

@Serializable
data class LanInviteResult(val invite: LanInvite = LanInvite())

/** `lan.redeemInvite` 的 peer 描述；account 与内核的 account 形状一致。 */
@Serializable
data class LanRedeemPeer(
    val deviceId: String,
    val name: String,
    val account: LanPeerAccount? = null,
)

@Serializable
data class LanPeerAccount(
    val email: String = "",
    val displayName: String = "",
)

@Serializable
data class LanRedeemInviteParams(
    val inviteId: String,
    val code: String,
    val peer: LanRedeemPeer,
)

// ── 授权（本地记录） ──────────────────────────────────────────────────────────

/**
 * `lan.grants` 里的一条授权记录。
 *
 * 主机侧 `deviceId` 是被授权的设备；访客侧是主机设备。二者都只是“关系的另一端”。
 */
@Serializable
data class LanGrant(
    val grantId: String = "",
    val projectId: String = "",
    val projectTitle: String = "",
    val role: String = LanContract.ROLE_PARTICIPANT,
    val deviceId: String = "",
    val deviceName: String = "",
    val accountEmail: String? = null,
    val createdAt: String = "",
    val revokedAt: String? = null,
    val lastSeenAt: String? = null,
) {
    val revoked: Boolean get() = !revokedAt.isNullOrBlank()
    val roleLabel: String get() = LanContract.roleLabel(role)
}

/** 访客加入成功后写回本机的授权摘要（`lan.importGrant`）。 */
@Serializable
data class LanGrantImport(
    val grantId: String,
    val projectId: String,
    val role: String = LanContract.ROLE_PARTICIPANT,
    val hostDeviceId: String = "",
    val hostName: String = "",
    val peerEmail: String? = null,
)

@Serializable
data class LanImportGrantParams(
    val projectId: String,
    val projectTitle: String,
    val grant: LanGrantImport,
)

@Serializable
data class LanGrantResult(val grant: LanGrant = LanGrant())

@Serializable
data class LanRedeemInviteResult(
    val grant: LanGrant = LanGrant(),
    val projectId: String = "",
    val projectTitle: String = "",
)

@Serializable
data class LanGrantsParams(val projectId: String? = null)

@Serializable
data class LanGrantsResult(val grants: List<LanGrant> = emptyList())

@Serializable
data class LanRevokeGrantParams(
    val projectId: String,
    val grantId: String,
)

/** 转让是桌面端能力；Android 不调用，但契约 DTO 保留以便对齐。 */
@Serializable
data class LanTransferOwnershipParams(
    val projectId: String,
    val toGrantId: String,
    val actorDeviceId: String,
)

@Serializable
data class LanTransferOwnershipResult(
    val ownerGrantId: String = "",
    val previousOwnerGrantId: String = "",
)

// ── 审计 ──────────────────────────────────────────────────────────────────────

@Serializable
data class LanAuditParams(
    val projectId: String? = null,
    val limit: Int = 50,
)

/**
 * 审计事件。
 *
 * [detail] 保持为 [JsonElement]：契约只写了字段名，没有限定是字符串还是对象，
 * 两种形状都能安全解析；展示时用 [detailText]。
 */
@Serializable
data class LanAuditEvent(
    val eventId: String = "",
    val at: String = "",
    val event: String = "",
    val projectId: String = "",
    val deviceId: String = "",
    val detail: JsonElement? = null,
) {
    val detailText: String get() = detail?.toString()?.trim('"') ?: ""

    val eventLabel: String get() = when (event) {
        "invite.created" -> "生成了邀请码"
        "invite.redeemed" -> "邀请码被兑换"
        "grant.imported" -> "导入了授权"
        "grant.revoked" -> "撤销了授权"
        "ownership.transferred" -> "转让了所有权"
        else -> event.ifBlank { "未知事件" }
    }
}

@Serializable
data class LanAuditResult(val events: List<LanAuditEvent> = emptyList())

// ── 发现报文 ──────────────────────────────────────────────────────────────────

/**
 * UDP 公告。字段名即 wire 名字，全部由 [LanBeaconCodec] 严格校验。
 *
 * `pairPort = 0` 表示该设备不托管（Android 端永远不会成为主机），桌面端可以据此忽略。
 */
@Serializable
data class LanBeacon(
    val proto: String = LanContract.PROTO,
    val deviceId: String = "",
    val name: String = "",
    val account: String? = null,
    val app: String = LanContract.APP_NAME,
    val version: String = "",
    val pairPort: Int = 0,
    val projectCount: Int = 0,
)

// ── 配对（明文 HTTP，契约既定边界） ───────────────────────────────────────────

@Serializable
data class LanPairDevice(
    val deviceId: String,
    val name: String,
)

@Serializable
data class LanPairAccount(
    val email: String = "",
    val displayName: String = "",
)

@Serializable
data class LanPairRequest(
    val code: String,
    val device: LanPairDevice,
    val account: LanPairAccount? = null,
)

@Serializable
data class LanHostDevice(
    val deviceId: String = "",
    val name: String = "",
)

@Serializable
data class LanPairResponse(
    val grantId: String = "",
    val projectId: String = "",
    val projectTitle: String = "",
    val role: String = LanContract.ROLE_PARTICIPANT,
    val hostDevice: LanHostDevice = LanHostDevice(),
    val secret: String = "",
)

// ── 只读摘要 ──────────────────────────────────────────────────────────────────

@Serializable
data class LanSummaryProject(
    val id: String = "",
    val title: String = "",
    val updatedAt: String = "",
)

@Serializable
data class LanSummaryCounts(
    val papers: Int = 0,
    val drafts: Int = 0,
    val annotations: Int = 0,
    val jobs: Int = 0,
)

@Serializable
data class LanRecentDraft(
    val title: String = "",
    val updatedAt: String = "",
)

@Serializable
data class LanSummary(
    val project: LanSummaryProject = LanSummaryProject(),
    val counts: LanSummaryCounts = LanSummaryCounts(),
    val recentDrafts: List<LanRecentDraft> = emptyList(),
)

/** 11 个 `lan.*` 方法的参数构造器；与 [CoreContract] 的私有参数构造保持同一形状。 */
internal object LanParams {

    val empty: JsonObject = JsonObject(emptyMap())

    fun saveIdentity(name: String): JsonObject =
        LanJson.encodeToJsonElement(LanSaveIdentityParams.serializer(), LanSaveIdentityParams(name = name.trim())).jsonObject

    fun saveAccount(email: String, displayName: String): JsonObject = LanJson.encodeToJsonElement(
        LanSaveAccountParams.serializer(),
        LanSaveAccountParams(email = email.trim(), displayName = displayName.trim()),
    ).jsonObject

    fun createInvite(projectId: String, role: String, ttlMinutes: Int): JsonObject = LanJson.encodeToJsonElement(
        LanCreateInviteParams.serializer(),
        LanCreateInviteParams(projectId = projectId.trim(), role = role.trim(), ttlMinutes = ttlMinutes),
    ).jsonObject

    fun redeemInvite(inviteId: String, code: String, peer: LanRedeemPeer): JsonObject = LanJson.encodeToJsonElement(
        LanRedeemInviteParams.serializer(),
        LanRedeemInviteParams(inviteId = inviteId.trim(), code = code.trim(), peer = peer),
    ).jsonObject

    fun importGrant(params: LanImportGrantParams): JsonObject =
        LanJson.encodeToJsonElement(LanImportGrantParams.serializer(), params).jsonObject

    fun grants(projectId: String?): JsonObject {
        val normalized = projectId?.trim()?.takeIf { it.isNotEmpty() }
        return if (normalized == null) empty else LanJson.encodeToJsonElement(
            LanGrantsParams.serializer(),
            LanGrantsParams(projectId = normalized),
        ).jsonObject
    }

    fun revokeGrant(projectId: String, grantId: String): JsonObject = LanJson.encodeToJsonElement(
        LanRevokeGrantParams.serializer(),
        LanRevokeGrantParams(projectId = projectId.trim(), grantId = grantId.trim()),
    ).jsonObject

    fun transferOwnership(projectId: String, toGrantId: String, actorDeviceId: String): JsonObject =
        LanJson.encodeToJsonElement(
            LanTransferOwnershipParams.serializer(),
            LanTransferOwnershipParams(
                projectId = projectId.trim(),
                toGrantId = toGrantId.trim(),
                actorDeviceId = actorDeviceId.trim(),
            ),
        ).jsonObject

    fun audit(projectId: String?, limit: Int): JsonObject {
        val normalized = projectId?.trim()?.takeIf { it.isNotEmpty() }
        val clamped = limit.coerceIn(1, 200)
        return LanJson.encodeToJsonElement(
            LanAuditParams.serializer(),
            LanAuditParams(projectId = normalized, limit = clamped),
        ).jsonObject
    }
}
