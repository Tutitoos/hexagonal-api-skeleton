package dev.openlintel.todos.core.usecases

import dev.openlintel.todos.core.domain.DomainError
import dev.openlintel.todos.core.domain.TodoLimits
import dev.openlintel.todos.core.domain.TodoState
import dev.openlintel.todos.core.support.FakeCredentials
import dev.openlintel.todos.core.support.FakeRemote
import dev.openlintel.todos.core.support.FixedClock
import dev.openlintel.todos.core.support.InMemoryTodoStore
import dev.openlintel.todos.core.support.SECRET
import dev.openlintel.todos.core.support.SequentialIds
import dev.openlintel.todos.core.support.fixedUuid
import dev.openlintel.todos.core.support.fixtureEpoch
import dev.openlintel.todos.core.support.makeTodo
import dev.openlintel.todos.core.support.token
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.jupiter.api.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNull
import kotlin.test.assertTrue

class AddTodoTest {
    @Test
    fun addsAnOpenTodoAndReturnsOnlyItsId() =
        runTest {
            val store = InMemoryTodoStore()
            val id = AddTodo(store, FixedClock(), SequentialIds()).execute("  Buy milk ")

            val stored = store.all().single()
            assertEquals(fixedUuid(1), id)
            assertEquals("Buy milk", stored.title)
            assertEquals(TodoState.Open, stored.state)
            assertEquals(fixtureEpoch, stored.createdAt)
        }

    @Test
    fun anInvalidTitleFailsAndLeavesTheStoreUntouched() =
        runTest {
            val existing = makeTodo(1)
            val store = InMemoryTodoStore(listOf(existing))

            assertFailsWith<DomainError.InvalidTitle> {
                AddTodo(store, FixedClock(), SequentialIds()).execute("   ")
            }
            assertEquals(listOf(existing), store.all())
        }

    @Test
    fun refusesToGrowPastTheLimit() =
        runTest {
            val full = (1..TodoLimits.MAX_COUNT).map { makeTodo(it) }
            val store = InMemoryTodoStore(full)

            assertFailsWith<DomainError.TooManyTodos> {
                AddTodo(store, FixedClock(), SequentialIds()).execute("one more")
            }
            assertEquals(TodoLimits.MAX_COUNT, store.all().size)
        }
}

class CompleteTodoTest {
    @Test
    fun marksTheTodoCompletedAtTheClockTime() =
        runTest {
            val store = InMemoryTodoStore(listOf(makeTodo(1)))

            CompleteTodo(store, FixedClock(fixtureEpoch)).execute(fixedUuid(1))

            assertEquals(TodoState.Completed(fixtureEpoch), store.all().single().state)
        }

    @Test
    fun completingAgainKeepsTheFirstCompletionTime() =
        runTest {
            val store = InMemoryTodoStore(listOf(makeTodo(1)))

            CompleteTodo(store, FixedClock(fixtureEpoch)).execute(fixedUuid(1))
            CompleteTodo(store, FixedClock(fixtureEpoch.plusSeconds(3_600))).execute(fixedUuid(1))

            assertEquals(TodoState.Completed(fixtureEpoch), store.all().single().state)
        }

    @Test
    fun anUnknownIdFailsAndLeavesTheStoreUntouched() =
        runTest {
            val existing = makeTodo(1)
            val store = InMemoryTodoStore(listOf(existing))

            assertFailsWith<DomainError.TodoNotFound> {
                CompleteTodo(store, FixedClock()).execute(fixedUuid(99))
            }
            assertEquals(listOf(existing), store.all())
        }
}

class ListTodosTest {
    @Test
    fun listsOpenTodosFirstThenOldestFirst() =
        runTest {
            val store =
                InMemoryTodoStore(
                    listOf(
                        makeTodo(1, title = "done late", minutes = 5, completed = true),
                        makeTodo(2, title = "open newer", minutes = 3),
                        makeTodo(3, title = "open oldest", minutes = 1),
                        makeTodo(4, title = "done early", minutes = 0, completed = true),
                    ),
                )

            val summaries = ListTodos(store).execute()

            assertEquals(
                listOf("open oldest", "open newer", "done early", "done late"),
                summaries.map { it.title },
            )
            assertEquals(listOf(false, false, true, true), summaries.map { it.isCompleted })
        }
}

