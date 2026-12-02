package com.openselena.libreget.androidbridge

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import java.util.concurrent.ConcurrentLinkedQueue

object ServiceActionBridge {
    private val pendingActions = ConcurrentLinkedQueue<String>()
    @Volatile
    private var listener: ((String) -> Unit)? = null

    fun setListener(newListener: ((String) -> Unit)?) {
        val drained = ArrayList<String>()
        synchronized(this) {
            listener = newListener
            if (newListener != null) {
                while (true) {
                    val next = pendingActions.poll() ?: break
                    drained.add(next)
                }
            }
        }
        for (action in drained) {
            newListener?.invoke(action)
        }
    }

    fun dispatch(action: String) {
        val currentListener = synchronized(this) {
            val l = listener
            if (l == null) {
                pendingActions.add(action)
            }
            l
        }
        currentListener?.invoke(action)
    }
}

class DownloadNotificationActionReceiver : BroadcastReceiver() {
    companion object {
        const val ACTION_PAUSE_ALL = "com.openselena.libreget.ACTION_PAUSE_ALL"
        const val ACTION_CANCEL_ALL = "com.openselena.libreget.ACTION_CANCEL_ALL"
    }

    override fun onReceive(context: Context?, intent: Intent?) {
        when (intent?.action) {
            ACTION_PAUSE_ALL -> ServiceActionBridge.dispatch("pauseAll")
            ACTION_CANCEL_ALL -> ServiceActionBridge.dispatch("cancelAll")
        }
    }
}
