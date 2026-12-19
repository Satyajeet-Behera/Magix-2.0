package app.freefall.android.security

import java.util.Locale

enum class Verdict {
    ALLOW,
    CONFIRM,
    DENY,
}

data class SafetyDecision(
    val verdict: Verdict,
    val reason: String,
    val matchedPattern: String? = null,
)

/**
 * Tiered action safety gate enforcing hard denies for destructive shell/system operations
 * and explicit user confirmation for deletions, messages, payments/UPI, and credential prompts.
 */
object SafetyGate {

    private data class Rule(val pattern: Regex, val reason: String)

    private val DENY_RULES: List<Rule> = listOf(
        Rule(
            pattern = Regex("""\brm\s+-[a-z]*(?:rf|fr)[a-z]*\b"""),
            reason = "Destructive recursive delete command is blocked."
        ),
        Rule(
            pattern = Regex("""\bmkfs\b"""),
            reason = "Filesystem formatting command is blocked."
        ),
        Rule(
            pattern = Regex("""\bformat\b(?!\s+(?:text|code|json|xml|document|date|time|number|cell|table|paragraph|font|style)\b)"""),
            reason = "Storage format command is blocked."
        ),
        Rule(
            pattern = Regex("""\bfactory[\s_-]+reset\b"""),
            reason = "Factory reset is blocked."
        ),
        Rule(
            pattern = Regex("""\bwipe[\s_-]+(?:data|device)\b"""),
            reason = "Device/data wipe is blocked."
        ),
        Rule(
            pattern = Regex("""\buninstall\b"""),
            reason = "App uninstall action is blocked."
        ),
        Rule(
            pattern = Regex("""\bdd\s+if="""),
            reason = "Raw disk write command is blocked."
        ),
        Rule(
            pattern = Regex("""\bfastboot\b"""),
            reason = "Bootloader/fastboot command is blocked."
        ),
    )

    private val CONFIRM_RULES: List<Rule> = listOf(
        Rule(
            pattern = Regex("""\b(?:password|passcode|otp|one[\s_-]*time\s+(?:password|code)|verification\s+code|2fa|mfa|pin\s+code|enter\s+pin|cvv|seed\s+phrase|recovery\s+phrase|api[\s_-]*key|secret[\s_-]*key|private[\s_-]*key)\b"""),
            reason = "Interacting with credential, OTP, or password prompts requires confirmation."
        ),
        Rule(
            pattern = Regex("""\b(?:pay|payment|upi|transfer|send\s+money|checkout|place\s+order|buy\s+now|purchase|authorize\s+payment|gpay|phonepe|paytm|bhim)\b"""),
            reason = "Payments, UPI, and money transfers require explicit confirmation."
        ),
        Rule(
            pattern = Regex("""\b(?:send\s+message|send\s+email|send\s+sms|send|reply|forward|publish|post\s+comment)\b"""),
            reason = "Sending messages or publishing content requires explicit confirmation."
        ),
        Rule(
            pattern = Regex("""\b(?:delete|remove|trash|erase|clear\s+all)\b"""),
            reason = "Deleting files or items requires explicit confirmation."
        ),
    )

    private val WHITESPACE_REGEX = Regex("""\s+""")

    fun evaluateAction(
        actionSummary: String,
        targetText: String = "",
        isPasswordField: Boolean = false,
    ): SafetyDecision {
        val combined = normalize("$actionSummary $targetText")

        for (rule in DENY_RULES) {
            val match = rule.pattern.find(combined)
            if (match != null) {
                return SafetyDecision(
                    verdict = Verdict.DENY,
                    reason = rule.reason,
                    matchedPattern = match.value,
                )
            }
        }

        if (isPasswordField) {
            return SafetyDecision(
                verdict = Verdict.CONFIRM,
                reason = "Target is a password field; explicit confirmation is required.",
                matchedPattern = "isPasswordField",
            )
        }

        for (rule in CONFIRM_RULES) {
            val match = rule.pattern.find(combined)
            if (match != null) {
                return SafetyDecision(
                    verdict = Verdict.CONFIRM,
                    reason = rule.reason,
                    matchedPattern = match.value,
                )
            }
        }

        return SafetyDecision(
            verdict = Verdict.ALLOW,
            reason = "No destructive or sensitive pattern detected.",
            matchedPattern = null,
        )
    }

    private fun normalize(text: String): String =
        text.trim().lowercase(Locale.ROOT).replace(WHITESPACE_REGEX, " ")
}
