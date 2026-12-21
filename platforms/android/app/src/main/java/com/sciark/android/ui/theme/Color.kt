package com.sciark.android.ui.theme

import androidx.compose.ui.graphics.Color

// SciArk「Meridian · 子午线」浅色色板。规格见 docs/design/UI-REDESIGN.md。
// 新代码使用语义名（Canvas / Surface / Primary / Beacon / Iris / Ember / Moss）；
// 底部保留 0.22 及以前的 token 名作为别名，使既有页面与外层组件随主题一起换肤。

// ── Surfaces ────────────────────────────────────────────────────────────────────
val Canvas = Color(0xFFF1F0EA)
val Surface = Color(0xFFFAF9F5)
val SurfaceRaised = Color(0xFFFFFFFF)
val SurfaceSunk = Color(0xFFE8E6DE)
val SurfaceAlt = Color(0xFFEDEBE3)

// ── Text ────────────────────────────────────────────────────────────────────────
val Ink = Color(0xFF111C24)
val InkSoft = Color(0xFF2F3D46)
val InkFaint = Color(0xFF46565F)
val Muted = Color(0xFF5A6971)

// ── Lines ───────────────────────────────────────────────────────────────────────
val Line = Color(0xFFD5D2C7)
val LineSoft = Color(0xFFE3E0D6)
val LineStrong = Color(0xFFB8B4A6)

// ── Primary: Meridian Navy ──────────────────────────────────────────────────────
val Primary = Color(0xFF1B4D63)
val PrimaryDeep = Color(0xFF0F3444)
val PrimaryBright = Color(0xFF2C6C87)
val PrimarySoft = Color(0xFFDBEAF0)
val PrimarySoftStrong = Color(0xFFC4DDE7)

// ── Ember: errors, destructive actions, conflicts ───────────────────────────────
val Ember = Color(0xFFB8492A)
val EmberDeep = Color(0xFF8A341A)
val EmberSoft = Color(0xFFF7E4DB)

// ── Beacon: attention signals (current step, evidence marks) ────────────────────
val Beacon = Color(0xFFE8B23C)
val BeaconDeep = Color(0xFF805B10)
val BeaconSoft = Color(0xFFFBF1D6)

// ── Iris: AI copilot and AI suggestions ─────────────────────────────────────────
val Iris = Color(0xFF5B54A3)
val IrisDeep = Color(0xFF3C3778)
val IrisSoft = Color(0xFFEAE8F7)

// ── Moss: success, active evidence, verified citations ──────────────────────────
val Moss = Color(0xFF2F7350)
val MossSoft = Color(0xFFDFEFE6)

// ── Supporting tones ────────────────────────────────────────────────────────────
val Gold = Color(0xFF9A732D)
val GoldDeep = Color(0xFF7A5B24)
val GoldSoft = Color(0xFFF4EBD9)

val Sky = Color(0xFF3F7C94)
val SkySoft = Color(0xFFE1EEF3)
val SkyDeep = Color(0xFF1F4554)

val Scrim = Color(0xB3101C24)

// ── 0.22 compatibility aliases ──────────────────────────────────────────────────
val Paper = Canvas
val PaperRaised = Surface
val PaperDeep = SurfaceSunk
val PaperWarm = SurfaceAlt
val PaperWhite = SurfaceRaised

val Pine = Primary
val PineDeep = PrimaryDeep
val PineSoft = PrimarySoft

val Rust = Ember
val RustSoft = EmberSoft
val RustDeep = EmberDeep

val Signal = Beacon
val SignalDark = BeaconDeep
val SignalSoft = BeaconSoft
