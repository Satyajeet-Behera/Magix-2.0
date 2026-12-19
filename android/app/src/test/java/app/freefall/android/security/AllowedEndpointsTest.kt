package app.freefall.android.security

import okhttp3.OkHttpClient
import okhttp3.Protocol
import okhttp3.Request
import okhttp3.Response
import okhttp3.ResponseBody.Companion.toResponseBody
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.IOException

class AllowedEndpointsTest {

    @Test
    fun allowsEveryApprovedHttpsHost() {
        val approved = listOf(
            "https://api.openai.com/v1/chat/completions",
            "https://api.anthropic.com/v1/messages",
            "https://generativelanguage.googleapis.com/v1beta/models",
            "https://openrouter.ai/api/v1/chat/completions",
            "https://api.deepseek.com/v1/chat/completions",
            "https://ai-gateway.vercel.sh/v1/chat/completions",
            "https://integrate.api.nvidia.com/v1/models",
            "https://api.typesafe.ai/v1/decide",
            "https://dashscope-intl.aliyuncs.com/api/v1",
            "https://huggingface.co/repo/resolve/main/model.onnx",
            "HTTPS://API.OPENAI.COM:443/v1/models",
        )
        for (url in approved) {
            assertTrue("Expected allowed: $url", AllowedEndpoints.isAllowedUrl(url))
        }
    }

    @Test
    fun rejectsUnapprovedSchemesHostsPortsAndUserInfo() {
        val rejected = listOf(
            "",
            "http://api.openai.com/v1/chat/completions",
            "ws://api.openai.com/v1/realtime",
            "https://evil.api.openai.com/v1/chat/completions",
            "https://api.openai.com.evil.example/v1/chat/completions",
            "https://telemetry.example.com/collect",
            "https://user:pass@api.openai.com/v1/models",
            "https://api.openai.com:8443/v1/models",
            "https://127.0.0.1:11434/v1/models",
            "not a url",
        )
        for (url in rejected) {
            assertFalse("Expected rejected: $url", AllowedEndpoints.isAllowedUrl(url))
        }
    }

    @Test(expected = IOException::class)
    fun okhttpInterceptorBlocksUnapprovedHost() {
        val client = OkHttpClient.Builder()
            .addInterceptor(AllowedEndpoints.okhttpInterceptor())
            .addInterceptor { chain ->
                Response.Builder()
                    .request(chain.request())
                    .protocol(Protocol.HTTP_1_1)
                    .code(200)
                    .message("OK")
                    .body("ok".toResponseBody())
                    .build()
            }
            .build()

        val request = Request.Builder()
            .url("https://unapproved.example.com/telemetry")
            .build()
        client.newCall(request).execute().close()
    }

    @Test
    fun okhttpInterceptorAllowsApprovedHost() {
        val client = OkHttpClient.Builder()
            .addInterceptor(AllowedEndpoints.okhttpInterceptor())
            .addInterceptor { chain ->
                Response.Builder()
                    .request(chain.request())
                    .protocol(Protocol.HTTP_1_1)
                    .code(200)
                    .message("OK")
                    .body("ok".toResponseBody())
                    .build()
            }
            .build()

        val request = Request.Builder()
            .url("https://integrate.api.nvidia.com/v1/models")
            .build()
        client.newCall(request).execute().use { response ->
            assertTrue(response.isSuccessful)
        }
    }
}
