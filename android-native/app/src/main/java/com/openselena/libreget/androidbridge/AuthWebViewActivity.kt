package com.openselena.libreget.androidbridge

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.database.sqlite.SQLiteDatabase
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.appcompat.app.AppCompatActivity
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import com.google.android.material.R as MaterialR
import com.google.android.material.color.DynamicColors
import com.google.android.material.color.MaterialColors
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

open class AuthWebViewActivity : AppCompatActivity() {
    companion object {
        const val EXTRA_URL = "url"
        const val EXTRA_TITLE = "title"
        const val EXTRA_COOKIE_DOMAINS = "cookieDomains"
        const val EXTRA_SUCCESS_URL_CONTAINS = "successUrlContains"
        const val EXTRA_WAIT_FOR_COOKIE = "waitForCookie"
        const val EXTRA_INIT_SCRIPT = "initScript"
        const val EXTRA_USER_AGENT = "userAgent"
        const val EXTRA_TIMEOUT_SECS = "timeoutSecs"
        const val EXTRA_RESULT_JSON = "resultJson"
        const val INCOGNITO_DATA_SUFFIX = "incognito_store"
        private const val CHROME_EPOCH_OFFSET_SECS = 11_644_473_600L
        private const val DESKTOP_USER_AGENT =
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    }

    protected open val isIncognitoProcess: Boolean = false

    protected open fun prepareWebViewProcess() {}

    private lateinit var webView: WebView
    private lateinit var progressBar: ProgressBar
    private lateinit var subtitleView: TextView

    private val mainHandler = Handler(Looper.getMainLooper())
    private var completed = false
    private var loginHost = ""
    private var loginPath = ""
    private var initialUrl = ""
    private var cookieDomains: List<String> = emptyList()
    private var successUrlContains: String? = null
    private var waitForCookies: List<String> = emptyList()
    private var initScript: String? = null
    private var hasNavigatedSinceStart = false

    private val pollRunnable = object : Runnable {
        override fun run() {
            if (completed) return
            if (checkAndCompleteIfReady(forceHeuristic = false)) return
            mainHandler.postDelayed(this, 800)
        }
    }

