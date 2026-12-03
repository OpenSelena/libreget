package com.openselena.libreget.nativeapp

import androidx.compose.runtime.Immutable
import kotlinx.serialization.KSerializer
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.descriptors.buildClassSerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonDecoder
import kotlinx.serialization.json.JsonEncoder
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

val EngineJson = Json {
    ignoreUnknownKeys = true
    isLenient = true
    encodeDefaults = true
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
    val platform: String = "unknown",
    val supported: Boolean = false,
    @SerialName("content_id")
    val contentId: String? = null,
    @SerialName("content_type")
    val contentType: String? = null,
)

@Immutable
@Serializable
data class MediaPreviewEventDto(
    val url: String = "",
    val title: String = "",
    val author: String = "",
    @SerialName("thumbnail_url")
    val thumbnailUrl: String? = null,
    @SerialName("duration_seconds")
    val durationSeconds: Double? = null,
)

@Immutable
@Serializable
data class MediaFormatDto(
    @SerialName("format_id")
    val formatId: String = "",
    val ext: String = "",
    val resolution: String? = null,
    val width: Int? = null,
    val height: Int? = null,
    val fps: Double? = null,
    val vcodec: String? = null,
    val acodec: String? = null,
    val filesize: Long? = null,
    val tbr: Double? = null,
    @SerialName("has_video")
    val hasVideo: Boolean = false,
    @SerialName("has_audio")
    val hasAudio: Boolean = false,
    @SerialName("format_note")
    val formatNote: String? = null,
)

@Immutable
@Serializable
data class PlaylistEntryDto(
    val index: Int = 0,
    val title: String = "",
    val url: String = "",
)

@Immutable
@Serializable
data class TorrentFileEntryDto(
    val index: Int = 0,
    val path: String = "",
    @SerialName("size_bytes")
    val sizeBytes: Long = 0L,
)

@Immutable
@Serializable(with = QueueStatusSerializer::class)
sealed class QueueStatusDto {
    data object Queued : QueueStatusDto()
    data object Active : QueueStatusDto()
    data object Paused : QueueStatusDto()
    data object Seeding : QueueStatusDto()
    data class Complete(val success: Boolean = true) : QueueStatusDto()
    data class Error(val message: String = "", val retryable: Boolean = false) : QueueStatusDto()

    val isFinished: Boolean
        get() = this is Complete || this is Error
}

object QueueStatusSerializer : KSerializer<QueueStatusDto> {
    override val descriptor: SerialDescriptor = buildClassSerialDescriptor("QueueStatusDto")

    override fun deserialize(decoder: Decoder): QueueStatusDto {
        val jsonDecoder = decoder as? JsonDecoder
            ?: throw SerializationException("QueueStatusDto requires JSON")
        val obj = jsonDecoder.decodeJsonElement().jsonObject
        val typeName = obj["type"]?.jsonPrimitive?.content ?: return QueueStatusDto.Queued
        val dataObj = (obj["data"] as? JsonObject)
        return when (typeName) {
            "Queued" -> QueueStatusDto.Queued
            "Active" -> QueueStatusDto.Active
            "Paused" -> QueueStatusDto.Paused
            "Seeding" -> QueueStatusDto.Seeding
            "Complete" -> QueueStatusDto.Complete(
                success = dataObj?.get("success")?.jsonPrimitive?.booleanOrNull ?: true,
            )
            "Error" -> QueueStatusDto.Error(
                message = dataObj?.get("message")?.jsonPrimitive?.content ?: "Download failed",
                retryable = dataObj?.get("retryable")?.jsonPrimitive?.booleanOrNull ?: false,
            )
            else -> QueueStatusDto.Queued
        }
    }

