package com.openselena.libreget.nativeapp

import android.content.Context
import androidx.compose.runtime.Immutable
import com.openselena.libreget.androidbridge.DownloadForegroundService
import com.openselena.libreget.androidbridge.ServiceActionBridge
import com.openselena.libreget.ffi.FfiException
import com.openselena.libreget.ffi.LibreGetEngine
import java.io.File
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

@Immutable
data class IncomingRequestState(
    val url: String,
    val openConfigurator: Boolean,
    val seq: Long,
)

@Immutable
data class TelegramSessionUiState(
    val checking: Boolean = true,
    val authenticated: Boolean = false,
    val phone: String? = null,
    val selfInfo: TelegramSelfDto? = null,
    val awaitingCode: Boolean = false,
    val awaiting2fa: Boolean = false,
    val passwordHint: String? = null,
    val qrSvg: String? = null,
    val qrStatusMessage: String? = null,
    val error: String? = null,
)

@Immutable
data class EngineUiState(
    val initializing: Boolean = true,
    val ready: Boolean = false,
    val initError: String? = null,
    val runtimeStatus: RuntimeStatusSnapshotDto? = null,
    val settings: AppSettingsFullDto? = null,
    val dependencies: List<DependencyStatusDto> = emptyList(),
    val permissions: AndroidPermissionsState? = null,
    val detecting: Boolean = false,
    val detectError: String? = null,
    val lastDetection: PlatformDetectionDto? = null,
    val mediaPreviews: Map<String, MediaPreviewEventDto> = emptyMap(),
    val queueItems: List<QueueItemDto> = emptyList(),
    val historyItems: List<HistoryEntryDto> = emptyList(),
    val recoveryItems: List<RecoveryItemDto> = emptyList(),
    val logsByDownloadId: Map<Long, List<String>> = emptyMap(),
    val cookieList: CookieListResponseDto? = null,
    val cookieHealth: CookieHealthResponseDto? = null,
    val rules: List<RuleDto> = emptyList(),
    val ytTemplates: List<YtTemplateDto> = emptyList(),
    val namiProfiles: Map<String, List<NamiProfileDto>> = emptyMap(),
    val namiPullStatus: String? = null,
    val namiPulling: Boolean = false,
    val telegramSession: TelegramSessionUiState = TelegramSessionUiState(),
    val telegramChats: List<TelegramChatDto> = emptyList(),
    val telegramChatsLoading: Boolean = false,
    val telegramMedia: List<TelegramMediaItemDto> = emptyList(),
    val telegramMediaLoading: Boolean = false,
    val telegramAccounts: List<TelegramAccountEntryDto> = emptyList(),
    val telegramThumbnails: Map<String, String> = emptyMap(),
    val telegramChatPhotos: Map<Long, String> = emptyMap(),
    val telegramBatchProgress: Map<Int, TelegramBatchFileStatusDto> = emptyMap(),
    val telegramActiveBatchId: Long? = null,
    val telegramTransferMessage: String? = null,
    val telegramTransferPercent: Double = 0.0,
    val incomingRequest: IncomingRequestState? = null,
    val recentEvents: List<EngineEventRecord> = emptyList(),
)

class LibreGetEngineHost(context: Context) {
    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val eventSeq = AtomicLong(1L)
    private val incomingSeq = AtomicLong(1L)
    private val engineDeferred = CompletableDeferred<LibreGetEngine>()
    private val notifiedTerminalIds = ConcurrentHashMap.newKeySet<Long>()
    private val lastProgressNotificationSyncMs = AtomicLong(0L)

    @Volatile
    var isAppInForeground: Boolean = false

    val authCoordinator = AuthCoordinator()
    private val nativeAuthBridge = NativeAuthBridgeImpl(appContext, authCoordinator)

    @Volatile
    private var engine: LibreGetEngine? = null

    private val _uiState = MutableStateFlow(
        EngineUiState(permissions = AndroidPermissions.snapshot(appContext)),
    )
    val uiState: StateFlow<EngineUiState> = _uiState.asStateFlow()

    private val _toastFlow = MutableSharedFlow<String>(extraBufferCapacity = 32)
    val toastFlow: SharedFlow<String> = _toastFlow.asSharedFlow()

    init {
        ServiceActionBridge.setListener { action ->
            val currentEngine = engine ?: return@setListener
            scope.launch {
                runCatching {
                    when (action) {
                        "pauseAll", "timeout" -> currentEngine.pauseAll()
                        "cancelAll" -> currentEngine.cancelAll()
                    }
                }
            }
        }
        scope.launch {
            initializeEngine()
        }
    }

    fun emitToast(message: String) {
        if (message.isNotBlank()) {
            _toastFlow.tryEmit(message)
        }
    }

    fun refreshPermissions() {
        _uiState.update { it.copy(permissions = AndroidPermissions.snapshot(appContext)) }
    }

    fun submitIncomingUrl(url: String, openConfigurator: Boolean = true) {
        val normalized = ShareIntentBridge.normalizeIncomingUrl(url) ?: url.trim()
        if (normalized.isEmpty()) return
        _uiState.update {
            it.copy(
                incomingRequest = IncomingRequestState(
                    url = normalized,
                    openConfigurator = openConfigurator,
                    seq = incomingSeq.getAndIncrement(),
                ),
            )
        }
        detectUrl(normalized)
        scope.launch { prefetchMediaInfo(normalized, null) }
    }

    fun consumeIncomingRequest(seq: Long) {
        _uiState.update { state ->
            if (state.incomingRequest?.seq == seq) {
                state.copy(incomingRequest = null)
            } else {
                state
            }
        }
    }

    fun enqueueQuickShare(
        urls: List<String>,
        mode: String? = null,
        quality: String? = null,
        outputDir: String? = null,
    ) {
        val clean = urls.mapNotNull { ShareIntentBridge.normalizeIncomingUrl(it) }
        if (clean.isEmpty()) return
        scope.launch {
            try {
                val activeEngine = awaitEngine()
                if (clean.size == 1) {
                    val req = EnqueueDownloadRequestDto(
                        url = clean.first(),
                        outputDir = outputDir,
                        downloadMode = mode,
                        quality = quality,
                    )
                    activeEngine.enqueueDownload(
                        EngineJson.encodeToString(EnqueueDownloadRequestDto.serializer(), req),
                    )
                } else {
                    activeEngine.enqueueBatch(clean, mode, quality, outputDir)
                }
                refreshQueueAndHistory()
                emitToast(
                    if (clean.size == 1) "Added download to queue" else "Added ${clean.size} items to queue",
                )
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                emitToast(errorMessage(t))
            }
        }
    }

