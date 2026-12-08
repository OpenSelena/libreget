package com.openselena.libreget.app.ui.tools

import android.graphics.BitmapFactory
import android.util.Base64
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.openselena.libreget.app.R
import com.openselena.libreget.app.core.LibreGetRuntime
import com.openselena.libreget.app.ui.parts.Str
import com.openselena.libreget.app.ui.parts.dotJoin
import com.openselena.libreget.app.ui.parts.str
import com.openselena.libreget.glass.R as GlassR
import com.openselena.libreget.glass.controls.Card
import com.openselena.libreget.glass.controls.GlassNavButton
import com.openselena.libreget.glass.controls.GroupedDivider
import com.openselena.libreget.glass.controls.GroupedRow
import com.openselena.libreget.glass.controls.GroupedSection
import com.openselena.libreget.glass.controls.LinkButton
import com.openselena.libreget.glass.controls.PlainIconButton
import com.openselena.libreget.glass.controls.PrimaryButton
import com.openselena.libreget.glass.controls.ProgressBar
import com.openselena.libreget.glass.controls.Radius
import com.openselena.libreget.glass.controls.SecondaryButton
import com.openselena.libreget.glass.controls.Segmented
import com.openselena.libreget.glass.icons.Icon
import com.openselena.libreget.glass.icons.Sym
import com.openselena.libreget.glass.nav.GlassScaffold
import com.openselena.libreget.glass.nav.TitleMode
import com.openselena.libreget.glass.overlay.AlertTextField
import com.openselena.libreget.glass.overlay.DialogAction
import com.openselena.libreget.glass.overlay.GlassAlert
import com.openselena.libreget.glass.theme.LibreGetType
import com.openselena.libreget.glass.theme.Palette
import com.openselena.libreget.glass.theme.Text
import com.openselena.libreget.glass.theme.weight
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import uniffi.libreget_mobile.MobileException

private data class TgChat(
  val id: Long,
  val title: String,
  val chatType: String,
)

private data class TgMediaItem(
  val messageId: Int,
  val fileName: String,
  val fileSize: Long,
  val mediaType: String,
  val caption: String?,
)

private data class TgAccount(
  val id: String,
  val label: String,
  val phoneRedacted: String?,
)

private val mediaFilterOptions = listOf("all", "video", "photo", "audio", "document")

