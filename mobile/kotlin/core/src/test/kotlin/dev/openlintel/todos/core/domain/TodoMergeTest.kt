package dev.openlintel.todos.core.domain

import dev.openlintel.todos.core.support.fixedUuid
import dev.openlintel.todos.core.support.fixtureEpoch
import dev.openlintel.todos.core.support.makeTodo
import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.CsvSource
import kotlin.test.assertEquals

class TodoMergeTest {
    @Test
    fun unionsByIdKeepingTheLocalTitleAndCreationTime() {
        val local = makeTodo(1, title = "Local title", minutes = 1)
        val remoteSame = makeTodo(1, title = "Remote title", minutes = 9)
        val remoteNew = makeTodo(2, title = "From server", minutes = 2)

        assertEquals(listOf(local, remoteNew), TodoMerge.merge(listOf(local), listOf(remoteSame, remoteNew)))
    }

    @ParameterizedTest
    @CsvSource("false,true,true", "true,false,true", "false,false,false", "true,true,true")
    fun completionOnlyMovesForward(
        localCompleted: Boolean,
        remoteCompleted: Boolean,
        expected: Boolean,
    ) {
        val merged =
            TodoMerge.merge(
                listOf(makeTodo(1, completed = localCompleted)),
                listOf(makeTodo(1, completed = remoteCompleted)),
            )
        assertEquals(expected, merged.single().isCompleted)
    }

    @Test
    fun keepsTheEarliestCompletionWhenBothSidesCompleted() {
        val later =
            Todo(
                fixedUuid(1),
                "Task",
                fixtureEpoch,
                TodoState.Completed(fixtureEpoch.plusSeconds(500)),
            )
        val earlier = makeTodo(1, minutes = 0, completed = true)

        assertEquals(earlier.state, TodoMerge.merge(listOf(later), listOf(earlier)).single().state)
    }

    @Test
    fun mergingTheSameSnapshotTwiceChangesNothing() {
        val local = listOf(makeTodo(1, minutes = 3), makeTodo(2, minutes = 1, completed = true))
        val remote = listOf(makeTodo(2, minutes = 1), makeTodo(3, minutes = 2, completed = true))

        val once = TodoMerge.merge(local, remote)

        assertEquals(once, TodoMerge.merge(once, remote))
    }

    @Test
    fun ordersByCreationTimeThenIdForAStableResult() {
        val late = makeTodo(1, minutes = 5)
        val early = makeTodo(2, minutes = 1)
        val tie = makeTodo(3, minutes = 1)

        assertEquals(
            listOf(early.id, tie.id, late.id),
            TodoMerge.merge(listOf(late, tie), listOf(early)).map { it.id },
        )
    }
}
