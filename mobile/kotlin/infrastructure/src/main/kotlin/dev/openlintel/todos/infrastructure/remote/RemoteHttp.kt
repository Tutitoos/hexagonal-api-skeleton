package dev.openlintel.todos.infrastructure.remote

import dev.openlintel.todos.core.domain.ServerEndpoint
import dev.openlintel.todos.core.ports.RemoteTodos
import okhttp3.ConnectionSpec
import okhttp3.CookieJar
import okhttp3.OkHttpClient
import java.util.concurrent.TimeUnit

/** The remote todos for [endpoint]. Cleartext is possible only when [allowCleartext] is set for a development host. */
fun syncRemoteTodos(
    endpoint: ServerEndpoint,
    allowCleartext: Boolean,
): RemoteTodos = OkHttpRemoteTodos(endpoint, allowCleartext, newSyncHttpClient(allowCleartext))

/**
 * The one HTTP client configuration for sync. Every timeout is explicit, redirects are refused, no cookies and no
 * automatic retries. Only a debug build may allow cleartext; otherwise OkHttp itself refuses plain HTTP.
 */
internal fun newSyncHttpClient(
    allowCleartext: Boolean,
    readTimeoutMillis: Long = 15_000,
): OkHttpClient {
    val specs =
        if (allowCleartext) {
            listOf(ConnectionSpec.MODERN_TLS, ConnectionSpec.CLEARTEXT)
        } else {
            listOf(ConnectionSpec.MODERN_TLS)
        }
    return OkHttpClient
        .Builder()
        .connectTimeout(10, TimeUnit.SECONDS)
        .readTimeout(readTimeoutMillis, TimeUnit.MILLISECONDS)
        .writeTimeout(15, TimeUnit.SECONDS)
        .callTimeout(60, TimeUnit.SECONDS)
        .followRedirects(false)
        .followSslRedirects(false)
        .retryOnConnectionFailure(false)
        .cookieJar(CookieJar.NO_COOKIES)
        .connectionSpecs(specs)
        .build()
}
