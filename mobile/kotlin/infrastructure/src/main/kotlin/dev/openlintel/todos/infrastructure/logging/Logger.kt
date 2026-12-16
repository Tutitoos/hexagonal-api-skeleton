package dev.openlintel.todos.infrastructure.logging

import android.util.Log

/**
 * The only file that calls android.util.Log. Callers pass a static area and event name, never a token, title, URL or body.
 */
internal object Logger {
    private const val PREFIX = "todos."

    fun warn(
        area: String,
        event: String,
    ) {
        Log.w(PREFIX + area, event)
    }

    fun error(
        area: String,
        event: String,
    ) {
        Log.e(PREFIX + area, event)
    }
}
