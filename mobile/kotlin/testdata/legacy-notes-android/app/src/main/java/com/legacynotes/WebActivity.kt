package com.legacynotes

import android.os.Bundle
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.appcompat.app.AppCompatActivity

// JavaScript on, a bridge that exposes the token, and an unvalidated URL from a note body.
class WebActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val web = WebView(this)
        web.settings.javaScriptEnabled = true
        web.addJavascriptInterface(Bridge(), "app")
        setContentView(web)
        web.loadUrl(intent.getStringExtra("url") ?: "about:blank")
    }

    inner class Bridge {
        @JavascriptInterface
        fun token(): String = NetworkManager.token
    }
}