@Composable
fun TelegramScreen(
  onBack: () -> Unit,
  demo: Boolean = false,
) {
  val scope = rememberCoroutineScope()
  val transfer by LibreGetRuntime.telegramTransfer.collectAsState()

  var checkedSession by remember { mutableStateOf(false) }
  var authenticatedPhone by rememberSaveable { mutableStateOf<String?>(null) }
  var authMethod by rememberSaveable { mutableStateOf(0) } // 0 = Phone, 1 = QR
  var phoneInput by rememberSaveable { mutableStateOf("") }
  var awaitingCode by rememberSaveable { mutableStateOf(false) }
  var codeInput by rememberSaveable { mutableStateOf("") }
  var awaiting2fa by rememberSaveable { mutableStateOf(false) }
  var passwordInput by rememberSaveable { mutableStateOf("") }
  var passwordHint by rememberSaveable { mutableStateOf<String?>(null) }
  var qrSvg by remember { mutableStateOf<String?>(null) }
  var authBusy by remember { mutableStateOf(false) }
  var authError by rememberSaveable { mutableStateOf<String?>(null) }

  var savedAccounts by remember { mutableStateOf<List<TgAccount>>(emptyList()) }
  var chats by remember { mutableStateOf<List<TgChat>>(emptyList()) }
  var chatsLoading by remember { mutableStateOf(false) }
  var selectedChat by remember { mutableStateOf<TgChat?>(null) }
  var mediaItems by remember { mutableStateOf<List<TgMediaItem>>(emptyList()) }
  var mediaLoading by remember { mutableStateOf(false) }
  var mediaFilter by rememberSaveable { mutableStateOf("all") }
  var chatQuery by rememberSaveable { mutableStateOf("") }
  var mediaQuery by rememberSaveable { mutableStateOf("") }
  var selectionMode by remember { mutableStateOf(false) }
  val selectedIds = remember { mutableStateListOf<Int>() }
  val thumbs = remember { mutableStateMapOf<String, String>() }
  val chatPhotos = remember { mutableStateMapOf<Long, String>() }
  var showSaveAccount by rememberSaveable { mutableStateOf(false) }
  var saveAccountLabel by rememberSaveable { mutableStateOf("") }

  fun refreshAccounts() {
    if (demo) return
    scope.launch {
      LibreGetRuntime.telegramCall("telegram_accounts_list")
        .onSuccess { raw -> savedAccounts = parseAccounts(raw) }
        .onFailure { authError = formatTelegramError(it) }
    }
  }

  fun loadChats() {
    if (demo) return
    scope.launch {
      chatsLoading = true
      val res = LibreGetRuntime.telegramCall("telegram_list_chats")
      chatsLoading = false
      res.onSuccess { chats = parseChats(it) }
      res.onFailure { authError = formatTelegramError(it) }
    }
  }

  fun loadMedia(chat: TgChat, filter: String, query: String) {
    if (demo) return
    scope.launch {
      mediaLoading = true
      val cleanQuery = query.trim()
      val res = if (cleanQuery.isNotEmpty()) {
        LibreGetRuntime.telegramCall(
          "telegram_search_media",
          JSONObject().apply {
            put("chat_id", chat.id)
            put("chat_type", chat.chatType)
            put("query", cleanQuery)
            if (filter != "all") put("media_type", filter)
            put("limit", 60)
          },
        )
      } else {
        LibreGetRuntime.telegramCall(
          "telegram_list_media",
          JSONObject().apply {
            put("chat_id", chat.id)
            put("chat_type", chat.chatType)
            if (filter != "all") put("media_type", filter)
            put("offset", 0)
            put("limit", 60)
          },
        )
      }
      mediaLoading = false
      res.onSuccess { mediaItems = parseMediaItems(it) }
      res.onFailure { authError = formatTelegramError(it) }
    }
  }

  LaunchedEffect(demo) {
    if (demo || checkedSession) return@LaunchedEffect
    checkedSession = true
    refreshAccounts()
    val res = LibreGetRuntime.telegramCall("telegram_check_session")
    res.onSuccess { raw ->
      val phone = parseJsonString(raw)
      authenticatedPhone = phone
      loadChats()
    }
  }

  LaunchedEffect(authMethod, authenticatedPhone, awaiting2fa, demo) {
    if (demo || authenticatedPhone != null || awaiting2fa || authMethod != 1) return@LaunchedEffect
    if (qrSvg == null) {
      LibreGetRuntime.telegramCall("telegram_qr_start")
        .onSuccess { raw ->
          qrSvg = runCatching { JSONObject(raw).optString("svg") }.getOrNull()?.takeIf { it.isNotBlank() }
        }
        .onFailure { authError = formatTelegramError(it) }
    }
    while (authenticatedPhone == null && !awaiting2fa && authMethod == 1) {
      delay(2000)
      val res = LibreGetRuntime.telegramCall("telegram_qr_poll")
      val poll = res.getOrNull()?.let(::parseJsonString).orEmpty()
      if (res.isFailure) {
        res.exceptionOrNull()?.let { err ->
          val msg = formatTelegramError(err)
          if (msg.isNotBlank()) authError = msg
        }
        continue
      }
      when {
        poll.startsWith("success:") -> {
          authenticatedPhone = poll.removePrefix("success:").ifBlank { "Telegram" }
          qrSvg = null
          loadChats()
          break
        }
        poll.startsWith("password_required") -> {
          passwordHint = poll.substringAfter(":", "").ifBlank { null }
          awaiting2fa = true
          break
        }
      }
    }
  }

  val activeChat = selectedChat
  val pageTitle = activeChat?.title ?: str(R.string.tg_title)
  GlassScaffold(
    title = pageTitle,
    titleMode = TitleMode.Inline,
    navigation = {
      GlassNavButton(
        sf = Sym.chevronLeft,
        contentDescription = str(R.string.pair_back),
        onClick = {
          if (activeChat != null) {
            selectedChat = null
            selectionMode = false
            selectedIds.clear()
          } else {
            onBack()
          }
        },
      )
    },
    trailing = {
      if (authenticatedPhone != null) {
        if (activeChat == null) {
          SecondaryButton(
            title = str(R.string.tg_logout),
            compact = true,
            danger = true,
            onClick = {
              scope.launch {
                LibreGetRuntime.telegramCall("telegram_logout")
                  .onSuccess {
                    authenticatedPhone = null
                    chats = emptyList()
                    selectedChat = null
                  }
                  .onFailure { authError = formatTelegramError(it) }
              }
            },
          )
        } else {
          SecondaryButton(
            title = str(if (selectionMode) R.string.tg_done else R.string.tg_select),
            compact = true,
            onClick = {
              selectionMode = !selectionMode
              if (!selectionMode) selectedIds.clear()
            },
          )
        }
      }
    },
  ) { padding ->
    if (authenticatedPhone == null) {
      Column(
        Modifier
          .fillMaxSize()
          .verticalScroll(rememberScrollState())
          .padding(
            start = 16.dp,
            end = 16.dp,
            top = padding.calculateTopPadding() + 8.dp,
            bottom = padding.calculateBottomPadding() + 24.dp,
          ),
        verticalArrangement = Arrangement.spacedBy(16.dp),
      ) {
        GroupedSection(
          header = str(R.string.tg_auth_header),
          footer = str(R.string.tg_auth_footer),
        ) {
          Column(
            Modifier.fillMaxWidth().padding(16.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
          ) {
            if (!awaiting2fa) {
              val phoneLabel = str(R.string.tg_mode_phone)
              val qrLabel = str(R.string.tg_mode_qr)
              Segmented(
                options = listOf(0, 1),
                selected = authMethod,
                label = { idx -> if (idx == 0) phoneLabel else qrLabel },
                onSelect = { authMethod = it },
              )
            }
            when {
              awaiting2fa -> {
                Text(str(R.string.tg_2fa_title), style = LibreGetType.headline, color = Palette.ink)
                passwordHint?.let { Text(it, style = LibreGetType.footnote, color = Palette.ink3) }
                InlineTextField(
                  value = passwordInput,
                  onChange = { passwordInput = it },
                  placeholder = str(R.string.tg_2fa_placeholder),
                  keyboardType = KeyboardType.Password,
                )
                PrimaryButton(
                  title = str(R.string.tg_verify_2fa),
                  enabled = !authBusy && passwordInput.isNotEmpty(),
                  onClick = {
                    scope.launch {
                      authBusy = true
                      val res = LibreGetRuntime.telegramCall(
                        "telegram_verify_2fa",
                        JSONObject().put("password", passwordInput),
                      )
                      authBusy = false
                      res.onSuccess { raw ->
                        authenticatedPhone = parseJsonString(raw).ifBlank { "Telegram" }
                        awaiting2fa = false
                        passwordInput = ""
                        loadChats()
                      }.onFailure { authError = formatTelegramError(it) }
                    }
                  },
                  modifier = Modifier.fillMaxWidth(),
                )
              }
              authMethod == 0 && !awaitingCode -> {
                InlineTextField(
                  value = phoneInput,
                  onChange = { phoneInput = it },
                  placeholder = str(R.string.tg_phone_placeholder),
                  keyboardType = KeyboardType.Phone,
                )
                PrimaryButton(
                  title = str(R.string.tg_send_code),
                  enabled = !demo && !authBusy && phoneInput.isNotBlank(),
                  onClick = {
                    scope.launch {
                      authBusy = true
                      val res = LibreGetRuntime.telegramCall(
                        "telegram_send_code",
                        JSONObject().put("phone", phoneInput.trim()),
                      )
                      authBusy = false
                      res.onSuccess { awaitingCode = true }.onFailure { authError = formatTelegramError(it) }
                    }
                  },
                  modifier = Modifier.fillMaxWidth(),
                )
              }
              authMethod == 0 -> {
                InlineTextField(
                  value = codeInput,
                  onChange = { codeInput = it },
                  placeholder = str(R.string.tg_code_placeholder),
                  keyboardType = KeyboardType.Number,
                )
                PrimaryButton(
                  title = str(R.string.tg_verify_code),
                  enabled = !authBusy && codeInput.isNotBlank(),
                  onClick = {
                    scope.launch {
                      authBusy = true
                      val res = LibreGetRuntime.telegramCall(
                        "telegram_verify_code",
                        JSONObject().put("code", codeInput.trim()),
                      )
                      authBusy = false
                      res.onSuccess { raw ->
                        authenticatedPhone = parseJsonString(raw).ifBlank { phoneInput.trim() }
                        awaitingCode = false
                        loadChats()
                      }.onFailure { err ->
                        val raw = telegramErrorRaw(err)
                        if (raw.startsWith("password_required:")) {
                          passwordHint = raw.removePrefix("password_required:").ifBlank { null }
                          awaiting2fa = true
                        } else {
                          authError = formatTelegramError(err)
                        }
                      }
                    }
                  },
                  modifier = Modifier.fillMaxWidth(),
                )
              }
              else -> {
                val svg = qrSvg
                if (svg != null) {
                  Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
                    QrSvgCanvas(svg, Modifier.size(200.dp))
                  }
                } else {
                  ProgressBar(0f, indeterminate = true)
                }
                Text(str(R.string.tg_qr_hint), style = LibreGetType.footnote, color = Palette.ink3)
                SecondaryButton(
                  title = str(R.string.tg_qr_refresh),
                  sf = Sym.arrowClockwise,
                  onClick = {
                    scope.launch {
                      qrSvg = null
                      LibreGetRuntime.telegramCall("telegram_qr_start")
                        .onSuccess { raw -> qrSvg = JSONObject(raw).optString("svg") }
                        .onFailure { authError = formatTelegramError(it) }
                    }
                  },
                  modifier = Modifier.fillMaxWidth(),
                )
              }
            }
          }
        }

        if (savedAccounts.isNotEmpty()) {
          GroupedSection(header = str(R.string.tg_saved_accounts)) {
            savedAccounts.forEachIndexed { idx, acc ->
              if (idx > 0) GroupedDivider()
              GroupedRow(
                title = acc.label,
                subtitle = acc.phoneRedacted ?: acc.id,
                sf = Sym.paperplane,
                trailing = {
                  Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    SecondaryButton(
                      title = str(R.string.tg_switch),
                      compact = true,
                      onClick = {
                        scope.launch {
                          LibreGetRuntime.telegramCall(
                            "telegram_accounts_restore",
                            JSONObject().put("account_id", acc.id).put("accountId", acc.id),
                          ).onSuccess {
                            authenticatedPhone = acc.phoneRedacted ?: acc.label
                            loadChats()
                          }.onFailure { authError = formatTelegramError(it) }
                        }
                      },
                    )
                    PlainIconButton(
                      sf = Sym.trash,
                      contentDescription = str(R.string.ctx_delete),
                      tint = Palette.err,
                      onClick = {
                        scope.launch {
                          LibreGetRuntime.telegramCall(
                            "telegram_accounts_remove",
                            JSONObject().put("account_id", acc.id).put("accountId", acc.id),
                          ).onSuccess {
                            refreshAccounts()
                          }.onFailure {
                            authError = formatTelegramError(it)
                          }
                        }
                      },
                    )
                  }
                },
              )
            }
          }
        }
      }
    } else if (activeChat == null) {
      val filteredChats = remember(chats, chatQuery) {
        val q = chatQuery.trim().lowercase()
        if (q.isEmpty()) chats else chats.filter { it.title.lowercase().contains(q) }
      }
      LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
          start = 16.dp,
          end = 16.dp,
          top = padding.calculateTopPadding() + 8.dp,
          bottom = padding.calculateBottomPadding() + 24.dp,
        ),
        verticalArrangement = Arrangement.spacedBy(10.dp),
      ) {
        item(key = "header-controls") {
          Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (transfer.activeId != null || !transfer.message.isNullOrBlank()) {
              TransferBanner(transfer)
            }
            InlineTextField(
              value = chatQuery,
              onChange = { chatQuery = it },
              placeholder = str(R.string.tg_search_chats),
              leadingSf = Sym.magnifyingglass,
            )
            Row(
              Modifier.fillMaxWidth(),
              horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
              SecondaryButton(
                title = str(R.string.tg_save_account),
                sf = Sym.plus,
                compact = true,
                onClick = {
                  saveAccountLabel = authenticatedPhone.orEmpty()
                  showSaveAccount = true
                },
              )
              SecondaryButton(
                title = str(R.string.tg_chats_header),
                sf = Sym.arrowClockwise,
                compact = true,
                onClick = { loadChats() },
              )
            }
            if (chatsLoading && chats.isEmpty()) {
              ProgressBar(0f, indeterminate = true)
            }
          }
        }
        if (!chatsLoading && filteredChats.isEmpty()) {
          item(key = "no-chats") {
            Card(Modifier.fillMaxWidth()) {
              Text(str(R.string.tg_no_chats), style = LibreGetType.subheadline, color = Palette.ink3)
            }
          }
        }
        itemsIndexed(filteredChats, key = { _, c -> c.id }) { _, chat ->
          LaunchedEffect(chat.id) {
            if (!chatPhotos.containsKey(chat.id)) {
              LibreGetRuntime.telegramCall(
                "telegram_get_chat_photo",
                JSONObject().put("chat_id", chat.id).put("chat_type", chat.chatType),
              ).onSuccess { raw ->
                val b64 = parseJsonString(raw)
                if (b64.isNotBlank() && b64 != "null") chatPhotos[chat.id] = b64
              }
            }
          }
          Card(
            Modifier.fillMaxWidth(),
            onClick = {
              selectedChat = chat
              mediaFilter = "all"
              mediaQuery = ""
              mediaItems = emptyList()
              loadMedia(chat, "all", "")
            },
          ) {
            Row(
              Modifier.fillMaxWidth(),
              verticalAlignment = Alignment.CenterVertically,
              horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
              Base64Avatar(chatPhotos[chat.id], 44.dp, CircleShape)
              Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(chat.title, style = LibreGetType.body.weight(FontWeight.SemiBold), color = Palette.ink, maxLines = 1)
                Text(chat.chatType, style = LibreGetType.footnote, color = Palette.ink3)
              }
              Icon(Sym.chevronRight, size = 18.dp, tint = Palette.ink4)
            }
          }
        }
      }
    } else {
      LazyColumn(
        Modifier.fillMaxSize(),
        contentPadding = PaddingValues(
          start = 16.dp,
          end = 16.dp,
          top = padding.calculateTopPadding() + 8.dp,
          bottom = padding.calculateBottomPadding() + 24.dp,
        ),
        verticalArrangement = Arrangement.spacedBy(10.dp),
      ) {
        item(key = "media-controls") {
          Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
            if (transfer.activeId != null || !transfer.message.isNullOrBlank()) {
              TransferBanner(transfer)
            }
            InlineTextField(
              value = mediaQuery,
              onChange = { q ->
                mediaQuery = q
                loadMedia(activeChat, mediaFilter, q)
              },
              placeholder = str(R.string.tg_search_media),
              leadingSf = Sym.magnifyingglass,
            )
            val filterLabels = mapOf(
              "all" to str(R.string.tg_filter_all),
              "video" to str(R.string.tg_filter_video),
              "photo" to str(R.string.tg_filter_photo),
              "audio" to str(R.string.tg_filter_audio),
              "document" to str(R.string.tg_filter_doc),
            )
            Segmented(
              options = mediaFilterOptions,
              selected = mediaFilter,
              label = { key -> filterLabels[key] ?: key },
              onSelect = { next ->
                mediaFilter = next
                loadMedia(activeChat, next, mediaQuery)
              },
            )
            if (selectionMode && selectedIds.isNotEmpty()) {
              PrimaryButton(
                title = str(R.string.tg_download_selected, selectedIds.size),
                sf = Sym.arrowDownCircle,
                onClick = {
                  val picked = mediaItems.filter { selectedIds.contains(it.messageId) }
                  selectionMode = false
                  selectedIds.clear()
                  scope.launch {
                    val itemsArr = JSONArray()
                    for (it in picked) {
                      itemsArr.put(
                        JSONObject()
                          .put("message_id", it.messageId)
                          .put("file_name", it.fileName)
                          .put("file_size", it.fileSize),
                      )
                    }
                    LibreGetRuntime.telegramCall(
                      "telegram_download_batch",
                      JSONObject()
                        .put("chat_id", activeChat.id)
                        .put("chat_type", activeChat.chatType)
                        .put("chat_title", activeChat.title)
                        .put("items", itemsArr),
                    ).onFailure { authError = formatTelegramError(it) }
                  }
                },
                modifier = Modifier.fillMaxWidth(),
              )
            }
            if (mediaLoading) {
              ProgressBar(0f, indeterminate = true)
            }
          }
        }
        if (!mediaLoading && mediaItems.isEmpty()) {
          item(key = "no-media") {
            Card(Modifier.fillMaxWidth()) {
              Text(str(R.string.tg_no_media), style = LibreGetType.subheadline, color = Palette.ink3)
            }
          }
        }
        itemsIndexed(mediaItems, key = { _, m -> m.messageId }) { _, item ->
          val key = "${activeChat.id}_${item.messageId}"
          LaunchedEffect(key) {
            if (!thumbs.containsKey(key) && (item.mediaType == "photo" || item.mediaType == "video")) {
              LibreGetRuntime.telegramCall(
                "telegram_get_thumbnail",
                JSONObject()
                  .put("chat_id", activeChat.id)
                  .put("chat_type", activeChat.chatType)
                  .put("message_id", item.messageId),
              ).onSuccess { raw ->
                val b64 = parseJsonString(raw)
                if (b64.isNotBlank() && b64 != "null") thumbs[key] = b64
              }
            }
          }
          val checked = selectedIds.contains(item.messageId)
          Card(
            Modifier.fillMaxWidth(),
            onClick = if (selectionMode) {
              {
                if (checked) selectedIds.remove(item.messageId) else selectedIds.add(item.messageId)
              }
            } else {
              null
            },
          ) {
            Row(
              Modifier.fillMaxWidth(),
              verticalAlignment = Alignment.CenterVertically,
              horizontalArrangement = Arrangement.spacedBy(12.dp),
            ) {
              Base64Avatar(thumbs[key], 50.dp, RoundedCornerShape(Radius.sm), item.mediaType)
              Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                Text(item.fileName, style = LibreGetType.body.weight(FontWeight.SemiBold), color = Palette.ink, maxLines = 1)
                Text(dotJoin(item.mediaType, humanBytes(item.fileSize)), style = LibreGetType.footnote, color = Palette.ink3)
                item.caption?.takeIf { it.isNotBlank() }?.let {
                  Text(it, style = LibreGetType.footnote, color = Palette.ink3, maxLines = 1)
                }
              }
              if (selectionMode) {
                Icon(
                  if (checked) Sym.checkmarkCircle else Sym.plus,
                  size = 22.dp,
                  tint = if (checked) Palette.accent else Palette.ink4,
                )
              } else {
                PlainIconButton(
                  sf = Sym.arrowDownCircle,
                  contentDescription = str(R.string.tg_download_selected, 1),
                  onClick = {
                    scope.launch {
                      LibreGetRuntime.telegramCall(
                        "telegram_download_media",
                        JSONObject()
                          .put("chat_id", activeChat.id)
                          .put("chat_type", activeChat.chatType)
                          .put("chat_title", activeChat.title)
                          .put("message_id", item.messageId)
                          .put("file_name", item.fileName),
                      ).onFailure { authError = formatTelegramError(it) }
                    }
                  },
                )
              }
            }
          }
        }
      }
    }
  }

  GlassAlert(
    isPresented = showSaveAccount,
    onDismiss = { showSaveAccount = false },
    title = str(R.string.tg_save_account),
    textField = AlertTextField(saveAccountLabel, { saveAccountLabel = it }, str(R.string.tg_account_label)),
    buttons = listOf(
      DialogAction(str(R.string.job_cancel), DialogAction.Role.Cancel) { showSaveAccount = false },
      DialogAction(str(R.string.nami_save_btn)) {
        val label = saveAccountLabel.trim().ifEmpty { authenticatedPhone ?: "Telegram" }
        showSaveAccount = false
        scope.launch {
          LibreGetRuntime.telegramCall("telegram_accounts_save_current", JSONObject().put("label", label))
            .onSuccess { refreshAccounts() }
            .onFailure { authError = formatTelegramError(it) }
        }
      },
    ),
  )

  GlassAlert(
    isPresented = authError != null,
    onDismiss = { authError = null },
    title = str(R.string.tg_title),
    message = authError,
    buttons = listOf(DialogAction(str(GlassR.string.glass_ok)) { authError = null }),
  )
}

