package dev.openlintel.todos.features.navigation

import androidx.activity.compose.BackHandler
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import dev.openlintel.todos.features.AppServices
import dev.openlintel.todos.features.login.LoginScreen
import dev.openlintel.todos.features.login.LoginViewModel
import dev.openlintel.todos.features.todos.TodoDetailScreen
import dev.openlintel.todos.features.todos.TodoDetailViewModel
import dev.openlintel.todos.features.todos.TodoListScreen
import dev.openlintel.todos.features.todos.TodoListViewModel

/** The todo list at the root, with whatever the navigation stack pushes on top of it. */
@Composable
fun AppRoot(
    services: AppServices,
    navigation: AppModel = viewModel(),
) {
    val path by navigation.path.collectAsStateWithLifecycle()
    val listModel: TodoListViewModel =
        viewModel(
            factory = viewModelFactory { initializer { TodoListViewModel(services) } },
        )

    BackHandler(enabled = path.isNotEmpty()) { navigation.pop() }

    when (val route = path.lastOrNull()) {
        null -> {
            TodoListScreen(
                viewModel = listModel,
                onOpenTodo = { navigation.push(Route.TodoDetail(it)) },
                onSignIn = { navigation.push(Route.Login) },
            )
        }

        is Route.TodoDetail -> {
            TodoDetailScreen(
                // shortcut: detail view models stay in the activity store until it is destroyed, one per todo opened; move to a bounded cache once lists are long.
                viewModel =
                    viewModel(
                        key = route.id.toString(),
                        factory = viewModelFactory { initializer { TodoDetailViewModel(route.id, services) } },
                    ),
                onBack = navigation::pop,
            )
        }

        Route.Login -> {
            LoginScreen(
                viewModel =
                    viewModel(
                        factory = viewModelFactory { initializer { LoginViewModel(services.signIn) } },
                    ),
                onSignedIn = navigation::finishSignIn,
            )
        }
    }
}