    override fun serialize(encoder: Encoder, value: QueueStatusDto) {
        val jsonEncoder = encoder as? JsonEncoder
            ?: throw SerializationException("QueueStatusDto requires JSON")
        val obj = when (value) {
            is QueueStatusDto.Queued -> buildJsonObject { put("type", "Queued") }
            is QueueStatusDto.Active -> buildJsonObject { put("type", "Active") }
            is QueueStatusDto.Paused -> buildJsonObject { put("type", "Paused") }
            is QueueStatusDto.Seeding -> buildJsonObject { put("type", "Seeding") }
            is QueueStatusDto.Complete -> buildJsonObject {
                put("type", "Complete")
                put("data", buildJsonObject { put("success", value.success) })
            }
            is QueueStatusDto.Error -> buildJsonObject {
                put("type", "Error")
                put(
                    "data",
                    buildJsonObject {
                        put("message", value.message)
                        put("retryable", value.retryable)
                    },
                )
            }
        }
        jsonEncoder.encodeJsonElement(obj)
    }
}

@Immutable
@Serializable
data class StreamInfoDto(
    @SerialName("format_id")
    val formatId: String = "",
    val height: Int? = null,
    val width: Int? = null,
    val fps: Double? = null,
    val vcodec: String? = null,
    val acodec: String? = null,
    val ext: String? = null,
    val filesize: Long? = null,
)

@Immutable
@Serializable
data class CommandRecordDto(
    val program: String = "",
    val args: List<String> = emptyList(),
    val display: String = "",
    val attempt: Int = 1,
    @SerialName("max_attempts")
    val maxAttempts: Int = 1,
    @SerialName("player_client")
    val playerClient: String? = null,
    val connections: Int = 0,
    val engine: String = "native",
    val overridden: Boolean = false,
)

@Immutable
@Serializable
data class QueueItemDto(
    val id: Long = 0L,
    val url: String = "",
    val platform: String = "",
    val title: String = "",
    val status: QueueStatusDto = QueueStatusDto.Queued,
    val percent: Double = 0.0,
    @SerialName("speed_bytes_per_sec")
    val speedBytesPerSec: Double = 0.0,
    @SerialName("downloaded_bytes")
    val downloadedBytes: Long = 0L,
    @SerialName("total_bytes")
    val totalBytes: Long? = null,
    @SerialName("file_path")
    val filePath: String? = null,
    @SerialName("file_size_bytes")
    val fileSizeBytes: Long? = null,
    @SerialName("file_count")
    val fileCount: Int? = null,
    @SerialName("thumbnail_url")
    val thumbnailUrl: String? = null,
    val kind: String? = null,
    val external: Boolean = false,
    @SerialName("eta_seconds")
    val etaSeconds: Long? = null,
    val quality: String? = null,
    @SerialName("download_mode")
    val downloadMode: String? = null,
    val author: String? = null,
    @SerialName("duration_seconds")
    val durationSeconds: Double? = null,
    val phase: String? = null,
    val stream: StreamInfoDto? = null,
    @SerialName("planned_formats")
    val plannedFormats: List<String>? = null,
    @SerialName("fragment_index")
    val fragmentIndex: Int? = null,
    @SerialName("fragment_count")
    val fragmentCount: Int? = null,
    val command: CommandRecordDto? = null,
)

@Immutable
@Serializable
data class QueueItemProgressEventDto(
    val id: Long = 0L,
    val title: String = "",
    val platform: String = "",
    val percent: Double = 0.0,
    @SerialName("speed_bytes_per_sec")
    val speedBytesPerSec: Double = 0.0,
    @SerialName("downloaded_bytes")
    val downloadedBytes: Long = 0L,
    @SerialName("total_bytes")
    val totalBytes: Long? = null,
    val phase: String = "",
    @SerialName("eta_seconds")
    val etaSeconds: Long? = null,
    val stream: StreamInfoDto? = null,
    @SerialName("fragment_index")
    val fragmentIndex: Int? = null,
    @SerialName("fragment_count")
    val fragmentCount: Int? = null,
    @SerialName("planned_formats")
    val plannedFormats: List<String>? = null,
)

@Immutable
@Serializable
data class DownloadLogEventDto(
    val id: Long = 0L,
    val line: String = "",
)

