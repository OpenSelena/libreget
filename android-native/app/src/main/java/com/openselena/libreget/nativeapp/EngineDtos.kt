package com.openselena.libreget.nativeapp

import androidx.compose.runtime.Immutable
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json

val EngineJson = Json {
    ignoreUnknownKeys = true
    isLenient = true
}

@Immutable
@Serializable
data class NativeProcessCapabilitiesDto(
    val ytdlpReady: Boolean = false,
    val ffmpegReady: Boolean = false,
    val ffprobeReady: Boolean = false,
    val quickjsReady: Boolean = false,
    val gallerydlReady: Boolean = false,
    val ytdlpError: String? = null,
    val ffmpegError: String? = null,
    val gallerydlError: String? = null,
)

@Immutable
@Serializable
data class RuntimeStatusSnapshotDto(
    val platform: String = "android",
    val version: String = "",
    val pathsInitialized: Boolean = false,
    val capabilities: NativeProcessCapabilitiesDto = NativeProcessCapabilitiesDto(),
    val registeredPlatforms: List<String> = emptyList(),
)

@Immutable
@Serializable
data class PlatformDetectionDto(
    val platform: String,
    val supported: Boolean,
    @SerialName("content_id")
    val contentId: String? = null,
    @SerialName("content_type")
    val contentType: String? = null,
)

@Immutable
@Serializable
data class DownloadSettingsSummaryDto(
    @SerialName("default_output_dir")
    val defaultOutputDir: String = "",
    @SerialName("video_quality")
    val videoQuality: String = "",
)

@Immutable
@Serializable
data class AppSettingsSummaryDto(
    @SerialName("schema_version")
    val schemaVersion: Int = 1,
    @SerialName("onboarding_completed")
    val onboardingCompleted: Boolean = false,
    @SerialName("legal_acknowledged")
    val legalAcknowledged: Boolean = false,
    val download: DownloadSettingsSummaryDto = DownloadSettingsSummaryDto(),
)

@Immutable
@Serializable
data class DependencyStatusDto(
    val name: String,
    val installed: Boolean,
    val version: String? = null,
    val source: String = "",
    val outdated: Boolean = false,
)

@Immutable
data class EngineEventRecord(
    val id: Long,
    val eventName: String,
    val payloadJson: String,
)