    private suspend fun awaitEngine(): LibreGetEngine = engine ?: engineDeferred.await()

    private suspend fun initializeEngine() {
        try {
            val dataDir = File(appContext.filesDir, "libreget").apply { mkdirs() }
            val cacheDir = File(appContext.cacheDir, "libreget").apply { mkdirs() }
            val stagingDir = File(appContext.filesDir, "downloads_staging").apply { mkdirs() }

            val created = LibreGetEngine.init(
                dataDir = dataDir.absolutePath,
                cacheDir = cacheDir.absolutePath,
                stagingDir = stagingDir.absolutePath,
                processBridge = NativeProcessBridgeImpl(appContext),
                storageBridge = NativeStorageBridgeImpl(appContext),
                authBridge = nativeAuthBridge,
                serviceBridge = NativeServiceBridgeImpl(appContext),
                events = EngineEventListenerImpl { eventName, payloadJson ->
                    handleEngineEvent(eventName, payloadJson)
                },
            )
            engine = created
            engineDeferred.complete(created)
            loadInitialSnapshot(created)
        } catch (ce: CancellationException) {
            throw ce
        } catch (t: Throwable) {
            _uiState.update {
                it.copy(
                    initializing = false,
                    ready = false,
                    initError = errorMessage(t),
                )
            }
        }
    }

    fun refreshDiagnostics() {
        val currentEngine = engine ?: run {
            scope.launch { initializeEngine() }
            return
        }
        scope.launch {
            _uiState.update { it.copy(initializing = true, initError = null) }
            try {
                loadInitialSnapshot(currentEngine)
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                _uiState.update { it.copy(initializing = false, initError = errorMessage(t)) }
            }
        }
    }

    private suspend fun loadInitialSnapshot(activeEngine: LibreGetEngine) = withContext(Dispatchers.IO) {
        val statusRaw = activeEngine.runtimeStatus()
        val settingsRaw = activeEngine.getSettings()
        val depsRaw = activeEngine.checkDependencies()
        val queueRaw = activeEngine.getQueueState()
        val historyRaw = activeEngine.getHistory()
        val recoveryRaw = activeEngine.getRecoveryItems()
        val cookiesRaw = runCatching { activeEngine.cookieBuckets() }.getOrNull()
        val cookiesHealthRaw = runCatching { activeEngine.cookiesHealth() }.getOrNull()
        val rulesRaw = runCatching { activeEngine.listRules() }.getOrNull()
        val templatesRaw = runCatching { activeEngine.ytTemplatesList() }.getOrNull()

        val status = EngineJson.decodeFromString<RuntimeStatusSnapshotDto>(statusRaw)
        val settings = EngineJson.decodeFromString<AppSettingsFullDto>(settingsRaw)
        val dependencies = EngineJson.decodeFromString<List<DependencyStatusDto>>(depsRaw)
        val queue = EngineJson.decodeFromString<List<QueueItemDto>>(queueRaw)
        val history = EngineJson.decodeFromString<List<HistoryEntryDto>>(historyRaw)
        val recovery = EngineJson.decodeFromString<List<RecoveryItemDto>>(recoveryRaw)
        val cookieList = cookiesRaw?.let { EngineJson.decodeFromString<CookieListResponseDto>(it) }
        val cookieHealth = cookiesHealthRaw?.let { EngineJson.decodeFromString<CookieHealthResponseDto>(it) }
        val rules = rulesRaw?.let { EngineJson.decodeFromString<List<RuleDto>>(it) } ?: emptyList()
        val templates = templatesRaw?.let { EngineJson.decodeFromString<List<YtTemplateDto>>(it) } ?: emptyList()

        for (item in queue) {
            if (item.status.isFinished) {
                notifiedTerminalIds.add(item.id)
            }
        }

        _uiState.update {
            it.copy(
                initializing = false,
                ready = true,
                initError = null,
                runtimeStatus = status,
                settings = settings,
                dependencies = dependencies,
                permissions = AndroidPermissions.snapshot(appContext),
                queueItems = queue,
                historyItems = history,
                recoveryItems = recovery,
                cookieList = cookieList,
                cookieHealth = cookieHealth,
                rules = rules,
                ytTemplates = templates,
            )
        }

        launch { refreshAllNamiProfiles() }
        launch { checkTelegramSession() }
    }

    fun detectUrl(url: String) {
        val trimmed = url.trim()
        if (trimmed.isEmpty()) {
            _uiState.update { it.copy(detectError = "Enter a URL to download", lastDetection = null) }
            return
        }
        val currentEngine = engine ?: run {
            _uiState.update { it.copy(detectError = "Engine is still starting") }
            return
        }
        scope.launch {
            _uiState.update { it.copy(detecting = true, detectError = null) }
            try {
                val raw = currentEngine.detectUrl(trimmed)
                val parsed = EngineJson.decodeFromString<PlatformDetectionDto>(raw)
                _uiState.update {
                    it.copy(detecting = false, detectError = null, lastDetection = parsed)
                }
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                _uiState.update {
                    it.copy(detecting = false, detectError = errorMessage(t))
                }
            }
        }
    }

