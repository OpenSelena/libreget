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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.BatteryChargingFull
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Edit
import androidx.compose.material.icons.rounded.Folder
import androidx.compose.material.icons.rounded.Key
import androidx.compose.material.icons.rounded.Notifications
import androidx.compose.material.icons.rounded.QrCode2
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.UploadFile
import androidx.compose.material.icons.rounded.Visibility
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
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
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.openselena.libreget.nativeapp.CookieAccountEntryDto
import com.openselena.libreget.nativeapp.CookieHealthItemDto
import com.openselena.libreget.nativeapp.EngineUiState
import com.openselena.libreget.nativeapp.LibreGetEngineHost
import com.openselena.libreget.nativeapp.RuleActionsDto
import com.openselena.libreget.nativeapp.RuleConditionDto
import com.openselena.libreget.nativeapp.RuleDto
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

enum class MoreSection(val label: String) {
    NAMI("Nami"),
    COOKIES("Cookies"),
    SETTINGS("Settings"),
    RULES("Rules"),
}

private data class CookieLoginPreset(
    val label: String,
    val title: String,
    val url: String,
    val domains: List<String>,
    val waitForCookie: String? = null,
)

private val COOKIE_LOGIN_PRESETS = listOf(
    CookieLoginPreset(
        label = "YouTube",
        title = "Sign in to YouTube",
        url = "https://accounts.google.com/ServiceLogin?service=youtube",
        domains = listOf("youtube.com", "google.com"),
        waitForCookie = "SAPISID",
    ),
    CookieLoginPreset(
        label = "Instagram",
        title = "Sign in to Instagram",
        url = "https://www.instagram.com/accounts/login/",
        domains = listOf("instagram.com"),
        waitForCookie = "sessionid",
    ),
    CookieLoginPreset(
        label = "TikTok",
        title = "Sign in to TikTok",
        url = "https://www.tiktok.com/login",
        domains = listOf("tiktok.com"),
        waitForCookie = "sessionid",
    ),
    CookieLoginPreset(
        label = "Facebook",
        title = "Sign in to Facebook",
        url = "https://www.facebook.com/login",
        domains = listOf("facebook.com"),
        waitForCookie = "c_user",
    ),
    CookieLoginPreset(
        label = "X / Twitter",
        title = "Sign in to X",
        url = "https://x.com/i/flow/login",
        domains = listOf("x.com", "twitter.com"),
        waitForCookie = "auth_token",
    ),
    CookieLoginPreset(
        label = "Reddit",
        title = "Sign in to Reddit",
        url = "https://www.reddit.com/login/",
        domains = listOf("reddit.com"),
        waitForCookie = "reddit_session",
    ),
    CookieLoginPreset(
        label = "Twitch",
        title = "Sign in to Twitch",
        url = "https://www.twitch.tv/login",
        domains = listOf("twitch.tv"),
        waitForCookie = "auth-token",
    ),
)

