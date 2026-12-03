package com.openselena.libreget.nativeapp

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.rounded.List
import androidx.compose.material.icons.automirrored.rounded.Send
import androidx.compose.material.icons.rounded.Download
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material.icons.rounded.Warning
import androidx.compose.material3.Badge
import androidx.compose.material3.BadgedBox
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.openselena.libreget.androidbridge.UriContentUtils
import com.openselena.libreget.nativeapp.ui.ActivityActions
import com.openselena.libreget.nativeapp.ui.DownloadScreen
import com.openselena.libreget.nativeapp.ui.MoreScreen
import com.openselena.libreget.nativeapp.ui.MoreSection
import com.openselena.libreget.nativeapp.ui.OnboardingSheet
import com.openselena.libreget.nativeapp.ui.QueueScreen
import com.openselena.libreget.nativeapp.ui.TelegramScreen
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

private enum class MainTab(val label: String) {
    DOWNLOAD("Download"),
    QUEUE("Queue"),
    TELEGRAM("Telegram"),
    MORE("More"),
}

class MainActivity : ComponentActivity() {
    private val engineHost: LibreGetEngineHost
        get() = (application as LibreGetApplication).engineHost

    private val activityScope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)

    private var pendingSafCallback: ((String) -> Unit)? = null
    private var pendingImportCallback: ((String) -> Unit)? = null

    private val authLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) { result ->
        engineHost.authCoordinator.completeActivityResult(result.resultCode, result.data)
    }

    private val requestNotificationsLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        engineHost.refreshPermissions()
        engineHost.emitToast(
            if (granted) "Notifications enabled" else "Notifications permission denied",
        )
    }

    private val requestLegacyStorageLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        engineHost.refreshPermissions()
        engineHost.emitToast(
            if (granted) "Storage permission granted" else "Storage permission denied",
        )
    }

    private val settingsResultLauncher = registerForActivityResult(
        ActivityResultContracts.StartActivityForResult(),
    ) {
        engineHost.refreshPermissions()
    }

    private val safFolderLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri ->
        val callback = pendingSafCallback
        pendingSafCallback = null
        if (uri != null) {
            runCatching {
                contentResolver.takePersistableUriPermission(
                    uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION,
                )
            }
            callback?.invoke(uri.toString())
        }
    }

    private val importFileLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocument(),
    ) { uri ->
        val callback = pendingImportCallback
        pendingImportCallback = null
        if (uri != null && callback != null) {
            activityScope.launch {
                val imported = withContext(Dispatchers.IO) {
                    UriContentUtils.copyUriToSandbox(this@MainActivity, uri)
                }
                if (imported != null) {
                    callback(imported.path)
                } else {
                    engineHost.emitToast("Failed to read selected file")
                }
            }
        }
    }

    private val activityActions: ActivityActions by lazy {
        ActivityActions(
            requestNotificationsPermission = {
                if (Build.VERSION.SDK_INT >= 33) {
                    val snapshot = AndroidPermissions.snapshot(this)
                    if (!snapshot.notificationsGranted) {
                        requestNotificationsLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)
                    } else {
                        settingsResultLauncher.launch(AndroidPermissions.appDetailsSettingsIntent(this))
                    }
                } else {
                    engineHost.refreshPermissions()
                }
            },
            requestLegacyStoragePermission = {
                if (Build.VERSION.SDK_INT <= 28) {
                    requestLegacyStorageLauncher.launch(Manifest.permission.WRITE_EXTERNAL_STORAGE)
                } else {
                    engineHost.refreshPermissions()
                }
            },
            openBatteryOptimizationSettings = {
                settingsResultLauncher.launch(AndroidPermissions.batteryOptimizationIntent(this))
            },
            openAllFilesAccessSettings = {
                settingsResultLauncher.launch(AndroidPermissions.allFilesAccessIntent(this))
            },
            toggleQuickDownloadAlias = { enabled ->
                val actual = AndroidPermissions.setQuickDownloadAliasEnabled(this, enabled)
                engineHost.refreshPermissions()
                engineHost.emitToast(
                    if (actual) "Quick Download added to share sheet" else "Quick Download removed from share sheet",
                )
            },
            pickSafFolder = { onPicked ->
                pendingSafCallback = onPicked
                safFolderLauncher.launch(null)
            },
            pickImportFile = { mimeTypes, onPicked ->
                pendingImportCallback = onPicked
                importFileLauncher.launch(mimeTypes)
            },
            readClipboard = {
                runCatching {
                    val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    cm?.primaryClip
                        ?.takeIf { it.itemCount > 0 }
                        ?.getItemAt(0)
                        ?.coerceToText(this)
                        ?.toString()
                        ?.takeIf { it.isNotBlank() }
                }.getOrNull()
            },
            copyToClipboard = { text ->
                runCatching {
                    val cm = getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
                    cm?.setPrimaryClip(ClipData.newPlainText("LibreGet", text))
                }
            },
        )
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        engineHost.authCoordinator.attachLauncher { intent ->
            authLauncher.launch(intent)
        }
        handleIncomingIntent(intent)

        setContent {
            val state by engineHost.uiState.collectAsStateWithLifecycle()
            val themeMode = state.settings?.appearance?.theme ?: "system"
            LibreGetTheme(themeMode = themeMode) {
                LibreGetMainApp(
                    state = state,
                    engineHost = engineHost,
                    actions = activityActions,
                )
            }
        }
    }

    override fun onStart() {
        super.onStart()
        engineHost.isAppInForeground = true
    }

    override fun onResume() {
        super.onResume()
        engineHost.refreshPermissions()
    }

    override fun onStop() {
        engineHost.isAppInForeground = false
        super.onStop()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent)
    }

    override fun onDestroy() {
        engineHost.authCoordinator.detachLauncher()
        pendingSafCallback = null
        pendingImportCallback = null
        activityScope.cancel()
        super.onDestroy()
    }

    private fun handleIncomingIntent(intent: Intent?) {
        val payload = ShareIntentBridge.parseIntent(intent) ?: return
        engineHost.submitIncomingUrl(payload.primaryUrl, openConfigurator = true)
    }
}