@Immutable
@Serializable
data class HistoryEntryDto(
    val id: Long = 0L,
    val url: String = "",
    val platform: String = "",
    val title: String = "",
    @SerialName("file_path")
    val filePath: String? = null,
    @SerialName("file_size_bytes")
    val fileSizeBytes: Long? = null,
    @SerialName("total_bytes")
    val totalBytes: Long? = null,
    val success: Boolean = false,
    val error: String? = null,
    @SerialName("completed_at")
    val completedAt: Long = 0L,
    @SerialName("thumbnail_url")
    val thumbnailUrl: String? = null,
    val kind: String? = null,
)

@Immutable
@Serializable
data class RecoveryItemDto(
    val id: Long = 0L,
    val url: String = "",
    val title: String = "",
    val platform: String = "",
    @SerialName("output_dir")
    val outputDir: String = "",
    @SerialName("download_mode")
    val downloadMode: String? = null,
    val quality: String? = null,
    @SerialName("format_id")
    val formatId: String? = null,
    val referer: String? = null,
)

@Immutable
@Serializable
data class LeftoverFileDto(
    val path: String = "",
    val name: String = "",
    @SerialName("size_bytes")
    val sizeBytes: Long = 0L,
)

@Immutable
@Serializable
data class DiagnosisDto(
    @SerialName("cause_key")
    val causeKey: String = "",
    val remedy: String = "none",
    val detail: String? = null,
)

@Immutable
@Serializable
data class EnqueueDownloadRequestDto(
    val url: String,
    val outputDir: String? = null,
    val downloadMode: String? = null,
    val quality: String? = null,
    val formatId: String? = null,
    val referer: String? = null,
    val cookieSlug: String? = null,
    val timeRange: String? = null,
    val playlistItems: List<Int>? = null,
    val torrentFiles: List<Int>? = null,
    val scheduledAt: Long? = null,
    val stopAt: Long? = null,
)

@Immutable
@Serializable
data class YtTemplateDto(
    val id: String = "",
    val name: String = "",
    val args: List<String> = emptyList(),
    @SerialName("created_at_ms")
    val createdAtMs: Long = 0L,
    @SerialName("updated_at_ms")
    val updatedAtMs: Long = 0L,
)

@Immutable
@Serializable(with = RuleConditionSerializer::class)
data class RuleConditionDto(
    val kind: String = "host_is",
    val value: String = "",
)

object RuleConditionSerializer : KSerializer<RuleConditionDto> {
    override val descriptor: SerialDescriptor = buildClassSerialDescriptor("RuleConditionDto")

    override fun deserialize(decoder: Decoder): RuleConditionDto {
        val jsonDecoder = decoder as? JsonDecoder
            ?: throw SerializationException("RuleConditionDto requires JSON")
        val obj = jsonDecoder.decodeJsonElement().jsonObject
        val key = obj.keys.firstOrNull() ?: return RuleConditionDto()
        val valStr = (obj[key] as? JsonObject)?.get("value")?.jsonPrimitive?.content.orEmpty()
        val kind = when (key) {
            "HostIs" -> "host_is"
            "UrlContains" -> "url_contains"
            "PlatformIs" -> "platform_is"
            else -> key
        }
        return RuleConditionDto(kind = kind, value = valStr)
    }

    override fun serialize(encoder: Encoder, value: RuleConditionDto) {
        val jsonEncoder = encoder as? JsonEncoder
            ?: throw SerializationException("RuleConditionDto requires JSON")
        val rustTag = when (value.kind) {
            "url_contains" -> "UrlContains"
            "platform_is" -> "PlatformIs"
            else -> "HostIs"
        }
        val obj = buildJsonObject {
            put(rustTag, buildJsonObject { put("value", value.value) })
        }
        jsonEncoder.encodeJsonElement(obj)
    }
}

@Immutable
@Serializable
data class RuleActionsDto(
    @SerialName("output_dir")
    val outputDir: String? = null,
    val quality: String? = null,
    @SerialName("audio_only")
    val audioOnly: Boolean? = null,
    val subtitles: Boolean? = null,
    val tags: List<String> = emptyList(),
)

