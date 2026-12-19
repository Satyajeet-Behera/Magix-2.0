package app.freefall.android.network

import app.freefall.android.security.AllowedEndpoints
import app.freefall.android.security.KeystoreSecretStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import okhttp3.Interceptor
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.IOException
import java.util.concurrent.TimeUnit

/**
 * Supported model providers for Freefall Android.
 * Uses minimal OkHttp calls with [AllowedEndpoints.okhttpInterceptor] and zero third-party LLM SDKs.
 */
enum class Provider(
    val displayName: String,
    val baseUrl: String,
    val testPath: String,
    val secretKeyName: String,
    val requiresApiKey: Boolean = true,
) {
    NVIDIA(
        displayName = "NVIDIA",
        baseUrl = "https://integrate.api.nvidia.com/v1",
        testPath = "/models",
        secretKeyName = "NVIDIA_API_KEY",
    ),
    OPENAI(
        displayName = "OpenAI",
        baseUrl = "https://api.openai.com/v1",
        testPath = "/models",
        secretKeyName = "OPENAI_API_KEY",
    ),
    ANTHROPIC(
        displayName = "Anthropic",
        baseUrl = "https://api.anthropic.com/v1",
        testPath = "/models",
        secretKeyName = "ANTHROPIC_API_KEY",
    ),
    GEMINI(
        displayName = "Gemini",
        baseUrl = "https://generativelanguage.googleapis.com/v1beta",
        testPath = "/models",
        secretKeyName = "GEMINI_API_KEY",
    ),
    OPENROUTER(
        displayName = "OpenRouter",
        baseUrl = "https://openrouter.ai/api/v1",
        testPath = "/models",
        secretKeyName = "OPENROUTER_API_KEY",
    ),
    DEEPSEEK(
        displayName = "DeepSeek",
        baseUrl = "https://api.deepseek.com/v1",
        testPath = "/models",
        secretKeyName = "DEEPSEEK_API_KEY",
    ),
    OLLAMA(
        displayName = "Ollama",
        baseUrl = "http://127.0.0.1:11434/v1",
        testPath = "/models",
        secretKeyName = "OLLAMA_API_KEY",
        requiresApiKey = false,
    );

    companion object {
        val DEFAULT: Provider = NVIDIA
    }
}

/**
 * Minimal OkHttp client enforcing [AllowedEndpoints] allowlisting and secret redaction.
 * API keys are transmitted strictly in HTTP headers, never in URLs or query parameters.
 */
class ProviderClient(
    private val httpClient: OkHttpClient = buildDefaultClient(),
    private val loopbackClient: OkHttpClient = buildLoopbackClient(),
) {

    suspend fun testConnectivity(provider: Provider, apiKey: String): Result<String> =
        withContext(Dispatchers.IO) {
            val trimmedKey = apiKey.trim()
            if (provider.requiresApiKey && trimmedKey.isEmpty()) {
                return@withContext Result.failure(
                    IllegalArgumentException("API key is required for ${provider.displayName}."),
                )
            }

            val url = provider.baseUrl.trimEnd('/') + provider.testPath
            val secretsToRedact = if (trimmedKey.isNotEmpty()) listOf(trimmedKey) else emptyList()

            try {
                val client = if (provider == Provider.OLLAMA) {
                    loopbackClient
                } else {
                    if (!AllowedEndpoints.isAllowedUrl(url)) {
                        return@withContext Result.failure(
                            IOException("Blocked unapproved endpoint for ${provider.displayName}: $url"),
                        )
                    }
                    httpClient
                }

                val request = buildConnectivityRequest(provider, url, trimmedKey)
                client.newCall(request).execute().use { response ->
                    val code = response.code
                    if (response.isSuccessful) {
                        Result.success("${provider.displayName} connected (HTTP $code)")
                    } else {
                        val rawBody = response.body?.string().orEmpty().take(300)
                        val redacted = KeystoreSecretStore.redactSecrets(rawBody, secretsToRedact)
                        val detail = if (redacted.isNotBlank()) ": $redacted" else ""
                        Result.failure(
                            IOException("${provider.displayName} returned HTTP $code$detail"),
                        )
                    }
                }
            } catch (t: Throwable) {
                val rawMessage = t.message ?: t::class.java.simpleName
                val redacted = KeystoreSecretStore.redactSecrets(rawMessage, secretsToRedact)
                Result.failure(IOException("${provider.displayName} check failed: $redacted", t))
            }
        }

    private fun buildConnectivityRequest(
        provider: Provider,
        url: String,
        apiKey: String,
    ): Request {
        val builder = Request.Builder()
            .url(url)
            .get()
            .header("Accept", "application/json")

        if (apiKey.isNotEmpty()) {
            when (provider) {
                Provider.ANTHROPIC -> {
                    builder.header("x-api-key", apiKey)
                    builder.header("anthropic-version", ANTHROPIC_VERSION)
                }

                Provider.GEMINI -> {
                    builder.header("x-goog-api-key", apiKey)
                }

                else -> {
                    builder.header("Authorization", "Bearer $apiKey")
                }
            }
        }
        return builder.build()
    }

    companion object {
        private const val CONNECT_TIMEOUT_SECONDS = 10L
        private const val READ_TIMEOUT_SECONDS = 15L
        private const val ANTHROPIC_VERSION = "2023-06-01"

        private fun buildDefaultClient(): OkHttpClient {
            return OkHttpClient.Builder()
                .addInterceptor(AllowedEndpoints.okhttpInterceptor())
                .connectTimeout(CONNECT_TIMEOUT_SECONDS, TimeUnit.SECONDS)
                .readTimeout(READ_TIMEOUT_SECONDS, TimeUnit.SECONDS)
                .followRedirects(false)
                .followSslRedirects(false)
                .build()
        }

        private fun buildLoopbackClient(): OkHttpClient {
            val loopbackOnlyInterceptor = Interceptor { chain ->
                val req = chain.request()
                val host = req.url.host
                if (host != "127.0.0.1" && host != "::1") {
                    throw IOException("Ollama loopback client rejected non-loopback host: $host")
                }
                chain.proceed(req)
            }
            return OkHttpClient.Builder()
                .addInterceptor(loopbackOnlyInterceptor)
                .connectTimeout(5L, TimeUnit.SECONDS)
                .readTimeout(10L, TimeUnit.SECONDS)
                .followRedirects(false)
                .followSslRedirects(false)
                .build()
        }
    }
}
