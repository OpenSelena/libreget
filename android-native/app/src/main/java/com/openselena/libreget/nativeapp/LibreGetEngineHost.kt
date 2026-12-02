package com.openselena.libreget.nativeapp

import android.content.Context
import androidx.compose.runtime.Immutable
import com.openselena.libreget.androidbridge.ServiceActionBridge
import com.openselena.libreget.ffi.FfiException
import com.openselena.libreget.ffi.LibreGetEngine
import java.io.File
import java.util.concurrent.atomic.AtomicLong
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@Immutable
data class EngineUiState(
    val initializing: Boolean = true,
    val ready: Boolean = false,
    val initError: String? = null,
    val runtimeStatus: RuntimeStatusSnapshotDto? = null,
    val settings: AppSettingsSummaryDto? = null,
    val dependencies: List<DependencyStatusDto> = emptyList(),
    val detecting: Boolean = false,
    val detectError: String? = null,
    val lastDetection: PlatformDetectionDto? = null,
    val recentEvents: List<EngineEventRecord> = emptyList(),
)

class LibreGetEngineHost(context: Context) {
    private val appContext = context.applicationContext
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val eventSeq = AtomicLong(1L)

    val authCoordinator = AuthCoordinator()

    @Volatile
    private var engine: LibreGetEngine? = null

    private val _uiState = MutableStateFlow(EngineUiState())
    val uiState: StateFlow<EngineUiState> = _uiState.asStateFlow()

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
                authBridge = NativeAuthBridgeImpl(appContext, authCoordinator),
                serviceBridge = NativeServiceBridgeImpl(appContext),
                events = EngineEventListenerImpl { eventName, payloadJson ->
                    appendEvent(eventName, payloadJson)
                },
            )
            engine = created
            loadDiagnostics(created)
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
                loadDiagnostics(currentEngine)
            } catch (ce: CancellationException) {
                throw ce
            } catch (t: Throwable) {
                _uiState.update { it.copy(initializing = false, initError = errorMessage(t)) }
            }
        }
    }

    fun detectUrl(url: String) {
        val trimmed = url.trim()
        if (trimmed.isEmpty()) {
            _uiState.update { it.copy(detectError = "Enter a URL to probe", lastDetection = null) }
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

    private suspend fun loadDiagnostics(activeEngine: LibreGetEngine) = withContext(Dispatchers.IO) {
        val statusRaw = activeEngine.runtimeStatus()
        val settingsRaw = activeEngine.getSettings()
        val depsRaw = activeEngine.checkDependencies()

        val status = EngineJson.decodeFromString<RuntimeStatusSnapshotDto>(statusRaw)
        val settings = EngineJson.decodeFromString<AppSettingsSummaryDto>(settingsRaw)
        val dependencies = EngineJson.decodeFromString<List<DependencyStatusDto>>(depsRaw)

        _uiState.update {
            it.copy(
                initializing = false,
                ready = true,
                initError = null,
                runtimeStatus = status,
                settings = settings,
                dependencies = dependencies,
            )
        }
    }

    private fun appendEvent(eventName: String, payloadJson: String) {
        val record = EngineEventRecord(
            id = eventSeq.getAndIncrement(),
            eventName = eventName,
            payloadJson = payloadJson,
        )
        _uiState.update { state ->
            state.copy(recentEvents = (listOf(record) + state.recentEvents).take(25))
        }
    }

    private fun errorMessage(t: Throwable): String =
        (t as? FfiException.Message)?.msg ?: t.message ?: t.toString()
}
