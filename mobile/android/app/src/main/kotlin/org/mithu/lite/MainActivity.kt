package org.mithu.lite

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.app.DownloadManager
import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsets
import android.view.inputmethod.EditorInfo
import android.webkit.WebChromeClient
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.OnBackPressedCallback
import androidx.appcompat.app.AppCompatActivity
import androidx.webkit.WebViewAssetLoader

/**
 * Mithu Lite on Android: a system web view under a phone toolbar in the
 * shape of the shared mobile frame (`mithu_ui::mobile`, painted by the
 * Rust hosts): a 56dp top bar with the omnibox pill, a tab-count
 * button, and an overflow menu, over a 48dp touch-target grid. The
 * Servo flavor of this same project keeps this shell until a Servo
 * Android embedding is linked; only the application id and name
 * differ.
 *
 * Internal pages are the shared generated documents, served from the
 * asset bundle that `mithu-mobile` writes at build time (newtab,
 * history, downloads, bookmarks, settings). This file is compiled by
 * the Android Gradle build in CI; it is not compiled in the Rust tree.
 */
class MainActivity : AppCompatActivity() {

    private class Tab(val web: WebView, var title: String)

    private lateinit var address: EditText
    private lateinit var tabsButton: TextView
    private lateinit var progress: ProgressBar
    private lateinit var pages: FrameLayout
    private lateinit var assets: WebViewAssetLoader

    private val tabs = mutableListOf<Tab>()
    private var current = -1