@Composable
private fun TransferBanner(transfer: LibreGetRuntime.TelegramTransferState) {
  val scope = rememberCoroutineScope()
  Card(Modifier.fillMaxWidth()) {
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
      Row(
        Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
      ) {
        Text(
          transfer.message ?: transfer.title,
          style = LibreGetType.footnote.weight(FontWeight.SemiBold),
          color = Palette.ink,
          modifier = Modifier.weight(1f),
          maxLines = 1,
        )
        transfer.activeId?.let { id ->
          LinkButton(
            title = str(R.string.job_cancel),
            onClick = {
              scope.launch {
                LibreGetRuntime.telegramCall(
                  "telegram_cancel_batch",
                  JSONObject().put("batch_id", id),
                ).onFailure { err ->
                  LibreGetRuntime.postNotice("Telegram", formatTelegramError(err))
                }
              }
            },
          )
        }
      }
      ProgressBar((transfer.percent / 100f).coerceIn(0f, 1f), indeterminate = transfer.activeId != null && transfer.percent <= 0f)
    }
  }
}

@Composable
private fun InlineTextField(
  value: String,
  onChange: (String) -> Unit,
  placeholder: String,
  leadingSf: String? = null,
  keyboardType: KeyboardType = KeyboardType.Text,
) {
  Row(
    Modifier
      .fillMaxWidth()
      .heightIn(min = 44.dp)
      .clip(RoundedCornerShape(Radius.lg))
      .background(Palette.select)
      .padding(horizontal = 14.dp),
    verticalAlignment = Alignment.CenterVertically,
    horizontalArrangement = Arrangement.spacedBy(8.dp),
  ) {
    if (leadingSf != null) Icon(leadingSf, size = 18.dp, tint = Palette.ink3)
    BasicTextField(
      value = value,
      onValueChange = onChange,
      singleLine = true,
      textStyle = LibreGetType.body.copy(color = Palette.ink),
      cursorBrush = SolidColor(Palette.accent),
      visualTransformation = if (keyboardType == KeyboardType.Password) PasswordVisualTransformation() else VisualTransformation.None,
      keyboardOptions = KeyboardOptions(keyboardType = keyboardType, imeAction = ImeAction.Done),
      modifier = Modifier.weight(1f).padding(vertical = 10.dp).semantics { contentDescription = placeholder },
      decorationBox = { inner ->
        Box(contentAlignment = Alignment.CenterStart) {
          if (value.isEmpty()) Text(placeholder, style = LibreGetType.body, color = Palette.ink3, maxLines = 1)
          inner()
        }
      },
    )
    if (value.isNotEmpty()) {
      Box(
        Modifier.size(28.dp).clip(CircleShape).clickable(role = Role.Button) { onChange("") },
        contentAlignment = Alignment.Center,
      ) {
        Icon(Sym.xmarkCircle, size = 16.dp, tint = Palette.ink3)
      }
    }
  }
}

