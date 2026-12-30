package app.auroramp.mobile

import android.app.Activity
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.provider.Settings
import android.util.Log
import com.chaquo.python.Python
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.lang.ref.WeakReference
import java.util.concurrent.ConcurrentLinkedQueue
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

object Bridge {
    private const val TAG = "AuroraBridge"
    private const val PERMISSION_REQUEST_CODE = 1002
    private const val LOCAL_NETWORK_PERMISSION_REQUEST_CODE = 1003
    private const val REQUEST_PICK_DOCUMENT = 2001
    private const val REQUEST_CREATE_DOCUMENT = 2002
    private const val REQUEST_PICK_AUDIO = 2003
    private const val LOCAL_NETWORK_PERMISSION = "android.permission.ACCESS_LOCAL_NETWORK"

    @Volatile private var contextRef: WeakReference<Context>? = null
    @Volatile private var activityRef: WeakReference<Activity>? = null
    @Volatile private var insetTop = 0f
    @Volatile private var insetRight = 0f
    @Volatile private var insetBottom = 0f
    @Volatile private var insetLeft = 0f
    @Volatile private var resumed = true

    private val mediaCommands = ConcurrentLinkedQueue<String>()

    @Volatile private var permissionLatch: CountDownLatch? = null
    @Volatile private var localNetworkPermissionLatch: CountDownLatch? = null
    @Volatile private var documentLatch: CountDownLatch? = null
    @Volatile private var documentUri: String? = null
    @Volatile private var documentError: String? = null
    @Volatile private var audioPickUris: List<String> = emptyList()
    private val documentLock = Any()

    fun setContext(context: Context) {
        contextRef = WeakReference(context.applicationContext)
    }

    fun setActivity(activity: Activity) {
        activityRef = WeakReference(activity)
        contextRef = WeakReference(activity.applicationContext)
    }

    fun context(): Context? = contextRef?.get()

    fun activity(): Activity? = activityRef?.get()

    fun setInsets(top: Float, right: Float, bottom: Float, left: Float) {
        insetTop = top
        insetRight = right
        insetBottom = bottom
        insetLeft = left
    }

    @JvmStatic
    fun insets(): String = "$insetTop,$insetRight,$insetBottom,$insetLeft"

    @JvmStatic
    fun apiVersion(): String = Build.VERSION.SDK_INT.toString()

    fun setResumed(value: Boolean) {
        resumed = value
    }

    @JvmStatic
    fun isResumed(): Boolean = resumed

    @JvmStatic
    fun requestAudioPermission() {
        val activity = activity() ?: return
        if (hasAudioPermission()) return
        activity.runOnUiThread {
            activity.requestPermissions(arrayOf(audioPermission()), PERMISSION_REQUEST_CODE)
        }
    }

    fun onPermissionResult(requestCode: Int, grantResults: IntArray) {
        if (requestCode == PERMISSION_REQUEST_CODE) {
            permissionLatch?.countDown()
        } else if (requestCode == LOCAL_NETWORK_PERMISSION_REQUEST_CODE) {
            localNetworkPermissionLatch?.countDown()
        }
    }

    fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        if (requestCode == REQUEST_PICK_DOCUMENT || requestCode == REQUEST_CREATE_DOCUMENT) {
            synchronized(documentLock) {
                if (resultCode == Activity.RESULT_OK) {
                    documentUri = data?.data?.toString()
                    documentError = if (documentUri == null) "No document URI returned" else null
                } else {
                    documentUri = null
                    documentError = "cancelled"
                }
            }
            documentLatch?.countDown()
        } else if (requestCode == REQUEST_PICK_AUDIO) {
            synchronized(documentLock) {
                if (resultCode == Activity.RESULT_OK) {
                    val uris = linkedSetOf<String>()
                    val clip = data?.clipData
                    if (clip != null) {
                        for (i in 0 until clip.itemCount) {
                            clip.getItemAt(i)?.uri?.toString()?.let { uris.add(it) }
                        }
                    }
                    data?.data?.toString()?.let { uris.add(it) }
                    audioPickUris = uris.toList()
                    documentError = if (audioPickUris.isEmpty()) "No audio files selected" else null
                } else {
                    audioPickUris = emptyList()
                    documentError = "cancelled"
                }
            }
            documentLatch?.countDown()
        }
    }

    private fun hasLocalNetworkPermission(): Boolean {
        if (Build.VERSION.SDK_INT < 36) return true
        val context = context() ?: return false
        return context.checkSelfPermission(LOCAL_NETWORK_PERMISSION) == PackageManager.PERMISSION_GRANTED
    }

    private fun localNetworkPermissionWasAsked(): Boolean {
        val ctx = context() ?: return false
        return try {
            ctx.getSharedPreferences("aurora_prefs", Context.MODE_PRIVATE)
                .getBoolean("local_network_permission_asked", false)
        } catch (_: Throwable) {
            false
        }
    }

    private fun markLocalNetworkPermissionAsked() {
        val ctx = context() ?: return
        try {
            ctx.getSharedPreferences("aurora_prefs", Context.MODE_PRIVATE)
                .edit()
                .putBoolean("local_network_permission_asked", true)
                .apply()
        } catch (_: Throwable) {
        }
    }

    @JvmStatic
    fun requestLocalNetworkPermission(): Boolean {
        if (hasLocalNetworkPermission()) return true
        // Never spam the permission dialog after a previous denial; the user
        // can grant Local Network in Android Settings and retry.
        if (localNetworkPermissionWasAsked()) return false
        markLocalNetworkPermissionAsked()
        val activity = activity() ?: return false
        val latch = CountDownLatch(1)
        localNetworkPermissionLatch = latch
        activity.runOnUiThread {
            if (hasLocalNetworkPermission()) {
                latch.countDown()
            } else {
                activity.requestPermissions(arrayOf(LOCAL_NETWORK_PERMISSION), LOCAL_NETWORK_PERMISSION_REQUEST_CODE)
            }
        }
        return try {
            latch.await(90, TimeUnit.SECONDS) && hasLocalNetworkPermission()
        } catch (_: InterruptedException) {
            false
        } finally {
            localNetworkPermissionLatch = null
        }
    }

    @JvmStatic
    fun hasLocalNetworkPermissionValue(): Boolean = hasLocalNetworkPermission()

    @JvmStatic
    fun shareText(text: String): Boolean {
        val activity = activity() ?: return false
        return try {
            val send = Intent(Intent.ACTION_SEND).apply {
                type = "text/plain"
                putExtra(Intent.EXTRA_TEXT, text)
            }
            activity.startActivity(Intent.createChooser(send, "Share track"))
            true
        } catch (t: Throwable) {
            Log.e(TAG, "Share failed", t)
            false
        }
    }

    @JvmStatic
    fun copyText(text: String): Boolean {
        val context = context() ?: return false
        return try {
            val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as android.content.ClipboardManager
            clipboard.setPrimaryClip(android.content.ClipData.newPlainText("AuroraMP", text))
            true
        } catch (t: Throwable) {
            Log.e(TAG, "Clipboard copy failed", t)
            false
        }
    }

    private fun queryDisplayName(uri: Uri): String? {
        val context = context() ?: return null
        try {
            context.contentResolver.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val idx = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
                    if (idx >= 0) return cursor.getString(idx)
                }
            }
        } catch (_: Throwable) {
        }
        return uri.lastPathSegment
    }

    @JvmStatic
    fun pickAudioDocuments(): String {
        val activity = activity() ?: return JSONObject().put("error", "Android activity unavailable").toString()
        val latch = CountDownLatch(1)
        synchronized(documentLock) {
            audioPickUris = emptyList()
            documentError = null
        }
        documentLatch = latch
        activity.runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "audio/*"
                    putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                    putExtra(Intent.EXTRA_MIME_TYPES, arrayOf(
                        "audio/*", "audio/mpeg", "audio/mp4", "audio/x-m4a",
                        "audio/wav", "audio/x-wav", "audio/ogg", "audio/flac", "audio/aac"
                    ))
                }
                activity.startActivityForResult(intent, REQUEST_PICK_AUDIO)
            } catch (t: Throwable) {
                synchronized(documentLock) { documentError = t.message ?: "Could not open audio picker" }
                latch.countDown()
            }
        }
        try {
            latch.await(120, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {
        } finally {
            documentLatch = null
        }
        val error = documentError
        if (error != null) {
            return JSONObject().put("error", error).toString()
        }
        val files = JSONArray()
        for (uriText in audioPickUris) {
            val uri = Uri.parse(uriText)
            files.put(JSONObject()
                .put("uri", uriText)
                .put("name", queryDisplayName(uri) ?: uri.lastPathSegment ?: "audio"))
        }
        if (files.length() == 0) {
            return JSONObject().put("error", "cancelled").toString()
        }
        return JSONObject().put("files", files).toString()
    }

    @JvmStatic
    fun pickDocumentContent(): String {
        val activity = activity() ?: return JSONObject().put("error", "Android activity unavailable").toString()
        val latch = CountDownLatch(1)
        synchronized(documentLock) {
            documentUri = null
            documentError = null
        }
        documentLatch = latch
        activity.runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = "*/*"
                    putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("text/csv", "text/comma-separated-values", "text/plain", "application/csv"))
                }
                activity.startActivityForResult(intent, REQUEST_PICK_DOCUMENT)
            } catch (t: Throwable) {
                synchronized(documentLock) { documentError = t.message ?: "Could not open file picker" }
                latch.countDown()
            }
        }
        try {
            latch.await(120, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {
        } finally {
            documentLatch = null
        }
        val uriText = documentUri
        val error = documentError
        if (uriText == null) {
            return JSONObject().put("error", error ?: "File selection timed out").toString()
        }
        return try {
            val context = context() ?: return JSONObject().put("error", "Android context unavailable").toString()
            val uri = Uri.parse(uriText)
            val content = context.contentResolver.openInputStream(uri)?.bufferedReader(Charsets.UTF_8)?.use { it.readText() }
                ?: return JSONObject().put("error", "Could not open selected file").toString()
            JSONObject()
                .put("name", queryDisplayName(uri) ?: "Imported Playlist.csv")
                .put("content", content)
                .toString()
        } catch (t: Throwable) {
            Log.e(TAG, "Reading document failed", t)
            JSONObject().put("error", "Could not read selected file: ${t.message}").toString()
        }
    }

    @JvmStatic
    fun createDocumentContent(defaultName: String, mimeType: String, content: String): String {
        val activity = activity() ?: return JSONObject().put("error", "Android activity unavailable").toString()
        val latch = CountDownLatch(1)
        synchronized(documentLock) {
            documentUri = null
            documentError = null
        }
        documentLatch = latch
        activity.runOnUiThread {
            try {
                val intent = Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
                    addCategory(Intent.CATEGORY_OPENABLE)
                    type = mimeType
                    putExtra(Intent.EXTRA_TITLE, defaultName)
                }
                activity.startActivityForResult(intent, REQUEST_CREATE_DOCUMENT)
            } catch (t: Throwable) {
                synchronized(documentLock) { documentError = t.message ?: "Could not open save picker" }
                latch.countDown()
            }
        }
        try {
            latch.await(120, TimeUnit.SECONDS)
        } catch (_: InterruptedException) {
        } finally {
            documentLatch = null
        }
        val uriText = documentUri
        val error = documentError
        if (uriText == null) {
            return JSONObject().put("error", error ?: "Save cancelled").toString()
        }
        return try {
            val context = context() ?: return JSONObject().put("error", "Android context unavailable").toString()
            val uri = Uri.parse(uriText)
            context.contentResolver.openOutputStream(uri, "wt")?.use { output ->
                output.write(content.toByteArray(Charsets.UTF_8))
            } ?: return JSONObject().put("error", "Could not open destination file").toString()
            JSONObject()
                .put("name", queryDisplayName(uri) ?: defaultName)
                .toString()
        } catch (t: Throwable) {
            Log.e(TAG, "Writing document failed", t)
            JSONObject().put("error", "Could not write file: ${t.message}").toString()
        }
    }

    private fun audioPermission(): String =
        if (Build.VERSION.SDK_INT >= 33) "android.permission.READ_MEDIA_AUDIO"
        else "android.permission.READ_EXTERNAL_STORAGE"

    private fun hasAudioPermission(): Boolean {
        val context = context() ?: return false
        return context.checkSelfPermission(audioPermission()) == PackageManager.PERMISSION_GRANTED
    }

    @JvmStatic
    fun scanDeviceAudio(): String {
        val context = context()
        if (context == null) {
            return JSONObject().put("error", "Android context unavailable").toString()
        }
        if (!hasAudioPermission()) {
            val latch = CountDownLatch(1)
            permissionLatch = latch
            requestAudioPermission()
            try {
                latch.await(45, TimeUnit.SECONDS)
            } catch (_: InterruptedException) {
            } finally {
                permissionLatch = null
            }
        }
        if (!hasAudioPermission()) {
            return JSONObject().put(
                "error",
                "Audio permission was not granted. Allow music access and tap Import device audio again."
            ).toString()
        }

        val result = JSONArray()
        val projection = arrayOf(
            MediaStore.Audio.Media._ID,
            MediaStore.Audio.Media.DISPLAY_NAME,
            MediaStore.Audio.Media.TITLE,
            MediaStore.Audio.Media.ARTIST,
            MediaStore.Audio.Media.ALBUM,
            MediaStore.Audio.Media.DURATION
        )
        try {
            context.contentResolver.query(
                MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                projection,
                "${MediaStore.Audio.Media.IS_MUSIC} != 0",
                null,
                "${MediaStore.Audio.Media.DATE_ADDED} DESC"
            )?.use { cursor ->
                val idIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media._ID)
                val nameIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DISPLAY_NAME)
                val titleIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.TITLE)
                val artistIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ARTIST)
                val albumIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.ALBUM)
                val durIdx = cursor.getColumnIndexOrThrow(MediaStore.Audio.Media.DURATION)
                var count = 0
                while (cursor.moveToNext() && count < 500) {
                    val id = cursor.getLong(idIdx)
                    val uri = ContentUris.withAppendedId(
                        MediaStore.Audio.Media.EXTERNAL_CONTENT_URI,
                        id
                    ).toString()
                    result.put(
                        JSONObject()
                            .put("uri", uri)
                            .put("displayName", cursor.getString(nameIdx) ?: "audio.mp3")
                            .put("title", cursor.getString(titleIdx) ?: "")
                            .put("artist", cursor.getString(artistIdx) ?: "")
                            .put("album", cursor.getString(albumIdx) ?: "")
                            .put("duration", cursor.getLong(durIdx))
                    )
                    count++
                }
            }
        } catch (t: Throwable) {
            Log.e(TAG, "MediaStore query failed", t)
            return JSONObject().put("error", "MediaStore query failed: ${t.message}").toString()
        }
        return result.toString()
    }

    @JvmStatic
    fun importAudio(uri: String, destPath: String): Boolean {
        val context = context() ?: return false
        return try {
            val destination = File(destPath)
            destination.parentFile?.mkdirs()
            context.contentResolver.openInputStream(Uri.parse(uri))?.use { input ->
                destination.outputStream().use { output ->
                    input.copyTo(output, 128 * 1024)
                }
            } ?: return false
            destination.length() > 0
        } catch (t: Throwable) {
            Log.e(TAG, "Failed to import $uri", t)
            false
        }
    }

    @JvmStatic
    fun pyVersion(archive: String): String {
        return try {
            Python.getInstance()
                .getModule("aurora_bridge")
                .callAttr("version", archive)
                .toString()
        } catch (t: Throwable) {
            Log.e(TAG, "Python version check failed", t)
            "ERROR: ${t.message ?: t.javaClass.simpleName}"
        }
    }

    @JvmStatic
    fun pyRun(archive: String, argsJson: String): String {
        return try {
            Python.getInstance()
                .getModule("aurora_bridge")
                .callAttr("run_archive", archive, argsJson)
                .toString()
        } catch (t: Throwable) {
            Log.e(TAG, "Python run failed", t)
            JSONObject()
                .put("code", 1)
                .put("stdout", "")
                .put("stderr", "Embedded Python error: ${t.message ?: t.javaClass.simpleName}")
                .toString()
        }
    }

    fun pushMediaCommand(command: String) {
        mediaCommands.add(command)
    }

    @JvmStatic
    fun mediaTakeCommands(): String {
        val builder = StringBuilder()
        while (true) {
            val command = mediaCommands.poll() ?: break
            if (builder.isNotEmpty()) builder.append('\n')
            builder.append(command)
        }
        return builder.toString()
    }

    @JvmStatic
    fun mediaUpdateMetadata(
        title: String,
        artist: String,
        album: String,
        durationMs: Long,
        artPath: String,
        accentColor: Int,
        generation: Long
    ) {
        PlaybackService.updateMetadata(context(), title, artist, album, durationMs, artPath, accentColor, generation)
    }

    @JvmStatic
    fun mediaUpdateArtwork(artPath: String, accentColor: Int) {
        PlaybackService.updateArtwork(artPath, accentColor)
    }

    @JvmStatic
    fun mediaUpdatePlayback(state: String, positionMs: Long, generation: Long) {
        PlaybackService.updatePlayback(context(), state, positionMs, generation)
    }

    @Volatile private var remotePcActive = false
    @Volatile private var remoteVolumePercent = 100

    fun isRemotePcActive(): Boolean = remotePcActive

    fun remoteVolumePercent(): Int = remoteVolumePercent

    @JvmStatic
    fun setRemotePcActive(active: Boolean) {
        remotePcActive = active
        PlaybackService.setRemotePcActive(active)
    }

    @JvmStatic
    fun remoteUpdateVolume(volume: Float) {
        remoteVolumePercent = (volume.coerceIn(0.0f, 1.0f) * 100f).toInt().coerceIn(0, 100)
        PlaybackService.updateRemoteVolume(remoteVolumePercent)
    }

    /** Called from hardware Volume keys / VolumeProvider while PC Remote is active. */
    fun remoteVolumeStep(delta: Float) {
        if (!remotePcActive) return
        remoteVolumePercent = (remoteVolumePercent + (delta * 100f).toInt()).coerceIn(0, 100)
        mediaCommands.add("remote_volume_step:$delta")
    }

    @JvmStatic
    fun mediaClearMetadata() {
        PlaybackService.clear(context())
    }

    @JvmStatic
    fun mediaShutdown() {
        PlaybackService.shutdown(context())
    }

    @JvmStatic
    fun shutdownAndroidApp() {
        val context = context()
        if (context != null) {
            PlaybackService.shutdown(context)
            try {
                context.stopService(Intent(context, PlaybackService::class.java))
            } catch (_: Throwable) {
            }
            try {
                val manager = context.getSystemService(Context.NOTIFICATION_SERVICE) as android.app.NotificationManager
                manager.cancel(1707)
            } catch (_: Throwable) {
            }
        }
        val activity = activity()
        if (activity != null) {
            activity.runOnUiThread {
                try {
                    activity.finishAndRemoveTask()
                } catch (_: Throwable) {
                    activity.finish()
                }
            }
        }
        Handler(Looper.getMainLooper()).postDelayed({
            try {
                android.os.Process.killProcess(android.os.Process.myPid())
            } catch (_: Throwable) {
            }
        }, 450)
    }

    @JvmStatic
    fun installCompanionHelper(apkPath: String): String {
        val context = context() ?: return "Android context unavailable"
        val apk = File(apkPath)
        if (!apk.isFile) {
            return "Optional FFmpeg companion APK not found at $apkPath. The base app already uses native audio decoding."
        }
        if (Build.VERSION.SDK_INT >= 26 && !context.packageManager.canRequestPackageInstalls()) {
            val activity = activity()
            if (activity != null) {
                val intent = Intent(
                    Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                    Uri.parse("package:${context.packageName}")
                )
                activity.startActivity(intent)
            }
            return "Allow AuroraMP to install unknown apps in Settings, then tap the helper button again."
        }
        return try {
            val installer = context.packageManager.packageInstaller
            val params = PackageInstaller.SessionParams(
                PackageInstaller.SessionParams.MODE_FULL_INSTALL
            )
            val sessionId = installer.createSession(params)
            installer.openSession(sessionId).use { session ->
                apk.inputStream().use { input ->
                    session.openWrite("base.apk", 0, apk.length()).use { output ->
                        input.copyTo(output)
                        session.fsync(output)
                    }
                }
                val statusIntent = Intent(context, InstallResultReceiver::class.java)
                val flags = PendingIntent.FLAG_UPDATE_CURRENT or
                    (if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0)
                val pending = PendingIntent.getBroadcast(
                    context,
                    sessionId,
                    statusIntent,
                    flags
                )
                session.commit(pending.intentSender)
            }
            "Companion helper install started."
        } catch (t: Throwable) {
            Log.e(TAG, "Companion install failed", t)
            "Companion helper install failed: ${t.message}"
        }
    }
}

class InstallResultReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, -1)
        val message = intent.getStringExtra(PackageInstaller.EXTRA_STATUS_MESSAGE)
        Log.i("AuroraBridge", "Package install status=$status message=$message")
    }
}
