package app.auroramp.mobile

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.os.SystemClock
import java.io.File

class PlaybackService : Service() {
    companion object {
        private const val CHANNEL_ID = "aurora_playback"
        private const val NOTIFICATION_ID = 1707
        private const val ACTION_START = "app.auroramp.mobile.action.START"
        private const val ACTION_UPDATE = "app.auroramp.mobile.action.UPDATE"
        private const val ACTION_NOTIF_TOGGLE = "app.auroramp.mobile.action.NOTIF_TOGGLE"
        private const val ACTION_NOTIF_PREV = "app.auroramp.mobile.action.NOTIF_PREV"
        private const val ACTION_NOTIF_NEXT = "app.auroramp.mobile.action.NOTIF_NEXT"
        private const val ACTION_NOTIF_DISMISS = "app.auroramp.mobile.action.NOTIF_DISMISS"

        @Volatile private var instance: PlaybackService? = null
        @Volatile private var title = ""
        @Volatile private var artist = ""
        @Volatile private var album = ""
        @Volatile private var artPath = ""
        @Volatile private var accentColor = 0xFF7C6CF2.toInt()
        @Volatile private var durationMs = 0L
        @Volatile private var positionMs = 0L
        @Volatile private var positionUpdatedAt = SystemClock.elapsedRealtime()
        @Volatile private var playbackState = "stopped"
        @Volatile private var hasMetadata = false
        @Volatile private var trackGeneration = 0L
        @Volatile private var remotePcActive = false
        @Volatile private var remoteVolumePercent = 100

        fun setRemotePcActive(active: Boolean) {
            remotePcActive = active
            mainHandler.post { instance?.applyRemoteVolumeMode() }
        }

        fun updateRemoteVolume(percent: Int) {
            remoteVolumePercent = percent.coerceIn(0, 100)
            mainHandler.post { instance?.refreshRemoteVolumeProvider() }
        }

        private val mainHandler = Handler(Looper.getMainLooper())

        fun updateMetadata(
            context: Context?,
            newTitle: String,
            newArtist: String,
            newAlbum: String,
            duration: Long,
            art: String,
            accent: Int,
            generation: Long
        ) {
            synchronized(this) {
                val newer = generation > trackGeneration
                if (newer) {
                    trackGeneration = generation
                    // New track generation: atomically reset the position so a
                    // delayed tick from the outgoing track can never surface.
                    positionMs = 0L
                    positionUpdatedAt = SystemClock.elapsedRealtime()
                    playbackState = "loading"
                }
                title = newTitle
                artist = newArtist
                album = newAlbum
                durationMs = duration
                artPath = art
                accentColor = accent
                hasMetadata = true
            }
            mainHandler.post { instance?.applyState() }
        }

        fun updateArtwork(path: String, accent: Int) {
            artPath = path
            accentColor = accent
            mainHandler.post { instance?.applyState() }
        }

        fun updatePlayback(context: Context?, state: String, position: Long, generation: Long) {
            synchronized(this) {
                if (generation < trackGeneration) {
                    // Stale playback tick from an older track generation.
                    return
                }
                if (generation > trackGeneration) {
                    trackGeneration = generation
                }
                playbackState = state
                positionMs = position.coerceAtLeast(0L)
                positionUpdatedAt = SystemClock.elapsedRealtime()
            }
            val active = instance
            if (state == "playing") {
                if (active == null && context != null) {
                    val intent = Intent(context, PlaybackService::class.java).setAction(ACTION_START)
                    if (Build.VERSION.SDK_INT >= 26) {
                        context.startForegroundService(intent)
                    } else {
                        context.startService(intent)
                    }
                } else {
                    mainHandler.post { active?.applyState() }
                }
            } else {
                mainHandler.post { active?.applyState() }
            }
        }

        fun clear(context: Context?) {
            hasMetadata = false
            title = ""
            artist = ""
            album = ""
            artPath = ""
            durationMs = 0
            positionMs = 0
            playbackState = "stopped"
            val active = instance
            if (active != null) {
                mainHandler.post { active.teardownSession() }
            } else if (context != null) {
                try {
                    (context.getSystemService(NOTIFICATION_SERVICE) as NotificationManager)
                        .cancel(NOTIFICATION_ID)
                } catch (_: Throwable) {
                }
            }
        }

        fun shutdown(context: Context?) {
            clear(context)
            if (context != null) {
                try {
                    (context.getSystemService(NOTIFICATION_SERVICE) as NotificationManager)
                        .cancel(NOTIFICATION_ID)
                    context.stopService(Intent(context, PlaybackService::class.java))
                } catch (_: Throwable) {
                }
            }
        }
    }

