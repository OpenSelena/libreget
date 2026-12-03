package com.openselena.libreget.nativeapp.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.ContentPaste
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.ErrorOutline
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.UploadFile
import androidx.compose.material.icons.rounded.VideoFile
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.openselena.libreget.nativeapp.CookieAccountEntryDto
import com.openselena.libreget.nativeapp.EngineUiState
import com.openselena.libreget.nativeapp.EnqueueDownloadRequestDto
import com.openselena.libreget.nativeapp.LibreGetEngineHost
import com.openselena.libreget.nativeapp.MediaFormatDto
import com.openselena.libreget.nativeapp.PlaylistEntryDto
import com.openselena.libreget.nativeapp.TorrentFileEntryDto
import kotlinx.coroutines.launch

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun DownloadScreen(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
    onOpenQueueTab: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var urlInput by rememberSaveable { mutableStateOf("") }
    var showConfigurator by rememberSaveable { mutableStateOf(false) }
    var showBatchDialog by rememberSaveable { mutableStateOf(false) }
    var quickDownloading by remember { mutableStateOf(false) }

    val incoming = state.incomingRequest
    LaunchedEffect(incoming?.seq) {
        if (incoming != null) {
            urlInput = incoming.url
            if (incoming.openConfigurator) {
                showConfigurator = true
            }
            engineHost.consumeIncomingRequest(incoming.seq)
        }
    }

    fun probeAndFetch(targetUrl: String) {
        val clean = targetUrl.trim()
        if (clean.isEmpty()) return
        engineHost.detectUrl(clean)
        scope.launch { engineHost.prefetchMediaInfo(clean, null) }
    }

    fun maybePromptNotificationsOnce() {
        if (state.permissions?.needsNotificationPrompt == true) {
            actions.requestNotificationsPermission()
        }
    }

    val preview = state.mediaPreviews[urlInput.trim()]

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        state.initError?.let { err ->
            Card(
                colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.errorContainer),
            ) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(
                        Icons.Rounded.ErrorOutline,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onErrorContainer,
                    )
                    Spacer(modifier = Modifier.width(10.dp))
                    Text(
                        text = err,
                        color = MaterialTheme.colorScheme.onErrorContainer,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
        }

        Card(
            colors = CardDefaults.cardColors(
                containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
            ),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "New Download",
                    style = MaterialTheme.typography.titleMedium,
                    fontWeight = FontWeight.SemiBold,
                )

                OutlinedTextField(
                    value = urlInput,
                    onValueChange = { urlInput = it },
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("Paste link or magnet URI") },
                    placeholder = { Text("https://... or magnet:?xt=...") },
                    singleLine = true,
                    keyboardOptions = KeyboardOptions(
                        keyboardType = KeyboardType.Uri,
                        imeAction = ImeAction.Search,
                    ),
                    keyboardActions = KeyboardActions(
                        onSearch = { probeAndFetch(urlInput) },
                    ),
                    trailingIcon = {
                        if (urlInput.isNotEmpty()) {
                            IconButton(onClick = { urlInput = "" }) {
                                Icon(Icons.Rounded.Close, contentDescription = "Clear URL")
                            }
                        }
                    },
                )

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = {
                            val clip = actions.readClipboard()?.trim().orEmpty()
                            if (clip.isNotEmpty()) {
                                urlInput = clip
                                probeAndFetch(clip)
                            } else {
                                engineHost.emitToast("Clipboard is empty")
                            }
                        },
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.ContentPaste, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Paste")
                    }

                    OutlinedButton(
                        onClick = { probeAndFetch(urlInput) },
                        enabled = state.ready && !state.detecting && urlInput.isNotBlank(),
                        modifier = Modifier.weight(1f),
                    ) {
                        if (state.detecting) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                        } else {
                            Icon(Icons.Rounded.Search, contentDescription = null)
                        }
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Inspect")
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = { showConfigurator = true },
                        enabled = state.ready && urlInput.isNotBlank(),
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.Tune, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Formats & Options")
                    }

                    Button(
                        onClick = {
                            val clean = urlInput.trim()
                            if (clean.isEmpty()) return@Button
                            maybePromptNotificationsOnce()
                            quickDownloading = true
                            scope.launch {
                                val req = EnqueueDownloadRequestDto(
                                    url = clean,
                                    quality = state.settings?.download?.videoQuality?.takeIf { it.isNotBlank() },
                                )
                                engineHost.enqueueDownloadAndAwait(req)
                                    .onSuccess {
                                        engineHost.emitToast("Added to download queue")
                                        onOpenQueueTab()
                                    }
                                    .onFailure { err ->
                                        engineHost.emitToast(err.message ?: "Failed to queue download")
                                    }
                                quickDownloading = false
                            }
                        },
                        enabled = state.ready && urlInput.isNotBlank() && !quickDownloading,
                        modifier = Modifier.weight(1f),
                    ) {
                        if (quickDownloading) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                        } else {
                            Icon(Icons.Rounded.Download, contentDescription = null)
                        }
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Download")
                    }
                }
            }
        }

        if (preview != null || state.lastDetection != null || state.detectError != null) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    state.detectError?.let { err ->
                        Text(
                            text = err,
                            color = MaterialTheme.colorScheme.error,
                            style = MaterialTheme.typography.bodyMedium,
                        )
                    }
                    state.lastDetection?.let { det ->
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            StatusPill(
                                label = "${det.platform}${det.contentType?.let { " • $it" }.orEmpty()}",
                                containerColor = if (det.supported) {
                                    MaterialTheme.colorScheme.primaryContainer
                                } else {
                                    MaterialTheme.colorScheme.errorContainer
                                },
                                contentColor = if (det.supported) {
                                    MaterialTheme.colorScheme.onPrimaryContainer
                                } else {
                                    MaterialTheme.colorScheme.onErrorContainer
                                },
                            )
                            TextButton(onClick = { showConfigurator = true }) {
                                Text("Configure")
                            }
                        }
                    }
                    if (preview != null) {
                        Text(
                            text = preview.title.ifBlank { "Media Info" },
                            style = MaterialTheme.typography.titleMedium,
                            fontWeight = FontWeight.Medium,
                        )
                        val meta = buildString {
                            if (preview.author.isNotBlank()) append(preview.author)
                            preview.durationSeconds?.let { d ->
                                if (isNotEmpty()) append(" • ")
                                append(formatDuration(d))
                            }
                        }
                        if (meta.isNotEmpty()) {
                            Text(
                                text = meta,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        }

        Card(
            colors = CardDefaults.cardColors(
                containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
            ),
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text(
                    text = "Batch & Files",
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.SemiBold,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    OutlinedButton(
                        onClick = { showBatchDialog = true },
                        enabled = state.ready,
                        modifier = Modifier.weight(1f),
                    ) {
                        Text("Multi-URL Batch")
                    }
                    OutlinedButton(
                        onClick = {
                            actions.pickImportFile(
                                arrayOf("application/x-bittorrent", "text/plain", "*/*"),
                            ) { localPath ->
                                if (localPath.endsWith(".torrent", ignoreCase = true)) {
                                    urlInput = localPath
                                    probeAndFetch(localPath)
                                    showConfigurator = true
                                } else {
                                    scope.launch {
                                        engineHost.parseBatchFile(localPath)
                                            .onSuccess { urls ->
                                                if (urls.isEmpty()) {
                                                    engineHost.emitToast("No links found in file")
                                                } else {
                                                    maybePromptNotificationsOnce()
                                                    engineHost.enqueueBatchAndAwait(urls)
                                                    engineHost.emitToast("Queued ${urls.size} URLs")
                                                    onOpenQueueTab()
                                                }
                                            }
                                            .onFailure { err ->
                                                engineHost.emitToast(err.message ?: "Failed to read file")
                                            }
                                    }
                                }
                            }
                        },
                        enabled = state.ready,
                        modifier = Modifier.weight(1f),
                    ) {
                        Icon(Icons.Rounded.UploadFile, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Import File")
                    }
                }
            }
        }

        val status = state.runtimeStatus
        if (status != null) {
            Card(
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
                ),
            ) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "Engine Tools & Extractors (${status.registeredPlatforms.size})",
                            style = MaterialTheme.typography.titleSmall,
                        )
                        Icon(
                            imageVector = if (status.capabilities.ytdlpReady && status.capabilities.ffmpegReady) {
                                Icons.Rounded.CheckCircle
                            } else {
                                Icons.Rounded.ErrorOutline
                            },
                            contentDescription = null,
                            tint = if (status.capabilities.ytdlpReady && status.capabilities.ffmpegReady) {
                                MaterialTheme.colorScheme.primary
                            } else {
                                MaterialTheme.colorScheme.error
                            },
                            modifier = Modifier.size(18.dp),
                        )
                    }
                    FlowRow(
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        ToolReadyChip("yt-dlp", status.capabilities.ytdlpReady)
                        ToolReadyChip("FFmpeg", status.capabilities.ffmpegReady)
                        ToolReadyChip("QuickJS", status.capabilities.quickjsReady)
                        ToolReadyChip("gallery-dl", status.capabilities.gallerydlReady)
                    }
                    Text(
                        text = "Save to: ${formatOutputPathDisplay(state.settings?.download?.defaultOutputDir)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
    }

    if (showConfigurator && urlInput.isNotBlank()) {
        DownloadConfiguratorSheet(
            url = urlInput.trim(),
            state = state,
            engineHost = engineHost,
            actions = actions,
            onDismiss = { showConfigurator = false },
            onEnqueued = {
                maybePromptNotificationsOnce()
                showConfigurator = false
                onOpenQueueTab()
            },
        )
    }

    if (showBatchDialog) {
        BatchUrlsDialog(
            onDismiss = { showBatchDialog = false },
            onSubmit = { urls, mode, quality ->
                showBatchDialog = false
                maybePromptNotificationsOnce()
                scope.launch {
                    engineHost.enqueueBatchAndAwait(urls, mode, quality, null)
                        .onSuccess { ids ->
                            engineHost.emitToast("Queued ${ids.size} items")
                            onOpenQueueTab()
                        }
                        .onFailure { err ->
                            engineHost.emitToast(err.message ?: "Batch enqueue failed")
                        }
                }
            },
        )
    }
}

