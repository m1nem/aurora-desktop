package app.auroramp.mobile

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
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

class PlaybackService : Service() {
    companion object {
        private const val CHANNEL_ID = "aurora_playback"
        private const val NOTIFICATION_ID = 1707
        private const val ACTION_START = "app.auroramp.mobile.action.START"
        private const val ACTION_UPDATE = "app.auroramp.mobile.action.UPDATE"
        private const val ACTION_NOTIF_TOGGLE = "app.auroramp.mobile.action.NOTIF_TOGGLE"
        private const val ACTION_NOTIF_PREV = "app.auroramp.mobile.action.NOTIF_PREV"
        private const val ACTION_NOTIF_NEXT = "app.auroramp.mobile.action.NOTIF_NEXT"

        @Volatile private var instance: PlaybackService? = null
        @Volatile private var title = ""
        @Volatile private var artist = ""
        @Volatile private var album = ""
        @Volatile private var artPath = ""
        @Volatile private var durationMs = 0L
        @Volatile private var positionMs = 0L
        @Volatile private var playbackState = "stopped"
        @Volatile private var hasMetadata = false

        private val mainHandler = Handler(Looper.getMainLooper())

        fun updateMetadata(
            context: Context?,
            newTitle: String,
            newArtist: String,
            newAlbum: String,
            duration: Long,
            art: String
        ) {
            title = newTitle
            artist = newArtist
            album = newAlbum
            durationMs = duration
            artPath = art
            hasMetadata = true
            mainHandler.post { instance?.applyState() }
        }

        fun updatePlayback(context: Context?, state: String, position: Long) {
            playbackState = state
            positionMs = position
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
            } else if (state == "stopped") {
                mainHandler.post { active?.applyState() }
            } else {
                mainHandler.post { active?.applyState() }
            }
        }

        fun clear(context: Context?) {
            hasMetadata = false
            title = ""
            artist = ""
            album = ""
            durationMs = 0
            positionMs = 0
            playbackState = "stopped"
            val active = instance
            if (active != null) {
                mainHandler.post { active.applyState() }
            }
        }

        fun shutdown(context: Context?) {
            clear(context)
        }
    }

    private lateinit var mediaSession: MediaSession
    private lateinit var audioManager: AudioManager
    private var focusRequest: AudioFocusRequest? = null
    private var wakeLock: PowerManager.WakeLock? = null
    private var resumeOnFocus = false

    private val focusListener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS -> {
                if (playbackState == "playing") {
                    resumeOnFocus = false
                    Bridge.pushMediaCommand("pause")
                }
            }
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                if (playbackState == "playing") {
                    resumeOnFocus = true
                    Bridge.pushMediaCommand("pause")
                }
            }
            AudioManager.AUDIOFOCUS_GAIN -> {
                if (resumeOnFocus) {
                    resumeOnFocus = false
                    Bridge.pushMediaCommand("play")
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
            setCallback(object : MediaSession.Callback() {
                override fun onPlay() {
                    Bridge.pushMediaCommand("play")
                }

                override fun onPause() {
                    Bridge.pushMediaCommand("pause")
                }

                override fun onSkipToNext() {
                    Bridge.pushMediaCommand("next")
                }

                override fun onSkipToPrevious() {
                    Bridge.pushMediaCommand("previous")
                }

                override fun onStop() {
                    Bridge.pushMediaCommand("stop")
                }

                override fun onSeekTo(pos: Long) {
                    Bridge.pushMediaCommand("set_position:${pos / 1000.0}")
                }
            })
            isActive = true
        }
        applyState()
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_NOTIF_TOGGLE -> Bridge.pushMediaCommand("toggle")
            ACTION_NOTIF_PREV -> Bridge.pushMediaCommand("previous")
            ACTION_NOTIF_NEXT -> Bridge.pushMediaCommand("next")
            ACTION_START, ACTION_UPDATE -> applyState()
            else -> applyState()
        }
        return START_STICKY
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        releaseFocus()
        releaseWakeLock()
        try {
            mediaSession.isActive = false
            mediaSession.release()
        } catch (_: Throwable) {
        }
        if (instance === this) {
            instance = null
        }
        super.onDestroy()
    }

    private fun applyState() {
        if (!hasMetadata || playbackState == "stopped") {
            releaseFocus()
            releaseWakeLock()
            try {
                stopForeground(STOP_FOREGROUND_REMOVE)
            } catch (_: Throwable) {
            }
            stopSelf()
            return
        }
        updateSession()
        val notification = buildNotification()
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        if (playbackState == "playing") {
            requestFocus()
            acquireWakeLock()
        } else {
            releaseFocus()
            releaseWakeLock()
        }
    }

    private fun updateSession() {
        val state = when (playbackState) {
            "playing" -> PlaybackState.STATE_PLAYING
            "paused" -> PlaybackState.STATE_PAUSED
            else -> PlaybackState.STATE_STOPPED
        }
        val actions = PlaybackState.ACTION_PLAY or
            PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or
            PlaybackState.ACTION_SKIP_TO_NEXT or
            PlaybackState.ACTION_SKIP_TO_PREVIOUS or
            PlaybackState.ACTION_SEEK_TO or
            PlaybackState.ACTION_STOP
        mediaSession.setPlaybackState(
            PlaybackState.Builder()
                .setActions(actions)
                .setState(state, positionMs, if (playbackState == "playing") 1.0f else 0.0f)
                .build()
        )
        val metadata = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title.ifEmpty { "AuroraMP" })
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, durationMs)
            .build()
        mediaSession.setMetadata(metadata)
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
        val toggleIcon = if (playbackState == "playing") {
            android.R.drawable.ic_media_pause
        } else {
            android.R.drawable.ic_media_play
        }
        val toggleLabel = if (playbackState == "playing") "Pause" else "Play"

        @Suppress("DEPRECATION")
        return Notification.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title.ifEmpty { "AuroraMP" })
            .setContentText(artist)
            .setContentIntent(contentPending)
            .setVisibility(Notification.VISIBILITY_PUBLIC)
            .setOngoing(playbackState == "playing")
            .setOnlyAlertOnce(true)
            .setShowWhen(false)
            .addAction(android.R.drawable.ic_media_previous, "Previous", prevPending)
            .addAction(toggleIcon, toggleLabel, togglePending)
            .addAction(android.R.drawable.ic_media_next, "Next", nextPending)
            .setStyle(
                Notification.MediaStyle()
                    .setMediaSession(mediaSession.sessionToken)
                    .setShowActionsInCompactView(0, 1, 2)
            )
            .build()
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
        audioManager.abandonAudioFocusRequest(request)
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
