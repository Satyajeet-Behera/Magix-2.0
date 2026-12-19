package app.freefall.android.security

import okhttp3.Interceptor
import java.io.IOException
import java.net.URI
import java.util.Locale

/**
 * Strict HTTPS outbound endpoint allowlist matching docs/security_report.md.
 * Zero telemetry, zero analytics, and exact host matching only (no wildcards or subdomains).
 */
object AllowedEndpoints {

    val ALLOWED_HOSTS: Set<String> = setOf(
        "api.openai.com",
        "api.anthropic.com",
        "generativelanguage.googleapis.com",
        "openrouter.ai",
        "api.deepseek.com",
        "ai-gateway.vercel.sh",
        "integrate.api.nvidia.com",
        "api.typesafe.ai",
        "dashscope-intl.aliyuncs.com",
        "huggingface.co",
    )

    fun isAllowedHost(host: String?): Boolean {
        if (host.isNullOrBlank()) return false
        return host.lowercase(Locale.ROOT) in ALLOWED_HOSTS
    }

    /**
     * Returns true only when [url] is a valid `https://` URL targeting an exact host in
     * [ALLOWED_HOSTS] with no embedded userinfo and default/443 port.
     */
    fun isAllowedUrl(url: String): Boolean {
        if (url.isBlank()) return false
        val uri = try {
            URI(url.trim())
        } catch (_: Exception) {
            return false
        }

        val scheme = uri.scheme?.lowercase(Locale.ROOT) ?: return false
        if (scheme != "https") return false
        if (uri.rawUserInfo != null) return false
        if (uri.port != -1 && uri.port != 443) return false

        val host = uri.host ?: return false
        return isAllowedHost(host)
    }

    /**
     * OkHttp interceptor that rejects any request whose URL is not approved by [isAllowedUrl].
     */
    fun okhttpInterceptor(): Interceptor = Interceptor { chain ->
        val request = chain.request()
        val url = request.url
        val allowed = url.isHttps &&
            url.port == 443 &&
            url.username.isEmpty() &&
            url.password.isEmpty() &&
            isAllowedUrl(url.toString())

        if (!allowed) {
            throw IOException("Blocked unapproved outbound endpoint: ${url.host}")
        }
        chain.proceed(request)
    }
}