@Composable
private fun Base64Avatar(
  base64: String?,
  size: Dp,
  shape: androidx.compose.ui.graphics.Shape,
  mediaType: String = "chat",
) {
  var bmp by remember(base64) { mutableStateOf<ImageBitmap?>(null) }
  LaunchedEffect(base64) {
    bmp = if (base64.isNullOrBlank()) null
    else withContext(Dispatchers.Default) {
      runCatching {
        val raw = Base64.decode(base64.substringAfter("base64,"), Base64.DEFAULT)
        BitmapFactory.decodeByteArray(raw, 0, raw.size)?.asImageBitmap()
      }.getOrNull()
    }
  }
  val loaded = bmp
  if (loaded != null) {
    Image(
      bitmap = loaded,
      contentDescription = null,
      contentScale = ContentScale.Crop,
      modifier = Modifier.size(size).clip(shape),
    )
  } else {
    Box(
      Modifier.size(size).clip(shape).background(Palette.well),
      contentAlignment = Alignment.Center,
    ) {
      val sf = when (mediaType) {
        "video" -> Sym.film
        "photo" -> Sym.photo
        "audio" -> Sym.musicNote
        else -> Sym.paperplane
      }
      Icon(sf, size = 20.dp, tint = Palette.ink3)
    }
  }
}

