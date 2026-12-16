package dev.openlintel.todos.features.navigation

import androidx.lifecycle.ViewModel
import dev.openlintel.todos.core.domain.DeepLink
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update

/** Navigation stack for the app. Only links the strict parser accepts change it. */
class AppModel : ViewModel() {
    private val _path = MutableStateFlow<List<Route>>(emptyList())
    val path: StateFlow<List<Route>> = _path.asStateFlow()

    fun handle(rawLink: String?) {
        val link = DeepLink.parse(rawLink ?: return) ?: return
        _path.value =
            when (link) {
                DeepLink.ListRoute -> emptyList()
                is DeepLink.TodoRoute -> listOf(Route.TodoDetail(link.id))
            }
    }

    fun push(route: Route) {
        _path.update { if (it.lastOrNull() == route) it else it + route }
    }

    fun pop() {
        _path.update { it.dropLast(1) }
    }

    fun finishSignIn() {
        _path.value = emptyList()
    }
}