@Immutable
@Serializable
data class RuleDto(
    val enabled: Boolean = true,
    val name: String = "",
    @SerialName("when")
    val whenCondition: RuleConditionDto = RuleConditionDto(),
    val then: RuleActionsDto = RuleActionsDto(),
)

@Immutable
@Serializable
data class AppearanceSettingsDto(
    val theme: String = "system",
    val language: String = "en",
)

@Immutable
@Serializable
data class DownloadSettingsFullDto(
    @SerialName("default_output_dir")
    val defaultOutputDir: String = "",
    @SerialName("saved_output_dirs")
    val savedOutputDirs: List<String> = emptyList(),
    @SerialName("always_ask_path")
    val alwaysAskPath: Boolean = false,
    @SerialName("video_quality")
    val videoQuality: String = "best",
    @SerialName("skip_existing")
    val skipExisting: Boolean = true,
    @SerialName("download_attachments")
    val downloadAttachments: Boolean = false,
    @SerialName("download_descriptions")
    val downloadDescriptions: Boolean = false,
    @SerialName("embed_metadata")
    val embedMetadata: Boolean = true,
    @SerialName("embed_thumbnail")
    val embedThumbnail: Boolean = true,
    @SerialName("write_nfo_sidecar")
    val writeNfoSidecar: Boolean = false,
    @SerialName("clipboard_detection")
    val clipboardDetection: Boolean = false,
    @SerialName("auto_download_on_paste")
    val autoDownloadOnPaste: Boolean = false,
    @SerialName("filename_template")
    val filenameTemplate: String = "%(title)s.%(ext)s",
    @SerialName("organize_by_platform")
    val organizeByPlatform: Boolean = true,
    @SerialName("download_subtitles")
    val downloadSubtitles: Boolean = false,
    @SerialName("include_auto_subtitles")
    val includeAutoSubtitles: Boolean = false,
    @SerialName("caption_locale")
    val captionLocale: String = "en",
    @SerialName("youtube_sponsorblock")
    val youtubeSponsorblock: Boolean = false,
    @SerialName("music_audio_format")
    val musicAudioFormat: String = "mp3",
    @SerialName("always_use_managed_cookies")
    val alwaysUseManagedCookies: Boolean = true,
)

@Immutable
@Serializable
data class AdvancedSettingsFullDto(
    @SerialName("max_concurrent_segments")
    val maxConcurrentSegments: Int = 4,
    @SerialName("max_retries")
    val maxRetries: Int = 3,
    @SerialName("max_concurrent_downloads")
    val maxConcurrentDownloads: Int = 2,
    @SerialName("concurrent_fragments")
    val concurrentFragments: Int = 8,
    @SerialName("stagger_delay_ms")
    val staggerDelayMs: Long = 150L,
    @SerialName("prevent_sleep")
    val preventSleep: Boolean = true,
    @SerialName("user_agent")
    val userAgent: String = "",
)

@Immutable
@Serializable
data class ProxySettingsDto(
    val enabled: Boolean = false,
    @SerialName("proxy_type")
    val proxyType: String = "http",
    val host: String = "",
    val port: Int = 8080,
    val username: String = "",
    val password: String = "",
)

@Immutable
@Serializable
data class AppSettingsFullDto(
    @SerialName("schema_version")
    val schemaVersion: Int = 1,
    val appearance: AppearanceSettingsDto = AppearanceSettingsDto(),
    val download: DownloadSettingsFullDto = DownloadSettingsFullDto(),
    val advanced: AdvancedSettingsFullDto = AdvancedSettingsFullDto(),
    val proxy: ProxySettingsDto = ProxySettingsDto(),
    @SerialName("onboarding_completed")
    val onboardingCompleted: Boolean = false,
    @SerialName("legal_acknowledged")
    val legalAcknowledged: Boolean = false,
)

