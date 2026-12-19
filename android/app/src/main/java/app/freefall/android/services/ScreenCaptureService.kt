package app.freefall.android.services

import android.app.Activity
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PixelFormat
import android.graphics.Rect
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.Image
import android.media.ImageReader
import android.media.projection.MediaProjection
import android.media.projection.MediaProjectionManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.util.DisplayMetrics
import android.view.WindowManager
import androidx.core.app.NotificationCompat
import app.freefall.android.protocol.FrameGate
import app.freefall.android.protocol.MediaFrame
import app.freefall.android.security.KillSwitchController
import app.freefall.android.security.PrivacyExclusionList
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.io.ByteArrayOutputStream
import kotlin.math.roundToInt

/**
 * Foreground service managing per-session [MediaProjection] screen capture with:
 * - Persistent notification with an explicit STOP action
 * - Automatic teardown on [MediaProjection.Callback.onStop] and [KillSwitchController]
 * - Stride-normalized RGBA_8888 ImageReader capture
 * - Password-field blackout using [FreefallAccessibilityService.lastPasswordRects]
 * - Frame holding whenever the foreground package/title is in [PrivacyExclusionList]
 * - JPEG encoding gated by [FrameGate]
 */
class ScreenCaptureService : Service() {

    private var mediaProjection: MediaProjection? = null
    private var virtualDisplay: VirtualDisplay? = null
    private var imageReader: ImageReader? = null
    private var captureThread: HandlerThread? = null
    private var captureHandler: Handler? = null

    private var screenWidth: Int = 0
    private var screenHeight: Int = 0
    private var captureWidth: Int = 0
    private var captureHeight: Int = 0
    private var densityDpi: Int = DisplayMetrics.DENSITY_DEFAULT

    private val frameGate = FrameGate()
    private lateinit var exclusionList: PrivacyExclusionList
    private val blackoutPaint = Paint().apply {
        color = Color.BLACK
        style = Paint.Style.FILL
    }

    private val stopCallback: () -> Unit = {
        stopCaptureInternal(updateKillSwitch = false)
    }

    private val projectionCallback = object : MediaProjection.Callback() {
        override fun onStop() {
            stopCaptureInternal(updateKillSwitch = false)
        }
    }

