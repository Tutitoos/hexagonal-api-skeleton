package com.legacynotes

import android.content.Context
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener
import java.util.Properties

// Provably safe: the literal always matches.
val BUILD_TAG: String = Regex("v\\d+").find("v7")!!.value

// Global mutable state shared by every screen (E3).
var pendingDeletes: MutableList<String> = ArrayList()
var lastSyncError: String? = null
var lastSyncAt: Long = 0L
var isSyncing = false
var currentUserName: String? = null

object Config {
    var baseUrl = "http://10.0.2.2:8080/api"
    var apiKey = "legacy-api-key-9f3a1c"
    var defaultPassword = "changeme-2018"
    var fallbackToken = "legacy-default-token-77"

    fun load(context: Context) {
        val props = Properties()
        context.assets.open("config.properties").use { props.load(it) }
        baseUrl = props.getProperty("api.base", baseUrl)
        apiKey = props.getProperty("api.key", apiKey)
        defaultPassword = props.getProperty("default.password", defaultPassword)
        fallbackToken = props.getProperty("fallback.token", fallbackToken)
    }
}

fun log(message: String) {
    Log.d("LEGACY", message)
}

// Unchecked casts on remote data: a non-array body or a non-object item throws ClassCastException.
fun parseNotes(json: String): MutableList<Note> {
    val out = ArrayList<Note>()
    val arr = JSONTokener(json).nextValue() as JSONArray
    for (i in 0 until arr.length()) {
        val o = arr.get(i) as JSONObject
        out.add(Note(o.getString("id"), o.getString("title"), o.getString("body"), o.getLong("updatedAt")))
    }
    return out
}
