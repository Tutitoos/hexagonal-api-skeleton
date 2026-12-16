package dev.openlintel.todos.app

import android.content.Context
import dev.openlintel.todos.core.usecases.AddTodo
import dev.openlintel.todos.core.usecases.CompleteTodo
import dev.openlintel.todos.core.usecases.ListTodos
import dev.openlintel.todos.core.usecases.SignIn
import dev.openlintel.todos.core.usecases.SignOut
import dev.openlintel.todos.core.usecases.SyncTodos
import dev.openlintel.todos.features.AppServices
import dev.openlintel.todos.infrastructure.credentials.keystoreCredentialStore
import dev.openlintel.todos.infrastructure.platform.RandomUuidGenerator
import dev.openlintel.todos.infrastructure.platform.SystemClock
import dev.openlintel.todos.infrastructure.remote.syncRemoteTodos
import dev.openlintel.todos.infrastructure.storage.FileTodoStore
import java.io.File

/** The only app file that reads BuildConfig or imports infrastructure: it turns configuration into adapters and use cases. */
internal object Composition {
    fun start(context: Context): Startup =
        when (val configuration = AppConfiguration.load(BuildConfig.API_BASE_URL, BuildConfig.DEBUG)) {
            is AppConfiguration.Ready -> Startup.Ready(services(context.filesDir, configuration))
            AppConfiguration.Invalid -> Startup.ConfigurationInvalid
        }

    private fun services(
        filesDir: File,
        configuration: AppConfiguration.Ready,
    ): AppServices {
        val store = FileTodoStore(File(filesDir, "todos.json"))
        val credentials = keystoreCredentialStore(File(filesDir, "token.bin"))
        val remote = syncRemoteTodos(configuration.endpoint, configuration.allowCleartext)
        val clock = SystemClock()
        return AppServices(
            listTodos = ListTodos(store),
            addTodo = AddTodo(store, clock, RandomUuidGenerator()),
            completeTodo = CompleteTodo(store, clock),
            syncTodos = SyncTodos(store, remote, credentials),
            signIn = SignIn(credentials),
            signOut = SignOut(credentials),
        )
    }
}

/** What the app shows at launch: the running services, or the configuration error screen. */
internal sealed interface Startup {
    data class Ready(
        val services: AppServices,
    ) : Startup

    data object ConfigurationInvalid : Startup
}
