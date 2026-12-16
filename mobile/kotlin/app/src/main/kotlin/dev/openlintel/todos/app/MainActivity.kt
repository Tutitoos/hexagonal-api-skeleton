package dev.openlintel.todos.app

import android.content.Intent
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.material3.MaterialTheme
import dev.openlintel.todos.features.navigation.AppModel
import dev.openlintel.todos.features.navigation.AppRoot
import dev.openlintel.todos.features.ui.ConfigurationErrorScreen

class MainActivity : ComponentActivity() {
    private val navigation: AppModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) navigation.handle(intent.dataString)
        val startup = (application as TodosApplication).startup
        setContent {
            MaterialTheme {
                when (startup) {
                    is Startup.Ready -> AppRoot(services = startup.services, navigation = navigation)
                    Startup.ConfigurationInvalid -> ConfigurationErrorScreen()
                }
            }
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        navigation.handle(intent.dataString)
    }
}