    override fun onCreate() {
        super.onCreate()
        exclusionList = PrivacyExclusionList.fromPreferences(this)
        createNotificationChannel()
        KillSwitchController.registerStopCallback(stopCallback)
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP_CAPTURE -> {
                KillSwitchController.trigger("Notification STOP")
                stopCaptureInternal(updateKillSwitch = false)
                return START_NOT_STICKY
            }

            ACTION_START_CAPTURE -> {
                exclusionList = PrivacyExclusionList.fromPreferences(this)
                val resultCode = intent.getIntExtra(EXTRA_RESULT_CODE, Activity.RESULT_CANCELED)
                val resultData = intent.getParcelableIntentExtra(EXTRA_RESULT_DATA)
                if (resultCode != Activity.RESULT_OK || resultData == null) {
                    stopSelf()
                    return START_NOT_STICKY
                }
                if (KillSwitchController.isStopped.value) {
                    stopSelf()
                    return START_NOT_STICKY
                }
                startForegroundWithProjectionType()
                startCapture(resultCode, resultData)
                return START_NOT_STICKY
            }

            else -> {
                stopSelf()
                return START_NOT_STICKY
            }
        }
    }

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onDestroy() {
        KillSwitchController.unregisterStopCallback(stopCallback)
        stopCaptureInternal(updateKillSwitch = false)
        super.onDestroy()
    }

    private fun startForegroundWithProjectionType() {
        val notification = buildCaptureNotification()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(
                NOTIFICATION_ID,
                notification,
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION,
            )
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
    }

    private fun startCapture(resultCode: Int, resultData: Intent) {
        tearDownProjectionResources()
        resolveDisplayMetrics()

        val projectionManager =
            getSystemService(Context.MEDIA_PROJECTION_SERVICE) as? MediaProjectionManager
        val projection = try {
            projectionManager?.getMediaProjection(resultCode, resultData)
        } catch (_: Throwable) {
            null
        }
        if (projection == null) {
            stopCaptureInternal(updateKillSwitch = false)
            return
        }

        val thread = HandlerThread("freefall-screen-capture").apply { start() }
        val handler = Handler(thread.looper)
        captureThread = thread
        captureHandler = handler
        mediaProjection = projection

        projection.registerCallback(projectionCallback, handler)

        val reader = ImageReader.newInstance(
            captureWidth,
            captureHeight,
            PixelFormat.RGBA_8888,
            MAX_IMAGES,
        )
        imageReader = reader

        reader.setOnImageAvailableListener({ r ->
            val image = try {
                r.acquireLatestImage()
            } catch (_: Throwable) {
                null
            } ?: return@setOnImageAvailableListener
            try {
                processImage(image)
            } finally {
                image.close()
            }
        }, handler)

        val display = try {
            projection.createVirtualDisplay(
                VIRTUAL_DISPLAY_NAME,
                captureWidth,
                captureHeight,
                densityDpi,
                DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR,
                reader.surface,
                null,
                handler,
            )
        } catch (_: Throwable) {
            null
        }

        if (display == null) {
            stopCaptureInternal(updateKillSwitch = false)
            return
        }

        virtualDisplay = display
        _isCapturing.value = true
        _isFrameHeld.value = false
        FreefallAccessibilityService.showStopOverlay()
    }

    private fun processImage(image: Image) {
        if (KillSwitchController.isStopped.value) {
            return
        }

        val foregroundPkg = FreefallAccessibilityService.currentPackageName.value.orEmpty()
        val foregroundTitle = FreefallAccessibilityService.currentWindowTitle.value
        if (exclusionList.isExcluded(foregroundPkg, foregroundTitle)) {
            _isFrameHeld.value = true
            return
        }
        _isFrameHeld.value = false

        val bitmap = imageToStrideNormalizedBitmap(image) ?: return
        try {
            blackoutPasswordRects(bitmap, FreefallAccessibilityService.lastPasswordRects)

            val outputStream = ByteArrayOutputStream()
            bitmap.compress(Bitmap.CompressFormat.JPEG, JPEG_QUALITY, outputStream)
            val jpegBytes = outputStream.toByteArray()

            if (!frameGate.shouldSend(jpegBytes)) {
                return
            }

            _lastFrameBytes.value = jpegBytes
            val timestamp = System.currentTimeMillis() / 1000.0
            val encoded = MediaFrame(
                type = MediaFrame.SCREEN_FRAME,
                timestamp = timestamp,
                payload = jpegBytes,
            ).encode()
            onEncodedFrame?.invoke(encoded)
        } finally {
            bitmap.recycle()
        }
    }

    private fun imageToStrideNormalizedBitmap(image: Image): Bitmap? {
        val plane = image.planes.firstOrNull() ?: return null
        val buffer = plane.buffer ?: return null
        val width = image.width
        val height = image.height
        val pixelStride = plane.pixelStride
        val rowStride = plane.rowStride
        val rowPadding = rowStride - pixelStride * width

        if (rowPadding <= 0) {
            val bitmap = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
            buffer.rewind()
            bitmap.copyPixelsFromBuffer(buffer)
            return bitmap
        }

        val paddedWidth = width + rowPadding / pixelStride
        val paddedBitmap = Bitmap.createBitmap(paddedWidth, height, Bitmap.Config.ARGB_8888)
        return try {
            buffer.rewind()
            paddedBitmap.copyPixelsFromBuffer(buffer)
            Bitmap.createBitmap(paddedBitmap, 0, 0, width, height)
        } finally {
            paddedBitmap.recycle()
        }
    }

    private fun blackoutPasswordRects(bitmap: Bitmap, rects: List<Rect>) {
        if (rects.isEmpty() || screenWidth <= 0 || screenHeight <= 0) return
        val scaleX = bitmap.width.toFloat() / screenWidth.toFloat()
        val scaleY = bitmap.height.toFloat() / screenHeight.toFloat()
        val canvas = Canvas(bitmap)

        for (rect in rects) {
            val left = (rect.left * scaleX).coerceIn(0f, bitmap.width.toFloat())
            val top = (rect.top * scaleY).coerceIn(0f, bitmap.height.toFloat())
            val right = (rect.right * scaleX).coerceIn(0f, bitmap.width.toFloat())
            val bottom = (rect.bottom * scaleY).coerceIn(0f, bitmap.height.toFloat())
            if (right > left && bottom > top) {
                canvas.drawRect(left, top, right, bottom, blackoutPaint)
            }
        }
    }

    private fun resolveDisplayMetrics() {
        val metrics = DisplayMetrics()
        val wm = getSystemService(Context.WINDOW_SERVICE) as? WindowManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R && wm != null) {
            val bounds = wm.maximumWindowMetrics.bounds
            screenWidth = bounds.width().coerceAtLeast(1)
            screenHeight = bounds.height().coerceAtLeast(1)
            densityDpi = resources.displayMetrics.densityDpi
        } else {
            @Suppress("DEPRECATION")
            wm?.defaultDisplay?.getRealMetrics(metrics)
            screenWidth = metrics.widthPixels.coerceAtLeast(resources.displayMetrics.widthPixels).coerceAtLeast(1)
            screenHeight = metrics.heightPixels.coerceAtLeast(resources.displayMetrics.heightPixels).coerceAtLeast(1)
            densityDpi = metrics.densityDpi.takeIf { it > 0 } ?: resources.displayMetrics.densityDpi
        }

        val maxEdge = maxOf(screenWidth, screenHeight)
        if (maxEdge > MAX_CAPTURE_EDGE) {
            val scale = MAX_CAPTURE_EDGE.toFloat() / maxEdge.toFloat()
            captureWidth = (screenWidth * scale).roundToInt().coerceAtLeast(1)
            captureHeight = (screenHeight * scale).roundToInt().coerceAtLeast(1)
        } else {
            captureWidth = screenWidth
            captureHeight = screenHeight
        }
    }

    private fun stopCaptureInternal(updateKillSwitch: Boolean) {
        if (updateKillSwitch) {
            KillSwitchController.trigger("Capture stopped")
        }
        tearDownProjectionResources()
        _isCapturing.value = false
        _isFrameHeld.value = false
        FreefallAccessibilityService.hideStopOverlay()

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } else {
            @Suppress("DEPRECATION")
            stopForeground(true)
        }
        stopSelf()
    }

    private fun tearDownProjectionResources() {
        try {
            virtualDisplay?.release()
        } catch (_: Throwable) {
            // Ignore
        }
        virtualDisplay = null

        try {
            imageReader?.setOnImageAvailableListener(null, null)
            imageReader?.close()
        } catch (_: Throwable) {
            // Ignore
        }
        imageReader = null

        val projection = mediaProjection
        mediaProjection = null
        if (projection != null) {
            try {
                projection.unregisterCallback(projectionCallback)
            } catch (_: Throwable) {
                // Ignore
            }
            try {
                projection.stop()
            } catch (_: Throwable) {
                // Ignore
            }
        }

        captureThread?.quitSafely()
        captureThread = null
        captureHandler = null
    }

    private fun createNotificationChannel() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val channel = NotificationChannel(
                CHANNEL_ID,
                "Freefall Screen Capture",
                NotificationManager.IMPORTANCE_LOW,
            ).apply {
                description = "Shown while Freefall is actively capturing the screen."
                setShowBadge(false)
            }
            val manager = getSystemService(NotificationManager::class.java)
            manager?.createNotificationChannel(channel)
        }
    }

    private fun buildCaptureNotification(): Notification {
        val stopIntent = Intent(this, ScreenCaptureService::class.java).apply {
            action = ACTION_STOP_CAPTURE
        }
        val stopPendingIntent = PendingIntent.getService(
            this,
            REQUEST_CODE_STOP,
            stopIntent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(android.R.drawable.ic_menu_view)
            .setContentTitle("Freefall is capturing your screen")
            .setContentText("Tap STOP at any time to immediately halt capture.")
            .setOngoing(true)
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .addAction(
                android.R.drawable.ic_menu_close_clear_cancel,
                "STOP",
                stopPendingIntent,
            )
            .build()
    }

    private fun Intent.getParcelableIntentExtra(key: String): Intent? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            getParcelableExtra(key, Intent::class.java)
        } else {
            @Suppress("DEPRECATION")
            getParcelableExtra(key)
        }
    }

    companion object {
        const val ACTION_START_CAPTURE = "app.freefall.android.action.START_CAPTURE"
        const val ACTION_STOP_CAPTURE = "app.freefall.android.action.STOP_CAPTURE"
        const val EXTRA_RESULT_CODE = "app.freefall.android.extra.RESULT_CODE"
        const val EXTRA_RESULT_DATA = "app.freefall.android.extra.RESULT_DATA"

        private const val CHANNEL_ID = "freefall_screen_capture"
        private const val NOTIFICATION_ID = 1001
        private const val REQUEST_CODE_STOP = 2001
        private const val VIRTUAL_DISPLAY_NAME = "FreefallScreenCapture"
        private const val MAX_IMAGES = 2
        private const val MAX_CAPTURE_EDGE = 1280
        private const val JPEG_QUALITY = 75

        private val _isCapturing = MutableStateFlow(false)
        val isCapturing: StateFlow<Boolean> = _isCapturing.asStateFlow()

        private val _isFrameHeld = MutableStateFlow(false)
        val isFrameHeld: StateFlow<Boolean> = _isFrameHeld.asStateFlow()

        private val _lastFrameBytes = MutableStateFlow<ByteArray?>(null)
        val lastFrameBytes: StateFlow<ByteArray?> = _lastFrameBytes.asStateFlow()

        @Volatile
        var onEncodedFrame: ((ByteArray) -> Unit)? = null
    }
}
