package dev.openlintel.todos.features

import dev.openlintel.todos.core.usecases.AddTodo
import dev.openlintel.todos.core.usecases.CompleteTodo
import dev.openlintel.todos.core.usecases.ListTodos
import dev.openlintel.todos.core.usecases.SignIn
import dev.openlintel.todos.core.usecases.SignOut
import dev.openlintel.todos.core.usecases.SyncTodos

/** Every use case the screens need, built once by the composition root. */
class AppServices(
    val listTodos: ListTodos,
    val addTodo: AddTodo,
    val completeTodo: CompleteTodo,
    val syncTodos: SyncTodos,
    val signIn: SignIn,
    val signOut: SignOut,
)
