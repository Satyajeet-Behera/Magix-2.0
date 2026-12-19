package app.freefall.android.services

import android.accessibilityservice.AccessibilityService
import android.accessibilityservice.GestureDescription
import android.annotation.SuppressLint
import android.graphics.Color
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Button
import app.freefall.android.security.KillSwitchController
import app.freefall.android.security.PrivacyExclusionList
import app.freefall.android.security.SafetyGate
import app.freefall.android.security.Verdict
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import java.lang.ref.WeakReference

/**
 * Snapshot of a visible accessibility node with password text stripped.
 */
data class VisibleElement(
    val packageName: String,
    val className: String,
    val viewId: String?,
    val text: String?,
    val contentDescription: String?,
    val bounds: Rect,
    val isClickable: Boolean,
    val isEditable: Boolean,
    val isScrollable: Boolean,
    val isPassword: Boolean,
)

/**
 * Outcome of a gated accessibility action or gesture.
 */
sealed class ActionResult {
    data class Allowed(val message: String) : ActionResult()
    data class Blocked(val reason: String) : ActionResult()
    data class NeedsConfirmation(val summary: String, val reason: String) : ActionResult()
}

/**
 * AccessibilityService providing redacted UI tree reading, safety-gated actions,
 * double-Esc hardware kill switch, and a floating emergency STOP overlay.
 */
class FreefallAccessibilityService : AccessibilityService() {

    private val mainHandler = Handler(Looper.getMainLooper())
    private var windowManager: WindowManager? = null
    private var stopOverlayView: View? = null
    private var lastEscDownMs: Long = 0L
    private lateinit var exclusionList: PrivacyExclusionList

    private val stopCallback: () -> Unit = {
        mainHandler.post {
            hideStopOverlayInternal()
        }
    }

    override fun onServiceConnected() {
        super.onServiceConnected()
        instanceRef = WeakReference(this)
        windowManager = getSystemService(WINDOW_SERVICE) as? WindowManager
        exclusionList = PrivacyExclusionList.fromPreferences(this)
        _isConnected.value = true
        KillSwitchController.registerStopCallback(stopCallback)
        updateCurrentForegroundState()
    }

    private fun currentExclusions(): PrivacyExclusionList {
        if (!::exclusionList.isInitialized) {
            exclusionList = PrivacyExclusionList.fromPreferences(this)
        }
        return exclusionList
    }

    fun reloadExclusions() {
        exclusionList = PrivacyExclusionList.fromPreferences(this)
    }

    override fun onAccessibilityEvent(event: AccessibilityEvent?) {
        if (event == null) return
        when (event.eventType) {
            AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED,
            AccessibilityEvent.TYPE_WINDOWS_CHANGED,
            AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED,
            -> {
                val pkg = event.packageName?.toString()
                if (!pkg.isNullOrBlank() && event.eventType == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED) {
                    _currentPackageName.value = pkg
                    val title = event.text?.firstOrNull()?.toString()
                    if (!title.isNullOrBlank()) {
                        _currentWindowTitle.value = title
                    }
                }
                refreshPasswordRectsOnly()
            }
        }
    }

    override fun onInterrupt() {
        lastPasswordRects = emptyList()
    }

    override fun onKeyEvent(event: KeyEvent?): Boolean {
        if (event != null &&
            event.keyCode == KeyEvent.KEYCODE_ESCAPE &&
            event.action == KeyEvent.ACTION_DOWN &&
            event.repeatCount == 0
        ) {
            val now = SystemClock.elapsedRealtime()
            if (lastEscDownMs > 0L && now - lastEscDownMs <= DOUBLE_ESC_WINDOW_MS) {
                lastEscDownMs = 0L
                KillSwitchController.trigger("Double Esc pressed")
                return true
            }
            lastEscDownMs = now
        }
        return super.onKeyEvent(event)
    }

    override fun onDestroy() {
        KillSwitchController.unregisterStopCallback(stopCallback)
        hideStopOverlayInternal()
        if (instanceRef?.get() === this) {
            instanceRef = null
        }
        _isConnected.value = false
        lastPasswordRects = emptyList()
        super.onDestroy()
    }