@Immutable
@Serializable
data class DependencyStatusDto(
    val name: String = "",
    val installed: Boolean = false,
    val version: String? = null,
    val source: String = "",
    val path: String? = null,
    val outdated: Boolean = false,
)

@Immutable
@Serializable
data class CookieAccountEntryDto(
    val slug: String = "",
    val alias: String = "",
    @SerialName("source_url")
    val sourceUrl: String? = null,
    @SerialName("source_label")
    val sourceLabel: String? = null,
    @SerialName("captured_at_ms")
    val capturedAtMs: Long = 0L,
    @SerialName("cookie_count")
    val cookieCount: Int = 0,
    @SerialName("last_used_at_ms")
    val lastUsedAtMs: Long? = null,
)

@Immutable
@Serializable
data class CookieBucketEntryDto(
    @SerialName("platform_kind")
    val platformKind: String = "",
    val accounts: List<CookieAccountEntryDto> = emptyList(),
    val enabled: Boolean = true,
)

@Immutable
@Serializable
data class CookieRegistryDto(
    val buckets: Map<String, CookieBucketEntryDto> = emptyMap(),
    @SerialName("disabled_domains")
    val disabledDomains: List<String> = emptyList(),
)

@Immutable
@Serializable
data class CookieListResponseDto(
    val registry: CookieRegistryDto = CookieRegistryDto(),
    @SerialName("cookies_dir")
    val cookiesDir: String = "",
)

@Immutable
@Serializable
data class AccountsForUrlResponseDto(
    val domain: String = "",
    val accounts: List<CookieAccountEntryDto> = emptyList(),
)

@Immutable
@Serializable
data class CookieHealthItemDto(
    val domain: String = "",
    val slug: String = "",
    val status: String = "fresh",
    @SerialName("age_days")
    val ageDays: Long = 0L,
    @SerialName("expires_in_days")
    val expiresInDays: Long = 0L,
    @SerialName("cookie_count")
    val cookieCount: Int = 0,
)

@Immutable
@Serializable
data class CookieHealthResponseDto(
    val items: List<CookieHealthItemDto> = emptyList(),
    @SerialName("fresh_days")
    val freshDays: Long = 14L,
    @SerialName("expire_days")
    val expireDays: Long = 30L,
)

@Immutable
@Serializable
data class CookieTestResponseDto(
    val ok: Boolean = false,
    val message: String = "",
)

@Immutable
@Serializable
data class BilibiliQrSessionDto(
    @SerialName("qrcode_key")
    val qrcodeKey: String = "",
    @SerialName("login_url")
    val loginUrl: String = "",
    @SerialName("qrcode_svg")
    val qrcodeSvg: String = "",
)

@Immutable
@Serializable
data class BilibiliQrPollDto(
    val status: String = "pending",
    val slug: String? = null,
    val uname: String? = null,
    val mid: Long? = null,
    @SerialName("is_vip")
    val isVip: Boolean = false,
)

@Immutable
@Serializable
data class BilibiliWebviewLoginResultDto(
    val slug: String = "",
    val uname: String = "",
    val mid: Long = 0L,
    @SerialName("is_vip")
    val isVip: Boolean = false,
)

@Immutable
@Serializable
data class BilibiliAccountStatusDto(
    @SerialName("logged_in")
    val loggedIn: Boolean = false,
    val slug: String? = null,
    val uname: String? = null,
    val mid: Long? = null,
    @SerialName("is_vip")
    val isVip: Boolean = false,
)

@Immutable
@Serializable
data class BilibiliImportResultDto(
    val total: Int = 0,
    val items: List<BilibiliImportedItemDto> = emptyList(),
)

@Immutable
@Serializable
data class BilibiliImportedItemDto(
    val url: String = "",
    val title: String = "",
)

@Immutable
@Serializable
data class NamiProfileDto(
    val url: String = "",
    val username: String? = null,
    val platform: String = "",
    @SerialName("added_at")
    val addedAt: Long = 0L,
    @SerialName("last_pulled_at")
    val lastPulledAt: Long? = null,
)

