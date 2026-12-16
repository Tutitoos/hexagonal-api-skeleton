package com.legacynotes

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent

// Not exported: only this app sends SYNC_DONE.
class SyncDoneReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        log("sync finished")
    }
}
