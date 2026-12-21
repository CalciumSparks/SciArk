package com.sciark.android.ui.theme

import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.unit.dp

// Meridian 浅色主题。色彩语义与 Windows 端 Styles/Theme.xaml 一一对应；
// 不作「主色 + 荧光高亮」的双强调，而是 Primary（操作/导航）、Beacon（注意力）、
// Iris（AI）、Ember（错误/破坏）、Moss（成功）各司其职。
private val SciArkLightColors = lightColorScheme(
    primary = Primary,
    onPrimary = SurfaceRaised,
    primaryContainer = PrimarySoft,
    onPrimaryContainer = PrimaryDeep,
    inversePrimary = Beacon,
    secondary = Iris,
    onSecondary = SurfaceRaised,
    secondaryContainer = IrisSoft,
    onSecondaryContainer = IrisDeep,
    tertiary = BeaconDeep,
    onTertiary = SurfaceRaised,
    tertiaryContainer = BeaconSoft,
    onTertiaryContainer = BeaconDeep,
    background = Canvas,
    onBackground = Ink,
    surface = Surface,
    onSurface = Ink,
    surfaceVariant = SurfaceSunk,
    onSurfaceVariant = InkFaint,
    surfaceTint = Primary,
    surfaceBright = SurfaceRaised,
    surfaceDim = SurfaceSunk,
    surfaceContainerLowest = SurfaceRaised,
    surfaceContainerLow = Surface,
    surfaceContainer = Canvas,
    surfaceContainerHigh = SurfaceAlt,
    surfaceContainerHighest = SurfaceSunk,
    inverseSurface = Ink,
    inverseOnSurface = Surface,
    error = Ember,
    onError = SurfaceRaised,
    errorContainer = EmberSoft,
    onErrorContainer = EmberDeep,
    outline = LineStrong,
    outlineVariant = LineSoft,
    scrim = Scrim,
)

// 克制的圆角：卡片 14dp、按钮 10dp、小标签 6dp。
private val SciArkShapes = Shapes(
    extraSmall = RoundedCornerShape(4.dp),
    small = RoundedCornerShape(6.dp),
    medium = RoundedCornerShape(10.dp),
    large = RoundedCornerShape(14.dp),
    extraLarge = RoundedCornerShape(20.dp),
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