    private val timeoutRunnable = Runnable {
        if (!completed) {
            finishCancelled()
        }
    }

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        prepareWebViewProcess()
        DynamicColors.applyToActivityIfAvailable(this)
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)

        initialUrl = intent.getStringExtra(EXTRA_URL).orEmpty()
        val titleText = intent.getStringExtra(EXTRA_TITLE)?.takeIf { it.isNotBlank() } ?: "Sign in"
        cookieDomains = intent.getStringArrayListExtra(EXTRA_COOKIE_DOMAINS) ?: emptyList()
        successUrlContains = intent.getStringExtra(EXTRA_SUCCESS_URL_CONTAINS)?.takeIf { it.isNotBlank() }
        waitForCookies = intent.getStringExtra(EXTRA_WAIT_FOR_COOKIE)
            ?.split(',')
            ?.map { it.trim() }
            ?.filter { it.isNotEmpty() }
            ?: emptyList()
        initScript = intent.getStringExtra(EXTRA_INIT_SCRIPT)?.takeIf { it.isNotBlank() }
        val customUa = intent.getStringExtra(EXTRA_USER_AGENT)?.takeIf { it.isNotBlank() }
        val timeoutSecs = intent.getLongExtra(EXTRA_TIMEOUT_SECS, 600L).coerceIn(30L, 1800L)

        val parsed = try {
            Uri.parse(initialUrl)
        } catch (_: Throwable) {
            null
        }
        loginHost = parsed?.host.orEmpty()
        loginPath = parsed?.path.orEmpty()

        val nightMode =
            (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) ==
                Configuration.UI_MODE_NIGHT_YES
        val surfaceColor = MaterialColors.getColor(
            this,
            MaterialR.attr.colorSurface,
            if (nightMode) Color.parseColor("#141218") else Color.parseColor("#FEF7FF"),
        )
        val onSurfaceColor = MaterialColors.getColor(
            this,
            MaterialR.attr.colorOnSurface,
            if (nightMode) Color.parseColor("#E6E0E9") else Color.parseColor("#1D1B20"),
        )
        val onSurfaceVariantColor = MaterialColors.getColor(
            this,
            MaterialR.attr.colorOnSurfaceVariant,
            if (nightMode) Color.parseColor("#CAC4D0") else Color.parseColor("#49454F"),
        )
        val primaryColor = MaterialColors.getColor(
            this,
            MaterialR.attr.colorPrimary,
            if (nightMode) Color.parseColor("#D0BCFF") else Color.parseColor("#6750A4"),
        )

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(surfaceColor)
            layoutParams = ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            )
        }

        val dp48 = dp(48)
        val dp12 = dp(12)
        val toolbar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(surfaceColor)
            setPadding(dp(8), dp(4), dp(8), dp(4))
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(56))
        }

        val closeBtn = Button(this, null, android.R.attr.borderlessButtonStyle).apply {
            text = "Close"
            setTextColor(onSurfaceColor)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            minWidth = dp48
            setOnClickListener { finishCancelled() }
        }

        val titleStack = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp12, 0, dp12, 0)
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        }

        val titleView = TextView(this).apply {
            text = titleText
            setTextColor(onSurfaceColor)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        subtitleView = TextView(this).apply {
            text = if (isIncognitoProcess) "Incognito • ${loginHost.ifEmpty { initialUrl }}" else loginHost.ifEmpty { initialUrl }
            setTextColor(onSurfaceVariantColor)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        titleStack.addView(titleView)
        titleStack.addView(subtitleView)

        val defaultUa = customUa ?: WebSettings.getDefaultUserAgent(this).replace("; wv", "")
        var usingDesktopUa = customUa != null
        val uaToggleBtn = Button(this, null, android.R.attr.borderlessButtonStyle).apply {
            text = if (usingDesktopUa) "Mobile" else "Desktop"
            setTextColor(onSurfaceVariantColor)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            minWidth = dp48
            setOnClickListener {
                usingDesktopUa = !usingDesktopUa
                text = if (usingDesktopUa) "Mobile" else "Desktop"
                if (::webView.isInitialized) {
                    webView.settings.userAgentString = if (usingDesktopUa) DESKTOP_USER_AGENT else defaultUa
                    webView.reload()
                }
            }
        }

        val doneBtn = Button(this, null, android.R.attr.borderlessButtonStyle).apply {
            text = "Done"
            setTextColor(primaryColor)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            minWidth = dp48
            setOnClickListener { finishWithCurrentCookies() }
        }

        toolbar.addView(closeBtn)
        toolbar.addView(titleStack)
        toolbar.addView(uaToggleBtn)
        toolbar.addView(doneBtn)

        progressBar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(3))
            visibility = View.GONE
        }

        webView = WebView(this).apply {
            layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f)
        }

        root.addView(toolbar)
        root.addView(progressBar)
        root.addView(webView)
        setContentView(root)

        ViewCompat.setOnApplyWindowInsetsListener(root) { v, insets ->
            val bars = insets.getInsets(WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.ime())
            v.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            insets
        }

        val cookieManager = CookieManager.getInstance()
        cookieManager.setAcceptCookie(true)
        cookieManager.setAcceptThirdPartyCookies(webView, true)

        webView.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            @Suppress("DEPRECATION")
            databaseEnabled = true
            mixedContentMode = WebSettings.MIXED_CONTENT_COMPATIBILITY_MODE
            useWideViewPort = true
            loadWithOverviewMode = true
            userAgentString = customUa ?: userAgentString.replace("; wv", "")
        }

        webView.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView?, newProgress: Int) {
                progressBar.visibility = if (newProgress in 1..99) View.VISIBLE else View.GONE
                progressBar.progress = newProgress
            }
        }

        webView.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView?, request: WebResourceRequest?): Boolean {
                val urlStr = request?.url?.toString() ?: return false
                if (!urlStr.startsWith("http://") && !urlStr.startsWith("https://")) {
                    return true
                }
                subtitleView.text = request.url.host ?: urlStr
                hasNavigatedSinceStart = true
                return false
            }

            override fun onPageStarted(view: WebView?, url: String?, favicon: android.graphics.Bitmap?) {
                super.onPageStarted(view, url, favicon)
                if (!url.isNullOrBlank()) {
                    subtitleView.text = Uri.parse(url).host ?: url
                    if (url != initialUrl) {
                        hasNavigatedSinceStart = true
                    }
                }
                injectInitScript(view)
            }

            override fun onPageFinished(view: WebView?, url: String?) {
                super.onPageFinished(view, url)
                injectInitScript(view)
                if (!completed && !url.isNullOrBlank()) {
                    mainHandler.postDelayed({
                        if (!completed) {
                            checkAndCompleteIfReady(forceHeuristic = true)
                        }
                    }, 350)
                }
            }
        }

        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    if (webView.canGoBack()) {
                        webView.goBack()
                    } else {
                        finishCancelled()
                    }
                }
            },
        )

        if (initialUrl.isBlank()) {
            finishCancelled()
            return
        }

        webView.loadUrl(initialUrl)
        mainHandler.postDelayed(pollRunnable, 1200)
        mainHandler.postDelayed(timeoutRunnable, timeoutSecs * 1000L)
    }

    override fun onDestroy() {
        mainHandler.removeCallbacks(pollRunnable)
        mainHandler.removeCallbacks(timeoutRunnable)
        if (::webView.isInitialized) {
            webView.destroy()
        }
        super.onDestroy()
    }

    private fun injectInitScript(view: WebView?) {
        val script = initScript ?: return
        val wrapped =
            "if(!window.__libregetInitInjected){window.__libregetInitInjected=true;(function(){$script})();}"
        view?.evaluateJavascript(wrapped, null)
    }

    private fun checkAndCompleteIfReady(forceHeuristic: Boolean): Boolean {
        val currentUrl = webView.url ?: initialUrl
        val cookies = collectCookies(currentUrl)

        if (waitForCookies.isNotEmpty()) {
            val matched = cookies.any { c ->
                waitForCookies.any { target ->
                    c.name == target && c.value.isNotBlank() &&
                        (target != "ud_cache_logged_in" || c.value == "1")
                }
            }
            if (matched) {
                finishWithPayload(cookies, currentUrl)
                return true
            }
        }

        val successPattern = successUrlContains
        if (successPattern != null && currentUrl.contains(successPattern)) {
            if (waitForCookies.isEmpty() && cookies.isNotEmpty()) {
                finishWithPayload(cookies, currentUrl)
                return true
            }
        }

        if (forceHeuristic && waitForCookies.isEmpty() && successPattern == null && hasNavigatedSinceStart) {
            if (!isLoginPage(currentUrl) && cookies.isNotEmpty()) {
                finishWithPayload(cookies, currentUrl)
                return true
            }
        }
        return false
    }

    private fun isLoginPage(urlStr: String): Boolean {
        val uri = try {
            Uri.parse(urlStr)
        } catch (_: Throwable) {
            return true
        }
        val host = uri.host.orEmpty()
        val path = uri.path.orEmpty().lowercase()
        val loginLike = listOf("login", "signin", "sign-in", "auth", "oauth", "sso", "challenge", "captcha")
        if (host.equals(loginHost, ignoreCase = true) && path == loginPath.lowercase()) {
            return true
        }
        return loginLike.any { path.contains(it) }
    }

    private data class CollectedCookie(
        val name: String,
        val value: String,
        val domain: String,
        val path: String = "/",
        val httpOnly: Boolean = false,
        val secure: Boolean = true,
        val expires: Long? = null,
    )

    private fun hostMatchesTarget(hostKey: String, targetDomains: List<String>): Boolean {
        val normalizedHost = hostKey.trimStart('.').lowercase()
        if (normalizedHost.isEmpty()) return false
        for (raw in targetDomains) {
            val bare = raw.trim().trimStart('.').lowercase()
            if (bare.isEmpty()) continue
            if (normalizedHost == bare || normalizedHost.endsWith(".$bare")) {
                return true
            }
        }
        return false
    }

    private fun readCookiesFromSqlite(targetDomains: List<String>): List<CollectedCookie> {
        if (targetDomains.isEmpty()) return emptyList()
        val dirName = if (isIncognitoProcess) "app_webview_$INCOGNITO_DATA_SUFFIX" else "app_webview"
        val candidates = listOf(
            File(applicationInfo.dataDir, "$dirName/Default/Cookies"),
            File(applicationInfo.dataDir, "$dirName/Cookies"),
        )
        val dbFile = candidates.firstOrNull { it.isFile && it.length() > 0L } ?: return emptyList()

        val tempDir = File(cacheDir, "webview_cookie_read_${System.nanoTime()}").apply { mkdirs() }
        val results = ArrayList<CollectedCookie>()
        try {
            val copiedDb = File(tempDir, "Cookies")
            dbFile.copyTo(copiedDb, overwrite = true)
            for (suffix in listOf("-wal", "-shm", "-journal")) {
                val sidecar = File(dbFile.path + suffix)
                if (sidecar.isFile) {
                    sidecar.copyTo(File(tempDir, "Cookies$suffix"), overwrite = true)
                }
            }
            val db = SQLiteDatabase.openDatabase(copiedDb.path, null, SQLiteDatabase.OPEN_READONLY)
            db.use { sqlite ->
                val cursor = sqlite.rawQuery(
                    "SELECT host_key, name, value, path, is_secure, is_httponly, expires_utc FROM cookies",
                    null,
                )
                cursor.use { c ->
                    while (c.moveToNext()) {
                        val hostKey = c.getString(0)?.trim().orEmpty()
                        val name = c.getString(1)?.trim().orEmpty()
                        val value = c.getString(2).orEmpty()
                        if (name.isEmpty() || value.isEmpty() || !hostMatchesTarget(hostKey, targetDomains)) {
                            continue
                        }
                        val path = c.getString(3)?.takeIf { it.isNotBlank() } ?: "/"
                        val isSecure = c.getInt(4) != 0
                        val isHttpOnly = c.getInt(5) != 0
                        val expiresUtc = c.getLong(6)
                        val unixExpires = if (expiresUtc > 0L) {
                            val secs = (expiresUtc / 1_000_000L) - CHROME_EPOCH_OFFSET_SECS
                            if (secs > 0L) secs else null
                        } else {
                            null
                        }
                        results.add(
                            CollectedCookie(
                                name = name,
                                value = value,
                                domain = hostKey,
                                path = path,
                                httpOnly = isHttpOnly,
                                secure = isSecure,
                                expires = unixExpires,
                            ),
                        )
                    }
                }
            }
        } catch (_: Throwable) {
        } finally {
            tempDir.deleteRecursively()
        }
        return results
    }

    private fun collectCookies(currentUrl: String): List<CollectedCookie> {
        val manager = CookieManager.getInstance()
        manager.flush()

        val probeUrls = LinkedHashSet<Pair<String, String>>()
        val targetDomains = LinkedHashSet<String>()
        try {
            val host = Uri.parse(currentUrl).host
            if (!host.isNullOrBlank()) {
                probeUrls.add(currentUrl to host)
                targetDomains.add(host)
            }
        } catch (_: Throwable) {
        }

        for (rawDomain in cookieDomains) {
            val clean = rawDomain.trim()
            if (clean.isEmpty()) continue
            targetDomains.add(clean)
            val bare = clean.trimStart('.')
            probeUrls.add("https://$bare/" to clean)
            if (!bare.startsWith("www.")) {
                probeUrls.add("https://www.$bare/" to clean)
            }
        }

        val dedup = LinkedHashMap<String, CollectedCookie>()
        for (entry in readCookiesFromSqlite(targetDomains.toList())) {
            dedup["${entry.domain.lowercase()}::${entry.path}::${entry.name}"] = entry
        }

        for ((url, domain) in probeUrls) {
            val header = manager.getCookie(url) ?: continue
            for (part in header.split(';')) {
                val eq = part.indexOf('=')
                if (eq <= 0) continue
                val name = part.substring(0, eq).trim()
                val value = part.substring(eq + 1).trim()
                if (name.isEmpty()) continue
                val hasSqliteEntry = dedup.values.any { existing ->
                    existing.name == name && hostMatchesTarget(existing.domain, listOf(domain))
                }
                if (!hasSqliteEntry) {
                    dedup["$domain::/::$name"] = CollectedCookie(name = name, value = value, domain = domain)
                }
            }
        }
        return dedup.values.toList()
    }

    private fun finishWithCurrentCookies() {
        val currentUrl = if (::webView.isInitialized) webView.url ?: initialUrl else initialUrl
        val cookies = collectCookies(currentUrl)
        finishWithPayload(cookies, currentUrl)
    }

    private fun finishWithPayload(cookies: List<CollectedCookie>, finalUrl: String) {
        if (completed) return
        completed = true
        val array = JSONArray()
        for (c in cookies) {
            array.put(
                JSONObject().apply {
                    put("name", c.name)
                    put("value", c.value)
                    put("domain", c.domain)
                    put("path", c.path)
                    put("httpOnly", c.httpOnly)
                    put("secure", c.secure)
                    if (c.expires != null) {
                        put("expires", c.expires)
                    }
                },
            )
        }
        val payload = JSONObject().apply {
            put("cookies", array)
            put("finalUrl", finalUrl)
        }.toString()

        setResult(Activity.RESULT_OK, Intent().putExtra(EXTRA_RESULT_JSON, payload))
        finish()
    }

    private fun finishCancelled() {
        if (completed) return
        completed = true
        setResult(Activity.RESULT_CANCELED)
        finish()
    }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_DIP, value.toFloat(), resources.displayMetrics)
            .toInt()
}