    /**
     * Walks active windows' [AccessibilityNodeInfo] trees, skipping packages/titles
     * matched by [PrivacyExclusionList]. Password text is stripped and screen rects
     * are recorded into [lastPasswordRects] for capture blackout.
     */
    fun readVisibleElements(maxNodes: Int = MAX_ELEMENTS_PER_READ): List<VisibleElement> {
        if (KillSwitchController.isStopped.value) {
            return emptyList()
        }
        val elements = mutableListOf<VisibleElement>()
        val passwordRects = mutableListOf<Rect>()

        val activeWindows = try {
            windows.orEmpty()
        } catch (_: Throwable) {
            emptyList()
        }

        if (activeWindows.isNotEmpty()) {
            for (window in activeWindows) {
                val root = try {
                    window.root
                } catch (_: Throwable) {
                    null
                } ?: continue

                val pkg = root.packageName?.toString().orEmpty()
                val title = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
                    window.title?.toString()
                } else {
                    null
                }
                if (currentExclusions().isExcluded(pkg, title)) {
                    root.recycleSafe()
                    continue
                }
                walkNode(root, pkg, elements, passwordRects, maxNodes, 0)
                root.recycleSafe()
                if (elements.size >= maxNodes) break
            }
        } else {
            val root = try {
                rootInActiveWindow
            } catch (_: Throwable) {
                null
            }
            if (root != null) {
                val pkg = root.packageName?.toString().orEmpty()
                if (!currentExclusions().isExcluded(pkg, _currentWindowTitle.value)) {
                    walkNode(root, pkg, elements, passwordRects, maxNodes, 0)
                }
                root.recycleSafe()
            }
        }

