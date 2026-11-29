package com.sciark.android.data

/**
 * 配对：POST 到主机 `pairPort`，成功后再把授权写进共享内核，最后才保存密钥与地址。
 *
 * 顺序是刻意的：邀请码是一次性的，本机没有可用的密钥保管时绝不发起请求；
 * 内核拒绝导入时也不保存 secret，避免出现“有密钥但没有授权记录”的半配对状态。
 */
class LanPairingService(
    private val client: LanPeerClient = LanPeerClient(),
    private val vault: LanSecretStore,
    private val pairs: LanPairStore,
    private val importGrant: (LanImportGrantParams) -> LanGrant,
    private val clockText: () -> String = { isoNow() },
) {

    fun pair(
        peer: LanPeer,
        rawCode: String,
        identity: LanLocalIdentity,
        account: LanPairAccount? = identity.toPairAccount(),
    ): LanPairing {
        if (!peer.canHost) throw LanPeerException("“${peer.name}”没有开启配对端口，无法加入。")
        if (identity.deviceId.isBlank()) throw LanPeerException("本机设备标识为空，请先打开一次协作页或检查共享内核。")
        if (identity.name.isBlank()) throw LanPeerException("设备名称为空，请先在协作页填写设备名。")
        if (!vault.available) throw LanPeerException("配对密钥无法保存：${vault.unavailableReason}")

        // 先在本地校验邀请码格式，避免无效请求消耗主机的一次性邀请码。
        LanJoinCodes.normalize(rawCode) ?: throw LanPeerException(
            "邀请码应为 ${LanContract.CODE_LENGTH} 位（不含 I、O、0、1），请检查后重试。",
        )

        val result = client.pair(
            host = peer.host,
            port = peer.pairPort,
            rawCode = rawCode,
            deviceId = identity.deviceId,
            name = identity.name,
            account = account,
        )
        val response = result.response

        val imported = try {
            importGrant(
                LanImportGrantParams(
                    projectId = response.projectId,
                    projectTitle = response.projectTitle.ifBlank { "未命名项目" },
                    grant = LanGrantImport(
                        grantId = response.grantId,
                        projectId = response.projectId,
                        role = response.role.ifBlank { LanContract.ROLE_PARTICIPANT },
                        hostDeviceId = response.hostDevice.deviceId,
                        hostName = response.hostDevice.name,
                        peerEmail = null,
                    ),
                ),
            )
        } catch (error: CoreException) {
            throw LanPeerException(
                "主机已接受配对，但共享内核拒绝导入授权：${error.message}（${error.code}）。" +
                    "共享内核需要 0.14.0 的 lan.* 支持，升级后再试；邀请码可能已在主机侧用掉，请在桌面端重新生成。",
                error,
            )
        } catch (error: LanPeerException) {
            throw error
        } catch (error: Exception) {
            throw LanPeerException(
                "主机已接受配对，但本机导入授权失败：${error.message ?: error.javaClass.simpleName}。" +
                    "邀请码可能已在主机侧用掉，请在桌面端重新生成。",
                error,
            )
        }
        if (imported.grantId.isNotBlank() && imported.grantId != response.grantId) {
            throw LanPeerException("共享内核返回的 grantId 与主机不一致，已放弃保存这条配对。")
        }

        val pairing = LanPairing(
            grantId = response.grantId,
            projectId = response.projectId,
            projectTitle = imported.projectTitle.ifBlank { response.projectTitle },
            role = imported.role.ifBlank { response.role },
            host = peer.host,
            pairPort = peer.pairPort,
            hostDeviceId = response.hostDevice.deviceId,
            hostName = response.hostDevice.name,
            peerDeviceId = identity.deviceId,
            accountEmail = identity.accountEmail.takeIf { it.isNotBlank() },
            pairedAt = clockText(),
        )
        try {
            vault.save(pairing.grantId, result.secret)
        } catch (error: LanVaultException) {
            throw LanPeerException("配对已被主机接受，但本机保存密钥失败：${error.message}。请在桌面端撤销这条授权后重试。", error)
        }
        try {
            pairs.save(pairing)
        } catch (error: Exception) {
            vault.delete(pairing.grantId)
            throw LanPeerException("配对已被主机接受，但本机保存连接信息失败：${error.message ?: error.javaClass.simpleName}。", error)
        }
        return pairing
    }
}

/**
 * 只读摘要：从本机配对记录取地址与项目，从 Keystore 取密钥，签 GET 请求。
 * 不写主机、不拉文件、不碰批注正文。
 */
class LanSummaryService(
    private val client: LanPeerClient = LanPeerClient(),
    private val vault: LanSecretStore,
    private val pairs: LanPairStore,
    private val clockText: () -> String = { isoNow() },
) {

    fun load(grantId: String): LanSummary {
        val pairing = pairs.find(grantId)
            ?: throw LanPeerException("本机没有保存这条授权的局域网地址，请在协作页重新加入。")
        if (pairing.host.isBlank() || pairing.pairPort !in 1..65535) {
            throw LanPeerException("这条授权没有可用的主机地址，请在协作页重新加入。")
        }
        val secret = vault.load(pairing.grantId)
        val summary = client.readSummary(
            host = pairing.host,
            port = pairing.pairPort,
            grantId = pairing.grantId,
            secret = secret,
            projectId = pairing.projectId,
        )
        pairs.markRead(pairing.grantId, clockText())
        return summary
    }
}

/** 本地授权 + 本机连接信息的合成视图，UI 只读。 */
data class LanGrantView(
    val grant: LanGrant,
    val pairing: LanPairing?,
    val secretAvailable: Boolean,
) {
    val revoked: Boolean get() = grant.revoked
    val canReadSummary: Boolean get() = !revoked && pairing != null && secretAvailable
    val hostLabel: String get() = pairing?.hostLabel ?: grant.deviceName.ifBlank { "未知主机" }
    val roleLabel: String get() = LanContract.roleLabel(grant.role)
    val statusLabel: String get() = if (revoked) "已撤销" else "可读取"
}

private fun LanLocalIdentity.toPairAccount(): LanPairAccount? =
    if (accountEmail.isBlank()) null else LanPairAccount(email = accountEmail, displayName = accountDisplayName)
