package app.freefall.android.security

import android.content.Context
import java.util.Locale
import java.util.concurrent.CopyOnWriteArrayList

/**
 * Privacy exclusion list preventing screen capture, UI tree reads, and AI actions
 * inside banking, UPI/payment apps, password managers, and user-specified apps.
 */
class PrivacyExclusionList(customRules: Collection<String> = emptyList()) {

    private val customRuleList = CopyOnWriteArrayList<String>()

    init {
        customRules.forEach { addCustomRule(it) }
    }

    val defaultRules: List<String> = DEFAULT_EXCLUSIONS

    fun customRules(): List<String> = customRuleList.toList()

    fun allRules(): List<String> {
        val merged = LinkedHashSet<String>(defaultRules.size + customRuleList.size)
        merged.addAll(defaultRules)
        merged.addAll(customRuleList)
        return merged.toList()
    }

    fun addCustomRule(rule: String): Boolean {
        val normalized = normalize(rule)
        if (normalized.isEmpty()) return false
        if (normalized in DEFAULT_EXCLUSIONS_SET) return false
        return customRuleList.addIfAbsent(normalized)
    }

    fun removeCustomRule(rule: String): Boolean {
        val normalized = normalize(rule)
        if (normalized.isEmpty()) return false
        return customRuleList.remove(normalized)
    }

    fun matchedRule(packageName: String?, windowTitle: String? = null): String? {
        val pkg = normalize(packageName)
        val title = normalize(windowTitle)
        if (pkg.isEmpty() && title.isEmpty()) return null

        for (rule in defaultRules) {
            if (matches(pkg, title, rule)) return rule
        }
        for (rule in customRuleList) {
            if (matches(pkg, title, rule)) return rule
        }
        return null
    }

    fun isExcluded(packageName: String?, windowTitle: String? = null): Boolean =
        matchedRule(packageName, windowTitle) != null

    fun saveCustomRules(context: Context) {
        val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        prefs.edit().putStringSet(KEY_CUSTOM_RULES, customRuleList.toSet()).apply()
    }

    private fun matches(normalizedPkg: String, normalizedTitle: String, rule: String): Boolean {
        if (normalizedPkg.isNotEmpty() && normalizedPkg.contains(rule)) return true
        if (normalizedTitle.isNotEmpty() && normalizedTitle.contains(rule)) return true
        return false
    }

    companion object {
        const val PREFS_NAME = "freefall_privacy_exclusions"
        const val KEY_CUSTOM_RULES = "custom_rules"

        val DEFAULT_EXCLUSIONS: List<String> = listOf(
            // UPI / payment / banking apps
            "phonepe",
            "gpay",
            "tez",
            "paytm",
            "bhim",
            "cred",
            "amazonpay",
            "sbi",
            "hdfc",
            "icici",
            "axis",
            "bank",
            // Password managers & authenticators
            "1password",
            "bitwarden",
            "keepass",
            "dashlane",
            "lastpass",
            "enpass",
            "authy",
        )

        private val DEFAULT_EXCLUSIONS_SET: Set<String> = DEFAULT_EXCLUSIONS.toSet()

        fun fromPreferences(context: Context): PrivacyExclusionList {
            val prefs = context.applicationContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
            val saved = prefs.getStringSet(KEY_CUSTOM_RULES, emptySet()).orEmpty()
            return PrivacyExclusionList(saved)
        }

        private fun normalize(value: String?): String =
            value?.trim()?.lowercase(Locale.ROOT).orEmpty()
    }
}