        lastPasswordRects = passwordRects.toList()
        return elements
    }

    fun performNodeClick(
        node: AccessibilityNodeInfo,
        actionSummary: String = "Click UI element",
    ): ActionResult {
        val gate = checkActionGate(
            packageName = node.packageName?.toString(),
            windowTitle = _currentWindowTitle.value,
            actionSummary = actionSummary,
            targetText = node.text?.toString() ?: node.contentDescription?.toString().orEmpty(),
            isPasswordField = node.isPassword,
        )
        if (gate != null) return gate

        val ok = node.performAction(AccessibilityNodeInfo.ACTION_CLICK)
        return if (ok) {
            ActionResult.Allowed("Clicked element")
        } else {
            ActionResult.Blocked("Accessibility click failed")
        }
    }

    fun performSetText(
        node: AccessibilityNodeInfo,
        text: String,
        actionSummary: String = "Enter text",
    ): ActionResult {
        val gate = checkActionGate(
            packageName = node.packageName?.toString(),
            windowTitle = _currentWindowTitle.value,
            actionSummary = actionSummary,
            targetText = node.hintTextSafe() ?: node.contentDescription?.toString().orEmpty(),
            isPasswordField = node.isPassword,
        )
        if (gate != null) return gate

        val args = Bundle().apply {
            putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
        }
        val ok = node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
        return if (ok) {
            ActionResult.Allowed("Text updated")
        } else {
            ActionResult.Blocked("Accessibility set-text failed")
        }
    }

    fun performScroll(
        node: AccessibilityNodeInfo,
        forward: Boolean = true,
        actionSummary: String = if (forward) "Scroll forward" else "Scroll backward",
    ): ActionResult {
        val gate = checkActionGate(
            packageName = node.packageName?.toString(),
            windowTitle = _currentWindowTitle.value,
            actionSummary = actionSummary,
            targetText = node.contentDescription?.toString().orEmpty(),
            isPasswordField = node.isPassword,
        )
        if (gate != null) return gate

        val action = if (forward) {
            AccessibilityNodeInfo.ACTION_SCROLL_FORWARD
        } else {
            AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD
        }
        val ok = node.performAction(action)
        return if (ok) {
            ActionResult.Allowed("Scrolled")
        } else {
            ActionResult.Blocked("Accessibility scroll failed")
        }
    }

    fun dispatchTap(
        x: Float,
        y: Float,
        actionSummary: String = "Tap (${x.toInt()}, ${y.toInt()})",
        targetText: String = "",
    ): ActionResult {
        val gate = checkActionGate(
            packageName = _currentPackageName.value,
            windowTitle = _currentWindowTitle.value,
            actionSummary = actionSummary,
            targetText = targetText,
            isPasswordField = isPointInPasswordRect(x, y),
        )
        if (gate != null) return gate

        val path = Path().apply { moveTo(x, y) }
        val stroke = GestureDescription.StrokeDescription(path, 0L, 60L)
        val gesture = GestureDescription.Builder().addStroke(stroke).build()
        val dispatched = dispatchGesture(gesture, null, null)
        return if (dispatched) {
            ActionResult.Allowed("Tap dispatched")
        } else {
            ActionResult.Blocked("Gesture dispatch rejected")
        }
    }

    fun dispatchSwipe(
        startX: Float,
        startY: Float,
        endX: Float,
        endY: Float,
        durationMs: Long = 300L,
        actionSummary: String = "Swipe screen",
        targetText: String = "",
    ): ActionResult {
        val gate = checkActionGate(
            packageName = _currentPackageName.value,
            windowTitle = _currentWindowTitle.value,
            actionSummary = actionSummary,
            targetText = targetText,
            isPasswordField = isPointInPasswordRect(startX, startY),
        )
        if (gate != null) return gate

        val safeDuration = durationMs.coerceIn(50L, 2_000L)
        val path = Path().apply {
            moveTo(startX, startY)
            lineTo(endX, endY)
        }
        val stroke = GestureDescription.StrokeDescription(path, 0L, safeDuration)
        val gesture = GestureDescription.Builder().addStroke(stroke).build()
        val dispatched = dispatchGesture(gesture, null, null)
        return if (dispatched) {
            ActionResult.Allowed("Swipe dispatched")
        } else {
            ActionResult.Blocked("Gesture dispatch rejected")
        }
    }

    private fun checkActionGate(
        packageName: String?,
        windowTitle: String?,
        actionSummary: String,
        targetText: String,
        isPasswordField: Boolean,
    ): ActionResult? {
        if (KillSwitchController.isStopped.value) {
            return ActionResult.Blocked("Kill switch active")
        }
        val pkg = packageName.orEmpty()
        if (currentExclusions().isExcluded(pkg, windowTitle)) {
            return ActionResult.Blocked("Blocked in privacy-excluded app: $pkg")
        }
        val decision = SafetyGate.evaluateAction(
            actionSummary = actionSummary,
            targetText = targetText,
            isPasswordField = isPasswordField,
        )
        return when (decision.verdict) {
            Verdict.ALLOW -> null
            Verdict.CONFIRM -> ActionResult.NeedsConfirmation(actionSummary, decision.reason)
            Verdict.DENY -> ActionResult.Blocked(decision.reason)
        }
    }

    private fun walkNode(
        node: AccessibilityNodeInfo,
        fallbackPkg: String,
        out: MutableList<VisibleElement>,
        passwordRects: MutableList<Rect>,
        maxNodes: Int,
        depth: Int,
    ) {
        if (out.size >= maxNodes || depth > MAX_TREE_DEPTH) return

        val bounds = Rect()
        node.getBoundsInScreen(bounds)
        val isPassword = node.isPassword
        if (isPassword && !bounds.isEmpty) {
            passwordRects.add(Rect(bounds))
        }

        val pkg = node.packageName?.toString().takeUnless { it.isNullOrBlank() } ?: fallbackPkg
        val sanitizedText = if (isPassword) null else node.text?.toString()
        val sanitizedDesc = if (isPassword) null else node.contentDescription?.toString()

        if (!bounds.isEmpty || !sanitizedText.isNullOrBlank() || !sanitizedDesc.isNullOrBlank() || node.isClickable) {
            out.add(
                VisibleElement(
                    packageName = pkg,
                    className = node.className?.toString().orEmpty(),
                    viewId = node.viewIdResourceName,
                    text = sanitizedText,
                    contentDescription = sanitizedDesc,
                    bounds = bounds,
                    isClickable = node.isClickable,
                    isEditable = node.isEditable,
                    isScrollable = node.isScrollable,
                    isPassword = isPassword,
                ),
            )
        }

        val count = node.childCount
        for (i in 0 until count) {
            if (out.size >= maxNodes) break
            val child = try {
                node.getChild(i)
            } catch (_: Throwable) {
                null
            } ?: continue
            walkNode(child, pkg, out, passwordRects, maxNodes, depth + 1)
            child.recycleSafe()
        }
    }

    private fun refreshPasswordRectsOnly() {
        val rects = mutableListOf<Rect>()
        val root = try {
            rootInActiveWindow
        } catch (_: Throwable) {
            null
        } ?: return

        collectPasswordRects(root, rects, 0)
        root.recycleSafe()
        lastPasswordRects = rects.toList()
    }

    private fun collectPasswordRects(
        node: AccessibilityNodeInfo,
        rects: MutableList<Rect>,
        depth: Int,
    ) {
        if (depth > MAX_TREE_DEPTH || rects.size >= MAX_PASSWORD_RECTS) return
        if (node.isPassword) {
            val rect = Rect()
            node.getBoundsInScreen(rect)
            if (!rect.isEmpty) {
                rects.add(rect)
            }
        }
        val count = node.childCount
        for (i in 0 until count) {
            val child = try {
                node.getChild(i)
            } catch (_: Throwable) {
                null
            } ?: continue
            collectPasswordRects(child, rects, depth + 1)
            child.recycleSafe()
        }
    }

    private fun updateCurrentForegroundState() {
        val root = try {
            rootInActiveWindow
        } catch (_: Throwable) {
            null
        } ?: return
        _currentPackageName.value = root.packageName?.toString()
        root.recycleSafe()
    }

    private fun isPointInPasswordRect(x: Float, y: Float): Boolean {
        val ix = x.toInt()
        val iy = y.toInt()
        return lastPasswordRects.any { it.contains(ix, iy) }
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun showStopOverlayInternal() {
        if (stopOverlayView != null) return
        val wm = windowManager ?: return

        val button = Button(this).apply {
            text = "STOP"
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
            isAllCaps = true
            setPadding(dp(16), dp(8), dp(16), dp(8))
            elevation = dp(8).toFloat()
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(24).toFloat()
                setColor(Color.parseColor("#DC2626"))
                setStroke(dp(1), Color.parseColor("#FEE2E2"))
            }
            contentDescription = "Emergency stop Freefall"
            setOnClickListener {
                KillSwitchController.trigger("Floating STOP button")
            }
        }

        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_ACCESSIBILITY_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
                WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or
                WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON,
            PixelFormat.TRANSLUCENT,
        ).apply {
            gravity = Gravity.TOP or Gravity.END
            x = dp(16)
            y = dp(96)
        }

        // Allow dragging the floating STOP button out of the way while keeping tap-to-stop instant.
        var initialX = 0
        var initialY = 0
        var initialTouchX = 0f
        var initialTouchY = 0f
        var dragged = false
        button.setOnTouchListener { view, event ->
            when (event.action) {
                MotionEvent.ACTION_DOWN -> {
                    initialX = params.x
                    initialY = params.y
                    initialTouchX = event.rawX
                    initialTouchY = event.rawY
                    dragged = false
                    false
                }

                MotionEvent.ACTION_MOVE -> {
                    val dx = (initialTouchX - event.rawX).toInt()
                    val dy = (event.rawY - initialTouchY).toInt()
                    if (kotlin.math.abs(dx) > dp(6) || kotlin.math.abs(dy) > dp(6)) {
                        dragged = true
                        params.x = (initialX + dx).coerceAtLeast(0)
                        params.y = (initialY + dy).coerceAtLeast(0)
                        try {
                            wm.updateViewLayout(view, params)
                        } catch (_: Throwable) {
                            // Ignore if detached
                        }
                    }
                    dragged
                }

                MotionEvent.ACTION_UP -> {
                    if (dragged) true else false
                }

                else -> false
            }
        }

        try {
            wm.addView(button, params)
            stopOverlayView = button
            _isOverlayVisible.value = true
        } catch (_: Throwable) {
            stopOverlayView = null
            _isOverlayVisible.value = false
        }
    }

    private fun hideStopOverlayInternal() {
        val view = stopOverlayView ?: return
        stopOverlayView = null
        _isOverlayVisible.value = false
        try {
            windowManager?.removeViewImmediate(view)
        } catch (_: Throwable) {
            // Already removed
        }
    }

    private fun dp(value: Int): Int {
        return TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()
    }

    private fun AccessibilityNodeInfo.hintTextSafe(): String? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            hintText?.toString()
        } else {
            null
        }
    }

    private fun AccessibilityNodeInfo.recycleSafe() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            @Suppress("DEPRECATION")
            try {
                recycle()
            } catch (_: Throwable) {
                // Already recycled
            }
        }
    }

    companion object {
        private const val DOUBLE_ESC_WINDOW_MS = 1_000L
        private const val MAX_ELEMENTS_PER_READ = 250
        private const val MAX_TREE_DEPTH = 24
        private const val MAX_PASSWORD_RECTS = 32

        @Volatile
        private var instanceRef: WeakReference<FreefallAccessibilityService>? = null

        val instance: FreefallAccessibilityService?
            get() = instanceRef?.get()

        private val _isConnected = MutableStateFlow(false)
        val isConnected: StateFlow<Boolean> = _isConnected.asStateFlow()

        private val _currentPackageName = MutableStateFlow<String?>(null)
        val currentPackageName: StateFlow<String?> = _currentPackageName.asStateFlow()

        private val _currentWindowTitle = MutableStateFlow<String?>(null)
        val currentWindowTitle: StateFlow<String?> = _currentWindowTitle.asStateFlow()

        private val _isOverlayVisible = MutableStateFlow(false)
        val isOverlayVisible: StateFlow<Boolean> = _isOverlayVisible.asStateFlow()

        @Volatile
        var lastPasswordRects: List<Rect> = emptyList()
            private set

        fun showStopOverlay() {
            val service = instance ?: return
            service.mainHandler.post { service.showStopOverlayInternal() }
        }

        fun hideStopOverlay() {
            val service = instance ?: return
            service.mainHandler.post { service.hideStopOverlayInternal() }
        }
    }
}