    suspend fun detectUrlImmediate(url: String): Result<PlatformDetectionDto> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            EngineJson.decodeFromString<PlatformDetectionDto>(active.detectUrl(url.trim()))
        }
    }

    suspend fun getMediaFormats(url: String, cookieSlug: String? = null): Result<List<MediaFormatDto>> =
        withContext(Dispatchers.IO) {
            runCatching {
                val active = awaitEngine()
                EngineJson.decodeFromString<List<MediaFormatDto>>(active.getMediaFormats(url.trim(), cookieSlug))
            }
        }

    suspend fun prefetchMediaInfo(url: String, cookieSlug: String? = null) = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            active.prefetchMediaInfo(url.trim(), cookieSlug)
        }
    }

    suspend fun fetchPlaylistEntries(url: String, cookieSlug: String? = null): Result<List<PlaylistEntryDto>> =
        withContext(Dispatchers.IO) {
            runCatching {
                val active = awaitEngine()
                EngineJson.decodeFromString<List<PlaylistEntryDto>>(active.playlistEntries(url.trim(), cookieSlug))
            }
        }

    suspend fun fetchTorrentContents(url: String): Result<List<TorrentFileEntryDto>> =
        withContext(Dispatchers.IO) {
            runCatching {
                val active = awaitEngine()
                EngineJson.decodeFromString<List<TorrentFileEntryDto>>(active.torrentContents(url.trim()))
            }
        }

    suspend fun enqueueDownloadAndAwait(request: EnqueueDownloadRequestDto): Result<Long> =
        withContext(Dispatchers.IO) {
            runCatching {
                val active = awaitEngine()
                val json = EngineJson.encodeToString(EnqueueDownloadRequestDto.serializer(), request)
                val id = active.enqueueDownload(json).toLong()
                refreshQueueAndHistory()
                id
            }
        }

    suspend fun enqueueCustomArgsAndAwait(
        url: String,
        outputDir: String? = null,
        customArgs: List<String>,
        cookieSlug: String? = null,
    ): Result<Long> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            val id = active.enqueueCustomArgs(url.trim(), outputDir, customArgs, cookieSlug).toLong()
            refreshQueueAndHistory()
            id
        }
    }

    suspend fun enqueueBatchAndAwait(
        urls: List<String>,
        mode: String? = null,
        quality: String? = null,
        outputDir: String? = null,
    ): Result<List<Long>> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            val ids = active.enqueueBatch(urls, mode, quality, outputDir).map { it.toLong() }
            refreshQueueAndHistory()
            ids
        }
    }

    suspend fun parseBatchFile(path: String): Result<List<String>> = withContext(Dispatchers.IO) {
        runCatching { awaitEngine().parseBatchFile(path) }
    }

    fun pauseDownload(id: Long) = launchQueueMutation { it.pause(id.toULong()) }
    fun resumeDownload(id: Long) = launchQueueMutation { it.resume(id.toULong()) }
    fun cancelDownload(id: Long) = launchQueueMutation { it.cancel(id.toULong()) }
    fun retryDownload(id: Long) = launchQueueMutation { it.retry(id.toULong()) }
    fun removeDownload(id: Long, deleteFile: Boolean = false, deletePartials: Boolean = true) =
        launchQueueMutation { it.remove(id.toULong(), deleteFile, deletePartials) }

    fun pauseAll() = launchQueueMutation { it.pauseAll() }
    fun resumeAll() = launchQueueMutation { it.resumeAll() }
    fun cancelAll() = launchQueueMutation { it.cancelAll() }
    fun clearFinished() = launchQueueMutation { it.clearFinished() }

    fun clearHistory() {
        val current = engine ?: return
        scope.launch {
            runCatching { current.clearHistory() }
            refreshQueueAndHistory()
        }
    }

    fun restoreRecovery() {
        val current = engine ?: return
        scope.launch {
            runCatching {
                val restored = current.restoreRecovery()
                refreshQueueAndHistory()
                emitToast("Restored $restored interrupted downloads")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun discardRecovery() {
        val current = engine ?: return
        scope.launch {
            runCatching { current.discardRecovery() }
            refreshQueueAndHistory()
        }
    }

    suspend fun loadDownloadLogs(id: Long): List<String> = withContext(Dispatchers.IO) {
        val active = engine ?: return@withContext emptyList()
        val lines = runCatching { active.getDownloadLog(id.toULong()) }.getOrDefault(emptyList())
        _uiState.update { state ->
            state.copy(logsByDownloadId = state.logsByDownloadId + (id to lines))
        }
        lines
    }

    suspend fun getDownloadCommand(id: Long): CommandRecordDto? = withContext(Dispatchers.IO) {
        val raw = engine?.getDownloadCommand(id.toULong()) ?: return@withContext null
        runCatching { EngineJson.decodeFromString<CommandRecordDto>(raw) }.getOrNull()
    }

    suspend fun retryWithCommand(id: Long, command: String): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            awaitEngine().retryWithCommand(id.toULong(), command)
            refreshQueueAndHistory()
        }
    }

    suspend fun diagnoseError(stderr: String): DiagnosisDto? = withContext(Dispatchers.IO) {
        val raw = runCatching { engine?.diagnoseError(stderr) }.getOrNull() ?: return@withContext null
        runCatching { EngineJson.decodeFromString<DiagnosisDto>(raw) }.getOrNull()
    }

    suspend fun failedLeftovers(id: Long): List<LeftoverFileDto> = withContext(Dispatchers.IO) {
        val raw = runCatching { engine?.failedDownloadLeftovers(id.toULong()) }.getOrNull()
            ?: return@withContext emptyList()
        runCatching { EngineJson.decodeFromString<List<LeftoverFileDto>>(raw) }.getOrDefault(emptyList())
    }

    suspend fun revealFile(path: String) = withContext(Dispatchers.IO) {
        runCatching { awaitEngine().revealFile(path) }
            .onFailure { emitToast(errorMessage(it)) }
    }

    suspend fun openPathDefault(path: String) = withContext(Dispatchers.IO) {
        runCatching { awaitEngine().openPathDefault(path) }
            .onFailure { emitToast(errorMessage(it)) }
    }

    suspend fun refreshQueueAndHistory() = withContext(Dispatchers.IO) {
        val active = engine ?: return@withContext
        val q = runCatching { EngineJson.decodeFromString<List<QueueItemDto>>(active.getQueueState()) }.getOrNull()
        val h = runCatching { EngineJson.decodeFromString<List<HistoryEntryDto>>(active.getHistory()) }.getOrNull()
        val r = runCatching { EngineJson.decodeFromString<List<RecoveryItemDto>>(active.getRecoveryItems()) }.getOrNull()
        _uiState.update { state ->
            state.copy(
                queueItems = q ?: state.queueItems,
                historyItems = h ?: state.historyItems,
                recoveryItems = r ?: state.recoveryItems,
            )
        }
    }

    private fun launchQueueMutation(block: suspend (LibreGetEngine) -> Unit) {
        val current = engine ?: return
        scope.launch {
            runCatching { block(current) }.onFailure { emitToast(errorMessage(it)) }
            refreshQueueAndHistory()
        }
    }

    suspend fun updateSettingsPatch(patch: JSONObject): Result<AppSettingsFullDto> =
        withContext(Dispatchers.IO) {
            runCatching {
                val active = awaitEngine()
                val updatedRaw = active.updateSettings(patch.toString())
                val updated = EngineJson.decodeFromString<AppSettingsFullDto>(updatedRaw)
                _uiState.update { it.copy(settings = updated) }
                updated
            }.onFailure { emitToast(errorMessage(it)) }
        }

    fun updateMaxConcurrent(max: Int) {
        scope.launch {
            runCatching {
                val active = awaitEngine()
                active.updateMaxConcurrent(max.coerceIn(1, 10).toUInt())
                updateSettingsPatch(
                    JSONObject().put("advanced", JSONObject().put("max_concurrent_downloads", max.coerceIn(1, 10))),
                )
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun completeOnboarding() {
        scope.launch {
            runCatching {
                val active = awaitEngine()
                active.markLegalAcknowledged()
                active.markOnboardingComplete()
                val updated = EngineJson.decodeFromString<AppSettingsFullDto>(active.getSettings())
                _uiState.update { it.copy(settings = updated) }
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun resetSettings() {
        scope.launch {
            runCatching {
                val active = awaitEngine()
                val updated = EngineJson.decodeFromString<AppSettingsFullDto>(active.resetSettings())
                _uiState.update { it.copy(settings = updated) }
                emitToast("Settings reset to defaults")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun installOrUpdateDependency(name: String, variant: String? = null, force: Boolean = true) {
        scope.launch {
            emitToast("Updating $name...")
            runCatching {
                val active = awaitEngine()
                val result = active.installDependency(name, variant, force)
                active.refreshToolCaches()
                val deps = EngineJson.decodeFromString<List<DependencyStatusDto>>(active.checkDependencies())
                val status = EngineJson.decodeFromString<RuntimeStatusSnapshotDto>(active.runtimeStatus())
                _uiState.update { it.copy(dependencies = deps, runtimeStatus = status) }
                emitToast("$name ready ($result)")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    suspend fun saveRules(rules: List<RuleDto>): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            val arr = JSONArray()
            for (r in rules) {
                arr.put(JSONObject(EngineJson.encodeToString(RuleDto.serializer(), r)))
            }
            active.saveRules(arr.toString())
            val reloaded = EngineJson.decodeFromString<List<RuleDto>>(active.listRules())
            _uiState.update { it.copy(rules = reloaded) }
        }
    }

    suspend fun saveTemplate(id: String?, name: String, args: List<String>): Result<Unit> =
        withContext(Dispatchers.IO) {
            runCatching {
                val active = awaitEngine()
                active.ytTemplatesSave(id, name, args)
                val list = EngineJson.decodeFromString<List<YtTemplateDto>>(active.ytTemplatesList())
                _uiState.update { it.copy(ytTemplates = list) }
            }
        }

    suspend fun deleteTemplate(id: String) = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            active.ytTemplatesDelete(id)
            val list = EngineJson.decodeFromString<List<YtTemplateDto>>(active.ytTemplatesList())
            _uiState.update { it.copy(ytTemplates = list) }
        }
    }

    // Cookies & Auth WebView
    suspend fun refreshCookies() = withContext(Dispatchers.IO) {
        val active = engine ?: return@withContext
        val list = runCatching {
            EngineJson.decodeFromString<CookieListResponseDto>(active.cookieBuckets())
        }.getOrNull()
        val health = runCatching {
            EngineJson.decodeFromString<CookieHealthResponseDto>(active.cookiesHealth())
        }.getOrNull()
        _uiState.update {
            it.copy(
                cookieList = list ?: it.cookieList,
                cookieHealth = health ?: it.cookieHealth,
            )
        }
    }

    suspend fun cookiesForUrl(url: String): AccountsForUrlResponseDto? = withContext(Dispatchers.IO) {
        val raw = runCatching { engine?.cookiesForUrl(url) }.getOrNull() ?: return@withContext null
        runCatching { EngineJson.decodeFromString<AccountsForUrlResponseDto>(raw) }.getOrNull()
    }

    suspend fun launchWebViewLogin(
        url: String,
        title: String,
        cookieDomains: List<String>,
        waitForCookie: String? = null,
        incognito: Boolean = false,
        alias: String? = null,
    ): Result<Int> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            val req = JSONObject().apply {
                put("url", url)
                put("title", title)
                put("cookieDomains", JSONArray(cookieDomains))
                if (!waitForCookie.isNullOrBlank()) put("waitForCookie", waitForCookie)
                put("timeoutSecs", 600L)
                put("incognito", incognito)
            }
            val rawResult = nativeAuthBridge.openAuthWebview(req.toString())
            val obj = JSONObject(rawResult)
            val cookiesArr = obj.optJSONArray("cookies") ?: JSONArray()
            val finalUrl = obj.optString("finalUrl").takeIf { it.isNotBlank() } ?: url
            if (cookiesArr.length() == 0) {
                throw IllegalStateException("No session cookies captured")
            }
            val defaultExp = (System.currentTimeMillis() / 1000L) + 3600L * 24L * 365L
            val normalized = JSONArray()
            for (i in 0 until cookiesArr.length()) {
                val c = cookiesArr.optJSONObject(i) ?: continue
                val name = c.optString("name")
                val value = c.optString("value")
                if (name.isBlank() || value.isBlank()) continue
                normalized.put(
                    JSONObject().apply {
                        put("name", name)
                        put("value", value)
                        put("domain", c.optString("domain").ifBlank { url })
                        put("path", c.optString("path").ifBlank { "/" })
                        put("httpOnly", c.optBoolean("httpOnly", false))
                        put("secure", c.optBoolean("secure", true))
                        put("expires", if (c.has("expires")) c.optLong("expires", defaultExp) else defaultExp)
                    },
                )
            }
            active.importCookies(normalized.toString(), finalUrl, "Android WebView", alias)
            refreshCookies()
            normalized.length()
        }
    }

    suspend fun importCookiesText(
        content: String,
        sourceUrl: String? = null,
        alias: String? = null,
    ): Result<String> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            val res = active.importCookies(content, sourceUrl, "Manual import", alias)
            refreshCookies()
            res
        }
    }

    suspend fun readCookieAccount(domain: String, slug: String?): String = withContext(Dispatchers.IO) {
        runCatching { awaitEngine().readCookieAccount(domain, slug) }.getOrDefault("[]")
    }

    fun renameCookieAccount(domain: String, slug: String?, alias: String) {
        scope.launch {
            runCatching {
                awaitEngine().renameCookieAccount(domain, slug, alias)
                refreshCookies()
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun deleteCookieAccount(domain: String, slug: String?) {
        scope.launch {
            runCatching {
                awaitEngine().deleteCookieAccount(domain, slug)
                refreshCookies()
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun setCookieBucketEnabled(domain: String, enabled: Boolean) {
        scope.launch {
            runCatching {
                awaitEngine().setCookieBucketEnabled(domain, enabled)
                refreshCookies()
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    suspend fun testCookieAccount(domain: String, slug: String?): CookieTestResponseDto? =
        withContext(Dispatchers.IO) {
            val url = when {
                domain.contains("youtube") -> "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
                domain.contains("bilibili") -> "https://www.bilibili.com/video/BV1xx411c7mu"
                else -> "https://$domain"
            }
            runCatching {
                val raw = awaitEngine().testCookieAccount(url, slug)
                EngineJson.decodeFromString<CookieTestResponseDto>(raw)
            }.getOrNull()
        }

    // Bilibili
    suspend fun bilibiliWebviewLogin(): Result<BilibiliWebviewLoginResultDto> =
        withContext(Dispatchers.IO) {
            runCatching {
                val res = EngineJson.decodeFromString<BilibiliWebviewLoginResultDto>(
                    awaitEngine().bilibiliWebviewLogin(),
                )
                refreshCookies()
                res
            }
        }

    suspend fun bilibiliQrGenerate(): Result<BilibiliQrSessionDto> = withContext(Dispatchers.IO) {
        runCatching {
            EngineJson.decodeFromString<BilibiliQrSessionDto>(awaitEngine().bilibiliQrGenerate(null))
        }
    }

    suspend fun bilibiliQrPoll(key: String): Result<BilibiliQrPollDto> = withContext(Dispatchers.IO) {
        runCatching {
            val poll = EngineJson.decodeFromString<BilibiliQrPollDto>(awaitEngine().bilibiliQrPoll(key, null))
            if (poll.status == "success") refreshCookies()
            poll
        }
    }

    suspend fun bilibiliImportWatchLater(slug: String? = null): Result<Int> = withContext(Dispatchers.IO) {
        runCatching {
            val active = awaitEngine()
            val imported = EngineJson.decodeFromString<BilibiliImportResultDto>(
                active.bilibiliImportWatchLater(slug),
            )
            if (imported.items.isNotEmpty()) {
                active.enqueueBatch(imported.items.map { it.url }, null, null, null)
                refreshQueueAndHistory()
            }
            imported.items.size
        }
    }

    // Nami
    suspend fun refreshAllNamiProfiles() = withContext(Dispatchers.IO) {
        val active = engine ?: return@withContext
        val platforms = listOf("instagram", "tiktok", "facebook", "x")
        val next = LinkedHashMap<String, List<NamiProfileDto>>()
        for (platform in platforms) {
            val raw = runCatching { active.namiLoadProfiles(platform) }.getOrNull() ?: continue
            val parsed = runCatching { EngineJson.decodeFromString<List<NamiProfileDto>>(raw) }.getOrDefault(emptyList())
            if (parsed.isNotEmpty()) {
                next[platform] = parsed
            }
        }
        _uiState.update { it.copy(namiProfiles = next) }
    }

    fun saveNamiProfile(platform: String, url: String) {
        scope.launch {
            runCatching {
                awaitEngine().namiSaveProfile(platform, url)
                refreshAllNamiProfiles()
                emitToast("Creator saved")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun deleteNamiProfile(platform: String, url: String) {
        scope.launch {
            runCatching {
                awaitEngine().namiDeleteProfile(platform, url)
                refreshAllNamiProfiles()
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun pullNamiCreator(platform: String, profileUrl: String, contentType: String = "all") {
        scope.launch {
            _uiState.update { it.copy(namiPulling = true, namiPullStatus = "Pulling $platform creator...") }
            runCatching {
                val raw = awaitEngine().namiPullCreator(profileUrl, platform, contentType, 5u, null)
                val res = EngineJson.decodeFromString<NamiDownloadResultDto>(raw)
                _uiState.update { it.copy(namiPulling = false, namiPullStatus = res.message) }
                refreshAllNamiProfiles()
                emitToast(res.message)
            }.onFailure { t ->
                val msg = errorMessage(t)
                _uiState.update { it.copy(namiPulling = false, namiPullStatus = msg) }
                emitToast(msg)
            }
        }
    }

    // Telegram
    private suspend fun invokeTelegram(command: String, args: JSONObject = JSONObject()): String =
        awaitEngine().invokeTelegram(command, args.toString())

    fun checkTelegramSession() {
        scope.launch {
            _uiState.update { it.copy(telegramSession = it.telegramSession.copy(checking = true, error = null)) }
            val result = runCatching {
                val phone = EngineJson.decodeFromString<String>(invokeTelegram("telegram_check_session"))
                val self = runCatching {
                    EngineJson.decodeFromString<TelegramSelfDto>(invokeTelegram("telegram_get_self"))
                }.getOrNull()
                phone to self
            }
            result.onSuccess { (phone, self) ->
                _uiState.update {
                    it.copy(
                        telegramSession = TelegramSessionUiState(
                            checking = false,
                            authenticated = true,
                            phone = phone,
                            selfInfo = self,
                        ),
                    )
                }
                loadTelegramChats()
                loadTelegramAccounts()
            }.onFailure { err ->
                val msg = errorMessage(err)
                _uiState.update {
                    it.copy(
                        telegramSession = TelegramSessionUiState(
                            checking = false,
                            authenticated = false,
                            error = if (msg.contains("not_authenticated")) null else msg,
                        ),
                    )
                }
                loadTelegramAccounts()
            }
        }
    }

    fun telegramSendCode(phone: String) {
        scope.launch {
            _uiState.update { it.copy(telegramSession = it.telegramSession.copy(checking = true, error = null)) }
            runCatching {
                invokeTelegram("telegram_send_code", JSONObject().put("phone", phone.trim()))
            }.onSuccess {
                _uiState.update {
                    it.copy(
                        telegramSession = it.telegramSession.copy(
                            checking = false,
                            awaitingCode = true,
                            phone = phone.trim(),
                            error = null,
                        ),
                    )
                }
            }.onFailure { err ->
                _uiState.update {
                    it.copy(telegramSession = it.telegramSession.copy(checking = false, error = errorMessage(err)))
                }
            }
        }
    }

    fun telegramVerifyCode(code: String) {
        scope.launch {
            _uiState.update { it.copy(telegramSession = it.telegramSession.copy(checking = true, error = null)) }
            runCatching {
                EngineJson.decodeFromString<String>(
                    invokeTelegram("telegram_verify_code", JSONObject().put("code", code.trim())),
                )
            }.onSuccess { phone ->
                _uiState.update {
                    it.copy(
                        telegramSession = TelegramSessionUiState(
                            checking = false,
                            authenticated = true,
                            phone = phone,
                        ),
                    )
                }
                checkTelegramSession()
            }.onFailure { err ->
                val msg = errorMessage(err)
                if (msg.startsWith("password_required:")) {
                    val hint = msg.substringAfter("password_required:")
                    _uiState.update {
                        it.copy(
                            telegramSession = it.telegramSession.copy(
                                checking = false,
                                awaitingCode = false,
                                awaiting2fa = true,
                                passwordHint = hint.takeIf { h -> h.isNotBlank() },
                                error = null,
                            ),
                        )
                    }
                } else {
                    _uiState.update {
                        it.copy(telegramSession = it.telegramSession.copy(checking = false, error = msg))
                    }
                }
            }
        }
    }

    fun telegramVerify2fa(password: String) {
        scope.launch {
            _uiState.update { it.copy(telegramSession = it.telegramSession.copy(checking = true, error = null)) }
            runCatching {
                EngineJson.decodeFromString<String>(
                    invokeTelegram("telegram_verify_2fa", JSONObject().put("password", password)),
                )
            }.onSuccess { phone ->
                _uiState.update {
                    it.copy(
                        telegramSession = TelegramSessionUiState(
                            checking = false,
                            authenticated = true,
                            phone = phone,
                        ),
                    )
                }
                checkTelegramSession()
            }.onFailure { err ->
                _uiState.update {
                    it.copy(telegramSession = it.telegramSession.copy(checking = false, error = errorMessage(err)))
                }
            }
        }
    }

    fun telegramQrStart() {
        scope.launch {
            _uiState.update { it.copy(telegramSession = it.telegramSession.copy(checking = true, error = null)) }
            runCatching {
                EngineJson.decodeFromString<TelegramQrStartDto>(invokeTelegram("telegram_qr_start"))
            }.onSuccess { qr ->
                _uiState.update {
                    it.copy(
                        telegramSession = it.telegramSession.copy(
                            checking = false,
                            qrSvg = qr.svg,
                            qrStatusMessage = "Scan in Telegram Settings -> Devices",
                        ),
                    )
                }
            }.onFailure { err ->
                _uiState.update {
                    it.copy(telegramSession = it.telegramSession.copy(checking = false, error = errorMessage(err)))
                }
            }
        }
    }

    suspend fun telegramQrPollOnce(): String {
        val raw = runCatching {
            EngineJson.decodeFromString<String>(invokeTelegram("telegram_qr_poll"))
        }.getOrElse { return "error:${errorMessage(it)}" }
        when {
            raw.startsWith("success:") -> {
                checkTelegramSession()
            }
            raw.startsWith("password_required") -> {
                val hint = raw.substringAfter("password_required:", "")
                _uiState.update {
                    it.copy(
                        telegramSession = it.telegramSession.copy(
                            qrSvg = null,
                            awaiting2fa = true,
                            passwordHint = hint.takeIf { h -> h.isNotBlank() },
                        ),
                    )
                }
            }
        }
        return raw
    }

    fun telegramLogout() {
        scope.launch {
            runCatching { invokeTelegram("telegram_logout") }
            _uiState.update {
                it.copy(
                    telegramSession = TelegramSessionUiState(checking = false, authenticated = false),
                    telegramChats = emptyList(),
                    telegramMedia = emptyList(),
                )
            }
        }
    }

    fun loadTelegramChats() {
        scope.launch {
            _uiState.update { it.copy(telegramChatsLoading = true) }
            runCatching {
                val page = EngineJson.decodeFromString<TelegramChatsPageDto>(
                    invokeTelegram("telegram_list_chats_page", JSONObject().put("limit", 120).put("offsetId", 0)),
                )
                page.chats
            }.onSuccess { chats ->
                _uiState.update { it.copy(telegramChats = chats, telegramChatsLoading = false) }
            }.onFailure { err ->
                _uiState.update { it.copy(telegramChatsLoading = false) }
                emitToast(errorMessage(err))
            }
        }
    }

    fun loadTelegramMedia(
        chatId: Long,
        chatType: String,
        mediaType: String? = null,
        query: String? = null,
        offset: Int = 0,
        limit: Int = 60,
    ) {
        scope.launch {
            _uiState.update { it.copy(telegramMediaLoading = true) }
            runCatching {
                if (!query.isNullOrBlank()) {
                    val args = JSONObject()
                        .put("chatId", chatId)
                        .put("chatType", chatType)
                        .put("query", query.trim())
                        .put("limit", limit)
                    if (!mediaType.isNullOrBlank() && mediaType != "all") args.put("mediaType", mediaType)
                    EngineJson.decodeFromString<List<TelegramMediaItemDto>>(invokeTelegram("telegram_search_media", args))
                } else {
                    val args = JSONObject()
                        .put("chatId", chatId)
                        .put("chatType", chatType)
                        .put("offset", offset)
                        .put("limit", limit)
                    if (!mediaType.isNullOrBlank() && mediaType != "all") args.put("mediaType", mediaType)
                    EngineJson.decodeFromString<List<TelegramMediaItemDto>>(invokeTelegram("telegram_list_media", args))
                }
            }.onSuccess { items ->
                _uiState.update { it.copy(telegramMedia = items, telegramMediaLoading = false) }
            }.onFailure { err ->
                _uiState.update { it.copy(telegramMediaLoading = false) }
                emitToast(errorMessage(err))
            }
        }
    }

    fun requestTelegramThumbnail(chatId: Long, chatType: String, messageId: Int) {
        val key = "${chatId}_$messageId"
        if (_uiState.value.telegramThumbnails.containsKey(key)) return
        scope.launch {
            runCatching {
                val b64 = EngineJson.decodeFromString<String>(
                    invokeTelegram(
                        "telegram_get_thumbnail",
                        JSONObject().put("chatId", chatId).put("chatType", chatType).put("messageId", messageId),
                    ),
                )
                if (b64.isNotBlank()) {
                    _uiState.update { it.copy(telegramThumbnails = it.telegramThumbnails + (key to b64)) }
                }
            }
        }
    }

    fun requestTelegramChatPhoto(chatId: Long, chatType: String) {
        if (_uiState.value.telegramChatPhotos.containsKey(chatId)) return
        scope.launch {
            runCatching {
                val raw = invokeTelegram(
                    "telegram_get_chat_photo",
                    JSONObject().put("chatId", chatId).put("chatType", chatType),
                )
                val b64 = EngineJson.decodeFromString<String?>(raw)
                if (!b64.isNullOrBlank()) {
                    _uiState.update { it.copy(telegramChatPhotos = it.telegramChatPhotos + (chatId to b64)) }
                }
            }
        }
    }

    suspend fun getTelegramChannelInfo(chatId: Long, chatType: String): TelegramFullChannelInfoDto? =
        withContext(Dispatchers.IO) {
            runCatching {
                val raw = invokeTelegram(
                    "telegram_full_channel_info",
                    JSONObject().put("chatId", chatId).put("chatType", chatType),
                )
                EngineJson.decodeFromString<TelegramFullChannelInfoDto>(raw)
            }.getOrNull()
        }

    fun downloadTelegramSingle(chat: TelegramChatDto, item: TelegramMediaItemDto) {
        scope.launch {
            runCatching {
                val outDir = _uiState.value.settings?.download?.defaultOutputDir?.takeIf { it.isNotBlank() }
                val args = JSONObject()
                    .put("chatId", chat.id)
                    .put("chatType", chat.chatType)
                    .put("chatTitle", chat.title)
                    .put("messageId", item.messageId)
                    .put("fileName", item.fileName)
                if (outDir != null) args.put("outputDir", outDir)
                invokeTelegram("telegram_download_media", args)
                emitToast("Downloading ${item.fileName}")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun downloadTelegramBatch(chat: TelegramChatDto, items: List<TelegramMediaItemDto>) {
        if (items.isEmpty()) return
        scope.launch {
            runCatching {
                val outDir = _uiState.value.settings?.download?.defaultOutputDir?.takeIf { it.isNotBlank() }
                val arr = JSONArray()
                for (it in items) {
                    arr.put(
                        JSONObject()
                            .put("message_id", it.messageId)
                            .put("file_name", it.fileName)
                            .put("file_size", it.fileSize),
                    )
                }
                val args = JSONObject()
                    .put("chatId", chat.id)
                    .put("chatType", chat.chatType)
                    .put("chatTitle", chat.title)
                    .put("items", arr)
                if (outDir != null) args.put("outputDir", outDir)
                val batchId = EngineJson.decodeFromString<Long>(invokeTelegram("telegram_download_batch", args))
                _uiState.update { state ->
                    state.copy(
                        telegramActiveBatchId = batchId,
                        telegramBatchProgress = items.associate { item ->
                            item.messageId to TelegramBatchFileStatusDto(batchId, item.messageId, "waiting", 0.0)
                        },
                    )
                }
                emitToast("Started Telegram batch (${items.size} files)")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun cancelTelegramBatch() {
        val batchId = _uiState.value.telegramActiveBatchId ?: return
        scope.launch {
            runCatching {
                invokeTelegram("telegram_cancel_batch", JSONObject().put("batchId", batchId))
                _uiState.update { it.copy(telegramActiveBatchId = null) }
                emitToast("Telegram batch cancelled")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun loadTelegramAccounts() {
        scope.launch {
            runCatching {
                EngineJson.decodeFromString<List<TelegramAccountEntryDto>>(invokeTelegram("telegram_accounts_list"))
            }.onSuccess { list ->
                _uiState.update { it.copy(telegramAccounts = list) }
            }
        }
    }

    fun saveCurrentTelegramAccount(label: String) {
        scope.launch {
            runCatching {
                invokeTelegram("telegram_accounts_save_current", JSONObject().put("label", label.ifBlank { "Account" }))
                loadTelegramAccounts()
                emitToast("Saved Telegram account")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun restoreTelegramAccount(id: String) {
        scope.launch {
            runCatching {
                invokeTelegram("telegram_accounts_restore", JSONObject().put("id", id))
                checkTelegramSession()
                emitToast("Switched Telegram account")
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    fun removeTelegramAccount(id: String) {
        scope.launch {
            runCatching {
                invokeTelegram("telegram_accounts_remove", JSONObject().put("id", id))
                loadTelegramAccounts()
            }.onFailure { emitToast(errorMessage(it)) }
        }
    }

    private fun handleEngineEvent(eventName: String, payloadJson: String) {
        when (eventName) {
            "queue-state-update" -> {
                val updated = runCatching {
                    EngineJson.decodeFromString<List<QueueItemDto>>(payloadJson)
                }.getOrNull() ?: return

                for (item in updated) {
                    if (item.status.isFinished && notifiedTerminalIds.add(item.id)) {
                        val success = (item.status as? QueueStatusDto.Complete)?.success == true
                        val errMsg = (item.status as? QueueStatusDto.Error)?.message
                        if (!isAppInForeground) {
                            DownloadForegroundService.notifyTransferResult(
                                context = appContext,
                                downloadId = item.id,
                                title = item.title.ifBlank { item.url },
                                success = success,
                                errorMessage = errMsg,
                            )
                        }
                    } else if (item.status == QueueStatusDto.Active || item.status == QueueStatusDto.Queued) {
                        notifiedTerminalIds.remove(item.id)
                    }
                }
                _uiState.update { it.copy(queueItems = updated) }
            }
            "queue-item-progress" -> {
                val p = runCatching {
                    EngineJson.decodeFromString<QueueItemProgressEventDto>(payloadJson)
                }.getOrNull() ?: return
                _uiState.update { state ->
                    var matched = false
                    val next = state.queueItems.map { item ->
                        if (item.id != p.id) {
                            item
                        } else {
                            matched = true
                            item.copy(
                                title = p.title.ifBlank { item.title },
                                platform = p.platform.ifBlank { item.platform },
                                percent = p.percent,
                                speedBytesPerSec = p.speedBytesPerSec,
                                downloadedBytes = p.downloadedBytes,
                                totalBytes = p.totalBytes ?: item.totalBytes,
                                phase = p.phase.takeIf { it.isNotBlank() } ?: item.phase,
                                etaSeconds = p.etaSeconds,
                                stream = p.stream ?: item.stream,
                                fragmentIndex = p.fragmentIndex ?: item.fragmentIndex,
                                fragmentCount = p.fragmentCount ?: item.fragmentCount,
                                plannedFormats = p.plannedFormats ?: item.plannedFormats,
                            )
                        }
                    }
                    val updatedState = if (matched) state.copy(queueItems = next) else state
                    syncLiveProgressToForeground(updatedState.queueItems, updatedState.settings?.advanced?.preventSleep ?: true)
                    updatedState
                }
            }
            "media-info-preview" -> {
                val preview = runCatching {
                    EngineJson.decodeFromString<MediaPreviewEventDto>(payloadJson)
                }.getOrNull() ?: return
                if (preview.url.isNotBlank()) {
                    _uiState.update { state ->
                        state.copy(mediaPreviews = state.mediaPreviews + (preview.url to preview))
                    }
                }
            }
            "download-log-update" -> {
                val ev = runCatching {
                    EngineJson.decodeFromString<DownloadLogEventDto>(payloadJson)
                }.getOrNull() ?: return
                if (ev.line.isNotBlank()) {
                    _uiState.update { state ->
                        val prev = state.logsByDownloadId[ev.id].orEmpty()
                        val updated = (prev + ev.line).takeLast(300)
                        state.copy(logsByDownloadId = state.logsByDownloadId + (ev.id to updated))
                    }
                }
            }
            "telegram-batch-file-status" -> {
                val st = runCatching {
                    EngineJson.decodeFromString<TelegramBatchFileStatusDto>(payloadJson)
                }.getOrNull() ?: return
                _uiState.update { state ->
                    state.copy(
                        telegramBatchProgress = state.telegramBatchProgress + (st.messageId to st),
                    )
                }
            }
            "generic-download-progress" -> {
                val gp = runCatching {
                    EngineJson.decodeFromString<GenericDownloadProgressDto>(payloadJson)
                }.getOrNull() ?: return
                if (gp.platform == "telegram") {
                    _uiState.update { state ->
                        state.copy(
                            telegramTransferMessage = "${gp.title} (${gp.percent.toInt()}%)",
                            telegramTransferPercent = gp.percent,
                        )
                    }
                }
            }
            "generic-download-complete" -> {
                val gc = runCatching {
                    EngineJson.decodeFromString<GenericDownloadCompleteDto>(payloadJson)
                }.getOrNull() ?: return
                if (gc.platform == "telegram") {
                    val notice = if (gc.success) {
                        "Saved ${gc.title}"
                    } else {
                        gc.error ?: "Telegram transfer failed"
                    }
                    _uiState.update { state ->
                        state.copy(
                            telegramActiveBatchId = if (state.telegramActiveBatchId == gc.id) null else state.telegramActiveBatchId,
                            telegramTransferMessage = notice,
                            telegramTransferPercent = if (gc.success) 100.0 else 0.0,
                        )
                    }
                    emitToast(notice)
                    if (!isAppInForeground) {
                        DownloadForegroundService.notifyTransferResult(
                            context = appContext,
                            downloadId = gc.id,
                            title = gc.title,
                            success = gc.success,
                            errorMessage = gc.error,
                        )
                    }
                }
            }
            "plugin-toast" -> {
                val toast = runCatching {
                    EngineJson.decodeFromString<PluginToastDto>(payloadJson)
                }.getOrNull()
                if (toast != null && toast.message.isNotBlank()) {
                    emitToast(toast.message)
                }
            }
        }

        val record = EngineEventRecord(
            id = eventSeq.getAndIncrement(),
            eventName = eventName,
            payloadJson = payloadJson,
        )
        _uiState.update { state ->
            state.copy(recentEvents = (listOf(record) + state.recentEvents).take(25))
        }
    }

    private fun syncLiveProgressToForeground(items: List<QueueItemDto>, preventSleep: Boolean) {
        val active = items.filter { it.status == QueueStatusDto.Active }
        if (active.isEmpty()) return
        val now = System.currentTimeMillis()
        val last = lastProgressNotificationSyncMs.get()
        if (now - last < 900L || !lastProgressNotificationSyncMs.compareAndSet(last, now)) {
            return
        }
        val avgPercent = active.sumOf { it.percent } / active.size.toDouble()
        val totalSpeed = active.sumOf { it.speedBytesPerSec }
        val activeTitle = active.firstOrNull()?.title?.takeIf { it.isNotBlank() }
        DownloadForegroundService.sync(
            context = appContext,
            activeCount = active.size,
            avgPercent = avgPercent,
            speedBps = totalSpeed,
            activeTitle = activeTitle,
            preventSleep = preventSleep,
        )
    }

    private fun errorMessage(t: Throwable): String =
        (t as? FfiException.Message)?.msg ?: t.message ?: t.toString()
}