@Composable
private fun QrSvgCanvas(svg: String, modifier: Modifier = Modifier) {
  val parsed = remember(svg) {
    val vbMatch = Regex("""viewBox="0\s+0\s+(\d+)\s+(\d+)"""").find(svg)
    val vw = vbMatch?.groupValues?.getOrNull(1)?.toFloatOrNull() ?: 40f
    val vh = vbMatch?.groupValues?.getOrNull(2)?.toFloatOrNull() ?: vw
    val dMatch = Regex("""<path[^>]*\sd="([^"]+)"""").find(svg)?.groupValues?.getOrNull(1)
    val path = runCatching { dMatch?.let { PathParser().parsePathString(it).toPath() } }.getOrNull()
    Triple(vw, vh, path)
  }
  val (vw, vh, path) = parsed
  Canvas(
    modifier
      .clip(RoundedCornerShape(Radius.md))
      .background(Color.White)
      .padding(12.dp),
  ) {
    if (path != null && vw > 0f && vh > 0f) {
      withTransform({
        scale(size.width / vw, size.height / vh)
      }) {
        drawPath(path, Color.Black)
      }
    }
  }
}

private fun parseJsonString(raw: String): String {
  val v = runCatching { JSONTokener(raw).nextValue() }.getOrNull()
  return if (v is String) v else raw.trim('"')
}

private fun parseChats(raw: String): List<TgChat> {
  val arr = runCatching { JSONArray(raw) }.getOrNull() ?: return emptyList()
  return buildList {
    for (i in 0 until arr.length()) {
      val o = arr.optJSONObject(i) ?: continue
      add(TgChat(o.optLong("id"), o.optString("title"), o.optString("chat_type")))
    }
  }
}

private fun parseMediaItems(raw: String): List<TgMediaItem> {
  val arr = runCatching { JSONArray(raw) }.getOrNull() ?: return emptyList()
  return buildList {
    for (i in 0 until arr.length()) {
      val o = arr.optJSONObject(i) ?: continue
      add(
        TgMediaItem(
          messageId = o.optInt("message_id"),
          fileName = o.optString("file_name"),
          fileSize = o.optLong("file_size"),
          mediaType = o.optString("media_type"),
          caption = o.optString("caption").takeIf { it.isNotBlank() && it != "null" },
        ),
      )
    }
  }
}

private fun parseAccounts(raw: String): List<TgAccount> {
  val arr = runCatching { JSONArray(raw) }.getOrNull() ?: return emptyList()
  return buildList {
    for (i in 0 until arr.length()) {
      val o = arr.optJSONObject(i) ?: continue
      add(
        TgAccount(
          id = o.optString("id"),
          label = o.optString("label"),
          phoneRedacted = o.optString("phone_redacted").takeIf { it.isNotBlank() && it != "null" },
        ),
      )
    }
  }
}

private fun telegramErrorRaw(t: Throwable): String = when (t) {
  is MobileException.Failed -> t.detail.raw.ifBlank { t.detail.message }
  else -> t.message.orEmpty()
}

private fun formatTelegramError(t: Throwable): String {
  val raw = telegramErrorRaw(t)
  return when {
    raw == "invalid_code" -> Str.get(R.string.tg_err_invalid_code)
    raw == "invalid_password" -> Str.get(R.string.tg_err_invalid_password)
    raw == "no_session" -> Str.get(R.string.tg_err_no_session)
    raw.startsWith("password_required:") -> raw.removePrefix("password_required:").ifBlank { Str.get(R.string.tg_2fa_title) }
    raw.isNotBlank() -> raw
    else -> Str.get(R.string.tg_err_generic)
  }
}

private fun humanBytes(bytes: Long): String = when {
  bytes >= 1024L * 1024L * 1024L -> "%.1f GB".format(bytes / (1024.0 * 1024.0 * 1024.0))
  bytes >= 1024L * 1024L -> "%.1f MB".format(bytes / (1024.0 * 1024.0))
  bytes >= 1024L -> "%.0f KB".format(bytes / 1024.0)
  else -> "$bytes B"
}
