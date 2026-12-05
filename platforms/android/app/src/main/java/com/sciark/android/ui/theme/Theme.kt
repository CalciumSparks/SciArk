package com.sciark.android.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp

// 只提供浅色主题：迁移阶段与 SciArk 的暖纸/深墨视觉保持一致。
private val SciArkLightColors = lightColorScheme(
    primary = Pine,
    onPrimary = PaperWhite,
    primaryContainer = PineSoft,
    onPrimaryContainer = PineDeep,
    inversePrimary = SignalDark,
    secondary = Gold,
    onSecondary = PaperWhite,
    secondaryContainer = GoldSoft,
    onSecondaryContainer = Ink,
    tertiary = Sky,
    onTertiary = PaperWhite,
    tertiaryContainer = SkySoft,
    onTertiaryContainer = SkyDeep,
    background = Paper,
    onBackground = Ink,
    surface = PaperRaised,
    onSurface = Ink,
    surfaceVariant = PaperDeep,
    onSurfaceVariant = InkFaint,
    surfaceTint = Pine,
    surfaceBright = PaperWhite,
    surfaceDim = PaperDeep,
    surfaceContainerLowest = PaperWhite,
    surfaceContainerLow = PaperRaised,
    surfaceContainer = Paper,
    surfaceContainerHigh = PaperWarm,
    surfaceContainerHighest = PaperDeep,
    inverseSurface = Ink,
    inverseOnSurface = Paper,
    error = Rust,
    onError = PaperWhite,
    errorContainer = RustSoft,
    onErrorContainer = RustDeep,
    outline = LineStrong,
    outlineVariant = LineSoft,
    scrim = Ink,
)

// 比 Material 默认更克制的圆角：卡片 8–12dp，接近 legacy desktop 端的 --radius。
private val SciArkShapes = Shapes(
    extraSmall = RoundedCornerShape(3.dp),
    small = RoundedCornerShape(5.dp),
    medium = RoundedCornerShape(8.dp),
    large = RoundedCornerShape(12.dp),
    extraLarge = RoundedCornerShape(18.dp),
)

@Composable
fun SciArkTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = SciArkLightColors,
        typography = SciArkTypography,
        shapes = SciArkShapes,
        content = content,
    )
}
