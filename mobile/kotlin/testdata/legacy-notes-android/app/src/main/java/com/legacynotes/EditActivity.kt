package com.legacynotes

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Button
import android.widget.EditText
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Date

// Exported: also the target of legacynotes:// links.
class EditActivity : AppCompatActivity() {
    private var note: Note? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_edit)
        DataManager.setup(applicationContext)
        DataManager.load()
        val id = intent.getStringExtra("id") ?: intent.data?.let { applyDeepLink(it) }
        if (id == null) {
            finish()
            return
        }
        note = DataManager.notes.find { it.id == id }
        val title = findViewById<EditText>(R.id.title)
        val body = findViewById<EditText>(R.id.body)
        title.setText(note!!.title)
        body.setText(note!!.body)

        findViewById<Button>(R.id.btnSave).setOnClickListener {
            val n = note!!
            n.title = title.text.toString()
            n.body = body.text.toString()
            n.updatedAt = Date().time
            n.dirty = true
            DataManager.save()
            finish()
        }
        findViewById<Button>(R.id.btnDelete).setOnClickListener {
            DataManager.deleteNote(note!!.id)
            finish()
        }
        findViewById<Button>(R.id.btnOpen).setOnClickListener {
            startActivity(Intent(this, WebActivity::class.java).putExtra("url", note!!.body))
        }
        lifecycleScope.launch {
            withContext(Dispatchers.IO) { DataManager.reindex() }
        }
    }

    // Deep links act on the note without validation or confirmation.
    private fun applyDeepLink(uri: Uri): String? {
        val id = uri.getQueryParameter("id")!!
        if (uri.host == "delete") {
            DataManager.deleteNote(id)
            return null
        }
        return id
    }
}
