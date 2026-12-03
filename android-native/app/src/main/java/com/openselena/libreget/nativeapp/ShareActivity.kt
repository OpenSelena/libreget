package com.openselena.libreget.nativeapp

import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.OpenInNew
import androidx.compose.material.icons.rounded.VideoFile
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle

class ShareActivity : ComponentActivity() {
    private val engineHost: LibreGetEngineHost
        get() = (application as LibreGetApplication).engineHost

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        val payload = ShareIntentBridge.parseIntent(intent)
        if (payload == null) {
            Toast.makeText(this, "No downloadable link found in share", Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        if (payload.isQuickDownload) {
            engineHost.enqueueQuickShare(payload.allUrls)
            val msg = if (payload.allUrls.size == 1) {
                "Downloading in background..."
            } else {
                "Queued ${payload.allUrls.size} items in background"
            }
            Toast.makeText(this, msg, Toast.LENGTH_SHORT).show()
            finish()
            return
        }

        setContent {
            val dark = isSystemInDarkTheme()
            val scheme = when {
                Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
                    val ctx = LocalContext.current
                    if (dark) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx)
                }
                dark -> darkColorScheme()
                else -> lightColorScheme()
            }
            MaterialTheme(colorScheme = scheme) {
                ShareSheetContent(
                    payload = payload,
                    engineHost = engineHost,
                    onDownloadNow = { mode, quality ->
                        engineHost.enqueueQuickShare(
                            urls = payload.allUrls,
                            mode = mode,
                            quality = quality,
                        )
                        Toast.makeText(this, "Queued in LibreGet", Toast.LENGTH_SHORT).show()
                        finish()
                    },
                    onOpenInApp = {
                        val openIntent = Intent(this, MainActivity::class.java).apply {
                            putExtra(ShareIntentBridge.EXTRA_INCOMING_URL, payload.primaryUrl)
                            addFlags(
                                Intent.FLAG_ACTIVITY_NEW_TASK or
                                    Intent.FLAG_ACTIVITY_SINGLE_TOP or
                                    Intent.FLAG_ACTIVITY_CLEAR_TOP,
                            )
                        }
                        startActivity(openIntent)
                        finish()
                    },
                    onDismiss = { finish() },
                )
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun ShareSheetContent(
    payload: IncomingSharePayload,
    engineHost: LibreGetEngineHost,
    onDownloadNow: (mode: String, quality: String) -> Unit,
    onOpenInApp: () -> Unit,
    onDismiss: () -> Unit,
) {
    val state by engineHost.uiState.collectAsStateWithLifecycle()
    val defaultQuality = state.settings?.download?.videoQuality?.takeIf { it.isNotBlank() } ?: "best"
    var mode by remember { mutableStateOf("video") }
    var quality by remember(defaultQuality) { mutableStateOf(defaultQuality) }
    var detectedPlatform by remember { mutableStateOf<String?>(null) }
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)

    LaunchedEffect(payload.primaryUrl) {
        engineHost.detectUrlImmediate(payload.primaryUrl).onSuccess { det ->
            detectedPlatform = det.platform
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = if (payload.allUrls.size == 1) {
                    "Download with LibreGet"
                } else {
                    "Download ${payload.allUrls.size} Links"
                },
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.SemiBold,
            )

            Text(
                text = payload.primaryUrl,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )

            detectedPlatform?.let { platform ->
                AssistChip(
                    onClick = {},
                    label = { Text("Platform: $platform") },
                )
            }

            HorizontalDivider()

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = mode == "video",
                    onClick = { mode = "video" },
                    label = { Text("Video") },
                    leadingIcon = { Icon(Icons.Rounded.VideoFile, contentDescription = null) },
                )
                FilterChip(
                    selected = mode == "audio",
                    onClick = { mode = "audio" },
                    label = { Text("Audio") },
                    leadingIcon = { Icon(Icons.Rounded.AudioFile, contentDescription = null) },
                )
            }

            if (mode == "video") {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    for (opt in listOf("best", "1080", "720", "480")) {
                        FilterChip(
                            selected = quality == opt,
                            onClick = { quality = opt },
                            label = { Text(if (opt == "best") "Best" else "${opt}p") },
                        )
                    }
                }
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                OutlinedButton(
                    onClick = onOpenInApp,
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(Icons.Rounded.OpenInNew, contentDescription = null)
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Configure")
                }
                Button(
                    onClick = { onDownloadNow(mode, quality) },
                    modifier = Modifier.weight(1f),
                ) {
                    Icon(Icons.Rounded.Download, contentDescription = null)
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Download Now")
                }
            }
        }
    }
}
