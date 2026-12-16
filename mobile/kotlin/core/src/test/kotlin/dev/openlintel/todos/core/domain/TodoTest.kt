package dev.openlintel.todos.core.domain

import dev.openlintel.todos.core.support.fixedUuid
import dev.openlintel.todos.core.support.fixtureEpoch
import dev.openlintel.todos.core.support.makeTodo
import org.junit.jupiter.api.Test
import org.junit.jupiter.params.ParameterizedTest
import org.junit.jupiter.params.provider.Arguments
import org.junit.jupiter.params.provider.MethodSource
import org.junit.jupiter.params.provider.ValueSource
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith

class TodoTest {
    @ParameterizedTest
    @MethodSource("acceptedTitles")
    fun acceptsAndTrimsValidTitles(
        input: String,
        expected: String,
    ) {
        assertEquals(expected, Todo.create(fixedUuid(1), input, fixtureEpoch).title)
    }

    @ParameterizedTest
    @MethodSource("rejectedTitles")
    fun rejectsInvalidTitles(input: String) {
        assertFailsWith<DomainError.InvalidTitle> { Todo.create(fixedUuid(1), input, fixtureEpoch) }
    }

    @ParameterizedTest
    @ValueSource(strings = [" padded", "padded "])
    fun constructorRejectsTitlesThatWereNotNormalized(input: String) {
        assertFailsWith<DomainError.InvalidTitle> { Todo(fixedUuid(1), input, fixtureEpoch) }
    }

    @Test
    fun completingKeepsTheFirstCompletionTime() {
        val first = makeTodo(1).complete(fixtureEpoch)
        val again = first.complete(fixtureEpoch.plusSeconds(60))
        assertEquals(TodoState.Completed(fixtureEpoch), again.state)
    }

    @Test
    fun mergingCompletionKeepsTheEarliestTime() {
        val later = makeTodo(1).complete(fixtureEpoch.plusSeconds(500))
        val earlier = makeTodo(1).complete(fixtureEpoch.plusSeconds(100))
        assertEquals(TodoState.Completed(fixtureEpoch.plusSeconds(100)), later.absorbCompletion(earlier.state).state)
        assertEquals(TodoState.Completed(fixtureEpoch.plusSeconds(100)), earlier.absorbCompletion(later.state).state)
    }

    companion object {
        @JvmStatic
        fun acceptedTitles() =
            listOf(
                Arguments.of("  Buy milk  ", "Buy milk"),
                Arguments.of("Call Ana\u00E9", "Call Ana\u00E9"),
                Arguments.of("a".repeat(200), "a".repeat(200)),
                Arguments.of("\uD83D\uDE00".repeat(200), "\uD83D\uDE00".repeat(200)),
            )

        @JvmStatic
        fun rejectedTitles() =
            listOf(
                "",
                " \n\t ",
                "a".repeat(201),
                "\uD83D\uDE00".repeat(201),
                "first line\nsecond line",
                "bell\u0007",
                "bidi\u202Eoverride",
                "zero\u200Bwidth",
            )
    }
}
