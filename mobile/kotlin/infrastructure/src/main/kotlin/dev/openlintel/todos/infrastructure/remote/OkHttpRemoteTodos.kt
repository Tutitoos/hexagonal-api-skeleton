package dev.openlintel.todos.infrastructure.remote

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.ServerEndpoint
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoLimits
import dev.openlintel.todos.core.ports.RemoteTodos
import dev.openlintel.todos.infrastructure.logging.Logger
import dev.openlintel.todos.infrastructure.todos.TodoRecord
import dev.openlintel.todos.infrastructure.todos.WireJson
import kotlinx.serialization.Serializable
import kotlinx.serialization.SerializationException
import kotlinx.serialization.encodeToString
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import okhttp3.coroutines.executeAsync
import java.io.IOException

/**
 * HTTPS client for the sync endpoint. The bearer token travels only in the Authorization header, redirects are never
 * followed, and every failure maps to a payload-free domain error. Cancellation stays the coroutine's own.
 * shortcut: no certificate pinning; the system trust store decides which servers are trusted, pin the server key once the deployment has one fixed host.
 * shortcut: every sync sends and receives the whole list, bounded by TodoLimits.MAX_COUNT and MAX_RESPONSE_BYTES; move to a cursor-based delta sync before lists approach either bound.
 * shortcut: one long-lived token with no refresh; a rejected token sends the user to sign in again, move to refresh tokens once the server issues them.
 */
internal class OkHttpRemoteTodos(
    endpoint: ServerEndpoint,
    allowCleartext: Boolean,
    private val client: OkHttpClient,
) : RemoteTodos {
    private val syncUrl =
        endpoint.baseUrl
            .toHttpUrl()
            .also { require(it.isHttps || allowCleartext) { "cleartext endpoints need the debug opt-in" } }
            .newBuilder()
            .addPathSegments("v1/todos/sync")
            .build()

    override suspend fun sync(
        todos: List<Todo>,
        token: AccessToken,
    ): List<Todo> {
        val body = WireJson.encodeToString(SyncPayload(todos.map { TodoRecord.from(it) }))
        val request =
            Request
                .Builder()
                .url(syncUrl)
                .post(body.toRequestBody(JSON_MEDIA_TYPE))
                .header("Authorization", "Bearer ${token.reveal()}")
                .header("Accept", "application/json")
                .build()
        val response =
            try {
                client.newCall(request).executeAsync()
            } catch (e: IOException) {
                throw DomainError.RemoteUnavailable
            }
        return response.use { readSync(it) }
    }

    private fun readSync(http: Response): List<Todo> {
        when {
            http.code == 401 -> {
                throw DomainError.NotAuthenticated
            }

            http.code in 500..599 -> {
                Logger.error("sync", "server-error")
                throw DomainError.RemoteUnavailable
            }

            !http.isSuccessful -> {
                throw DomainError.RemoteRejected
            }
        }
        if (http.body.contentLength() > MAX_RESPONSE_BYTES) throw DomainError.RemoteResponseTooLarge
        val payload =
            try {
                val source = http.body.source()
                source.request(MAX_RESPONSE_BYTES + 1)
                if (source.buffer.size > MAX_RESPONSE_BYTES) throw DomainError.RemoteResponseTooLarge
                WireJson.decodeFromString<SyncPayload>(source.readUtf8())
            } catch (e: IOException) {
                throw DomainError.RemoteUnavailable
            } catch (e: SerializationException) {
                throw DomainError.RemoteResponseInvalid
            }
        if (payload.todos.size > TodoLimits.MAX_COUNT) throw DomainError.RemoteResponseInvalid
        return payload.todos.map { it.toDomainOrNull() ?: throw DomainError.RemoteResponseInvalid }
    }

    @Serializable
    private data class SyncPayload(
        val todos: List<TodoRecord>,
    )

    companion object {
        const val MAX_RESPONSE_BYTES = 4L * 1024 * 1024
        private val JSON_MEDIA_TYPE = "application/json; charset=utf-8".toMediaType()
    }
}