    private lateinit var mediaSession: MediaSession
    private lateinit var audioManager: AudioManager
    private var focusRequest: AudioFocusRequest? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var resumeOnFocus = false
    private var cachedArtPath = ""
    private var cachedBitmap: Bitmap? = null
    private var cachedColor = 0
    private var remoteVolumeProvider: android.media.VolumeProvider? = null

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> {
                if (playbackState == "playing") {
                    resumeOnFocus = false
                    dispatchTransport("pause")
                }
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                if (playbackState == "playing") {
                    resumeOnFocus = true
                    dispatchTransport("pause")
                }
            }
            AudioManager.AUDIOFOCUS_GAIN -> {
                if (resumeOnFocus) {
                    resumeOnFocus = false
                    dispatchTransport("play")
                }
            }
        }
    }

    override fun onCreate() {
        super.onCreate()
        instance = this
        createChannel()
        audioManager = getSystemService(AUDIO_SERVICE) as AudioManager
        mediaSession = MediaSession(this, "AuroraMP").apply {
            setFlags(
                MediaSession.FLAG_HANDLES_MEDIA_BUTTONS or
                    MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS
            )
            setCallback(object : MediaSession.Callback() {
                override fun onPlay() {
                    dispatchTransport("play")
                }

                override fun onPause() {
                    dispatchTransport("pause")
                }

                override fun onSkipToNext() {
                    dispatchTransport("next")
                }

                override fun onSkipToPrevious() {
                    dispatchTransport("previous")
                }

                override fun onStop() {
                    Bridge.pushMediaCommand("stop")
                    clear(this@PlaybackService)
                }

                override fun onSeekTo(pos: Long) {
                    positionMs = pos.coerceAtLeast(0L)
                    positionUpdatedAt = SystemClock.elapsedRealtime()
                    Bridge.pushMediaCommand("set_position:${pos / 1000.0}")
                    applyState()
                }
            })
        }
        applyState()
        applyRemoteVolumeMode()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_NOTIF_TOGGLE -> dispatchTransport("toggle")
            ACTION_NOTIF_PREV -> dispatchTransport("previous")
            ACTION_NOTIF_NEXT -> dispatchTransport("next")
            ACTION_NOTIF_DISMISS -> {
                Bridge.pushMediaCommand("pause")
                clear(this)
            }
            ACTION_START, ACTION_UPDATE -> applyState()
            else -> applyState()
        }
        return START_NOT_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onTaskRemoved(rootIntent: Intent?) {
        Bridge.pushMediaCommand("stop")
        hasMetadata = false
        playbackState = "stopped"
        teardownSession()
        stopSelf()
        // Never leave a stale native event loop alive after the task is swiped away.
        mainHandler.postDelayed({
            try {
                android.os.Process.killProcess(android.os.Process.myPid())
            } catch (_: Throwable) {
            }
        }, 350)
        super.onTaskRemoved(rootIntent)
    }

    override fun onDestroy() {
        releaseFocus()
        releaseWakeLock()
        try {
            mediaSession.setPlaybackState(
                PlaybackState.Builder()
                    .setState(PlaybackState.STATE_NONE, 0L, 0f)
                    .build()
            )
            mediaSession.isActive = false
            mediaSession.release()
        } catch (_: Throwable) {
        }
        if (instance === this) {
            instance = null
        }
        super.onDestroy()
    }

    private fun dispatchTransport(command: String) {
        Bridge.pushMediaCommand(command)
        when (command) {
            "play" -> {
                playbackState = "playing"
                positionUpdatedAt = SystemClock.elapsedRealtime()
            }
            "pause" -> {
                positionMs = currentPositionMs()
                positionUpdatedAt = SystemClock.elapsedRealtime()
                playbackState = "paused"
            }
            "toggle" -> {
                if (playbackState == "playing") {
                    positionMs = currentPositionMs()
                    playbackState = "paused"
                } else {
                    playbackState = "playing"
                }
                positionUpdatedAt = SystemClock.elapsedRealtime()
            }
            "next", "previous" -> {
                positionMs = 0L
                positionUpdatedAt = SystemClock.elapsedRealtime()
            }
        }
        if (hasMetadata) {
            applyState()
        }
    }

    private fun currentPositionMs(): Long {
        if (!hasMetadata) return 0L
        if (playbackState != "playing") return positionMs
        return positionMs + (SystemClock.elapsedRealtime() - positionUpdatedAt).coerceAtLeast(0L)
    }

    private fun teardownSession() {
        releaseFocus()
        releaseWakeLock()
        try {
            mediaSession.setPlaybackState(
                PlaybackState.Builder()
                    .setState(PlaybackState.STATE_NONE, 0L, 0f)
                    .setActions(0L)
                    .build()
            )
            mediaSession.isActive = false
        } catch (_: Throwable) {
        }
        try {
            if (Build.VERSION.SDK_INT >= 24) {
                stopForeground(STOP_FOREGROUND_REMOVE)
            } else {
                @Suppress("DEPRECATION")
                stopForeground(true)
            }
        } catch (_: Throwable) {
        }
        try {
            (getSystemService(NOTIFICATION_SERVICE) as NotificationManager).cancel(NOTIFICATION_ID)
        } catch (_: Throwable) {
        }
        stopSelf()
    }

    private fun applyState() {
        if (!hasMetadata || playbackState == "stopped") {
            teardownSession()
            return
        }
        updateSession()
        val notification = buildNotification()
        val playing = playbackState == "playing"
        if (playing) {
            if (Build.VERSION.SDK_INT >= 29) {
                startForeground(
                    NOTIFICATION_ID,
                    notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
                )
            } else {
                startForeground(NOTIFICATION_ID, notification)
            }
            requestFocus()
            acquireWakeLock()
        } else {
            releaseFocus()
            releaseWakeLock()
            try {
                if (Build.VERSION.SDK_INT >= 24) {
                    stopForeground(STOP_FOREGROUND_DETACH)
                }
            } catch (_: Throwable) {
            }
            try {
                (getSystemService(NOTIFICATION_SERVICE) as NotificationManager)
                    .notify(NOTIFICATION_ID, notification)
            } catch (_: Throwable) {
            }
        }
    }

    private fun updateSession() {
        val state = when (playbackState) {
            "playing" -> PlaybackState.STATE_PLAYING
            "paused" -> PlaybackState.STATE_PAUSED
            "loading" -> PlaybackState.STATE_BUFFERING
            else -> PlaybackState.STATE_NONE
        }
        val actions = PlaybackState.ACTION_PLAY or
            PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_STOP or
            PlaybackState.ACTION_SKIP_TO_NEXT or
            PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO
        mediaSession.setPlaybackState(
            PlaybackState.Builder()
                .setActions(actions)
                .setState(
                    state,
                    currentPositionMs().coerceAtLeast(0L),
                    if (playbackState == "playing") 1.0f else 0.0f,
                    SystemClock.elapsedRealtime()
                )
                .build()
        )
        val art = loadArtwork()
        val metadata = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title.ifEmpty { "AuroraMP" })
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, durationMs)
            .apply {
                if (art != null) {
                    putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, art)
                    putBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON, art)
                }
            }
            .build()
        mediaSession.setMetadata(metadata)
        mediaSession.isActive = true
    }

    private fun loadArtwork(): Bitmap? {
        if (artPath == cachedArtPath && (cachedBitmap != null || artPath.isEmpty())) {
            return cachedBitmap
        }
        cachedArtPath = artPath
        cachedBitmap = null
        cachedColor = accentColor
        if (artPath.isNotEmpty()) {
            try {
                val file = File(artPath)
                if (file.isFile) {
                    val decoded = BitmapFactory.decodeFile(artPath)
                    if (decoded != null) {
                        cachedBitmap = decoded
                        cachedColor = extractDominantColor(decoded, accentColor)
                    }
                }
            } catch (_: Throwable) {
            }
        }
        return cachedBitmap
    }

    private fun applyRemoteVolumeMode() {
        try {
            if (remotePcActive) {
                val provider = object : android.media.VolumeProvider(
                    android.media.VolumeProvider.VOLUME_CONTROL_RELATIVE,
                    100,
                    remoteVolumePercent
                ) {
                    override fun onAdjustVolume(direction: Int) {
                        Bridge.remoteVolumeStep(direction * 0.05f)
                        setCurrentVolume(Bridge.remoteVolumePercent())
                    }

                    override fun onSetVolumeTo(volume: Int) {
                        val target = volume.coerceIn(0, 100)
                        val delta = (target - Bridge.remoteVolumePercent()) / 100f
                        if (delta != 0f) Bridge.remoteVolumeStep(delta)
                        setCurrentVolume(Bridge.remoteVolumePercent())
                    }
                }
                remoteVolumeProvider = provider
                mediaSession.setPlaybackToRemote(provider)
            } else {
                remoteVolumeProvider = null
                mediaSession.setPlaybackToLocal(
                    AudioAttributes.Builder()
                        .setUsage(AudioAttributes.USAGE_MEDIA)
                        .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                        .build()
                )
            }
        } catch (_: Throwable) {
        }
    }

    private fun refreshRemoteVolumeProvider() {
        try {
            remoteVolumeProvider?.setCurrentVolume(remoteVolumePercent)
        } catch (_: Throwable) {
        }
    }

    private fun extractDominantColor(bitmap: Bitmap, fallback: Int): Int {
        return try {
            val size = 24
            val scaled = Bitmap.createScaledBitmap(bitmap, size, size, true)
            val pixels = IntArray(size * size)
            scaled.getPixels(pixels, 0, size, 0, 0, size, size)
            if (scaled !== bitmap) scaled.recycle()
            val buckets = HashMap<Int, DoubleArray>()
            for (pixel in pixels) {
                if (Color.alpha(pixel) < 48) continue
                val r = Color.red(pixel)
                val g = Color.green(pixel)
                val b = Color.blue(pixel)
                val max = maxOf(r, g, b)
                val min = minOf(r, g, b)
                val lum = (r * 299 + g * 587 + b * 114) / 1000
                if (lum < 20 || lum > 242) continue
                val sat = if (max == 0) 0.0 else (max - min).toDouble() / max.toDouble()
                val weight = 0.25 + sat * 2.5
                val key = ((r shr 5) shl 10) or ((g shr 5) shl 5) or (b shr 5)
                val bucket = buckets.getOrPut(key) { DoubleArray(5) }
                bucket[0] += weight
                bucket[1] += r * weight
                bucket[2] += g * weight
                bucket[3] += b * weight
                bucket[4] += weight
            }
            val best = buckets.values.maxByOrNull { it[0] } ?: return fallback
            if (best[4] <= 0.0) return fallback
            var r = (best[1] / best[4]).toInt().coerceIn(0, 255)
            var g = (best[2] / best[4]).toInt().coerceIn(0, 255)
            var b = (best[3] / best[4]).toInt().coerceIn(0, 255)
            // Lift very dark colors slightly so OneUI keeps readable contrast.
            val lum = (r * 299 + g * 587 + b * 114) / 1000
            if (lum < 50) {
                val lift = (50 - lum).coerceAtLeast(0)
                r = (r + lift).coerceAtMost(255)
                g = (g + lift).coerceAtMost(255)
                b = (b + lift).coerceAtMost(255)
            }
            Color.rgb(r, g, b)
        } catch (_: Throwable) {
            fallback
        }
    }

    private fun buildNotification(): Notification {
        val launchIntent = Intent(this, MainActivity::class.java).apply {
            addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
        }
        val contentPending = PendingIntent.getActivity(
            this,
            0,
            launchIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
        val prevPending = servicePending(ACTION_NOTIF_PREV, 1)
        val togglePending = servicePending(ACTION_NOTIF_TOGGLE, 2)
        val nextPending = servicePending(ACTION_NOTIF_NEXT, 3)
        val dismissPending = servicePending(ACTION_NOTIF_DISMISS, 4)
        val toggleIcon = if (playbackState == "playing") {
            android.R.drawable.ic_media_pause
        } else {
            android.R.drawable.ic_media_play
        }
        val toggleLabel = if (playbackState == "playing") "Pause" else "Play"
        val art = loadArtwork()
        val color = if (art != null) cachedColor else accentColor

        @Suppress("DEPRECATION")
        val builder = Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title.ifEmpty { "AuroraMP" })
            .setContentText(artist)
            .setContentIntent(contentPending)
            .setDeleteIntent(dismissPending)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setOngoing(playbackState == "playing")
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .setColor(color)
            .setColorized(true)
            .addAction(android.R.drawable.ic_media_previous, "Previous", prevPending)
            .addAction(toggleIcon, toggleLabel, togglePending)
            .addAction(android.R.drawable.ic_media_next, "Next", nextPending)
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )
        if (art != null) {
            builder.setLargeIcon(art)
        }
        if (Build.VERSION.SDK_INT >= 31) {
            builder.setForegroundServiceBehavior(Notification.FOREGROUND_SERVICE_IMMEDIATE)
        }
        return builder.build()
    }

    private fun servicePending(action: String, requestCode: Int): PendingIntent {
        val intent = Intent(this, PlaybackService::class.java).setAction(action)
        return PendingIntent.getService(
            this,
            requestCode,
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        )
    }

    private fun createChannel() {
        val manager = getSystemService(NotificationManager::class.java)
        if (manager.getNotificationChannel(CHANNEL_ID) == null) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Playback",
                NotificationManager.IMPORTANCE_LOW
            ).apply {
                description = "Now playing controls"
                setShowBadge(false)
            }
            manager.createNotificationChannel(channel)
        }
    }

    private fun requestFocus() {
        if (focusRequest != null) return
        val attributes = AudioAttributes.Builder()
            .setUsage(AudioAttributes.USAGE_MEDIA)
            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
            .build()
        val request = AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(attributes)
            .setOnAudioFocusChangeListener(focusListener)
            .setWillPauseWhenDucked(true)
            .build()
        focusRequest = request
        audioManager.requestAudioFocus(request)
    }

    private fun releaseFocus() {
        val request = focusRequest ?: return
        focusRequest = null
        try {
            audioManager.abandonAudioFocusRequest(request)
        } catch (_: Throwable) {
        }
    }

    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) return
        val power = getSystemService(POWER_SERVICE) as PowerManager
        wakeLock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "AuroraMP:Playback").apply {
            setReferenceCounted(false)
            acquire(6 * 60 * 60 * 1000L)
        }
    }

    private fun releaseWakeLock() {
        try {
            if (wakeLock?.isHeld == true) {
                wakeLock?.release()
            }
        } catch (_: Throwable) {
        }
        wakeLock = null
    }
}
