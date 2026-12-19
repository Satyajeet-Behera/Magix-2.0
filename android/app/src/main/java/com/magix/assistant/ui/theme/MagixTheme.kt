package com.magix.assistant.ui.theme

import android.os.Build
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

// J.A.R.V.I.S. HUD Palette
val MagixNavy = Color(0xFF060B18)
val MagixNavySurface = Color(0xFF0C1426)
val MagixNavyElevated = Color(0xFF13203B)
val MagixHudBorder = Color(0xFF1E3A5F)
val MagixCyan = Color(0xFF00E5FF)
val MagixCobalt = Color(0xFF1E88E5)
val MagixIceText = Color(0xFFE6F4FF)
val MagixMutedText = Color(0xFF8BA3C7)

val MagixDanger = Color(0xFFEF4444)
val MagixWarning = Color(0xFFF59E0B)
val MagixSuccess = Color(0xFF10B981)

private val DarkColorScheme = darkColorScheme(
    primary = MagixCyan,
    onPrimary = MagixNavy,
    primaryContainer = Color(0xFF0A2E4D),
    onPrimaryContainer = MagixCyan,
    secondary = MagixCobalt,
    onSecondary = Color.White,
    secondaryContainer = Color(0xFF102A4C),
    onSecondaryContainer = Color(0xFF90CAF9),
    error = MagixDanger,
    onError = Color.White,
    errorContainer = Color(0xFF450A0A),
    onErrorContainer = Color(0xFFFECACA),
    background = MagixNavy,
    onBackground = MagixIceText,
    surface = MagixNavySurface,
    onSurface = MagixIceText,
    surfaceVariant = MagixNavyElevated,
    onSurfaceVariant = MagixMutedText,
    outline = MagixHudBorder,
)

private val LightColorScheme = lightColorScheme(
    primary = MagixCobalt,
    onPrimary = Color.White,
    primaryContainer = Color(0xFFD6EEFF),
    onPrimaryContainer = Color(0xFF062544),
    secondary = Color(0xFF0097A7),
    onSecondary = Color.White,
    secondaryContainer = Color(0xFFE0F7FA),
    onSecondaryContainer = Color(0xFF00363D),
    error = MagixDanger,
    onError = Color.White,
    errorContainer = Color(0xFFFEE2E2),
    onErrorContainer = Color(0xFF7F1D1D),
    background = Color(0xFFF4F8FC),
    onBackground = MagixNavy,
    surface = Color.White,
    onSurface = MagixNavy,
    surfaceVariant = Color(0xFFE8F1FA),
    onSurfaceVariant = Color(0xFF3E5675),
    outline = Color(0xFFB3CCE6),
)

private val MagixTypography = Typography(
    headlineSmall = TextStyle(
        fontSize = 22.sp,
        lineHeight = 28.sp,
        fontWeight = FontWeight.SemiBold,
        letterSpacing = 0.5.sp,
    ),
    titleMedium = TextStyle(
        fontSize = 16.sp,
        lineHeight = 22.sp,
        fontWeight = FontWeight.SemiBold,
    ),
    titleSmall = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
        fontWeight = FontWeight.Medium,
    ),
    bodyMedium = TextStyle(
        fontSize = 14.sp,
        lineHeight = 20.sp,
    ),
    bodySmall = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
    ),
    labelMedium = TextStyle(
        fontSize = 12.sp,
        lineHeight = 16.sp,
        fontWeight = FontWeight.Medium,
    ),
)

/**
 * Material 3 J.A.R.V.I.S.-inspired HUD theme for Magix Android.
 * Defaults to the dark obsidian/navy (#060B18) + electric cyan (#00E5FF) + cobalt (#1E88E5) palette.
 */
@Composable
fun MagixTheme(
    darkTheme: Boolean = true,
    dynamicColor: Boolean = false,
    content: @Composable () -> Unit,
) {
    val colorScheme = when {
        dynamicColor && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val context = LocalContext.current
            if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        darkTheme -> DarkColorScheme
        else -> LightColorScheme
    }

    MaterialTheme(
        colorScheme = colorScheme,
        typography = MagixTypography,
        content = content,
    )
}
