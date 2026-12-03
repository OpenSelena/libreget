package com.openselena.libreget.nativeapp.ui

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.openselena.libreget.nativeapp.QrCodeSvgParser
import java.net.URLDecoder
import java.util.Locale

@Immutable
data class ActivityActions(
    val requestNotificationsPermission: () -> Unit,
    val requestLegacyStoragePermission: () -> Unit,
    val openBatteryOptimizationSettings: () -> Unit,
    val openAllFilesAccessSettings: () -> Unit,
    val toggleQuickDownloadAlias: (Boolean) -> Unit,
    val pickSafFolder: (onPicked: (String) -> Unit) -> Unit,
    val pickImportFile: (mimeTypes: Array<String>, onPicked: (String) -> Unit) -> Unit,
    val readClipboard: () -> String?,
    val copyToClipboard: (String) -> Unit,
)

fun formatBytes(bytes: Long?): String {
    if (bytes == null || bytes < 0L) return "—"
    if (bytes < 1024L) return "$bytes B"
    val kb = bytes / 1024.0
    if (kb < 1024.0) return String.format(Locale.US, "%.1f KB", kb)
    val mb = kb / 1024.0
    if (mb < 1024.0) return String.format(Locale.US, "%.1f MB", mb)
    val gb = mb / 1024.0
    return String.format(Locale.US, "%.2f GB", gb)
}

fun formatSpeed(bytesPerSec: Double): String {
    if (bytesPerSec <= 1.0) return "—"
    if (bytesPerSec >= 1024.0 * 1024.0 * 1024.0) {
        return String.format(Locale.US, "%.1f GB/s", bytesPerSec / (1024.0 * 1024.0 * 1024.0))
    }
    if (bytesPerSec >= 1024.0 * 1024.0) {
        return String.format(Locale.US, "%.1f MB/s", bytesPerSec / (1024.0 * 1024.0))
    }
    if (bytesPerSec >= 1024.0) {
        return String.format(Locale.US, "%.0f KB/s", bytesPerSec / 1024.0)
    }
    return String.format(Locale.US, "%.0f B/s", bytesPerSec)
}

fun formatDuration(seconds: Double?): String {
    if (seconds == null || seconds <= 0.0) return "—"
    val total = seconds.toLong()
    val h = total / 3600L
    val m = (total % 3600L) / 60L
    val s = total % 60L
    return if (h > 0L) {
        String.format(Locale.US, "%d:%02d:%02d", h, m, s)
    } else {
        String.format(Locale.US, "%d:%02d", m, s)
    }
}

fun formatOutputPathDisplay(raw: String?): String {
    val trimmed = raw?.trim().orEmpty()
    if (trimmed.isEmpty() || trimmed.equals("media://downloads", ignoreCase = true)) {
        return "System Downloads (MediaStore)"
    }
    if (trimmed.startsWith("media://", ignoreCase = true)) {
        return "MediaStore: ${trimmed.removePrefix("media://")}"
    }
    if (trimmed.startsWith("content://", ignoreCase = true)) {
        val treeSeg = trimmed.substringAfter("/tree/", "")
        if (treeSeg.isNotEmpty()) {
            val decoded = runCatching {
                URLDecoder.decode(treeSeg.replace("+", "%2B"), "UTF-8")
            }.getOrDefault(treeSeg).substringBefore("/document/")
            val afterColon = decoded.substringAfter(':', decoded).trim('/')
            if (afterColon.isNotEmpty()) return "Folder: $afterColon"
        }
        return "Selected SAF Folder"
    }
    return trimmed
}

fun decodeBase64Image(b64: String?): ImageBitmap? {
    if (b64.isNullOrBlank()) return null
    val cleaned = b64.substringAfter("base64,", b64).trim()
    return runCatching {
        val raw = Base64.decode(cleaned, Base64.DEFAULT)
        BitmapFactory.decodeByteArray(raw, 0, raw.size)?.asImageBitmap()
    }.getOrNull()
}

@Composable
fun Base64Thumbnail(
    base64: String?,
    contentDescription: String?,
    modifier: Modifier = Modifier,
    placeholder: @Composable () -> Unit = {},
) {
    val bitmap = remember(base64) { decodeBase64Image(base64) }
    if (bitmap != null) {
        Image(
            bitmap = bitmap,
            contentDescription = contentDescription,
            modifier = modifier,
            contentScale = ContentScale.Crop,
        )
    } else {
        placeholder()
    }
}

@Composable
fun QrSvgView(
    svg: String,
    modifier: Modifier = Modifier,
) {
    val parsed = remember(svg) { QrCodeSvgParser.parse(svg) }
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(16.dp))
            .background(Color.White)
            .padding(14.dp),
        contentAlignment = Alignment.Center,
    ) {
        if (parsed != null) {
            Canvas(modifier = Modifier.fillMaxSize()) {
                val scaleX = size.width / parsed.width
                val scaleY = size.height / parsed.height
                val scale = minOf(scaleX, scaleY)
                val offsetX = (size.width - parsed.width * scale) / 2f
                val offsetY = (size.height - parsed.height * scale) / 2f
                for (rect in parsed.darkRects) {
                    drawRect(
                        color = Color.Black,
                        topLeft = Offset(offsetX + rect.x * scale, offsetY + rect.y * scale),
                        size = Size(rect.width * scale, rect.height * scale),
                    )
                }
            }
        } else {
            Text("QR unavailable", color = Color.Black, style = MaterialTheme.typography.bodySmall)
        }
    }
}

@Composable
fun StatusPill(
    label: String,
    containerColor: Color,
    contentColor: Color,
    modifier: Modifier = Modifier,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(999.dp),
        color = containerColor,
    ) {
        Text(
            text = label,
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 4.dp),
            style = MaterialTheme.typography.labelSmall,
            fontWeight = FontWeight.Medium,
            color = contentColor,
        )
    }
}

@Composable
fun SectionHeading(
    title: String,
    subtitle: String? = null,
    trailing: (@Composable () -> Unit)? = null,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 8.dp, bottom = 4.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.SemiBold,
            )
            if (!subtitle.isNullOrBlank()) {
                Spacer(modifier = Modifier.height(2.dp))
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        if (trailing != null) {
            Spacer(modifier = Modifier.width(8.dp))
            trailing()
        }
    }
}
