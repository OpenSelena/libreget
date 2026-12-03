package com.openselena.libreget.nativeapp.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.ArrowBack
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AudioFile
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Description
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Group
import androidx.compose.material.icons.rounded.Image
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Lock
import androidx.compose.material.icons.rounded.Person
import androidx.compose.material.icons.rounded.Phone
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.VideoFile
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.openselena.libreget.nativeapp.EngineUiState
import com.openselena.libreget.nativeapp.LibreGetEngineHost
import com.openselena.libreget.nativeapp.TelegramChatDto
import com.openselena.libreget.nativeapp.TelegramFullChannelInfoDto
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch

@Composable
fun TelegramScreen(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
) {
    val session = state.telegramSession
    if (!session.authenticated) {
        TelegramLoginView(state = state, engineHost = engineHost)
    } else {
        TelegramWorkspaceView(state = state, engineHost = engineHost)
    }
}

@Composable
private fun TelegramLoginView(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
) {
    val session = state.telegramSession
    var authMethod by rememberSaveable { mutableIntStateOf(0) }
    var phone by rememberSaveable { mutableStateOf("") }
    var code by rememberSaveable { mutableStateOf("") }
    var password by rememberSaveable { mutableStateOf("") }

    LaunchedEffect(authMethod, session.qrSvg) {
        if (authMethod == 1 && !session.qrSvg.isNullOrBlank()) {
            while (!session.authenticated && !session.awaiting2fa && session.qrSvg != null) {
                delay(2500L)
                val poll = engineHost.telegramQrPollOnce()
                if (poll.startsWith("success:") || poll.startsWith("password_required") || poll.startsWith("error:")) {
                    break
                }
            }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Text(
            text = "Telegram Media Sync",
            style = MaterialTheme.typography.headlineSmall,
            fontWeight = FontWeight.Bold,
        )
        Text(
            text = "Sign in to browse channels, groups, and batch-download Telegram files to storage.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )

        if (!session.awaiting2fa) {
            SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                SegmentedButton(
                    selected = authMethod == 0,
                    onClick = { authMethod = 0 },
                    shape = SegmentedButtonDefaults.itemShape(index = 0, count = 2),
                    icon = { Icon(Icons.Rounded.Phone, contentDescription = null) },
                    label = { Text("Phone") },
                )
                SegmentedButton(
                    selected = authMethod == 1,
                    onClick = {
                        authMethod = 1
                        if (session.qrSvg == null) engineHost.telegramQrStart()
                    },
                    shape = SegmentedButtonDefaults.itemShape(index = 1, count = 2),
                    icon = { Icon(Icons.Rounded.QrCode2, contentDescription = null) },
                    label = { Text("QR Code") },
                )
            }
        }

        session.error?.let { err ->
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.errorContainer)) {
                Text(
                    text = err,
                    modifier = Modifier.padding(12.dp),
                    color = MaterialTheme.colorScheme.onErrorContainer,
                )
            }
        }

        if (session.awaiting2fa) {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow)) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Text("Two-Step Verification", style = MaterialTheme.typography.titleMedium)
                    session.passwordHint?.let { hint ->
                        Text("Hint: $hint", style = MaterialTheme.typography.bodySmall)
                    }
                    OutlinedTextField(
                        value = password,
                        onValueChange = { password = it },
                        modifier = Modifier.fillMaxWidth(),
                        label = { Text("2FA Cloud Password") },
                        visualTransformation = PasswordVisualTransformation(),
                        singleLine = true,
                    )
                    Button(
                        onClick = { engineHost.telegramVerify2fa(password) },
                        enabled = !session.checking && password.isNotEmpty(),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Rounded.Lock, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Verify Password")
                    }
                }
            }
        } else if (authMethod == 0) {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow)) {
                Column(
                    modifier = Modifier.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    if (!session.awaitingCode) {
                        OutlinedTextField(
                            value = phone,
                            onValueChange = { phone = it },
                            modifier = Modifier.fillMaxWidth(),
                            label = { Text("Phone number with country code") },
                            placeholder = { Text("+12345678900") },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Phone),
                            singleLine = true,
                        )
                        Button(
                            onClick = { engineHost.telegramSendCode(phone) },
                            enabled = !session.checking && phone.isNotBlank(),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(if (session.checking) "Sending..." else "Send Login Code")
                        }
                    } else {
                        Text(
                            text = "Enter the verification code sent to ${session.phone ?: "your Telegram"}",
                            style = MaterialTheme.typography.bodyMedium,
                        )
                        OutlinedTextField(
                            value = code,
                            onValueChange = { code = it },
                            modifier = Modifier.fillMaxWidth(),
                            label = { Text("Login Code") },
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            singleLine = true,
                        )
                        Button(
                            onClick = { engineHost.telegramVerifyCode(code) },
                            enabled = !session.checking && code.isNotBlank(),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Text(if (session.checking) "Verifying..." else "Sign In")
                        }
                    }
                }
            }
        } else {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow)) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(16.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    val qrSvg = session.qrSvg
                    if (qrSvg != null) {
                        QrSvgView(svg = qrSvg, modifier = Modifier.size(220.dp))
                        Text(
                            text = session.qrStatusMessage ?: "Scan in Telegram Settings -> Devices -> Link Desktop Device",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    } else {
                        CircularProgressIndicator()
                    }
                    OutlinedButton(onClick = { engineHost.telegramQrStart() }, enabled = !session.checking) {
                        Icon(Icons.Rounded.Refresh, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Refresh QR Code")
                    }
                }
            }
        }

        if (state.telegramAccounts.isNotEmpty()) {
            SectionHeading(title = "Saved Telegram Accounts")
            for (acc in state.telegramAccounts) {
                Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow)) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(12.dp),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(acc.label, style = MaterialTheme.typography.titleSmall)
                            Text(
                                text = acc.phoneRedacted ?: acc.id,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            OutlinedButton(onClick = { engineHost.restoreTelegramAccount(acc.id) }) {
                                Text("Use")
                            }
                            IconButton(onClick = { engineHost.removeTelegramAccount(acc.id) }) {
                                Icon(Icons.Rounded.Delete, contentDescription = "Delete account")
                            }
                        }
                    }
                }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun TelegramWorkspaceView(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
) {
    val scope = rememberCoroutineScope()
    var selectedChat by remember { mutableStateOf<TelegramChatDto?>(null) }
    var chatQuery by rememberSaveable { mutableStateOf("") }
    var mediaQuery by rememberSaveable { mutableStateOf("") }
    var mediaFilter by rememberSaveable { mutableStateOf("all") }
    var selectionMode by remember { mutableStateOf(false) }
    val selectedIds = remember { mutableStateListOf<Int>() }
    var showSaveAccountDialog by remember { mutableStateOf(false) }
    var channelInfoDialog by remember { mutableStateOf<TelegramFullChannelInfoDto?>(null) }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 16.dp, vertical = 10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        val selfInfo = state.telegramSession.selfInfo
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier.weight(1f),
            ) {
                if (selectedChat != null) {
                    IconButton(onClick = {
                        selectedChat = null
                        selectionMode = false
                        selectedIds.clear()
                    }) {
                        Icon(Icons.AutoMirrored.Rounded.ArrowBack, contentDescription = "Back to chats")
                    }
                }
                Column {
                    Text(
                        text = selectedChat?.title ?: (selfInfo?.firstName?.ifBlank { "Telegram" } ?: "Telegram"),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                    )
                    Text(
                        text = selectedChat?.chatType ?: (selfInfo?.username?.let { "@$it" } ?: state.telegramSession.phone ?: ""),
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }

            if (selectedChat == null) {
                Row {
                    IconButton(onClick = { showSaveAccountDialog = true }) {
                        Icon(Icons.Rounded.Add, contentDescription = "Save account")
                    }
                    IconButton(onClick = { engineHost.loadTelegramChats() }) {
                        Icon(Icons.Rounded.Refresh, contentDescription = "Refresh chats")
                    }
                    TextButton(onClick = { engineHost.telegramLogout() }) {
                        Text("Logout")
                    }
                }
            } else {
                TextButton(onClick = {
                    selectionMode = !selectionMode
                    if (!selectionMode) selectedIds.clear()
                }) {
                    Text(if (selectionMode) "Done" else "Select")
                }
            }
        }

        if (state.telegramActiveBatchId != null || !state.telegramTransferMessage.isNullOrBlank()) {
            Card(colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer)) {
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(12.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = state.telegramTransferMessage ?: "Batch download active",
                            style = MaterialTheme.typography.bodyMedium,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                            modifier = Modifier.weight(1f),
                        )
                        if (state.telegramActiveBatchId != null) {
                            TextButton(onClick = { engineHost.cancelTelegramBatch() }) {
                                Text("Cancel")
                            }
                        }
                    }
                    LinearProgressIndicator(
                        progress = { (state.telegramTransferPercent.toFloat() / 100f).coerceIn(0f, 1f) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            }
        }

        val currentChat = selectedChat
        if (currentChat == null) {
            OutlinedTextField(
                value = chatQuery,
                onValueChange = { chatQuery = it },
                modifier = Modifier.fillMaxWidth(),
                placeholder = { Text("Search chats & channels...") },
                leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                singleLine = true,
            )

            if (state.telegramChatsLoading && state.telegramChats.isEmpty()) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            } else {
                val filteredChats = remember(state.telegramChats, chatQuery) {
                    val q = chatQuery.trim().lowercase()
                    if (q.isEmpty()) state.telegramChats
                    else state.telegramChats.filter { it.title.lowercase().contains(q) }
                }
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(filteredChats, key = { it.id }) { chat ->
                        LaunchedEffect(chat.id) {
                            engineHost.requestTelegramChatPhoto(chat.id, chat.chatType)
                        }
                        Card(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    selectedChat = chat
                                    mediaFilter = "all"
                                    mediaQuery = ""
                                    engineHost.loadTelegramMedia(chat.id, chat.chatType)
                                },
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Base64Thumbnail(
                                    base64 = state.telegramChatPhotos[chat.id],
                                    contentDescription = chat.title,
                                    modifier = Modifier
                                        .size(44.dp)
                                        .clip(CircleShape),
                                    placeholder = {
                                        Box(
                                            modifier = Modifier
                                                .size(44.dp)
                                                .clip(CircleShape)
                                                .background(MaterialTheme.colorScheme.primaryContainer),
                                            contentAlignment = Alignment.Center,
                                        ) {
                                            Icon(
                                                imageVector = if (chat.chatType == "user") Icons.Rounded.Person else Icons.Rounded.Group,
                                                contentDescription = null,
                                            )
                                        }
                                    },
                                )
                                Spacer(modifier = Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = chat.title,
                                        style = MaterialTheme.typography.titleSmall,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = chat.chatType.replaceFirstChar { it.uppercase() },
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                if (chat.chatType == "channel" || chat.chatType == "group") {
                                    IconButton(onClick = {
                                        scope.launch {
                                            channelInfoDialog = engineHost.getTelegramChannelInfo(chat.id, chat.chatType)
                                        }
                                    }) {
                                        Icon(Icons.Rounded.Info, contentDescription = "Channel info")
                                    }
                                }
                            }
                        }
                    }
                }
            }
        } else {
            OutlinedTextField(
                value = mediaQuery,
                onValueChange = { mediaQuery = it },
                modifier = Modifier.fillMaxWidth(),
                placeholder = { Text("Search messages & files...") },
                leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                trailingIcon = {
                    if (mediaQuery.isNotBlank()) {
                        IconButton(onClick = {
                            mediaQuery = ""
                            engineHost.loadTelegramMedia(currentChat.id, currentChat.chatType, mediaFilter, "")
                        }) {
                            Icon(Icons.Rounded.Close, contentDescription = "Clear search")
                        }
                    }
                },
                singleLine = true,
            )

            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                FlowRow(
                    modifier = Modifier.weight(1f),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    for (chip in listOf("all" to "All", "video" to "Video", "photo" to "Photo", "audio" to "Audio", "document" to "Docs")) {
                        FilterChip(
                            selected = mediaFilter == chip.first,
                            onClick = {
                                mediaFilter = chip.first
                                engineHost.loadTelegramMedia(currentChat.id, currentChat.chatType, chip.first, mediaQuery)
                            },
                            label = { Text(chip.second) },
                        )
                    }
                }
                OutlinedButton(onClick = {
                    engineHost.loadTelegramMedia(currentChat.id, currentChat.chatType, mediaFilter, mediaQuery)
                }) {
                    Text("Go")
                }
            }

            if (selectionMode && selectedIds.isNotEmpty()) {
                Button(
                    onClick = {
                        val chosen = state.telegramMedia.filter { selectedIds.contains(it.messageId) }
                        engineHost.downloadTelegramBatch(currentChat, chosen)
                        selectionMode = false
                        selectedIds.clear()
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Icon(Icons.Rounded.Download, contentDescription = null)
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Download Selected (${selectedIds.size})")
                }
            }

            if (state.telegramMediaLoading) {
                Box(modifier = Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                    CircularProgressIndicator()
                }
            } else {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    items(state.telegramMedia, key = { it.messageId }) { item ->
                        LaunchedEffect(item.messageId) {
                            if (item.mediaType == "photo" || item.mediaType == "video") {
                                engineHost.requestTelegramThumbnail(currentChat.id, currentChat.chatType, item.messageId)
                            }
                        }
                        val thumbKey = "${currentChat.id}_${item.messageId}"
                        val batchStatus = state.telegramBatchProgress[item.messageId]
                        val isChecked = selectedIds.contains(item.messageId)

                        Card(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    if (selectionMode) {
                                        if (isChecked) selectedIds.remove(item.messageId) else selectedIds.add(item.messageId)
                                    }
                                },
                            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                if (selectionMode) {
                                    Checkbox(
                                        checked = isChecked,
                                        onCheckedChange = {
                                            if (it) selectedIds.add(item.messageId) else selectedIds.remove(item.messageId)
                                        },
                                    )
                                }
                                Base64Thumbnail(
                                    base64 = state.telegramThumbnails[thumbKey],
                                    contentDescription = item.fileName,
                                    modifier = Modifier
                                        .size(52.dp)
                                        .clip(RoundedCornerShape(8.dp)),
                                    placeholder = {
                                        Surface(
                                            modifier = Modifier.size(52.dp),
                                            shape = RoundedCornerShape(8.dp),
                                            color = MaterialTheme.colorScheme.secondaryContainer,
                                        ) {
                                            Box(contentAlignment = Alignment.Center) {
                                                val icon = when (item.mediaType) {
                                                    "video" -> Icons.Rounded.VideoFile
                                                    "photo" -> Icons.Rounded.Image
                                                    "audio" -> Icons.Rounded.AudioFile
                                                    else -> Icons.Rounded.Description
                                                }
                                                Icon(icon, contentDescription = null)
                                            }
                                        }
                                    },
                                )
                                Spacer(modifier = Modifier.width(12.dp))
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = item.fileName,
                                        style = MaterialTheme.typography.titleSmall,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    val sub = buildString {
                                        append(item.mediaType)
                                        append(" • ${formatBytes(item.fileSize)}")
                                        if (batchStatus != null) {
                                            append(" • ${batchStatus.status} (${batchStatus.percent.toInt()}%)")
                                        }
                                    }
                                    Text(
                                        text = sub,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                    item.caption?.takeIf { it.isNotBlank() }?.let { cap ->
                                        Text(
                                            text = cap,
                                            style = MaterialTheme.typography.bodySmall,
                                            maxLines = 1,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                IconButton(onClick = { engineHost.downloadTelegramSingle(currentChat, item) }) {
                                    Icon(Icons.Rounded.Download, contentDescription = "Download file")
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showSaveAccountDialog) {
        var label by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { showSaveAccountDialog = false },
            title = { Text("Save Current Account") },
            text = {
                OutlinedTextField(
                    value = label,
                    onValueChange = { label = it },
                    label = { Text("Account label") },
                    singleLine = true,
                )
            },
            confirmButton = {
                Button(onClick = {
                    engineHost.saveCurrentTelegramAccount(label)
                    showSaveAccountDialog = false
                }) { Text("Save") }
            },
            dismissButton = {
                TextButton(onClick = { showSaveAccountDialog = false }) { Text("Cancel") }
            },
        )
    }

    channelInfoDialog?.let { info ->
        AlertDialog(
            onDismissRequest = { channelInfoDialog = null },
            title = { Text(info.title) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    info.username?.let { Text("@$it") }
                    info.participantsCount?.let { Text("Members: $it") }
                    if (info.about.isNotBlank()) Text(info.about)
                }
            },
            confirmButton = {
                TextButton(onClick = { channelInfoDialog = null }) { Text("Close") }
            },
        )
    }
}
