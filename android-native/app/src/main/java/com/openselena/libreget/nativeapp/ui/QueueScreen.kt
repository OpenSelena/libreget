package com.openselena.libreget.nativeapp.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ClearAll
import androidx.compose.material.icons.rounded.ContentCopy
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.OpenInNew
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Replay
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.openselena.libreget.nativeapp.CommandRecordDto
import com.openselena.libreget.nativeapp.DiagnosisDto
import com.openselena.libreget.nativeapp.EngineUiState
import com.openselena.libreget.nativeapp.HistoryEntryDto
import com.openselena.libreget.nativeapp.LeftoverFileDto
import com.openselena.libreget.nativeapp.LibreGetEngineHost
import com.openselena.libreget.nativeapp.QueueItemDto
import com.openselena.libreget.nativeapp.QueueStatusDto
import kotlinx.coroutines.launch

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class)
@Composable
fun QueueScreen(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
    onJumpToDownload: () -> Unit,
    onJumpToCookies: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var subTab by rememberSaveable { mutableIntStateOf(0) }
    var historyQuery by rememberSaveable { mutableStateOf("") }
    var inspectingItem by remember { mutableStateOf<QueueItemDto?>(null) }
    var confirmRemoveItem by remember { mutableStateOf<QueueItemDto?>(null) }
    var confirmClearHistory by remember { mutableStateOf(false) }

    LaunchedEffect(subTab) {
        engineHost.refreshQueueAndHistory()
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
            SegmentedButton(
                selected = subTab == 0,
                onClick = { subTab = 0 },
                shape = SegmentedButtonDefaults.itemShape(index = 0, count = 2),
                label = { Text("Queue (${state.queueItems.size})") },
            )
            SegmentedButton(
                selected = subTab == 1,
                onClick = { subTab = 1 },
                shape = SegmentedButtonDefaults.itemShape(index = 1, count = 2),
                label = { Text("History (${state.historyItems.size})") },
            )
        }

        if (subTab == 0) {
            if (state.recoveryItems.isNotEmpty()) {
                ElevatedCard(
                    colors = CardDefaults.elevatedCardColors(
                        containerColor = MaterialTheme.colorScheme.secondaryContainer,
                    ),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(Icons.Rounded.Warning, contentDescription = null)
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(
                                text = "${state.recoveryItems.size} interrupted download(s)",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Button(onClick = { engineHost.restoreRecovery() }) {
                                Text("Restore All")
                            }
                            OutlinedButton(onClick = { engineHost.discardRecovery() }) {
                                Text("Discard")
                            }
                        }
                    }
                }
            }

            if (state.queueItems.isNotEmpty()) {
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(4.dp),
                ) {
                    OutlinedButton(onClick = { engineHost.pauseAll() }) {
                        Icon(Icons.Rounded.Pause, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Pause All")
                    }
                    OutlinedButton(onClick = { engineHost.resumeAll() }) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Resume All")
                    }
                    OutlinedButton(onClick = { engineHost.clearFinished() }) {
                        Icon(Icons.Rounded.ClearAll, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Clear Done")
                    }
                }
            }

            if (state.queueItems.isEmpty()) {
                EmptyCenterState(
                    title = "Queue is empty",
                    subtitle = "Paste or share a link to start downloading.",
                )
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(state.queueItems, key = { it.id }) { item ->
                        QueueItemCard(
                            item = item,
                            onPause = { engineHost.pauseDownload(item.id) },
                            onResume = { engineHost.resumeDownload(item.id) },
                            onRetry = { engineHost.retryDownload(item.id) },
                            onOpenFile = {
                                item.filePath?.let { p -> scope.launch { engineHost.openPathDefault(p) } }
                            },
                            onShareFile = {
                                item.filePath?.let { p -> scope.launch { engineHost.revealFile(p) } }
                            },
                            onInspect = { inspectingItem = item },
                            onRemove = { confirmRemoveItem = item },
                        )
                    }
                }
            }
        } else {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                OutlinedTextField(
                    value = historyQuery,
                    onValueChange = { historyQuery = it },
                    modifier = Modifier.weight(1f),
                    placeholder = { Text("Search history...") },
                    leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                    singleLine = true,
                )
                if (state.historyItems.isNotEmpty()) {
                    IconButton(onClick = { confirmClearHistory = true }) {
                        Icon(Icons.Rounded.Delete, contentDescription = "Clear history")
                    }
                }
            }

            val filtered = remember(state.historyItems, historyQuery) {
                val q = historyQuery.trim().lowercase()
                if (q.isEmpty()) {
                    state.historyItems
                } else {
                    state.historyItems.filter {
                        it.title.lowercase().contains(q) ||
                            it.platform.lowercase().contains(q) ||
                            it.url.lowercase().contains(q)
                    }
                }
            }

            if (filtered.isEmpty()) {
                EmptyCenterState(
                    title = "No history entries",
                    subtitle = if (historyQuery.isNotBlank()) "No items match your search." else "Completed and failed transfers appear here.",
                )
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    items(filtered, key = { "${it.id}_${it.completedAt}" }) { entry ->
                        HistoryItemCard(
                            entry = entry,
                            onOpen = {
                                entry.filePath?.let { p -> scope.launch { engineHost.openPathDefault(p) } }
                            },
                            onShare = {
                                entry.filePath?.let { p -> scope.launch { engineHost.revealFile(p) } }
                            },
                            onRedownload = {
                                engineHost.submitIncomingUrl(entry.url, openConfigurator = true)
                                onJumpToDownload()
                            },
                        )
                    }
                }
            }
        }
    }

    inspectingItem?.let { target ->
        DownloadInspectorSheet(
            item = target,
            logs = state.logsByDownloadId[target.id].orEmpty(),
            engineHost = engineHost,
            actions = actions,
            onJumpToCookies = {
                inspectingItem = null
                onJumpToCookies()
            },
            onDismiss = { inspectingItem = null },
        )
    }

    confirmRemoveItem?.let { target ->
        AlertDialog(
            onDismissRequest = { confirmRemoveItem = null },
            title = { Text("Remove Download?") },
            text = { Text("Remove \"${target.title.ifBlank { target.url }}\" from the queue?") },
            confirmButton = {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (!target.filePath.isNullOrBlank()) {
                        TextButton(
                            onClick = {
                                engineHost.removeDownload(target.id, deleteFile = true, deletePartials = true)
                                confirmRemoveItem = null
                            },
                        ) { Text("Delete File") }
                    }
                    Button(
                        onClick = {
                            engineHost.removeDownload(target.id, deleteFile = false, deletePartials = true)
                            confirmRemoveItem = null
                        },
                    ) { Text("Remove") }
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmRemoveItem = null }) { Text("Cancel") }
            },
        )
    }

    if (confirmClearHistory) {
        AlertDialog(
            onDismissRequest = { confirmClearHistory = false },
            title = { Text("Clear Download History?") },
            text = { Text("Removes history records inside LibreGet. Downloaded files on disk are kept.") },
            confirmButton = {
                Button(
                    onClick = {
                        engineHost.clearHistory()
                        confirmClearHistory = false
                    },
                ) { Text("Clear") }
            },
            dismissButton = {
                TextButton(onClick = { confirmClearHistory = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun EmptyCenterState(title: String, subtitle: String) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(24.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.Center,
    ) {
        Text(title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Medium)
        Spacer(modifier = Modifier.height(4.dp))
        Text(
            text = subtitle,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun QueueItemCard(
    item: QueueItemDto,
    onPause: () -> Unit,
    onResume: () -> Unit,
    onRetry: () -> Unit,
    onOpenFile: () -> Unit,
    onShareFile: () -> Unit,
    onInspect: () -> Unit,
    onRemove: () -> Unit,
) {
    val statusLabel = when (val s = item.status) {
        is QueueStatusDto.Queued -> "Queued"
        is QueueStatusDto.Active -> item.phase?.replace('_', ' ') ?: "Downloading"
        is QueueStatusDto.Paused -> "Paused"
        is QueueStatusDto.Seeding -> "Seeding"
        is QueueStatusDto.Complete -> if (s.success) "Complete" else "Finished"
        is QueueStatusDto.Error -> "Failed"
    }
    val containerColor = when (item.status) {
        is QueueStatusDto.Error -> MaterialTheme.colorScheme.errorContainer
        is QueueStatusDto.Complete -> MaterialTheme.colorScheme.primaryContainer
        else -> MaterialTheme.colorScheme.secondaryContainer
    }
    val contentColor = when (item.status) {
        is QueueStatusDto.Error -> MaterialTheme.colorScheme.onErrorContainer
        is QueueStatusDto.Complete -> MaterialTheme.colorScheme.onPrimaryContainer
        else -> MaterialTheme.colorScheme.onSecondaryContainer
    }

    Card(
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text(
                        text = item.title.ifBlank { item.url },
                        style = MaterialTheme.typography.titleSmall,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = item.platform.ifBlank { "unknown" },
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Spacer(modifier = Modifier.width(8.dp))
                StatusPill(label = statusLabel, containerColor = containerColor, contentColor = contentColor)
            }

            if (item.status == QueueStatusDto.Active || item.status == QueueStatusDto.Paused) {
                LinearProgressIndicator(
                    progress = { (item.percent.toFloat() / 100f).coerceIn(0f, 1f) },
                    modifier = Modifier.fillMaxWidth(),
                )
                val metrics = buildString {
                    append("${item.percent.toInt()}%")
                    append(" • ${formatBytes(item.downloadedBytes)}")
                    item.totalBytes?.let { append(" / ${formatBytes(it)}") }
                    if (item.speedBytesPerSec > 1.0) append(" • ${formatSpeed(item.speedBytesPerSec)}")
                    item.etaSeconds?.let { append(" • ETA ${formatDuration(it.toDouble())}") }
                }
                Text(
                    text = metrics,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }

            if (item.status is QueueStatusDto.Error) {
                Text(
                    text = item.status.message,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                    maxLines = 3,
                    overflow = TextOverflow.Ellipsis,
                )
            }

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(6.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                if (item.status == QueueStatusDto.Active) {
                    OutlinedButton(onClick = onPause) {
                        Icon(Icons.Rounded.Pause, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Pause")
                    }
                } else if (item.status == QueueStatusDto.Paused) {
                    OutlinedButton(onClick = onResume) {
                        Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Resume")
                    }
                } else if (item.status is QueueStatusDto.Error) {
                    Button(onClick = onRetry) {
                        Icon(Icons.Rounded.Replay, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Retry")
                    }
                }

                if (item.status is QueueStatusDto.Complete && !item.filePath.isNullOrBlank()) {
                    OutlinedButton(onClick = onOpenFile) {
                        Icon(Icons.Rounded.OpenInNew, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Open")
                    }
                    OutlinedButton(onClick = onShareFile) {
                        Icon(Icons.Rounded.Share, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Share")
                    }
                }

                IconButton(onClick = onInspect) {
                    Icon(Icons.Rounded.Terminal, contentDescription = "Logs & Command")
                }
                IconButton(onClick = onRemove) {
                    Icon(Icons.Rounded.Delete, contentDescription = "Remove")
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun HistoryItemCard(
    entry: HistoryEntryDto,
    onOpen: () -> Unit,
    onShare: () -> Unit,
    onRedownload: () -> Unit,
) {
    Card(
        colors = CardDefaults.cardColors(
            containerColor = MaterialTheme.colorScheme.surfaceContainerLow,
        ),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = entry.title.ifBlank { entry.url },
                    style = MaterialTheme.typography.titleSmall,
                    fontWeight = FontWeight.Medium,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                    modifier = Modifier.weight(1f),
                )
                Spacer(modifier = Modifier.width(8.dp))
                StatusPill(
                    label = if (entry.success) "Saved" else "Failed",
                    containerColor = if (entry.success) {
                        MaterialTheme.colorScheme.primaryContainer
                    } else {
                        MaterialTheme.colorScheme.errorContainer
                    },
                    contentColor = if (entry.success) {
                        MaterialTheme.colorScheme.onPrimaryContainer
                    } else {
                        MaterialTheme.colorScheme.onErrorContainer
                    },
                )
            }
            Text(
                text = "${entry.platform} • ${formatBytes(entry.fileSizeBytes ?: entry.totalBytes)}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            entry.error?.takeIf { it.isNotBlank() }?.let { err ->
                Text(
                    text = err,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (entry.success && !entry.filePath.isNullOrBlank()) {
                    OutlinedButton(onClick = onOpen) {
                        Icon(Icons.Rounded.OpenInNew, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Open")
                    }
                    OutlinedButton(onClick = onShare) {
                        Icon(Icons.Rounded.Share, contentDescription = null)
                        Spacer(modifier = Modifier.width(4.dp))
                        Text("Share")
                    }
                }
                OutlinedButton(onClick = onRedownload) {
                    Icon(Icons.Rounded.Replay, contentDescription = null)
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Redownload")
                }
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun DownloadInspectorSheet(
    item: QueueItemDto,
    logs: List<String>,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
    onJumpToCookies: () -> Unit,
    onDismiss: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    val sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)
    var commandRecord by remember { mutableStateOf<CommandRecordDto?>(item.command) }
    var editedCommand by remember { mutableStateOf(item.command?.display.orEmpty()) }
    var diagnosis by remember { mutableStateOf<DiagnosisDto?>(null) }
    var leftovers by remember { mutableStateOf<List<LeftoverFileDto>>(emptyList()) }

    LaunchedEffect(item.id) {
        val loadedLogs = engineHost.loadDownloadLogs(item.id)
        val cmd = engineHost.getDownloadCommand(item.id)
        if (cmd != null) {
            commandRecord = cmd
            if (editedCommand.isBlank()) editedCommand = cmd.display
        }
        val errText = buildString {
            (item.status as? QueueStatusDto.Error)?.message?.let { appendLine(it) }
            loadedLogs.takeLast(30).forEach { appendLine(it) }
        }
        if (errText.isNotBlank()) {
            diagnosis = engineHost.diagnoseError(errText)
        }
        leftovers = engineHost.failedLeftovers(item.id)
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
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = "Transfer Inspector",
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.SemiBold,
                )
                IconButton(onClick = { scope.launch { engineHost.loadDownloadLogs(item.id) } }) {
                    Icon(Icons.Rounded.Refresh, contentDescription = "Refresh logs")
                }
            }

            Text(
                text = item.title.ifBlank { item.url },
                style = MaterialTheme.typography.bodyMedium,
                fontWeight = FontWeight.Medium,
            )

            diagnosis?.let { diag ->
                Card(
                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
                ) {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(6.dp),
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Icon(Icons.Rounded.Info, contentDescription = null)
                            Spacer(modifier = Modifier.width(8.dp))
                            Text(
                                text = "Diagnosis: ${diag.causeKey.removePrefix("error.cause.").replace('_', ' ')}",
                                style = MaterialTheme.typography.titleSmall,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }
                        diag.detail?.let { d ->
                            Text(d, style = MaterialTheme.typography.bodySmall)
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (diag.remedy == "import_cookies") {
                                Button(onClick = onJumpToCookies) { Text("Sign in / Cookies") }
                            } else if (diag.remedy == "update_ytdlp") {
                                Button(onClick = { engineHost.installOrUpdateDependency("yt-dlp", "stable", true) }) {
                                    Text("Update yt-dlp")
                                }
                            } else {
                                OutlinedButton(onClick = {
                                    engineHost.retryDownload(item.id)
                                    onDismiss()
                                }) {
                                    Text("Retry")
                                }
                            }
                        }
                    }
                }
            }

            if (commandRecord != null || editedCommand.isNotBlank()) {
                HorizontalDivider()
                Text("Command Override", style = MaterialTheme.typography.titleSmall)
                OutlinedTextField(
                    value = editedCommand,
                    onValueChange = { editedCommand = it },
                    modifier = Modifier.fillMaxWidth(),
                    textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                    minLines = 2,
                    maxLines = 5,
                )
                Button(
                    onClick = {
                        scope.launch {
                            engineHost.retryWithCommand(item.id, editedCommand)
                                .onSuccess {
                                    engineHost.emitToast("Retrying with custom command")
                                    onDismiss()
                                }
                                .onFailure { err ->
                                    engineHost.emitToast(err.message ?: "Invalid command")
                                }
                        }
                    },
                    enabled = editedCommand.isNotBlank(),
                ) {
                    Text("Retry With Command")
                }
            }

            if (leftovers.isNotEmpty()) {
                HorizontalDivider()
                Text("Leftover Temp Files (${leftovers.size})", style = MaterialTheme.typography.titleSmall)
                for (lf in leftovers.take(10)) {
                    Text(
                        text = "${lf.name} (${formatBytes(lf.sizeBytes)})",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            HorizontalDivider()
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text("Live Logs (${logs.size})", style = MaterialTheme.typography.titleSmall)
                TextButton(
                    onClick = {
                        actions.copyToClipboard(logs.joinToString("\n"))
                        engineHost.emitToast("Logs copied")
                    },
                    enabled = logs.isNotEmpty(),
                ) {
                    Icon(Icons.Rounded.ContentCopy, contentDescription = null)
                    Spacer(modifier = Modifier.width(4.dp))
                    Text("Copy")
                }
            }

            Surface(
                shape = MaterialTheme.shapes.medium,
                color = MaterialTheme.colorScheme.surfaceContainerHighest,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(
                    text = if (logs.isEmpty()) "No log lines recorded yet." else logs.takeLast(80).joinToString("\n"),
                    modifier = Modifier.padding(12.dp),
                    style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                )
            }
        }
    }
}
