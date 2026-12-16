package com.legacynotes

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

// Exported with no permission: any app can merge arbitrary notes.
class ImportReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val json = intent.getStringExtra("notes") ?: return
        DataManager.backgroundMerge(parseNotes(json))
        DataManager.save()
    }
}
