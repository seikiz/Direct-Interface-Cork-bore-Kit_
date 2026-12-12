// 生成物：由 dick-cli gen 从 design/tokens.json 生成，别手改。
package com.dick.app

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

data class DickPalette(
    val bg: Color,
    val surface: Color,
    val surface2: Color,
    val border: Color,
    val borderStrong: Color,
    val text: Color,
    val textSub: Color,
    val textDim: Color,
    val accent: Color,
    val accentText: Color,
    val danger: Color,
    val warn: Color,
    val ok: Color,
    val focusRing: Color,
    val scrim: Color,
    val scrimSoft: Color,
    val stage: Color,
    val stageLine: Color,
    val onIdentity: Color
)

data class DickAccent(val key: String, val name: String, val dark: Color, val light: Color)
enum class DickThemeMode { System, Dark, Light, Oled }
val LocalDickPalette = staticCompositionLocalOf { DickTokens.dark }

object DickTokens {
    val dark = DickPalette(
        bg = Color(0xFF0F1115),
        surface = Color(0xFF14161C),
        surface2 = Color(0xFF1A1E26),
        border = Color(0xFF5C6478),
        borderStrong = Color(0xFF7B8598),
        text = Color(0xFFE5E7EB),
        textSub = Color(0xFF94A3B8),
        textDim = Color(0xFF7C8598),
        accent = Color(0xFF60A5FA),
        accentText = Color(0xFF0B1220),
        danger = Color(0xFFF87171),
        warn = Color(0xFFF59E0B),
        ok = Color(0xFF4ADE80),
        focusRing = Color(0xFF93C5FD),
        scrim = Color(0xCC0A0C10),
        scrimSoft = Color(0x99000000),
        stage = Color(0xFF111111),
        stageLine = Color(0xFFFFFFFF),
        onIdentity = Color(0xFF0B1220),
    )
    val light = DickPalette(
        bg = Color(0xFFF5F6F8),
        surface = Color(0xFFFFFFFF),
        surface2 = Color(0xFFFFFFFF),
        border = Color(0xFF8A9199),
        borderStrong = Color(0xFF6B7280),
        text = Color(0xFF1F2937),
        textSub = Color(0xFF656C79),
        textDim = Color(0xFF7F8792),
        accent = Color(0xFF2563EB),
        accentText = Color(0xFFFFFFFF),
        danger = Color(0xFFCF2222),
        warn = Color(0xFFB45309),
        ok = Color(0xFF15803D),
        focusRing = Color(0xFF1D4ED8),
        scrim = Color(0xCC0A0C10),
        scrimSoft = Color(0x99000000),
        stage = Color(0xFF111111),
        stageLine = Color(0xFFFFFFFF),
        onIdentity = Color(0xFF0B1220),
    )
    val oled = DickPalette(
        bg = Color(0xFF000000),
        surface = Color(0xFF0A0A0C),
        surface2 = Color(0xFF101014),
        border = Color(0xFF5C6478),
        borderStrong = Color(0xFF7B8598),
        text = Color(0xFFE5E7EB),
        textSub = Color(0xFF94A3B8),
        textDim = Color(0xFF7C8598),
        accent = Color(0xFF60A5FA),
        accentText = Color(0xFF0B1220),
        danger = Color(0xFFF87171),
        warn = Color(0xFFF59E0B),
        ok = Color(0xFF4ADE80),
        focusRing = Color(0xFF93C5FD),
        scrim = Color(0xCC0A0C10),
        scrimSoft = Color(0x99000000),
        stage = Color(0xFF111111),
        stageLine = Color(0xFFFFFFFF),
        onIdentity = Color(0xFF0B1220),
    )
    val accents: List<DickAccent> = listOf(
        DickAccent("blue", "蓝", Color(0xFF60A5FA), Color(0xFF2563EB)),
        DickAccent("green", "绿", Color(0xFF4ADE80), Color(0xFF15803D)),
        DickAccent("purple", "紫", Color(0xFFA78BFA), Color(0xFF6D28D9)),
        DickAccent("pink", "粉", Color(0xFFF472B6), Color(0xFFBE185D)),
    )
    val radiusSm: Dp = 6.dp
    val radiusMd: Dp = 12.dp
    val radiusLg: Dp = 14.dp
    val iconSm: Dp = 12.dp
    val iconMd: Dp = 16.dp
    val iconLg: Dp = 20.dp
    val space1: Dp = 2.dp
    val space2: Dp = 4.dp
    val space3: Dp = 6.dp
    val space4: Dp = 8.dp
    val space6: Dp = 16.dp
    val fontXs: TextUnit = 11.sp
    val fontSm: TextUnit = 12.sp
    val fontMd: TextUnit = 13.sp
    val fontLg: TextUnit = 15.sp
    val lhTight: Float = 1.3f
    val lhLoose: Float = 1.8f
}

fun dickPalette(mode: DickThemeMode, systemDark: Boolean): DickPalette = when (mode) {
    DickThemeMode.Dark -> DickTokens.dark
    DickThemeMode.Light -> DickTokens.light
    DickThemeMode.Oled -> DickTokens.oled
    DickThemeMode.System -> if (systemDark) DickTokens.dark else DickTokens.light
}

fun dickIsLight(mode: DickThemeMode, systemDark: Boolean): Boolean = when (mode) {
    DickThemeMode.Light -> true
    DickThemeMode.Dark, DickThemeMode.Oled -> false
    DickThemeMode.System -> !systemDark
}

fun accentFor(idx: Int, light: Boolean): Color {
    val a = DickTokens.accents[idx.coerceIn(0, DickTokens.accents.size - 1)]
    return if (light) a.light else a.dark
}

@Composable
fun DickTheme(mode: DickThemeMode = DickThemeMode.System, accentIdx: Int = 0, content: @Composable () -> Unit) {
    val systemDark = isSystemInDarkTheme()
    val pal = dickPalette(mode, systemDark)
    val light = dickIsLight(mode, systemDark)
    val acc = accentFor(accentIdx, light)
    val scheme = if (light) lightColorScheme(primary = acc, onPrimary = Color.White, background = pal.bg, onBackground = pal.text, surface = pal.surface, onSurface = pal.text, surfaceVariant = pal.surface2, onSurfaceVariant = pal.textSub, error = pal.danger, outline = pal.border) else darkColorScheme(primary = acc, onPrimary = Color.White, background = pal.bg, onBackground = pal.text, surface = pal.surface, onSurface = pal.text, surfaceVariant = pal.surface2, onSurfaceVariant = pal.textSub, error = pal.danger, outline = pal.border)
    CompositionLocalProvider(LocalDickPalette provides pal, LocalContentColor provides pal.text) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