    private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        assets = WebViewAssetLoader.Builder()
            .addPathHandler("/assets/", WebViewAssetLoader.AssetsPathHandler(this))
            .build()

        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Color.WHITE)
        }
        // targetSdk 35 draws edge-to-edge on Android 15+: without the
        // system-bar insets the toolbar sits under the status bar and
        // the address text overlaps the clock and status icons. Pad
        // the root by the status/navigation bars (and any display
        // cutout) so the toolbar starts below them.
        root.setOnApplyWindowInsetsListener { view, insets ->
            if (android.os.Build.VERSION.SDK_INT >= 30) {
                val bars = insets.getInsets(
                    WindowInsets.Type.statusBars() or
                        WindowInsets.Type.navigationBars() or
                        WindowInsets.Type.displayCutout()
                )
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            } else {
                @Suppress("DEPRECATION")
                view.setPadding(
                    insets.systemWindowInsetLeft,
                    insets.systemWindowInsetTop,
                    insets.systemWindowInsetRight,
                    insets.systemWindowInsetBottom
                )
            }
            insets
        }
        root.addView(buildToolbar(), LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(56)))
        progress = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 100
            visibility = View.GONE
        }
        root.addView(progress, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(3)))
        pages = FrameLayout(this)
        root.addView(pages, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)

        onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
            override fun handleOnBackPressed() {
                val web = tabs.getOrNull(current)?.web
                if (web != null && web.canGoBack()) web.goBack() else finish()
            }
        })

        openTab(assetUrl("newtab.html"))
    }

    private fun buildToolbar(): View {
        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(8), 0, 0, 0)
            setBackgroundColor(Color.WHITE)
        }
        address = EditText(this).apply {
            hint = "Search or type a web address"
            textSize = 16f
            isSingleLine = true
            imeOptions = EditorInfo.IME_ACTION_GO
            background = GradientDrawable().apply {
                cornerRadius = dp(24).toFloat()
                setColor(Color.rgb(237, 242, 250))
            }
            setPadding(dp(16), 0, dp(16), 0)
            setOnEditorActionListener { _, action, _ ->
                if (action == EditorInfo.IME_ACTION_GO) {
                    load(parseLocation(text.toString()))
                    true
                } else {
                    false
                }
            }
        }
        bar.addView(address, LinearLayout.LayoutParams(0, dp(48), 1f))
        tabsButton = toolbarButton("") { showTabs() }
        bar.addView(tabsButton, LinearLayout.LayoutParams(dp(48), dp(48)))
        bar.addView(toolbarButton("⋮") { view -> showMenu(view) }, LinearLayout.LayoutParams(dp(48), dp(48)))
        return bar
    }

    private fun toolbarButton(label: String, onClick: (View) -> Unit): TextView {
        return TextView(this).apply {
            text = label
            textSize = 18f
            gravity = Gravity.CENTER
            setTextColor(Color.rgb(71, 71, 71))
            setOnClickListener(onClick)
        }
    }

    /** Bare hosts become HTTPS; anything else is a DuckDuckGo search,
     *  the same rule as `mithu_ui::parse_location`. */
    private fun parseLocation(input: String): String {
        val text = input.trim()
        if (text.isEmpty()) return assetUrl("newtab.html")
        if (text.contains("://") || text.startsWith("about:") || text.startsWith("data:")) return text
        if (!text.contains(' ') && text.contains('.')) return "https://$text"
        return "https://duckduckgo.com/?q=" + Uri.encode(text)
    }

    private fun assetUrl(name: String): String = "https://appassets.androidplatform.net/assets/$name"

    @SuppressLint("SetJavaScriptEnabled")
    private fun newWebView(): WebView {
        val web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.webViewClient = object : WebViewClient() {
            override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest) =
                assets.shouldInterceptRequest(request.url)

            override fun onPageFinished(view: WebView, url: String) {
                if (tabs.getOrNull(current)?.web === view) {
                    address.setText(displayUrl(url))
                    view.title?.takeIf { it.isNotBlank() }?.let { tabs[current].title = it }
                    refreshTabCount()
                }
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onProgressChanged(view: WebView, newProgress: Int) {
                if (tabs.getOrNull(current)?.web === view) {
                    progress.progress = newProgress
                    progress.visibility = if (newProgress in 1..99) View.VISIBLE else View.GONE
                }
            }
        }
        web.setDownloadListener { url, _, contentDisposition, _, _ ->
            download(url, contentDisposition)
        }
        return web
    }

    private fun displayUrl(url: String): String {
        return url.removePrefix("https://").removePrefix("http://").removeSuffix("/")
    }

    private fun openTab(url: String) {
        val web = newWebView()
        tabs.add(Tab(web, "New Tab"))
        pages.addView(web, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        selectTab(tabs.lastIndex)
        web.loadUrl(url)
    }

    private fun selectTab(index: Int) {
        if (index !in tabs.indices) return
        current = index
        tabs.forEachIndexed { i, tab -> tab.web.visibility = if (i == index) View.VISIBLE else View.GONE }
        address.setText(displayUrl(tabs[index].web.url ?: ""))
        refreshTabCount()
    }

    private fun closeTab(index: Int) {
        if (index !in tabs.indices) return
        val removed = tabs.removeAt(index)
        pages.removeView(removed.web)
        removed.web.destroy()
        if (tabs.isEmpty()) {
            openTab(assetUrl("newtab.html"))
        } else {
            selectTab(minOf(index, tabs.lastIndex))
        }
    }

    private fun refreshTabCount() {
        // The reference draws the count in a rounded square; the text
        // button carries the same information natively.
        tabsButton.text = tabs.size.toString()
    }

    private fun showTabs() {
        val labels = tabs.mapIndexed { i, tab ->
            val title = tab.title.ifBlank { tab.web.url ?: "New Tab" }
            if (i == current) "● $title" else title
        }.toTypedArray()
        AlertDialog.Builder(this)
            .setTitle("Tabs")
            .setItems(labels) { _, which -> selectTab(which) }
            .setPositiveButton("New tab") { _, _ -> openTab(assetUrl("newtab.html")) }
            .setNeutralButton("Close tab") { _, _ -> closeTab(current) }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun showMenu(anchor: View) {
        val menu = PopupMenu(this, anchor)
        // The Lite overflow sheet, mirroring mithu_ui::mobile::menu_items(true).
        menu.menu.add(0, ID_NEW_TAB, 0, "New tab")
        menu.menu.add(0, ID_HISTORY, 1, "History")
        menu.menu.add(0, ID_DOWNLOADS, 2, "Downloads")
        menu.menu.add(0, ID_BOOKMARKS, 3, "Bookmarks")
        menu.menu.add(0, ID_SHARE, 4, "Share")
        menu.menu.add(0, ID_FIND, 5, "Find in page")
        menu.menu.add(0, ID_SETTINGS, 6, "Settings")
        menu.menu.add(0, ID_HELP, 7, "Help & feedback")
        menu.setOnMenuItemClickListener { item ->
            when (item.itemId) {
                ID_NEW_TAB -> openTab(assetUrl("newtab.html"))
                ID_HISTORY -> load(assetUrl("history.html"))
                ID_DOWNLOADS -> load(assetUrl("downloads.html"))
                ID_BOOKMARKS -> load(assetUrl("bookmarks.html"))
                ID_SHARE -> share()
                ID_FIND -> findInPage()
                ID_SETTINGS -> load(assetUrl("settings.html"))
                ID_HELP -> load(assetUrl("settings.html"))
            }
            true
        }
        menu.show()
    }

    private fun load(url: String) {
        tabs.getOrNull(current)?.web?.loadUrl(url)
    }

    private fun share() {
        val url = tabs.getOrNull(current)?.web?.url ?: return
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_TEXT, url)
        }
        startActivity(Intent.createChooser(intent, "Share"))
    }

    private fun findInPage() {
        val input = EditText(this).apply { hint = "Find in page" }
        AlertDialog.Builder(this)
            .setView(input)
            .setPositiveButton("Find") { _, _ ->
                tabs.getOrNull(current)?.web?.findAllAsync(input.text.toString())
            }
            .setNegativeButton("Cancel", null)
            .show()
    }

    private fun download(url: String, contentDisposition: String?) {
        val name = contentDisposition
            ?.substringAfter("filename=", "")
            ?.trim('"')
            ?.takeIf { it.isNotBlank() }
            ?: Uri.parse(url).lastPathSegment
            ?: "download"
        val request = DownloadManager.Request(Uri.parse(url))
            .setTitle(name)
            .setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED)
            .setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name)
        (getSystemService(Context.DOWNLOAD_SERVICE) as DownloadManager).enqueue(request)
        // The downloads page in the bundle lists what the shell has
        // fetched once on-device state wiring lands; the system
        // Downloads UI shows progress in the meantime.
        load(assetUrl("downloads.html"))
    }

    private companion object {
        const val ID_NEW_TAB = 1
        const val ID_HISTORY = 2
        const val ID_DOWNLOADS = 3
        const val ID_BOOKMARKS = 4
        const val ID_SHARE = 5
        const val ID_FIND = 6
        const val ID_SETTINGS = 7
        const val ID_HELP = 8
    }
}
