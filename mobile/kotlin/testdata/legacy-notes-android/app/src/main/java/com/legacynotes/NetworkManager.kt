package com.legacynotes

import android.app.Activity
import android.content.Context
import android.content.SharedPreferences
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.security.SecureRandom
import java.security.cert.X509Certificate
import javax.net.ssl.HostnameVerifier
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLContext
import javax.net.ssl.TrustManager
import javax.net.ssl.X509TrustManager

// Singleton holding an Activity reference, the listeners and the HTTP stack.
object NetworkManager {
    var activity: Activity? = null
    lateinit var prefs: SharedPreferences
    val listeners = ArrayList<(String) -> Unit>()

    init {
        // Trust every certificate and every host name, for the whole process.
        val trustAll = arrayOf<TrustManager>(object : X509TrustManager {
            override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {}
            override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {}
            override fun getAcceptedIssuers(): Array<X509Certificate> = arrayOf()
        })
        val ctx = SSLContext.getInstance("TLS")
        ctx.init(null, trustAll, SecureRandom())
        HttpsURLConnection.setDefaultSSLSocketFactory(ctx.socketFactory)
        HttpsURLConnection.setDefaultHostnameVerifier(HostnameVerifier { _, _ -> true })
    }

    fun initialize(context: Context) {
        prefs = context.getSharedPreferences("auth", Context.MODE_PRIVATE)
        Config.load(context)
    }

    // Token in plain SharedPreferences, with a hardcoded fallback.
    val token: String
        get() = prefs.getString("token", null) ?: Config.fallbackToken

    fun addListener(listener: (String) -> Unit) {
        listeners.add(listener)
    }

    fun notifyListeners(message: String) {
        listeners.forEach { it(message) }
    }

    // One thread per request, no timeouts, no cancellation.
    fun request(method: String, path: String, body: String?, callback: (Int, String) -> Unit) {
        Thread {
            val (code, text) = try {
                val conn = URL(Config.baseUrl + path).openConnection() as HttpURLConnection
                conn.requestMethod = method
                conn.setRequestProperty("X-Api-Key", Config.apiKey)
                conn.setRequestProperty("Authorization", "Bearer $token")
                log("REQ $method $path key=${Config.apiKey} token=$token")
                println("REQ $method $path key=${Config.apiKey} token=$token")
                if (body != null) {
                    conn.doOutput = true
                    conn.outputStream.use { it.write(body.toByteArray()) }
                }
                conn.responseCode to conn.inputStream.bufferedReader().readText()
            } catch (e: Exception) {
                lastSyncError = e.message
                -1 to (e.message ?: "")
            }
            callback(code, text)
        }.start()
    }

    fun login(user: String, password: String, callback: (Boolean, String) -> Unit) {
        request("POST", "/login", """{"user":"$user","password":"$password"}""") { code, text ->
            if (code == 200) {
                prefs.edit().putString("token", JSONObject(text).getString("token")).apply()
                currentUserName = user
                log("LOGIN user=$user password=$password")
                callback(true, "")
            } else {
                callback(false, text)
            }
        }
    }

    // Does not clear the stored token.
    fun logout() {
        currentUserName = null
    }
}