@Composable
private fun ToolReadyChip(label: String, ready: Boolean) {
    StatusPill(
        label = if (ready) "$label ready" else "$label missing",
        containerColor = if (ready) {
            MaterialTheme.colorScheme.secondaryContainer
        } else {
            MaterialTheme.colorScheme.surfaceContainerHighest
        },
        contentColor = if (ready) {
            MaterialTheme.colorScheme.onSecondaryContainer
        } else {
            MaterialTheme.colorScheme.onSurfaceVariant
        },
    )
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
private fun DownloadConfiguratorSheet(
    url: String,
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
    onDismiss: () -> Unit,
    onEnqueued: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var downloadMode by remember { mutableStateOf("video") }
    var quality by remember(state.settings?.download?.videoQuality) {
        mutableStateOf(state.settings?.download?.videoQuality?.takeIf { it.isNotBlank() } ?: "best")
    }
    var selectedFormatId by remember { mutableStateOf<String?>(null) }
    var outputDirOverride by remember { mutableStateOf<String?>(null) }
    var timeRange by remember { mutableStateOf("") }
    var selectedCookieSlug by remember { mutableStateOf<String?>(null) }
    var customArgsText by remember { mutableStateOf("") }

    var loadingFormats by remember { mutableStateOf(false) }
    var formats by remember { mutableStateOf<List<MediaFormatDto>>(emptyList()) }
    var formatsError by remember { mutableStateOf<String?>(null) }
    var formatFilter by remember { mutableStateOf("all") }

    var loadingPlaylist by remember { mutableStateOf(false) }
    var playlistEntries by remember { mutableStateOf<List<PlaylistEntryDto>>(emptyList()) }
    val selectedPlaylistIndices = remember { mutableStateListOf<Int>() }

    var loadingTorrent by remember { mutableStateOf(false) }
    var torrentFiles by remember { mutableStateOf<List<TorrentFileEntryDto>>(emptyList()) }
    val selectedTorrentIndices = remember { mutableStateListOf<Int>() }

    var cookieAccounts by remember { mutableStateOf<List<CookieAccountEntryDto>>(emptyList()) }
    var submitting by remember { mutableStateOf(false) }

    val isTorrent = remember(url) {
        url.startsWith("magnet:", ignoreCase = true) || url.endsWith(".torrent", ignoreCase = true)
    }

    LaunchedEffect(url) {
        engineHost.cookiesForUrl(url)?.let { resp ->
            cookieAccounts = resp.accounts
        }
    }

    ModalBottomSheet(
        onDismissRequest = onDismiss,
        sheetState = sheetState,
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 20.dp)
                .padding(bottom = 28.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Text(
                text = "Configure Download",
                style = MaterialTheme.typography.titleLarge,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = url,
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )

            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = downloadMode == "video",
                    onClick = { downloadMode = "video" },
                    label = { Text("Video") },
                    leadingIcon = { Icon(Icons.Rounded.VideoFile, contentDescription = null) },
                )
                FilterChip(
                    selected = downloadMode == "audio",
                    onClick = { downloadMode = "audio" },
                    label = { Text("Audio") },
                    leadingIcon = { Icon(Icons.Rounded.AudioFile, contentDescription = null) },
                )
                FilterChip(
                    selected = downloadMode == "custom",
                    onClick = { downloadMode = "custom" },
                    label = { Text("Custom Args") },
                    leadingIcon = { Icon(Icons.Rounded.Terminal, contentDescription = null) },
                )
            }

            if (downloadMode == "video") {
                Text("Target Quality", style = MaterialTheme.typography.labelLarge)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    for (opt in listOf("best", "2160", "1440", "1080", "720", "480")) {
                        FilterChip(
                            selected = quality == opt && selectedFormatId == null,
                            onClick = {
                                quality = opt
                                selectedFormatId = null
                            },
                            label = { Text(if (opt == "best") "Best" else "${opt}p") },
                        )
                    }
                }
            }

            if (downloadMode == "custom") {
                if (state.ytTemplates.isNotEmpty()) {
                    Text("Saved Templates", style = MaterialTheme.typography.labelLarge)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (tpl in state.ytTemplates) {
                            AssistChip(
                                onClick = { customArgsText = tpl.args.joinToString(" ") },
                                label = { Text(tpl.name) },
                            )
                        }
                    }
                }
                OutlinedTextField(
                    value = customArgsText,
                    onValueChange = { customArgsText = it },
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("yt-dlp flags (space-separated)") },
                    placeholder = { Text("--write-subs --embed-chapters") },
                    minLines = 2,
                )
            }

            if (!isTorrent && downloadMode != "custom") {
                HorizontalDivider()
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Exact Format Picker", style = MaterialTheme.typography.titleSmall)
                    OutlinedButton(
                        onClick = {
                            loadingFormats = true
                            formatsError = null
                            scope.launch {
                                engineHost.getMediaFormats(url, selectedCookieSlug)
                                    .onSuccess { list -> formats = list }
                                    .onFailure { err -> formatsError = err.message ?: "Failed to load formats" }
                                loadingFormats = false
                            }
                        },
                        enabled = !loadingFormats,
                    ) {
                        if (loadingFormats) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                            Spacer(modifier = Modifier.width(6.dp))
                        }
                        Text(if (formats.isEmpty()) "Fetch Formats" else "Refresh Formats")
                    }
                }

                formatsError?.let { err ->
                    Text(err, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
                }

                if (formats.isNotEmpty()) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (tab in listOf("all" to "All", "muxed" to "Muxed", "video" to "Video", "audio" to "Audio")) {
                            FilterChip(
                                selected = formatFilter == tab.first,
                                onClick = { formatFilter = tab.first },
                                label = { Text(tab.second) },
                            )
                        }
                    }
                    val filtered = formats.filter { fmt ->
                        when (formatFilter) {
                            "muxed" -> fmt.hasVideo && fmt.hasAudio
                            "video" -> fmt.hasVideo && !fmt.hasAudio
                            "audio" -> fmt.hasAudio && !fmt.hasVideo
                            else -> true
                        }
                    }.take(30)
                    for (fmt in filtered) {
                        val label = buildString {
                            append(fmt.resolution ?: fmt.formatNote ?: fmt.ext)
                            append(" • ${fmt.ext}")
                            fmt.filesize?.let { append(" • ${formatBytes(it)}") }
                        }
                        Card(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    selectedFormatId = if (selectedFormatId == fmt.formatId) null else fmt.formatId
                                },
                            colors = CardDefaults.cardColors(
                                containerColor = if (selectedFormatId == fmt.formatId) {
                                    MaterialTheme.colorScheme.primaryContainer
                                } else {
                                    MaterialTheme.colorScheme.surfaceContainerLow
                                },
                            ),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 12.dp, vertical = 10.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(label, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                    Text(
                                        text = "id=${fmt.formatId} ${fmt.vcodec ?: ""} ${fmt.acodec ?: ""}".trim(),
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                if (selectedFormatId == fmt.formatId) {
                                    Icon(Icons.Rounded.CheckCircle, contentDescription = "Selected")
                                }
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Playlist Selection", style = MaterialTheme.typography.titleSmall)
                    OutlinedButton(
                        onClick = {
                            loadingPlaylist = true
                            scope.launch {
                                engineHost.fetchPlaylistEntries(url, selectedCookieSlug)
                                    .onSuccess { list ->
                                        playlistEntries = list
                                        selectedPlaylistIndices.clear()
                                        selectedPlaylistIndices.addAll(list.map { it.index })
                                    }
                                    .onFailure { err -> engineHost.emitToast(err.message ?: "Not a playlist") }
                                loadingPlaylist = false
                            }
                        },
                        enabled = !loadingPlaylist,
                    ) {
                        if (loadingPlaylist) {
                            CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                            Spacer(modifier = Modifier.width(6.dp))
                        }
                        Text("Load Playlist")
                    }
                }
                if (playlistEntries.isNotEmpty()) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        TextButton(onClick = {
                            selectedPlaylistIndices.clear()
                            selectedPlaylistIndices.addAll(playlistEntries.map { it.index })
                        }) { Text("Select All") }
                        TextButton(onClick = { selectedPlaylistIndices.clear() }) { Text("Clear") }
                    }
                    for (entry in playlistEntries.take(50)) {
                        val checked = selectedPlaylistIndices.contains(entry.index)
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    if (checked) selectedPlaylistIndices.remove(entry.index)
                                    else selectedPlaylistIndices.add(entry.index)
                                },
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Checkbox(
                                checked = checked,
                                onCheckedChange = {
                                    if (it) selectedPlaylistIndices.add(entry.index)
                                    else selectedPlaylistIndices.remove(entry.index)
                                },
                            )
                            Text(
                                text = "${entry.index}. ${entry.title}",
                                maxLines = 1,
                                overflow = TextOverflow.Ellipsis,
                                style = MaterialTheme.typography.bodyMedium,
                            )
                        }
                    }
                }
            } else if (isTorrent) {
                HorizontalDivider()
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text("Torrent Files", style = MaterialTheme.typography.titleSmall)
                    OutlinedButton(
                        onClick = {
                            loadingTorrent = true
                            scope.launch {
                                engineHost.fetchTorrentContents(url)
                                    .onSuccess { list ->
                                        torrentFiles = list
                                        selectedTorrentIndices.clear()
                                        selectedTorrentIndices.addAll(list.map { it.index })
                                    }
                                    .onFailure { err -> engineHost.emitToast(err.message ?: "Failed to read torrent") }
                                loadingTorrent = false
                            }
                        },
                        enabled = !loadingTorrent,
                    ) {
                        Text(if (loadingTorrent) "Reading..." else "Inspect Torrent")
                    }
                }
                for (file in torrentFiles.take(50)) {
                    val checked = selectedTorrentIndices.contains(file.index)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                if (checked) selectedTorrentIndices.remove(file.index)
                                else selectedTorrentIndices.add(file.index)
                            },
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Checkbox(
                            checked = checked,
                            onCheckedChange = {
                                if (it) selectedTorrentIndices.add(file.index)
                                else selectedTorrentIndices.remove(file.index)
                            },
                        )
                        Column(modifier = Modifier.weight(1f)) {
                            Text(file.path, maxLines = 1, overflow = TextOverflow.Ellipsis)
                            Text(
                                formatBytes(file.sizeBytes),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }

            HorizontalDivider()

            if (cookieAccounts.isNotEmpty()) {
                Text("Account Cookie", style = MaterialTheme.typography.labelLarge)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(
                        selected = selectedCookieSlug == null,
                        onClick = { selectedCookieSlug = null },
                        label = { Text("Auto Default") },
                        leadingIcon = { Icon(Icons.Rounded.Key, contentDescription = null) },
                    )
                    for (acc in cookieAccounts) {
                        FilterChip(
                            selected = selectedCookieSlug == acc.slug,
                            onClick = { selectedCookieSlug = acc.slug },
                            label = { Text(acc.alias.ifBlank { acc.slug }) },
                        )
                    }
                }
            }

            if (downloadMode != "custom" && !isTorrent) {
                OutlinedTextField(
                    value = timeRange,
                    onValueChange = { timeRange = it },
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("Optional Time Clip (e.g. 00:15-01:30)") },
                    singleLine = true,
                )
            }

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(
                    modifier = Modifier.weight(1f),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Icon(Icons.Rounded.Folder, contentDescription = null)
                    Spacer(modifier = Modifier.width(8.dp))
                    Text(
                        text = formatOutputPathDisplay(outputDirOverride ?: state.settings?.download?.defaultOutputDir),
                        style = MaterialTheme.typography.bodySmall,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
                OutlinedButton(onClick = { actions.pickSafFolder { uri -> outputDirOverride = uri } }) {
                    Text("Folder")
                }
            }

            Button(
                onClick = {
                    submitting = true
                    scope.launch {
                        val result = if (downloadMode == "custom") {
                            val args = customArgsText.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
                            engineHost.enqueueCustomArgsAndAwait(
                                url = url,
                                outputDir = outputDirOverride,
                                customArgs = args,
                                cookieSlug = selectedCookieSlug,
                            )
                        } else {
                            engineHost.enqueueDownloadAndAwait(
                                EnqueueDownloadRequestDto(
                                    url = url,
                                    outputDir = outputDirOverride,
                                    downloadMode = downloadMode,
                                    quality = if (downloadMode == "video") quality else null,
                                    formatId = selectedFormatId,
                                    cookieSlug = selectedCookieSlug,
                                    timeRange = timeRange.trim().takeIf { it.isNotEmpty() },
                                    playlistItems = selectedPlaylistIndices.takeIf {
                                        playlistEntries.isNotEmpty() && it.size < playlistEntries.size
                                    }?.toList(),
                                    torrentFiles = selectedTorrentIndices.takeIf {
                                        torrentFiles.isNotEmpty() && it.size < torrentFiles.size
                                    }?.toList(),
                                ),
                            )
                        }
                        submitting = false
                        result.onSuccess {
                            engineHost.emitToast("Queued download")
                            onEnqueued()
                        }.onFailure { err ->
                            engineHost.emitToast(err.message ?: "Failed to queue")
                        }
                    }
                },
                enabled = !submitting,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Icon(Icons.Rounded.Download, contentDescription = null)
                Spacer(modifier = Modifier.width(8.dp))
                Text(if (submitting) "Queueing..." else "Start Download")
            }
        }
    }
}

@Composable
private fun BatchUrlsDialog(
    onDismiss: () -> Unit,
    onSubmit: (urls: List<String>, mode: String, quality: String) -> Unit,
) {
    var text by remember { mutableStateOf("") }
    var mode by remember { mutableStateOf("video") }
    var quality by remember { mutableStateOf("best") }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Multi-URL Batch") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it },
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("One URL per line") },
                    minLines = 4,
                    maxLines = 8,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    FilterChip(selected = mode == "video", onClick = { mode = "video" }, label = { Text("Video") })
                    FilterChip(selected = mode == "audio", onClick = { mode = "audio" }, label = { Text("Audio") })
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    val urls = text.lines().map { it.trim() }.filter { it.isNotEmpty() }
                    if (urls.isNotEmpty()) onSubmit(urls, mode, quality)
                },
            ) {
                Text("Queue All")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}