@Composable
private fun LibreGetTheme(
    themeMode: String,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val dark = when (themeMode) {
        "dark" -> true
        "light" -> false
        else -> systemDark
    }
    val colorScheme = when {
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val ctx = LocalContext.current
            if (dark) dynamicDarkColorScheme(ctx) else dynamicLightColorScheme(ctx)
        }
        dark -> darkColorScheme()
        else -> lightColorScheme()
    }
    MaterialTheme(colorScheme = colorScheme, content = content)
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun LibreGetMainApp(
    state: EngineUiState,
    engineHost: LibreGetEngineHost,
    actions: ActivityActions,
) {
    val scope = rememberCoroutineScope()
    val snackbarHostState = remember { SnackbarHostState() }
    var selectedTab by rememberSaveable { mutableStateOf(MainTab.DOWNLOAD) }
    var moreSection by rememberSaveable { mutableStateOf(MoreSection.SETTINGS) }

    LaunchedEffect(Unit) {
        engineHost.toastFlow.collect { msg ->
            snackbarHostState.showSnackbar(msg)
        }
    }

    LaunchedEffect(state.incomingRequest?.seq) {
        if (state.incomingRequest != null) {
            selectedTab = MainTab.DOWNLOAD
        }
    }

    val activeDownloadCount = remember(state.queueItems) {
        state.queueItems.count {
            it.status == QueueStatusDto.Active || it.status == QueueStatusDto.Queued
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = {
                    Column {
                        Text(
                            text = "LibreGet",
                            style = MaterialTheme.typography.titleLarge,
                            fontWeight = FontWeight.SemiBold,
                        )
                        val subtitle = when {
                            activeDownloadCount > 0 -> "$activeDownloadCount active download(s)"
                            state.initializing -> "Starting Rust engine..."
                            state.initError != null -> "Engine error"
                            else -> {
                                val ver = state.runtimeStatus?.version?.takeIf { it.isNotBlank() }
                                if (ver != null) "v$ver • Native Android" else "Native Android core"
                            }
                        }
                        Text(
                            text = subtitle,
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                },
                actions = {
                    if (state.initError != null || state.initializing) {
                        IconButton(onClick = { engineHost.refreshDiagnostics() }) {
                            Icon(Icons.Rounded.Refresh, contentDescription = "Reload engine")
                        }
                    }
                },
            )
        },
        snackbarHost = { SnackbarHost(hostState = snackbarHostState) },
        bottomBar = {
            NavigationBar {
                MainTab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = selectedTab == tab,
                        onClick = { selectedTab = tab },
                        icon = {
                            if (tab == MainTab.QUEUE && activeDownloadCount > 0) {
                                BadgedBox(
                                    badge = {
                                        Badge {
                                            Text(activeDownloadCount.toString())
                                        }
                                    },
                                ) {
                                    Icon(Icons.AutoMirrored.Rounded.List, contentDescription = tab.label)
                                }
                            } else {
                                val vector = when (tab) {
                                    MainTab.DOWNLOAD -> Icons.Rounded.Download
                                    MainTab.QUEUE -> Icons.AutoMirrored.Rounded.List
                                    MainTab.TELEGRAM -> Icons.AutoMirrored.Rounded.Send
                                    MainTab.MORE -> Icons.Rounded.Tune
                                }
                                Icon(vector, contentDescription = tab.label)
                            }
                        },
                        label = {
                            Text(tab.label, maxLines = 1, overflow = TextOverflow.Ellipsis)
                        },
                    )
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            when {
                state.initializing && state.settings == null -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        CircularProgressIndicator()
                        Spacer(modifier = Modifier.height(14.dp))
                        Text(
                            text = "Initializing native Rust core...",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
                state.initError != null && !state.ready -> {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(24.dp),
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Card(
                            colors = CardDefaults.cardColors(
                                containerColor = MaterialTheme.colorScheme.errorContainer,
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(
                                modifier = Modifier.padding(18.dp),
                                verticalArrangement = Arrangement.spacedBy(10.dp),
                            ) {
                                Icon(
                                    Icons.Rounded.Warning,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onErrorContainer,
                                )
                                Text(
                                    text = "Engine failed to start",
                                    style = MaterialTheme.typography.titleMedium,
                                    fontWeight = FontWeight.SemiBold,
                                    color = MaterialTheme.colorScheme.onErrorContainer,
                                )
                                Text(
                                    text = state.initError,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = MaterialTheme.colorScheme.onErrorContainer,
                                )
                                Button(onClick = { engineHost.refreshDiagnostics() }) {
                                    Icon(Icons.Rounded.Refresh, contentDescription = null)
                                    Spacer(modifier = Modifier.width(6.dp))
                                    Text("Retry")
                                }
                            }
                        }
                    }
                }
                else -> {
                    when (selectedTab) {
                        MainTab.DOWNLOAD -> DownloadScreen(
                            state = state,
                            engineHost = engineHost,
                            actions = actions,
                            onOpenQueueTab = { selectedTab = MainTab.QUEUE },
                        )
                        MainTab.QUEUE -> QueueScreen(
                            state = state,
                            engineHost = engineHost,
                            actions = actions,
                            onJumpToDownload = { selectedTab = MainTab.DOWNLOAD },
                            onJumpToCookies = {
                                moreSection = MoreSection.COOKIES
                                selectedTab = MainTab.MORE
                            },
                        )
                        MainTab.TELEGRAM -> TelegramScreen(
                            state = state,
                            engineHost = engineHost,
                        )
                        MainTab.MORE -> MoreScreen(
                            state = state,
                            engineHost = engineHost,
                            actions = actions,
                            selectedSection = moreSection,
                            onSelectSection = { moreSection = it },
                        )
                    }
                }
            }
        }
    }

    val activeSettings = state.settings
    if (activeSettings != null && !activeSettings.onboardingCompleted) {
        OnboardingSheet(
            settings = activeSettings,
            permissions = state.permissions,
            actions = actions,
            onSelectOutputDir = { uri ->
                scope.launch {
                    engineHost.updateSettingsPatch(
                        JSONObject().put("download", JSONObject().put("default_output_dir", uri)),
                    )
                }
            },
            onComplete = { engineHost.completeOnboarding() },
        )
    }
}
