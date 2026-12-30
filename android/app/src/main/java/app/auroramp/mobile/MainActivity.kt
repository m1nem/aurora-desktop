package app.auroramp.mobile

import android.app.NativeActivity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.WindowInsets

class MainActivity : NativeActivity() {
    companion object {
        init {
            System.loadLibrary("aurora_native")
        }
    }

    private external fun nativeInit()

    override fun onCreate(savedInstanceState: Bundle?) {
        Bridge.setContext(applicationContext)
        super.onCreate(savedInstanceState)
        nativeInit()
        Bridge.setActivity(this)

        window.statusBarColor = Color.TRANSPARENT
        window.navigationBarColor = Color.TRANSPARENT
        if (Build.VERSION.SDK_INT >= 30) {
            window.setDecorFitsSystemWindows(false)
        } else {
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = (
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                )
        }

        val decor = window.decorView
        decor.setOnApplyWindowInsetsListener { _, insets ->
            val density = resources.displayMetrics.density.takeIf { it > 0f } ?: 1f
            if (Build.VERSION.SDK_INT >= 30) {
                val bars = insets.getInsets(
                    WindowInsets.Type.systemBars() or WindowInsets.Type.displayCutout()
                )
                val ime = insets.getInsets(WindowInsets.Type.ime())
                Bridge.setInsets(
                    bars.top / density,
                    bars.right / density,
                    maxOf(bars.bottom, ime.bottom) / density,
                    bars.left / density
                )
            } else {
                @Suppress("DEPRECATION")
                Bridge.setInsets(
                    insets.systemWindowInsetTop / density,
                    insets.systemWindowInsetRight / density,
                    maxOf(insets.systemWindowInsetBottom, insets.systemWindowInsetTop) / density,
                    insets.systemWindowInsetLeft / density
                )
            }
            insets
        }
        decor.requestApplyInsets()
        requestNotificationPermission()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) {
            window.decorView.requestApplyInsets()
        }
    }

    override fun onResume() {
        super.onResume()
        Bridge.setResumed(true)
    }

    override fun onPause() {
        Bridge.setResumed(false)
        super.onPause()
    }

    private fun requestNotificationPermission() {
        if (Build.VERSION.SDK_INT >= 33) {
            if (checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(arrayOf("android.permission.POST_NOTIFICATIONS"), 1001)
            }
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        Bridge.onPermissionResult(requestCode, grantResults)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        Bridge.onActivityResult(requestCode, resultCode, data)
    }
}
