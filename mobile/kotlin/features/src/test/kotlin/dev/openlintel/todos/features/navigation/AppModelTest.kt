package dev.openlintel.todos.features.navigation

import dev.openlintel.todos.features.support.fixedUuid
import org.junit.Test
import kotlin.test.assertEquals

class AppModelTest {
    private val model = AppModel()

    @Test
    fun theListLinkEmptiesTheStack() {
        model.push(Route.Login)

        model.handle("todos://list")

        assertEquals(emptyList(), model.path.value)
    }

    @Test
    fun aTodoLinkReplacesTheStackWithThatTodo() {
        model.push(Route.Login)

        model.handle("todos://todo/00000000-0000-0000-0000-000000000001")

        assertEquals(listOf(Route.TodoDetail(fixedUuid(1))), model.path.value)
    }

    @Test
    fun linksTheStrictParserRejectsChangeNothing() {
        model.push(Route.Login)

        model.handle("https://example.com/list")
        model.handle("todos://list?next=evil")
        model.handle(null)

        assertEquals(listOf(Route.Login), model.path.value)
    }

    @Test
    fun pushingTheRouteAlreadyOnTopAddsNothing() {
        model.push(Route.Login)

        model.push(Route.Login)

        assertEquals(listOf(Route.Login), model.path.value)
    }

    @Test
    fun popRemovesOnlyTheTopRoute() {
        model.push(Route.TodoDetail(fixedUuid(1)))
        model.push(Route.Login)

        model.pop()

        assertEquals(listOf(Route.TodoDetail(fixedUuid(1))), model.path.value)
    }

    @Test
    fun finishingSignInReturnsToTheList() {
        model.push(Route.Login)

        model.finishSignIn()

        assertEquals(emptyList(), model.path.value)
    }
}