class SyncTodosTest {
    @Test
    fun failsClosedWithoutACredential() =
        runTest {
            val existing = makeTodo(1)
            val store = InMemoryTodoStore(listOf(existing))
            val remote = FakeRemote(response = listOf(makeTodo(2)))

            assertFailsWith<DomainError.NotAuthenticated> {
                SyncTodos(store, remote, FakeCredentials()).execute()
            }
            assertTrue(remote.requests.isEmpty())
            assertEquals(listOf(existing), store.all())
        }

    @Test
    fun sendsTheLocalSnapshotWithTheTokenAndMergesTheServerView() =
        runTest {
            val local = makeTodo(1)
            val serverOnly = makeTodo(2, minutes = 2)
            val store = InMemoryTodoStore(listOf(local))
            val remote = FakeRemote(response = listOf(local, serverOnly))

            SyncTodos(store, remote, FakeCredentials(token())).execute()

            assertEquals(listOf(SECRET), remote.requests.map { it.token })
            assertEquals(listOf(local), remote.requests.single().todos)
            assertEquals(listOf(local, serverOnly), store.all())
        }

    @Test
    fun runningTwiceChangesNothingTheSecondTime() =
        runTest {
            val store = InMemoryTodoStore(listOf(makeTodo(1)))
            val remote = FakeRemote(response = listOf(makeTodo(2, minutes = 2, completed = true)))
            val useCase = SyncTodos(store, remote, FakeCredentials(token()))

            useCase.execute()
            val afterFirst = store.all()
            useCase.execute()

            assertEquals(afterFirst, store.all())
        }

    @Test
    fun keepsTodosAddedWhileTheRequestWasInFlight() =
        runTest {
            val store = InMemoryTodoStore(listOf(makeTodo(1)))
            val added = makeTodo(3, minutes = 9)
            val remote =
                FakeRemote(
                    response = listOf(makeTodo(2, minutes = 2)),
                    beforeReturning = { store.update { current -> current + added } },
                )

            SyncTodos(store, remote, FakeCredentials(token())).execute()

            assertEquals(listOf(fixedUuid(1), fixedUuid(2), fixedUuid(3)), store.all().map { it.id })
        }

    @Test
    @OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
    fun cancellationWhileWaitingForTheServerChangesNothing() =
        runTest {
            val existing = makeTodo(1)
            val store = InMemoryTodoStore(listOf(existing))
            val remote = FakeRemote(beforeReturning = { awaitCancellation() })
            val job = launch { SyncTodos(store, remote, FakeCredentials(token())).execute() }

            runCurrent()
            job.cancelAndJoin()

            assertTrue(job.isCancelled)
            assertEquals(listOf(existing), store.all())
        }

    @Test
    fun aRemoteRejectionPropagatesAndChangesNothing() =
        runTest {
            val existing = makeTodo(1)
            val store = InMemoryTodoStore(listOf(existing))
            val remote = FakeRemote(failure = DomainError.RemoteRejected)

            assertFailsWith<DomainError.RemoteRejected> {
                SyncTodos(store, remote, FakeCredentials(token())).execute()
            }
            assertEquals(listOf(existing), store.all())
        }

    @Test
    fun aRevokedTokenPropagatesAsNotAuthenticatedAndKeepsTheCredential() =
        runTest {
            val credentials = FakeCredentials(token())
            val remote = FakeRemote(failure = DomainError.NotAuthenticated)

            assertFailsWith<DomainError.NotAuthenticated> {
                SyncTodos(InMemoryTodoStore(), remote, credentials).execute()
            }
            assertEquals(SECRET, credentials.token()?.reveal())
        }
}

class CredentialUseCasesTest {
    @Test
    fun signInStoresAValidToken() =
        runTest {
            val credentials = FakeCredentials()

            SignIn(credentials).execute(SECRET)

            assertEquals(SECRET, credentials.token()?.reveal())
        }

    @Test
    fun signInRejectsAMalformedTokenAndStoresNothing() =
        runTest {
            val credentials = FakeCredentials()

            assertFailsWith<DomainError.InvalidToken> { SignIn(credentials).execute("bad token") }
            assertNull(credentials.token())
        }

    @Test
    fun signOutForgetsTheTokenAndKeepsTheTodos() =
        runTest {
            val credentials = FakeCredentials(token())
            val store = InMemoryTodoStore(listOf(makeTodo(1)))

            SignOut(credentials).execute()

            assertNull(credentials.token())
            assertEquals(1, store.all().size)
        }
}
