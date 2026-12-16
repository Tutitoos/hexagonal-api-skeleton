package dev.openlintel.todos.infrastructure.remote

import dev.openlintel.todos.core.domain.AccessToken
import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.ServerEndpoint
import dev.openlintel.todos.core.domain.Todo
import dev.openlintel.todos.core.domain.TodoState
import dev.openlintel.todos.infrastructure.support.SECRET
import dev.openlintel.todos.infrastructure.support.fixedUuid
import dev.openlintel.todos.infrastructure.support.todo
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import mockwebserver3.MockResponse
import mockwebserver3.MockWebServer
import okio.Buffer
import org.junit.After
import org.junit.Before
import org.junit.Test
import java.time.Instant
import java.util.concurrent.TimeUnit
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse

class OkHttpRemoteTodosTest {
    private val server = MockWebServer()

    @Before
    fun start() {
        server.start()
    }

    @After
    fun stop() {
        server.close()
    }

    private fun remote(
        readTimeoutMillis: Long = 5_000,
        port: Int = server.port,
    ) = OkHttpRemoteTodos(
        endpoint = ServerEndpoint.parse("http://localhost:$port", allowCleartextDevHost = true),
        allowCleartext = true,
        client = newSyncHttpClient(allowCleartext = true, readTimeoutMillis = readTimeoutMillis),
    )

    private fun respond(
        status: Int,
        body: String = "",
    ) {
        server.enqueue(
            MockResponse
                .Builder()
                .code(status)
                .body(body)
                .build(),
        )
    }

    @Test
    fun sendsTheTokenOnlyInTheAuthorizationHeader() =
        runBlocking<Unit> {
            respond(200, """{"todos":[]}""")

            remote().sync(listOf(todo(1)), AccessToken.parse(SECRET))

            val sent = server.takeRequest()
            assertEquals("POST", sent.method)
            assertEquals("/v1/todos/sync", sent.url.encodedPath)
            assertEquals("Bearer $SECRET", sent.headers["Authorization"])
            assertFalse(sent.url.toString().contains(SECRET))
            assertFalse(checkNotNull(sent.body).utf8().contains(SECRET))
        }

    @Test
    fun sendsTheLocalSnapshotAsWireRecords() =
        runBlocking<Unit> {
            respond(200, """{"todos":[]}""")

            remote().sync(listOf(todo(7, title = "Buy milk")), AccessToken.parse(SECRET))

            val sent = Json.parseToJsonElement(checkNotNull(server.takeRequest().body).utf8()).jsonObject
            val record =
                sent
                    .getValue("todos")
                    .jsonArray
                    .single()
                    .jsonObject
            assertEquals("Buy milk", record.getValue("title").jsonPrimitive.content)
            assertEquals(fixedUuid(7).toString(), record.getValue("id").jsonPrimitive.content)
        }

    @Test
    fun mapsServerTodosToDomainValues() =
        runBlocking<Unit> {
            respond(
                200,
                """{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"  Ship it ",""" +
                    """"createdAt":1800000000.25,"completedAt":1800000100.5}]}""",
            )

            val todos = remote().sync(emptyList(), AccessToken.parse(SECRET))

            assertEquals(
                listOf(
                    Todo(
                        id = fixedUuid(7),
                        title = "Ship it",
                        createdAt = Instant.ofEpochSecond(1_800_000_000, 250_000_000),
                        state = TodoState.Completed(Instant.ofEpochSecond(1_800_000_100, 500_000_000)),
                    ),
                ),
                todos,
            )
        }

    @Test
    fun doesNotFollowRedirects() =
        runBlocking<Unit> {
            server.enqueue(
                MockResponse
                    .Builder()
                    .code(302)
                    .addHeader("Location", server.url("/elsewhere").toString())
                    .build(),
            )

            assertFailsWith<DomainError.RemoteRejected> {
                remote().sync(emptyList(), AccessToken.parse(SECRET))
            }
            assertEquals(1, server.requestCount)
        }

    @Test
    fun aRejectedTokenAsksForSignInAgain() =
        runBlocking<Unit> {
            respond(401)

            assertFailsWith<DomainError.NotAuthenticated> {
                remote().sync(emptyList(), AccessToken.parse(SECRET))
            }
        }

    @Test
    fun clientErrorsAreRejectedAndServerErrorsAreUnavailable() =
        runBlocking<Unit> {
            respond(403, "echo $SECRET private title")
            assertFailsWith<DomainError.RemoteRejected> {
                remote().sync(emptyList(), AccessToken.parse(SECRET))
            }

            respond(503, "echo $SECRET private title")
            assertFailsWith<DomainError.RemoteUnavailable> {
                remote().sync(emptyList(), AccessToken.parse(SECRET))
            }
        }

    @Test
    fun anUnreachableServerIsRemoteUnavailable() =
        runBlocking<Unit> {
            val gone = MockWebServer()
            gone.start()
            val port = gone.port
            gone.close()

            assertFailsWith<DomainError.RemoteUnavailable> {
                remote(port = port).sync(emptyList(), AccessToken.parse(SECRET))
            }
        }

    @Test
    fun aSilentServerTimesOutAsRemoteUnavailable() =
        runBlocking<Unit> {
            server.enqueue(
                MockResponse
                    .Builder()
                    .code(200)
                    .headersDelay(5, TimeUnit.SECONDS)
                    .build(),
            )

            assertFailsWith<DomainError.RemoteUnavailable> {
                remote(readTimeoutMillis = 200).sync(emptyList(), AccessToken.parse(SECRET))
            }
        }

    @Test
    fun cancellationStaysACancellationAndIsNotADomainError() {
        server.enqueue(
            MockResponse
                .Builder()
                .code(200)
                .headersDelay(5, TimeUnit.SECONDS)
                .build(),
        )

        assertFailsWith<CancellationException> {
            runBlocking<Unit> {
                withTimeout(200) { remote().sync(emptyList(), AccessToken.parse(SECRET)) }
            }
        }
    }

    @Test
    fun anOversizedBodyIsRejectedBeforeItIsBuffered() =
        runBlocking<Unit> {
            val oversized = Buffer().write(ByteArray(OkHttpRemoteTodos.MAX_RESPONSE_BYTES.toInt() + 1) { 0x20 })
            server.enqueue(
                MockResponse
                    .Builder()
                    .code(200)
                    .body(oversized)
                    .build(),
            )

            assertFailsWith<DomainError.RemoteResponseTooLarge> {
                remote().sync(emptyList(), AccessToken.parse(SECRET))
            }
        }

    @Test
    fun malformedOrInvalidTodosAreRejected() =
        runBlocking<Unit> {
            val bodies =
                listOf(
                    "not json",
                    """{"todos":[{"id":"nope","title":"x","createdAt":1}]}""",
                    """{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"   ","createdAt":1}]}""",
                    """{"todos":[{"id":"00000000-0000-0000-0000-000000000007","title":"x","createdAt":1,""" +
                        """"completedAt":"y"}]}""",
                )
            for (body in bodies) {
                respond(200, body)
                assertFailsWith<DomainError.RemoteResponseInvalid> {
                    remote().sync(emptyList(), AccessToken.parse(SECRET))
                }
            }
        }

    @Test
    fun aCleartextEndpointNeedsTheDebugOptIn() {
        val endpoint = ServerEndpoint.parse("http://localhost:${server.port}", allowCleartextDevHost = true)

        assertFailsWith<IllegalArgumentException> {
            OkHttpRemoteTodos(endpoint, allowCleartext = false, client = newSyncHttpClient(allowCleartext = false))
        }
    }
}
