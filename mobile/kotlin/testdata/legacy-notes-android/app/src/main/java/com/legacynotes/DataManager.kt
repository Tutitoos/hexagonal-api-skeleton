package com.legacynotes

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.io.ObjectInputStream
import java.io.ObjectOutputStream
import java.util.concurrent.Executors

// Persistence, search, export and merge in one global object.
object DataManager {
    lateinit var appContext: Context
    lateinit var db: SQLiteDatabase
    val notes = ArrayList<Note>()
    private val pool = Executors.newFixedThreadPool(4)
    var onChange: (() -> Unit)? = null

    fun setup(context: Context) {
        appContext = context
        db = SQLiteDatabase.openOrCreateDatabase(File(context.filesDir, "search.db"), null)
        db.execSQL("CREATE TABLE IF NOT EXISTS notes_fts (id TEXT, title TEXT)")
    }

    fun archiveFile(): File = File(appContext.getExternalFilesDir(null)!!, "notes.ser")

    // Java deserialisation of a file in shared storage.
    fun load() {
        val f = archiveFile()
        if (!f.exists()) return
        try {
            ObjectInputStream(f.inputStream()).use { ins ->
                @Suppress("UNCHECKED_CAST")
                val list = ins.readObject() as ArrayList<Note>
                notes.clear()
                notes.addAll(list)
            }
        } catch (e: Exception) {
            // Load failures are ignored: the user sees an empty list.
        }
    }

    fun save() {
        try {
            ObjectOutputStream(FileOutputStream(archiveFile())).use { it.writeObject(ArrayList(notes)) }
            reindex()
        } catch (e: Exception) {
            // Save failures are ignored.
        }
    }

    fun reindex() {
        db.delete("notes_fts", null, null)
        for (n in notes) {
            db.insert("notes_fts", null, ContentValues().apply {
                put("id", n.id)
                put("title", n.title)
            })
        }
    }

    // The term is concatenated into the SQL.
    fun searchUnsafe(term: String): List<String> =
        queryIds("SELECT id FROM notes_fts WHERE title LIKE '%$term%'", null)

    // Bound parameter: the safe form of the same query.
    fun searchSafe(term: String): List<String> =
        queryIds("SELECT id FROM notes_fts WHERE title LIKE ?", arrayOf("%$term%"))

    private fun queryIds(sql: String, args: Array<String>?): List<String> {
        val out = ArrayList<String>()
        db.rawQuery(sql, args).use { c ->
            while (c.moveToNext()) out.add(c.getString(0))
        }
        return out
    }

    // World-readable export.
    fun exportAll(): File {
        val f = File(appContext.getExternalFilesDir(null)!!, "export.json")
        val arr = JSONArray()
        for (n in notes) {
            arr.put(JSONObject().put("id", n.id).put("title", n.title).put("body", n.body))
        }
        f.writeText(arr.toString())
        f.setReadable(true, false)
        return f
    }

    fun deleteNote(id: String): Boolean {
        pendingDeletes.add(id)
        val removed = notes.removeAll { it.id == id }
        save()
        return removed
    }

    // Merges from pool threads into a list the UI reads, without a lock.
    fun backgroundMerge(incoming: List<Note>) {
        pool.execute {
            for (n in incoming) {
                val idx = notes.indexOfFirst { it.id == n.id }
                if (idx >= 0) notes[idx] = n else notes.add(n)
            }
            onChange?.invoke()
        }
    }
}