@Immutable
@Serializable
data class NamiDownloadResultDto(
    val success: Boolean = false,
    val message: String = "",
    @SerialName("files_count")
    val filesCount: Int = 0,
    val cancelled: Boolean = false,
)

@Immutable
@Serializable
data class TelegramQrStartDto(
    val svg: String = "",
    val expires: Int = 30,
)

@Immutable
@Serializable
data class TelegramSelfDto(
    @SerialName("user_id")
    val userId: Long = 0L,
    val username: String? = null,
    @SerialName("first_name")
    val firstName: String = "",
    @SerialName("last_name")
    val lastName: String? = null,
    val phone: String? = null,
)

@Immutable
@Serializable
data class TelegramAccountEntryDto(
    val id: String = "",
    val label: String = "",
    @SerialName("phone_redacted")
    val phoneRedacted: String? = null,
    @SerialName("user_id")
    val userId: Long? = null,
    @SerialName("created_at")
    val createdAt: Long = 0L,
    @SerialName("updated_at")
    val updatedAt: Long = 0L,
)

@Immutable
@Serializable
data class TelegramChatDto(
    val id: Long = 0L,
    val title: String = "",
    @SerialName("chat_type")
    val chatType: String = "channel",
    @SerialName("peer_hash")
    val peerHash: Long? = null,
)

@Immutable
@Serializable
data class TelegramChatsPageDto(
    val chats: List<TelegramChatDto> = emptyList(),
    @SerialName("next_offset")
    val nextOffset: JsonObject? = null,
)

@Immutable
@Serializable
data class TelegramFullChannelInfoDto(
    @SerialName("chat_id")
    val chatId: Long = 0L,
    val title: String = "",
    val about: String = "",
    @SerialName("participants_count")
    val participantsCount: Int? = null,
    @SerialName("admins_count")
    val adminsCount: Int? = null,
    val username: String? = null,
    @SerialName("invite_link")
    val inviteLink: String? = null,
    @SerialName("is_megagroup")
    val isMegagroup: Boolean = false,
    @SerialName("is_broadcast")
    val isBroadcast: Boolean = false,
)

@Immutable
@Serializable
data class TelegramMediaItemDto(
    @SerialName("message_id")
    val messageId: Int = 0,
    @SerialName("file_name")
    val fileName: String = "",
    @SerialName("file_size")
    val fileSize: Long = 0L,
    @SerialName("media_type")
    val mediaType: String = "",
    val date: Long = 0L,
    val caption: String? = null,
    @SerialName("grouped_id")
    val groupedId: Long? = null,
)

@Immutable
@Serializable
data class TelegramDownloadStartedDto(
    val id: Long = 0L,
    @SerialName("file_name")
    val fileName: String = "",
)

@Immutable
@Serializable
data class GenericDownloadProgressDto(
    val id: Long = 0L,
    val title: String = "",
    val platform: String = "",
    val percent: Double = 0.0,
)

@Immutable
@Serializable
data class GenericDownloadCompleteDto(
    val id: Long = 0L,
    val title: String = "",
    val platform: String = "",
    val success: Boolean = false,
    val error: String? = null,
    @SerialName("file_path")
    val filePath: String? = null,
    @SerialName("file_size_bytes")
    val fileSizeBytes: Long? = null,
    @SerialName("file_count")
    val fileCount: Int? = null,
)

@Immutable
@Serializable
data class TelegramBatchFileStatusDto(
    @SerialName("batch_id")
    val batchId: Long = 0L,
    @SerialName("message_id")
    val messageId: Int = 0,
    val status: String = "waiting",
    val percent: Double = 0.0,
    val error: String? = null,
)

@Immutable
@Serializable
data class PluginToastDto(
    val type: String = "info",
    val message: String = "",
)

@Immutable
data class EngineEventRecord(
    val id: Long,
    val eventName: String,
    val payloadJson: String,
)
