package com.sciark.android.data

import android.content.Context
import android.webkit.CookieManager
import android.webkit.WebStorage

/**
 * M2.3.0 本机会话存储：只存 [CampusSessionRecord] 的四个字段（state/origin/sourceId/lastCheckedAt）。
 *
 * - 写入前再过一次 [CampusSessionCodec.sanitize]，坏数据不会落盘。
 * - 读到无法解析的记录时直接删除，按「未登录」重新开始。
 * - 不保存、不读取任何 Cookie / 令牌 / 密码；WebView 的 Cookie 由系统 WebView 管理，
 *   「退出并清除」通过 [CampusWebSession.clear] 一并清理。
 */
class CampusSessionStore(context: Context?) {
    private val prefs = context?.applicationContext
        ?.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)

    /** 测试/无 Context 场景下 store 为空，此时会话只存在内存里。 */
    val persists: Boolean get() = prefs != null

    fun load(): CampusSessionRecord {
        val store = prefs ?: return CampusSessionRecord()
        val raw = store.getString(KEY_SESSION, null) ?: return CampusSessionRecord()
        val decoded = CampusSessionCodec.decode(raw)
        if (decoded == null) {
            store.edit().remove(KEY_SESSION).commit()
            return CampusSessionRecord()
        }
        return decoded
    }

    fun save(record: CampusSessionRecord): CampusSessionRecord {
        val safe = CampusSessionCodec.sanitize(record)
        val store = prefs ?: return safe
        @Suppress("ApplySharedPref")
        val ok = store.edit().putString(KEY_SESSION, CampusSessionCodec.encode(safe)).commit()
        // 写盘失败时不要让界面显示“已记录”：调用方会用返回值更新状态。
        return if (ok) safe else CampusSessionRecord()
    }

    fun clear() {
        prefs?.edit()?.remove(KEY_SESSION)?.commit()
    }

    companion object {
        const val PREFS_NAME: String = "campus_session"
        const val KEY_SESSION: String = "campus.session.v1"
    }
}

/** WebView 侧的会话清理：Cookie + WebStorage（不含 HTTP 缓存/文件，避免误删已导入文献）。 */
object CampusWebSession {
    fun clear() {
        val cookies = CookieManager.getInstance()
        cookies.removeAllCookies { cookies.flush() }
        cookies.flush()
        runCatching { WebStorage.getInstance().deleteAllData() }
    }
}
