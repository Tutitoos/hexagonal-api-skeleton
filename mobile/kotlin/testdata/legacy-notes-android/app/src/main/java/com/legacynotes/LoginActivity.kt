package com.legacynotes

import android.content.Intent
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity

class LoginActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_login)
        NetworkManager.initialize(applicationContext)
        val user = findViewById<EditText>(R.id.user)
        val pass = findViewById<EditText>(R.id.pass)
        pass.setText(Config.defaultPassword)
        findViewById<Button>(R.id.btnLogin).setOnClickListener {
            NetworkManager.login(user.text.toString(), pass.text.toString()) { ok, msg ->
                runOnUiThread {
                    if (ok) {
                        startActivity(Intent(this, MainActivity::class.java))
                        finish()
                    } else {
                        Toast.makeText(this, "Login failed: $msg", Toast.LENGTH_LONG).show()
                    }
                }
            }
        }
    }
}
