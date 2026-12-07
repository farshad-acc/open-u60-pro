package com.openu60

import android.app.Application
import android.util.Log
import dagger.hilt.android.HiltAndroidApp
import kotlinx.coroutines.CoroutineExceptionHandler
import kotlin.coroutines.cancellation.CancellationException

@HiltAndroidApp
class OpenU60App : Application() {
    override fun onCreate() {
        super.onCreate()
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            if (error is CancellationException) return@setDefaultUncaughtExceptionHandler
            if (error is Exception) {
                Log.e("OpenU60", "Uncaught exception on ${thread.name}", error)
                return@setDefaultUncaughtExceptionHandler
            }
            previous?.uncaughtException(thread, error)
        }
    }

    companion object {
        val coroutineExceptionHandler = CoroutineExceptionHandler { _, error ->
            if (error !is CancellationException) Log.e("OpenU60", "Coroutine failed", error)
        }
    }
}
