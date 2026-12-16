package com.legacynotes

import android.content.Intent
import android.os.Bundle
import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.EditText
import android.widget.ListView
import android.widget.TextView
import android.widget.Toast
import androidx.appcompat.app.AppCompatActivity
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.DelicateCoroutinesApi
import kotlinx.coroutines.GlobalScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Date
import java.util.UUID

// Networking, parsing, merge rules, persistence and search in one screen.
class MainActivity : AppCompatActivity() {
    private lateinit var list: ListView
    private lateinit var status: TextView
    private lateinit var search: EditText
    private val titles = ArrayList<String>()
    private var visible: List<Note> = emptyList()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)
        list = findViewById(R.id.list)
        status = findViewById(R.id.status)
        search = findViewById(R.id.search)
        NetworkManager.activity = this
        NetworkManager.initialize(applicationContext)
        DataManager.setup(applicationContext)
        DataManager.load()
        runCatching { DataManager.reindex() }
        DataManager.onChange = { runOnUiThread { refresh() } }
        NetworkManager.addListener { msg -> status.text = msg }

        findViewById<Button>(R.id.btnAdd).setOnClickListener {
            val n = Note(UUID.randomUUID().toString(), "New note", "", Date().time, dirty = true)
            DataManager.notes.add(n)
            DataManager.save()
            refresh()
            startActivity(Intent(this, EditActivity::class.java).putExtra("id", n.id))
        }
        findViewById<Button>(R.id.btnSync).setOnClickListener { sync() }
        findViewById<Button>(R.id.btnSearch).setOnClickListener { doSearch() }
        findViewById<Button>(R.id.btnHelp).setOnClickListener {
            startActivity(Intent(this, HelpActivity::class.java))
        }
        list.setOnItemClickListener { _, _, pos, _ ->
            startActivity(Intent(this, EditActivity::class.java).putExtra("id", visible[pos].id))
        }
        refresh()
        sync()
    }

    private fun refresh() = show(DataManager.notes)

    // Non-sensitive UI preference in SharedPreferences.
    private fun show(source: List<Note>) {
        val sort = getSharedPreferences("ui", MODE_PRIVATE).getString("sort", "updated")
        visible = if (sort == "title") source.sortedBy { it.title } else source.sortedByDescending { it.updatedAt }
        titles.clear()
        for (n in visible) titles.add(if (canEdit(n)) n.title else "${n.title} (locked)")
        list.adapter = ArrayAdapter(this, android.R.layout.simple_list_item_1, titles)
    }

    // Business rule: notes older than a day are locked. Reads the system clock directly.
    private fun canEdit(n: Note): Boolean = n.updatedAt > System.currentTimeMillis() - 86_400_000L

    private fun doSearch() {
        val ids = DataManager.searchUnsafe(search.text.toString())
        status.text = "Found ${ids.size} notes"
        show(DataManager.notes.filter { it.id in ids })
    }

    private fun sync() {
        if (isSyncing) return
        isSyncing = true
        status.text = "Syncing..."
        NetworkManager.request("GET", "/notes", null) { code, body ->
            if (code == 401) {
                isSyncing = false
                status.text = "Session expired"
                NetworkManager.logout()
                return@request
            }
            if (code != 200) {
                isSyncing = false
                lifecycleScope.launch {
                    withContext(Dispatchers.Main) {
                        Toast.makeText(this@MainActivity, "Sync failed: $body", Toast.LENGTH_LONG).show()
                    }
                }
                return@request
            }
            val remote = parseNotes(body)
            val merged = mergeRules(remote)
            log("SYNC bodies=${merged.map { it.body }}")
            lifecycleScope.launch {
                withContext(Dispatchers.Main) {
                    isSyncing = false
                    DataManager.notes.clear()
                    DataManager.notes.addAll(merged)
                    DataManager.save()
                    refresh()
                    NetworkManager.notifyListeners("Synced ${merged.size} notes")
                    sendBroadcast(Intent("com.legacynotes.SYNC_DONE").setPackage(packageName))
                }
                pushDirty()
            }
        }
    }

    // A dirty local edit wins when it is newer than the server copy.
    private fun mergeRules(remote: List<Note>): List<Note> {
        val local = DataManager.notes.toList()
        val out = ArrayList<Note>()
        for (r in remote) {
            val mine = local.find { it.id == r.id }
            out.add(if (mine != null && mine.dirty && mine.updatedAt > r.updatedAt) mine else r)
        }
        for (l in local) if (l.dirty && out.none { it.id == l.id }) out.add(l)
        lastSyncAt = System.currentTimeMillis()
        lastSyncError = null
        return out.filter { !pendingDeletes.contains(it.id) }
    }

    // GlobalScope outlives the Activity.
    @OptIn(DelicateCoroutinesApi::class)
    private fun pushDirty() {
        GlobalScope.launch(Dispatchers.IO) {
            for (n in DataManager.notes.filter { it.dirty }) {
                val json = """{"id":"${n.id}","title":"${n.title}","body":"${n.body}"}"""
                NetworkManager.request("PUT", "/notes/${n.id}", json) { code, _ ->
                    if (code == 200) n.dirty = false
                }
            }
        }
    }
}
