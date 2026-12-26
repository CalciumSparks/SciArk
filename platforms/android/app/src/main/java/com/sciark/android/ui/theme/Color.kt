package com.sciark.android.ui.theme

import androidx.compose.ui.graphics.Color

// SciArk「Meridian Studio 3.0 · 子午线」现代科研工作室浅色色板。
// 新代码使用语义名（Canvas / Surface / Primary / Beacon / Iris / Ember / Moss）；
// 底部保留 0.22 及以前的 token 名作为别名，使既有页面与外层组件随主题一起换肤。

// ── Surfaces ────────────────────────────────────────────────────────────────────
val Canvas = Color(0xFFF8FAFC)
val Surface = Color(0xFFF1F5F9)
val SurfaceRaised = Color(0xFFFFFFFF)
val SurfaceSunk = Color(0xFFE2E8F0)
val SurfaceAlt = Color(0xFFEEF2F6)

// ── Text ────────────────────────────────────────────────────────────────────────
val Ink = Color(0xFF0F172A)
val InkSoft = Color(0xFF334155)
val InkFaint = Color(0xFF475569)
val Muted = Color(0xFF64748B)

// ── Lines ───────────────────────────────────────────────────────────────────────
val Line = Color(0xFFCBD5E1)
val LineSoft = Color(0xFFE2E8F0)
val LineStrong = Color(0xFF94A3B8)

// ── Primary: Scientific Teal ────────────────────────────────────────────────────
val Primary = Color(0xFF0D9488)
val PrimaryDeep = Color(0xFF0F766E)
val PrimaryBright = Color(0xFF14B8A6)
val PrimarySoft = Color(0xFFCCFBF1)
val PrimarySoftStrong = Color(0xFF99F6E4)

// ── Ember: errors, destructive actions, conflicts ───────────────────────────────
val Ember = Color(0xFFDC2626)
val EmberDeep = Color(0xFF991B1B)
val EmberSoft = Color(0xFFFEE2E2)

// ── Beacon: attention signals (current step, evidence marks) ────────────────────
val Beacon = Color(0xFFD97706)
val BeaconDeep = Color(0xFF92400E)
val BeaconSoft = Color(0xFFFEF3C7)

// ── Iris: AI copilot and AI suggestions ─────────────────────────────────────────
val Iris = Color(0xFF6366F1)
val IrisDeep = Color(0xFF4338CA)
val IrisSoft = Color(0xFFE0E7FF)

// ── Moss: success, active evidence, verified citations ──────────────────────────
val Moss = Color(0xFF059669)
val MossSoft = Color(0xFFD1FAE5)

// ── Supporting tones ────────────────────────────────────────────────────────────
val Gold = Color(0xFFB45309)
val GoldDeep = Color(0xFF78350F)
val GoldSoft = Color(0xFFFEF3C7)

val Sky = Color(0xFF0284C7)
val SkySoft = Color(0xFFE0F2FE)
val SkyDeep = Color(0xFF075985)

val Scrim = Color(0xB30F172A)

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
