package dev.openlintel.todos.app

import android.app.Application

class TodosApplication : Application() {
    internal val startup: Startup by lazy { Composition.start(this) }
}
