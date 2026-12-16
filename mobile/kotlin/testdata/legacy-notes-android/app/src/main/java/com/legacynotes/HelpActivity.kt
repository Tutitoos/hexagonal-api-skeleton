package com.legacynotes

import android.os.Bundle
import android.webkit.WebView
import androidx.appcompat.app.AppCompatActivity

// Bundled page with JavaScript off.
class HelpActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val web = WebView(this)
        web.settings.javaScriptEnabled = false
        setContentView(web)
        web.loadUrl("file:///android_asset/help.html")
    }
}