@Composable
fun MoreScreen(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
    selectedSection: MoreSection,
    onSelectSection: (MoreSection) -> Unit,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
            val sections = MoreSection.entries
            sections.forEachIndexed { index, section ->
                SegmentedButton(
                    selected = selectedSection == section,
                    onClick = { onSelectSection(section) },
                    shape = SegmentedButtonDefaults.itemShape(index = index, count = sections.size),
                    label = { Text(section.label, maxLines = 1, overflow = TextOverflow.Ellipsis) },
                )
            }
        }

        when (selectedSection) {
            MoreSection.NAMI -> NamiSection(state = state, engineHost = engineHost)
            MoreSection.COOKIES -> CookiesSection(state = state, engineHost = engineHost, actions = actions)
            MoreSection.SETTINGS -> SettingsSection(state = state, engineHost = engineHost, actions = actions)
            MoreSection.RULES -> RulesSection(state = state, engineHost = engineHost)
        }

        Spacer(modifier = Modifier.height(20.dp))
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun NamiSection(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
) {
    var platform by rememberSaveable { mutableStateOf("instagram") }
    var profileInput by rememberSaveable { mutableStateOf("") }

    SectionHeading(
        title = "Nami Creator Profiles",
        subtitle = "Save creator profiles and pull new media using gallery-dl.",
    )

    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                listOf("instagram" to "Instagram", "tiktok" to "TikTok", "facebook" to "Facebook", "x" to "X").forEach { (id, label) ->
                    FilterChip(
                        selected = platform == id,
                        onClick = { platform = id },
                        label = { Text(label) },
                    )
                }
            }
            OutlinedTextField(
                value = profileInput,
                onValueChange = { profileInput = it },
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
                label = { Text("@username or creator URL") },
            )
            Button(
                onClick = {
                    val trimmed = profileInput.trim()
                    if (trimmed.isNotEmpty()) {
                        engineHost.saveNamiProfile(platform, trimmed)
                        profileInput = ""
                    }
                },
                enabled = profileInput.isNotBlank(),
            ) {
                Icon(Icons.Rounded.Add, contentDescription = null)
                Spacer(modifier = Modifier.width(6.dp))
                Text("Save Creator")
            }
        }
    }

    if (state.namiPulling || !state.namiPullStatus.isNullOrBlank()) {
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.secondaryContainer),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = state.namiPullStatus ?: "Pulling creator...",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSecondaryContainer,
                )
                if (state.namiPulling) {
                    LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
                }
            }
        }
    }

    if (state.namiProfiles.isEmpty()) {
        Text(
            text = "No saved creators yet.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    } else {
        state.namiProfiles.forEach { (plat, profiles) ->
            Text(
                text = plat.replaceFirstChar { it.uppercase() },
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            for (profile in profiles) {
                ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                    Column(
                        modifier = Modifier.padding(14.dp),
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    text = profile.username?.takeIf { it.isNotBlank() } ?: profile.url,
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                                Text(
                                    text = profile.url,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    maxLines = 1,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            IconButton(onClick = { engineHost.deleteNamiProfile(plat, profile.url) }) {
                                Icon(Icons.Rounded.Delete, contentDescription = "Delete profile")
                            }
                        }
                        FlowRow(
                            horizontalArrangement = Arrangement.spacedBy(6.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Button(
                                onClick = { engineHost.pullNamiCreator(plat, profile.url, "all") },
                                enabled = !state.namiPulling,
                            ) {
                                Icon(Icons.Rounded.Download, contentDescription = null)
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Pull All")
                            }
                            OutlinedButton(
                                onClick = { engineHost.pullNamiCreator(plat, profile.url, "videos") },
                                enabled = !state.namiPulling,
                            ) {
                                Text("Videos")
                            }
                            OutlinedButton(
                                onClick = { engineHost.pullNamiCreator(plat, profile.url, "images") },
                                enabled = !state.namiPulling,
                            ) {
                                Text("Photos")
                            }
                            if (plat == "instagram") {
                                OutlinedButton(
                                    onClick = { engineHost.pullNamiCreator(plat, profile.url, "stories") },
                                    enabled = !state.namiPulling,
                                ) {
                                    Text("Stories")
                                }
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
private fun CookiesSection(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
) {
    val scope = rememberCoroutineScope()
    var incognitoLogin by rememberSaveable { mutableStateOf(false) }
    var loginInFlight by remember { mutableStateOf(false) }
    var showCustomLoginDialog by remember { mutableStateOf(false) }
    var showPasteDialog by remember { mutableStateOf(false) }
    var showBiliQrDialog by remember { mutableStateOf(false) }
    var viewingCookiesTitle by remember { mutableStateOf<String?>(null) }
    var viewingCookiesJson by remember { mutableStateOf<String?>(null) }
    var renamingAccount by remember { mutableStateOf<Pair<String, CookieAccountEntryDto>?>(null) }

    SectionHeading(
        title = "Cookies & WebView Sign-In",
        subtitle = "Sign in using an embedded browser or import Netscape/JSON cookies.",
        trailing = {
            IconButton(onClick = { scope.launch { engineHost.refreshCookies() } }) {
                Icon(Icons.Rounded.Refresh, contentDescription = "Refresh cookies")
            }
        },
    )

    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    Text("Incognito login process", style = MaterialTheme.typography.titleSmall)
                    Text(
                        text = "Runs WebView in isolated :incognito_process and wipes session storage afterward.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
                Switch(checked = incognitoLogin, onCheckedChange = { incognitoLogin = it })
            }

            if (loginInFlight) {
                LinearProgressIndicator(modifier = Modifier.fillMaxWidth())
            }

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                for (preset in COOKIE_LOGIN_PRESETS) {
                    OutlinedButton(
                        enabled = !loginInFlight,
                        onClick = {
                            loginInFlight = true
                            scope.launch {
                                engineHost.launchWebViewLogin(
                                    url = preset.url,
                                    title = preset.title,
                                    cookieDomains = preset.domains,
                                    waitForCookie = preset.waitForCookie,
                                    incognito = incognitoLogin,
                                ).onSuccess { count ->
                                    engineHost.emitToast("Captured $count ${preset.label} cookies")
                                }.onFailure { err ->
                                    engineHost.emitToast(err.message ?: "Login cancelled")
                                }
                                loginInFlight = false
                            }
                        },
                    ) {
                        Icon(Icons.Rounded.Key, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text(preset.label)
                    }
                }
                OutlinedButton(
                    enabled = !loginInFlight,
                    onClick = { showCustomLoginDialog = true },
                ) {
                    Text("Custom URL")
                }
            }

            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                OutlinedButton(onClick = { showPasteDialog = true }) {
                    Text("Paste Cookies")
                }
                OutlinedButton(
                    onClick = {
                        actions.pickImportFile(arrayOf("text/plain", "application/json", "*/*")) { path ->
                            scope.launch {
                                val text = withContext(Dispatchers.IO) {
                                    runCatching { File(path).readText() }.getOrNull()
                                }
                                if (text.isNullOrBlank()) {
                                    engineHost.emitToast("Selected file is empty or unreadable")
                                } else {
                                    engineHost.importCookiesText(text, sourceUrl = null, alias = File(path).nameWithoutExtension)
                                        .onSuccess { engineHost.emitToast("Imported cookies") }
                                        .onFailure { engineHost.emitToast(it.message ?: "Cookie import failed") }
                                }
                            }
                        }
                    },
                ) {
                    Icon(Icons.Rounded.UploadFile, contentDescription = null)
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("Import File")
                }
            }
        }
    }

    Card(
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text("Bilibili Account & Watch Later", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                OutlinedButton(
                    enabled = !loginInFlight,
                    onClick = {
                        loginInFlight = true
                        scope.launch {
                            engineHost.bilibiliWebviewLogin()
                                .onSuccess { res -> engineHost.emitToast("Signed in: ${res.uname}") }
                                .onFailure { err -> engineHost.emitToast(err.message ?: "Bilibili login failed") }
                            loginInFlight = false
                        }
                    },
                ) {
                    Text("WebView Login")
                }
                OutlinedButton(onClick = { showBiliQrDialog = true }) {
                    Icon(Icons.Rounded.QrCode2, contentDescription = null)
                    Spacer(modifier = Modifier.width(6.dp))
                    Text("QR Login")
                }
                OutlinedButton(
                    onClick = {
                        scope.launch {
                            engineHost.bilibiliImportWatchLater()
                                .onSuccess { count -> engineHost.emitToast("Queued $count Watch Later videos") }
                                .onFailure { err -> engineHost.emitToast(err.message ?: "Watch Later import failed") }
                        }
                    },
                ) {
                    Text("Import Watch Later")
                }
            }
        }
    }

    val buckets = state.cookieList?.registry?.buckets.orEmpty()
    val healthMap: Map<Pair<String, String>, CookieHealthItemDto> = remember(state.cookieHealth) {
        state.cookieHealth?.items.orEmpty().associateBy { it.domain to it.slug }
    }

    if (buckets.isEmpty()) {
        Text(
            text = "No saved cookie buckets yet.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    } else {
        buckets.entries.forEach { (domain, bucket) ->
            ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                Column(
                    modifier = Modifier.padding(14.dp),
                    verticalArrangement = Arrangement.spacedBy(10.dp),
                ) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(domain, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                            Text(
                                text = "${bucket.accounts.size} account(s) • ${bucket.platformKind}",
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Switch(
                            checked = bucket.enabled,
                            onCheckedChange = { engineHost.setCookieBucketEnabled(domain, it) },
                        )
                    }

                    for (account in bucket.accounts) {
                        HorizontalDivider()
                        val health = healthMap[domain to account.slug]
                        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        text = account.alias.ifBlank { account.slug },
                                        style = MaterialTheme.typography.bodyMedium,
                                        fontWeight = FontWeight.Medium,
                                    )
                                    Text(
                                        text = "${account.cookieCount} cookies" +
                                            if (health != null) " • ${health.ageDays}d old" else "",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                if (health != null) {
                                    val (bg, fg) = when (health.status.lowercase()) {
                                        "fresh" -> MaterialTheme.colorScheme.tertiaryContainer to MaterialTheme.colorScheme.onTertiaryContainer
                                        "aging" -> MaterialTheme.colorScheme.secondaryContainer to MaterialTheme.colorScheme.onSecondaryContainer
                                        else -> MaterialTheme.colorScheme.errorContainer to MaterialTheme.colorScheme.onErrorContainer
                                    }
                                    StatusPill(label = health.status.uppercase(), containerColor = bg, contentColor = fg)
                                }
                            }
                            FlowRow(
                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                OutlinedButton(
                                    onClick = {
                                        scope.launch {
                                            val res = engineHost.testCookieAccount(domain, account.slug)
                                            engineHost.emitToast(res?.message ?: "Test completed")
                                        }
                                    },
                                ) {
                                    Text("Test")
                                }
                                OutlinedButton(
                                    onClick = {
                                        scope.launch {
                                            viewingCookiesTitle = "$domain (${account.alias.ifBlank { account.slug }})"
                                            viewingCookiesJson = engineHost.readCookieAccount(domain, account.slug)
                                        }
                                    },
                                ) {
                                    Icon(Icons.Rounded.Visibility, contentDescription = null)
                                    Spacer(modifier = Modifier.width(4.dp))
                                    Text("View")
                                }
                                OutlinedButton(onClick = { renamingAccount = domain to account }) {
                                    Icon(Icons.Rounded.Edit, contentDescription = null)
                                    Spacer(modifier = Modifier.width(4.dp))
                                    Text("Rename")
                                }
                                TextButton(onClick = { engineHost.deleteCookieAccount(domain, account.slug) }) {
                                    Text("Delete")
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    if (showCustomLoginDialog) {
        CustomWebViewLoginDialog(
            onDismiss = { showCustomLoginDialog = false },
            onLaunch = { url, domainFilter, alias ->
                showCustomLoginDialog = false
                loginInFlight = true
                scope.launch {
                    val domains = domainFilter.split(',')
                        .map { it.trim() }
                        .filter { it.isNotEmpty() }
                    engineHost.launchWebViewLogin(
                        url = url,
                        title = "Sign in",
                        cookieDomains = domains,
                        incognito = incognitoLogin,
                        alias = alias.takeIf { it.isNotBlank() },
                    ).onSuccess { count ->
                        engineHost.emitToast("Captured $count cookies")
                    }.onFailure { err ->
                        engineHost.emitToast(err.message ?: "Login cancelled")
                    }
                    loginInFlight = false
                }
            },
        )
    }

    if (showPasteDialog) {
        PasteCookiesDialog(
            onDismiss = { showPasteDialog = false },
            onImport = { content, sourceUrl, alias ->
                showPasteDialog = false
                scope.launch {
                    engineHost.importCookiesText(
                        content = content,
                        sourceUrl = sourceUrl.takeIf { it.isNotBlank() },
                        alias = alias.takeIf { it.isNotBlank() },
                    ).onSuccess {
                        engineHost.emitToast("Cookies imported")
                    }.onFailure { err ->
                        engineHost.emitToast(err.message ?: "Invalid cookies format")
                    }
                }
            },
        )
    }

    if (showBiliQrDialog) {
        BilibiliQrDialog(
            engineHost = engineHost,
            onDismiss = { showBiliQrDialog = false },
        )
    }

    if (viewingCookiesJson != null) {
        AlertDialog(
            onDismissRequest = {
                viewingCookiesTitle = null
                viewingCookiesJson = null
            },
            title = { Text(viewingCookiesTitle ?: "Saved Cookies") },
            text = {
                Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
                    Text(
                        text = viewingCookiesJson.orEmpty().take(12000),
                        style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                    )
                }
            },
            confirmButton = {
                TextButton(
                    onClick = {
                        actions.copyToClipboard(viewingCookiesJson.orEmpty())
                        engineHost.emitToast("Copied cookie JSON")
                    },
                ) {
                    Text("Copy")
                }
            },
            dismissButton = {
                TextButton(
                    onClick = {
                        viewingCookiesTitle = null
                        viewingCookiesJson = null
                    },
                ) {
                    Text("Close")
                }
            },
        )
    }

    renamingAccount?.let { (domain, account) ->
        var aliasText by remember(domain, account.slug) { mutableStateOf(account.alias.ifBlank { account.slug }) }
        AlertDialog(
            onDismissRequest = { renamingAccount = null },
            title = { Text("Rename Account") },
            text = {
                OutlinedTextField(
                    value = aliasText,
                    onValueChange = { aliasText = it },
                    singleLine = true,
                    label = { Text("Account label") },
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(
                    onClick = {
                        engineHost.renameCookieAccount(domain, account.slug, aliasText.trim())
                        renamingAccount = null
                    },
                    enabled = aliasText.isNotBlank(),
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                TextButton(onClick = { renamingAccount = null }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun CustomWebViewLoginDialog(
    onDismiss: () -> Unit,
    onLaunch: (url: String, domains: String, alias: String) -> Unit,
) {
    var url by remember { mutableStateOf("https://") }
    var domains by remember { mutableStateOf("") }
    var alias by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Custom Site Login") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = url,
                    onValueChange = { url = it },
                    singleLine = true,
                    label = { Text("Login URL") },
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = domains,
                    onValueChange = { domains = it },
                    singleLine = true,
                    label = { Text("Cookie domains (comma-separated, optional)") },
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = alias,
                    onValueChange = { alias = it },
                    singleLine = true,
                    label = { Text("Account label (optional)") },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { onLaunch(url.trim(), domains.trim(), alias.trim()) },
                enabled = url.startsWith("http://") || url.startsWith("https://"),
            ) {
                Text("Open Browser")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}

@Composable
private fun PasteCookiesDialog(
    onDismiss: () -> Unit,
    onImport: (content: String, sourceUrl: String, alias: String) -> Unit,
) {
    var content by remember { mutableStateOf("") }
    var sourceUrl by remember { mutableStateOf("") }
    var alias by remember { mutableStateOf("") }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Import Cookies") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = content,
                    onValueChange = { content = it },
                    label = { Text("Netscape cookies.txt or JSON array") },
                    minLines = 4,
                    maxLines = 8,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = sourceUrl,
                    onValueChange = { sourceUrl = it },
                    singleLine = true,
                    label = { Text("Source URL (optional)") },
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = alias,
                    onValueChange = { alias = it },
                    singleLine = true,
                    label = { Text("Account label (optional)") },
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        },
        confirmButton = {
            Button(
                onClick = { onImport(content.trim(), sourceUrl.trim(), alias.trim()) },
                enabled = content.isNotBlank(),
            ) {
                Text("Import")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}

@Composable
private fun BilibiliQrDialog(
    engineHost: LibreGetEngineHost,
    onDismiss: () -> Unit,
) {
    var svg by remember { mutableStateOf<String?>(null) }
    var statusText by remember { mutableStateOf("Generating QR code...") }

    LaunchedEffect(Unit) {
        val gen = engineHost.bilibiliQrGenerate()
        val session = gen.getOrNull()
        if (session == null) {
            statusText = gen.exceptionOrNull()?.message ?: "Failed to generate QR code"
            return@LaunchedEffect
        }
        svg = session.qrcodeSvg
        statusText = "Scan with the Bilibili app"
        while (true) {
            delay(2000L)
            val poll = engineHost.bilibiliQrPoll(session.qrcodeKey).getOrNull()
            when (poll?.status) {
                "success" -> {
                    engineHost.emitToast("Bilibili signed in: ${poll.uname ?: "Account"}")
                    onDismiss()
                    return@LaunchedEffect
                }
                "scanned" -> statusText = "QR scanned — confirm on device"
                "expired" -> {
                    statusText = "QR code expired. Close and try again."
                    return@LaunchedEffect
                }
            }
        }
    }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Bilibili QR Login") },
        text = {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
                modifier = Modifier.fillMaxWidth(),
            ) {
                val activeSvg = svg
                if (activeSvg != null) {
                    QrSvgView(svg = activeSvg, modifier = Modifier.size(210.dp))
                } else {
                    CircularProgressIndicator()
                }
                Text(statusText, style = MaterialTheme.typography.bodySmall)
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text("Close") }
        },
    )
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsSection(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
) {
    val scope = rememberCoroutineScope()
    val settings = state.settings
    val permissions = state.permissions
    var showResetConfirm by remember { mutableStateOf(false) }

    fun patchDownload(key: String, value: Any) {
        scope.launch {
            engineHost.updateSettingsPatch(JSONObject().put("download", JSONObject().put(key, value)))
        }
    }

    fun patchAppearance(key: String, value: Any) {
        scope.launch {
            engineHost.updateSettingsPatch(JSONObject().put("appearance", JSONObject().put(key, value)))
        }
    }

    SectionHeading(
        title = "Android & App Settings",
        subtitle = "Storage, permissions, downloader defaults, network proxy, and bundled engines.",
    )

    if (settings != null) {
        // Appearance
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Theme", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    listOf("system" to "System", "light" to "Light", "dark" to "Dark").forEach { (id, label) ->
                        FilterChip(
                            selected = settings.appearance.theme == id,
                            onClick = { patchAppearance("theme", id) },
                            label = { Text(label) },
                        )
                    }
                }
            }
        }
    }

    // Android Permissions & Share Tile
    if (permissions != null) {
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("Android Integration", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)

                if (permissions.notificationsRequired) {
                    PermissionActionLine(
                        icon = { Icon(Icons.Rounded.Notifications, contentDescription = null) },
                        title = "Download Notifications",
                        subtitle = if (permissions.notificationsGranted) "Granted" else "Tap Allow for foreground transfer progress",
                        granted = permissions.notificationsGranted,
                        onAction = actions.requestNotificationsPermission,
                    )
                }

                PermissionActionLine(
                    icon = { Icon(Icons.Rounded.BatteryChargingFull, contentDescription = null) },
                    title = "Background Battery Access",
                    subtitle = if (permissions.batteryOptimizationIgnored) "Unrestricted" else "Recommended for background downloads",
                    granted = permissions.batteryOptimizationIgnored,
                    onAction = actions.openBatteryOptimizationSettings,
                )

                if (permissions.legacyStorageRequired) {
                    PermissionActionLine(
                        icon = { Icon(Icons.Rounded.Folder, contentDescription = null) },
                        title = "Legacy Storage Write",
                        subtitle = if (permissions.legacyStorageGranted) "Granted" else "Required on Android 9 and below",
                        granted = permissions.legacyStorageGranted,
                        onAction = actions.requestLegacyStoragePermission,
                    )
                }

                if (permissions.allFilesSupported) {
                    PermissionActionLine(
                        icon = { Icon(Icons.Rounded.Security, contentDescription = null) },
                        title = "All-Files Storage Access",
                        subtitle = if (permissions.allFilesAccessGranted) "Granted (direct paths enabled)" else "Optional in GitHub APK build",
                        granted = permissions.allFilesAccessGranted,
                        onAction = actions.openAllFilesAccessSettings,
                    )
                }

                HorizontalDivider()
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text("Quick Download share target", style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                        Text(
                            text = "Adds \"Quick Download\" directly to Android's share sheet.",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Switch(
                        checked = permissions.quickDownloadAliasEnabled,
                        onCheckedChange = actions.toggleQuickDownloadAlias,
                    )
                }
            }
        }
    }

    if (settings != null) {
        // Storage Location
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Default Save Location", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                Text(
                    text = formatOutputPathDisplay(settings.download.defaultOutputDir),
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = { actions.pickSafFolder { uri -> patchDownload("default_output_dir", uri) } }) {
                        Icon(Icons.Rounded.Folder, contentDescription = null)
                        Spacer(modifier = Modifier.width(6.dp))
                        Text("Pick SAF Folder")
                    }
                    TextButton(onClick = { patchDownload("default_output_dir", "media://downloads") }) {
                        Text("Use System Downloads")
                    }
                }
            }
        }

        // Downloader Defaults
        var templateText by remember(settings.download.filenameTemplate) {
            mutableStateOf(settings.download.filenameTemplate)
        }
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Text("Downloader Defaults", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)

                Text("Default Video Quality", style = MaterialTheme.typography.labelLarge)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("best", "4k", "1080p", "720p", "480p").forEach { q ->
                        FilterChip(
                            selected = settings.download.videoQuality == q,
                            onClick = { patchDownload("video_quality", q) },
                            label = { Text(q.uppercase()) },
                        )
                    }
                }

                Text("Audio Extract Format", style = MaterialTheme.typography.labelLarge)
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    listOf("mp3", "m4a", "flac", "opus", "wav").forEach { fmt ->
                        FilterChip(
                            selected = settings.download.musicAudioFormat == fmt,
                            onClick = { patchDownload("music_audio_format", fmt) },
                            label = { Text(fmt.uppercase()) },
                        )
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text("Concurrent Downloads", style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                        Text(
                            text = "${settings.advanced.maxConcurrentDownloads} active slot(s)",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        OutlinedButton(
                            onClick = {
                                engineHost.updateMaxConcurrent((settings.advanced.maxConcurrentDownloads - 1).coerceAtLeast(1))
                            },
                            enabled = settings.advanced.maxConcurrentDownloads > 1,
                        ) { Text("−") }
                        OutlinedButton(
                            onClick = {
                                engineHost.updateMaxConcurrent((settings.advanced.maxConcurrentDownloads + 1).coerceAtMost(10))
                            },
                            enabled = settings.advanced.maxConcurrentDownloads < 10,
                        ) { Text("+") }
                    }
                }

                OutlinedTextField(
                    value = templateText,
                    onValueChange = { templateText = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("Filename Template") },
                    trailingIcon = {
                        if (templateText != settings.download.filenameTemplate && templateText.isNotBlank()) {
                            TextButton(onClick = { patchDownload("filename_template", templateText.trim()) }) {
                                Text("Save")
                            }
                        }
                    },
                )

                SettingsToggleRow(
                    title = "Organize by platform",
                    checked = settings.download.organizeByPlatform,
                    onCheckedChange = { patchDownload("organize_by_platform", it) },
                )
                SettingsToggleRow(
                    title = "Embed metadata",
                    checked = settings.download.embedMetadata,
                    onCheckedChange = { patchDownload("embed_metadata", it) },
                )
                SettingsToggleRow(
                    title = "Embed thumbnail",
                    checked = settings.download.embedThumbnail,
                    onCheckedChange = { patchDownload("embed_thumbnail", it) },
                )
                SettingsToggleRow(
                    title = "YouTube SponsorBlock",
                    checked = settings.download.youtubeSponsorblock,
                    onCheckedChange = { patchDownload("youtube_sponsorblock", it) },
                )
                SettingsToggleRow(
                    title = "Always use managed cookies",
                    checked = settings.download.alwaysUseManagedCookies,
                    onCheckedChange = { patchDownload("always_use_managed_cookies", it) },
                )
                SettingsToggleRow(
                    title = "Always prompt for folder",
                    checked = settings.download.alwaysAskPath,
                    onCheckedChange = { patchDownload("always_ask_path", it) },
                )
                SettingsToggleRow(
                    title = "Skip existing files",
                    checked = settings.download.skipExisting,
                    onCheckedChange = { patchDownload("skip_existing", it) },
                )
                SettingsToggleRow(
                    title = "Clipboard link detection",
                    checked = settings.download.clipboardDetection,
                    onCheckedChange = { patchDownload("clipboard_detection", it) },
                )
            }
        }

        // Bundled Tools
        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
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
                    Text("Bundled Tools & Versions", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                    IconButton(onClick = { engineHost.refreshDiagnostics() }) {
                        Icon(Icons.Rounded.Refresh, contentDescription = "Refresh tools")
                    }
                }
                state.dependencies.forEach { dep ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(dep.name, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                        Text(
                            text = buildString {
                                append(if (dep.installed) dep.version ?: "installed" else "missing")
                                append(" (")
                                append(dep.source)
                                append(")")
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    OutlinedButton(onClick = { engineHost.installOrUpdateDependency("yt-dlp", "stable", true) }) {
                        Text("Update yt-dlp")
                    }
                    OutlinedButton(onClick = { engineHost.installOrUpdateDependency("yt-dlp", "nightly", true) }) {
                        Text("yt-dlp Nightly")
                    }
                    OutlinedButton(onClick = { engineHost.installOrUpdateDependency("gallery-dl", null, true) }) {
                        Text("Update gallery-dl")
                    }
                }
            }
        }

        // Proxy & User-Agent
        var proxyEnabled by remember(settings.proxy.enabled) { mutableStateOf(settings.proxy.enabled) }
        var proxyType by remember(settings.proxy.proxyType) { mutableStateOf(settings.proxy.proxyType) }
        var proxyHost by remember(settings.proxy.host) { mutableStateOf(settings.proxy.host) }
        var proxyPort by remember(settings.proxy.port) { mutableStateOf(settings.proxy.port.toString()) }
        var proxyUser by remember(settings.proxy.username) { mutableStateOf(settings.proxy.username) }
        var proxyPass by remember(settings.proxy.password) { mutableStateOf(settings.proxy.password) }
        var userAgent by remember(settings.advanced.userAgent) { mutableStateOf(settings.advanced.userAgent) }

        Card(
            colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerLow),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text("Network, Proxy & User-Agent", style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.SemiBold)
                SettingsToggleRow(
                    title = "Enable Proxy",
                    checked = proxyEnabled,
                    onCheckedChange = { proxyEnabled = it },
                )
                if (proxyEnabled) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf("http", "socks5").forEach { kind ->
                            FilterChip(
                                selected = proxyType == kind,
                                onClick = { proxyType = kind },
                                label = { Text(kind.uppercase()) },
                            )
                        }
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        OutlinedTextField(
                            value = proxyHost,
                            onValueChange = { proxyHost = it },
                            label = { Text("Host") },
                            singleLine = true,
                            modifier = Modifier.weight(2f),
                        )
                        OutlinedTextField(
                            value = proxyPort,
                            onValueChange = { proxyPort = it },
                            label = { Text("Port") },
                            singleLine = true,
                            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                            modifier = Modifier.weight(1f),
                        )
                    }
                    OutlinedTextField(
                        value = proxyUser,
                        onValueChange = { proxyUser = it },
                        label = { Text("Username (optional)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = proxyPass,
                        onValueChange = { proxyPass = it },
                        label = { Text("Password (optional)") },
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                OutlinedTextField(
                    value = userAgent,
                    onValueChange = { userAgent = it },
                    label = { Text("Custom User-Agent (optional)") },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = {
                        val portNum = proxyPort.toIntOrNull()?.coerceIn(1, 65535) ?: 8080
                        scope.launch {
                            engineHost.updateSettingsPatch(
                                JSONObject()
                                    .put(
                                        "proxy",
                                        JSONObject()
                                            .put("enabled", proxyEnabled)
                                            .put("proxy_type", proxyType)
                                            .put("host", proxyHost.trim())
                                            .put("port", portNum)
                                            .put("username", proxyUser)
                                            .put("password", proxyPass),
                                    )
                                    .put("advanced", JSONObject().put("user_agent", userAgent.trim())),
                            ).onSuccess {
                                engineHost.emitToast("Network settings saved")
                            }
                        }
                    },
                ) {
                    Text("Save Network Settings")
                }
            }
        }

        OutlinedButton(
            onClick = { showResetConfirm = true },
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Reset Settings to Defaults")
        }
    }

    if (showResetConfirm) {
        AlertDialog(
            onDismissRequest = { showResetConfirm = false },
            title = { Text("Reset Settings?") },
            text = { Text("All downloader, appearance, and proxy preferences will revert to defaults.") },
            confirmButton = {
                Button(
                    onClick = {
                        engineHost.resetSettings()
                        showResetConfirm = false
                    },
                ) {
                    Text("Reset")
                }
            },
            dismissButton = {
                TextButton(onClick = { showResetConfirm = false }) { Text("Cancel") }
            },
        )
    }
}

@Composable
private fun PermissionActionLine(
    icon: @Composable () -> Unit,
    title: String,
    subtitle: String,
    granted: Boolean,
    onAction: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(modifier = Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            icon()
            Spacer(modifier = Modifier.width(10.dp))
            Column {
                Text(title, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                Text(subtitle, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
        Spacer(modifier = Modifier.width(8.dp))
        if (granted) {
            StatusPill(
                label = "Ready",
                containerColor = MaterialTheme.colorScheme.tertiaryContainer,
                contentColor = MaterialTheme.colorScheme.onTertiaryContainer,
            )
        } else {
            OutlinedButton(onClick = onAction) { Text("Allow") }
        }
    }
}

@Composable
private fun SettingsToggleRow(
    title: String,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            text = title,
            modifier = Modifier.weight(1f),
            style = MaterialTheme.typography.bodyMedium,
        )
        Switch(checked = checked, onCheckedChange = onCheckedChange)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RulesSection(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
) {
    val scope = rememberCoroutineScope()
    var showAddRuleDialog by remember { mutableStateOf(false) }
    var showAddTemplateDialog by remember { mutableStateOf(false) }

    SectionHeading(
        title = "Automation Rules",
        subtitle = "Auto-apply quality, audio mode, or folder overrides when URLs match.",
        trailing = {
            OutlinedButton(onClick = { showAddRuleDialog = true }) {
                Icon(Icons.Rounded.Add, contentDescription = null)
                Spacer(modifier = Modifier.width(4.dp))
                Text("Add")
            }
        },
    )

    if (state.rules.isEmpty()) {
        Text(
            text = "No automation rules configured.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    } else {
        state.rules.forEachIndexed { idx, rule ->
            ElevatedCard(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(14.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                        Text(
                            text = rule.name.ifBlank { "Rule ${idx + 1}" },
                            style = MaterialTheme.typography.titleSmall,
                            fontWeight = FontWeight.SemiBold,
                        )
                        Text(
                            text = "${rule.whenCondition.kind}: ${rule.whenCondition.value}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        val acts = buildList {
                            rule.then.quality?.let { add("quality=$it") }
                            if (rule.then.audioOnly == true) add("audio only")
                            rule.then.outputDir?.let { add("dir=${formatOutputPathDisplay(it)}") }
                        }.joinToString(" • ")
                        if (acts.isNotEmpty()) {
                            Text(
                                text = acts,
                                style = MaterialTheme.typography.labelSmall,
                                color = MaterialTheme.colorScheme.primary,
                            )
                        }
                    }
                    Switch(
                        checked = rule.enabled,
                        onCheckedChange = { enabled ->
                            val updated = state.rules.mapIndexed { i, r ->
                                if (i == idx) r.copy(enabled = enabled) else r
                            }
                            scope.launch { engineHost.saveRules(updated) }
                        },
                    )
                    IconButton(
                        onClick = {
                            val updated = state.rules.filterIndexed { i, _ -> i != idx }
                            scope.launch { engineHost.saveRules(updated) }
                        },
                    ) {
                        Icon(Icons.Rounded.Delete, contentDescription = "Delete rule")
                    }
                }
            }
        }
    }

    HorizontalDivider(modifier = Modifier.padding(vertical = 4.dp))

    SectionHeading(
        title = "yt-dlp Argument Templates",
        subtitle = "Reusable CLI flag presets available in Download -> Custom Args.",
        trailing = {
            OutlinedButton(onClick = { showAddTemplateDialog = true }) {
                Icon(Icons.Rounded.Add, contentDescription = null)
                Spacer(modifier = Modifier.width(4.dp))
                Text("Add")
            }
        },
    )

    if (state.ytTemplates.isEmpty()) {
        Text(
            text = "No argument templates saved yet.",
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    } else {
        for (tpl in state.ytTemplates) {
            Surface(
                shape = MaterialTheme.shapes.medium,
                color = MaterialTheme.colorScheme.surfaceContainerLow,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Row(
                    modifier = Modifier.padding(12.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(tpl.name, style = MaterialTheme.typography.titleSmall, fontWeight = FontWeight.Medium)
                        Text(
                            text = tpl.args.joinToString(" "),
                            style = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    IconButton(onClick = { scope.launch { engineHost.deleteTemplate(tpl.id) } }) {
                        Icon(Icons.Rounded.Delete, contentDescription = "Delete template")
                    }
                }
            }
        }
    }

    if (showAddRuleDialog) {
        AddRuleDialog(
            onDismiss = { showAddRuleDialog = false },
            onSave = { rule ->
                showAddRuleDialog = false
                scope.launch { engineHost.saveRules(state.rules + rule) }
            },
        )
    }

    if (showAddTemplateDialog) {
        var name by remember { mutableStateOf("") }
        var argsText by remember { mutableStateOf("--write-subs --embed-subs") }
        AlertDialog(
            onDismissRequest = { showAddTemplateDialog = false },
            title = { Text("Add yt-dlp Template") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = name,
                        onValueChange = { name = it },
                        singleLine = true,
                        label = { Text("Template name") },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    OutlinedTextField(
                        value = argsText,
                        onValueChange = { argsText = it },
                        minLines = 2,
                        maxLines = 4,
                        label = { Text("Arguments") },
                        textStyle = MaterialTheme.typography.bodySmall.copy(fontFamily = FontFamily.Monospace),
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val parsedArgs = argsText.trim().split(Regex("\\s+")).filter { it.isNotEmpty() }
                        if (name.isNotBlank() && parsedArgs.isNotEmpty()) {
                            scope.launch { engineHost.saveTemplate(null, name.trim(), parsedArgs) }
                            showAddTemplateDialog = false
                        }
                    },
                    enabled = name.isNotBlank() && argsText.isNotBlank(),
                ) {
                    Text("Save")
                }
            },
            dismissButton = {
                TextButton(onClick = { showAddTemplateDialog = false }) { Text("Cancel") }
            },
        )
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AddRuleDialog(
    onDismiss: () -> Unit,
    onSave: (RuleDto) -> Unit,
) {
    var name by remember { mutableStateOf("") }
    var kind by remember { mutableStateOf("host_is") }
    var matchValue by remember { mutableStateOf("") }
    var quality by remember { mutableStateOf("best") }
    var audioOnly by remember { mutableStateOf(false) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text("Add Automation Rule") },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    singleLine = true,
                    label = { Text("Rule name") },
                    modifier = Modifier.fillMaxWidth(),
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("host_is" to "Host", "url_contains" to "URL Contains", "platform_is" to "Platform").forEach { (id, label) ->
                        FilterChip(selected = kind == id, onClick = { kind = id }, label = { Text(label) })
                    }
                }
                OutlinedTextField(
                    value = matchValue,
                    onValueChange = { matchValue = it },
                    singleLine = true,
                    label = { Text("Match value (e.g. youtube.com)") },
                    modifier = Modifier.fillMaxWidth(),
                )
                FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("best", "1080p", "720p").forEach { q ->
                        FilterChip(selected = quality == q, onClick = { quality = q }, label = { Text(q.uppercase()) })
                    }
                }
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(checked = audioOnly, onCheckedChange = { audioOnly = it })
                    Text("Audio only")
                }
            }
        },
        confirmButton = {
            Button(
                onClick = {
                    onSave(
                        RuleDto(
                            enabled = true,
                            name = name.trim().ifBlank { matchValue.trim() },
                            whenCondition = RuleConditionDto(kind = kind, value = matchValue.trim()),
                            then = RuleActionsDto(
                                quality = if (audioOnly) null else quality,
                                audioOnly = if (audioOnly) true else null,
                            ),
                        ),
                    )
                },
                enabled = matchValue.isNotBlank(),
            ) {
                Text("Save Rule")
            }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text("Cancel") }
        },
    )
}
