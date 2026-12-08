package com.openu60.core.network

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import com.openu60.core.model.SimIdentityTracker
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.*
import okhttp3.Interceptor
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import okhttp3.Response
import java.io.IOException
import java.io.InterruptedIOException
import java.net.ConnectException
import java.net.NoRouteToHostException
import java.net.SocketTimeoutException
import java.net.UnknownHostException
import java.util.concurrent.TimeUnit

/**
 * Talks to the on-router agent. Sockets are pinned to Wi-Fi so a phone with
 * mobile data enabled does not try to reach 192.168.0.1 over the cellular
 * network. The no-arg constructor is for JVM unit tests, which never open a socket.
 */
class AgentClient @JvmOverloads constructor(
    private val appContext: Context? = null,
) {

    companion object {
        private val JSON_MEDIA_TYPE = "application/json".toMediaType()
        @PublishedApi
        internal val json = Json { ignoreUnknownKeys = true }
    }

    private val clientsLock = Any()
    private var boundKey: String? = null
    private var httpClient: OkHttpClient? = null
    private var pingClient: OkHttpClient? = null

    var baseURL: String = "http://192.168.0.1:9090"
    var token: String? = null

    private val identity = SimIdentityTracker()
    private val _identityRevision = MutableStateFlow(0L)

    /**
     * Moves when a stamped reply (signal, SIM info, eSIM switch) shows a new SIM identity. Any
     * screen's poll feeds it; the dashboard keeps polling the signal while other screens are open.
     */
    val identityRevision: StateFlow<Long> = _identityRevision.asStateFlow()

    // MARK: - Typed REST methods

    suspend inline fun <reified T> get(path: String): T {
        val data = request("GET", path, null)
        return decodeResponse(data)
    }

    suspend inline fun <reified T> post(path: String, body: String? = null): T {
        val data = request("POST", path, body)
        return decodeResponse(data)
    }

    suspend inline fun <reified T> put(path: String, body: String? = null): T {
        val data = request("PUT", path, body)
        return decodeResponse(data)
    }

    // MARK: - Raw JSON methods

    /**
     * Read `/api/events` until the call is cancelled or the stream drops.
     * Callers fall back to polling when this throws.
     */
    suspend fun readEventStream(onLine: suspend (String) -> Unit) {
        withContext(Dispatchers.IO) {
            val request = Request.Builder()
                .url(baseURL.trimEnd('/') + "/api/events")
                .header("Accept", "text/event-stream")
                .apply { token?.let { header("Authorization", "Bearer $it") } }
                .build()
            val streaming = apiHttp().newBuilder().readTimeout(0, TimeUnit.MILLISECONDS).callTimeout(0, TimeUnit.MILLISECONDS).build()
            streaming.newCall(request).execute().use { response ->
                if (!response.isSuccessful) throw IOException("events ${response.code}")
                val source = response.body?.source() ?: return@use
                while (true) {
                    val line = source.readUtf8Line() ?: break
                    if (line.startsWith("data:")) onLine(line.removePrefix("data:").trim())
                }
            }
        }
    }

    suspend fun getJSON(path: String): Map<String, Any?> {
        val data = request("GET", path, null)
        return unwrapResponse(data)
    }

    suspend fun getJSONArray(path: String): List<Map<String, Any?>> {
        val data = request("GET", path, null)
        val element = Json.parseToJsonElement(data)
        if (element is JsonArray) {
            return element.mapNotNull { item -> (item as? JsonObject)?.toMap() }
        }
        val obj = element.jsonObject
        val ok = obj["ok"]?.jsonPrimitive?.booleanOrNull ?: false
        if (!ok) throw AgentError.ServerError(obj["error"]?.jsonPrimitive?.contentOrNull ?: "Unknown error")
        val dataElement = obj["data"]
        if (dataElement is JsonArray) {
            return dataElement.mapNotNull { item -> (item as? JsonObject)?.toMap() }
        }
        return emptyList()
    }

    suspend fun postJSON(path: String, body: Map<String, Any?> = emptyMap()): Map<String, Any?> {
        val bodyStr = mapToJsonString(body)
        val data = request("POST", path, bodyStr)
        return unwrapResponse(data)
    }

    suspend fun putJSON(path: String, body: Map<String, Any?> = emptyMap()): Map<String, Any?> {
        val bodyStr = mapToJsonString(body)
        val data = request("PUT", path, bodyStr)
        return unwrapResponse(data)
    }

    suspend fun deleteJSON(path: String, body: Map<String, Any?> = emptyMap()): Map<String, Any?> {
        val bodyStr = mapToJsonString(body)
        val data = request("DELETE", path, bodyStr)
        return unwrapResponse(data)
    }

    // MARK: - Auth

    suspend fun login(password: String): String {
        val bodyStr = """{"password":"${password.replace("\"", "\\\"")}"}"""
        val data = request("POST", "/api/auth/login", bodyStr, authenticated = false)
        val element = Json.parseToJsonElement(data)
        val obj = element.jsonObject
        val ok = obj["ok"]?.jsonPrimitive?.booleanOrNull ?: false
        val dataObj = obj["data"]?.jsonObject
        val receivedToken = dataObj?.get("token")?.jsonPrimitive?.contentOrNull

        if (!ok || receivedToken.isNullOrEmpty()) {
            throw AgentError.Unauthorized()
        }
        token = receivedToken
        return receivedToken
    }

    suspend fun ping(): Boolean = withContext(Dispatchers.IO) {
        try {
            val request = Request.Builder()
                .url(baseURL)
                .head()
                .build()
            val response = pingHttp().newCall(request).execute()
            response.code > 0
        } catch (_: Exception) {
            false
        }
    }

    // MARK: - Internal

    suspend fun request(
        method: String,
        path: String,
        body: String?,
        authenticated: Boolean = true,
    ): String = withContext(Dispatchers.IO) {
        val url = baseURL + path

        val requestBody = body?.toRequestBody(JSON_MEDIA_TYPE)
        val builder = Request.Builder().url(url)

        when (method) {
            "GET" -> builder.get()
            "POST" -> builder.post(requestBody ?: "".toRequestBody(JSON_MEDIA_TYPE))
            "PUT" -> builder.put(requestBody ?: "".toRequestBody(JSON_MEDIA_TYPE))
            "DELETE" -> builder.delete(requestBody)
            "HEAD" -> builder.head()
        }

        if (body != null) {
            builder.header("Content-Type", "application/json")
        }

        if (authenticated) {
            token?.let { builder.header("Authorization", "Bearer $it") }
        }

        try {
            val response = apiHttp().newCall(builder.build()).execute()
            val responseBody = response.body?.string() ?: ""

            when (response.code) {
                in 200..299 -> responseBody
                401 -> throw AgentError.Unauthorized()
                else -> {
                    val friendly = if (
                        response.code == 503 &&
                        (responseBody.contains("Method not found", ignoreCase = true) ||
                            responseBody.contains("unsupported", ignoreCase = true))
                    ) {
                        "Not supported on this firmware"
                    } else {
                        responseBody.ifEmpty { "HTTP ${response.code}" }
                    }
                    throw AgentError.ServerError(friendly)
                }
            }
        } catch (e: AgentError) {
            throw e
        } catch (e: SocketTimeoutException) {
            throw AgentError.Timeout()
        } catch (e: java.net.ConnectException) {
            throw AgentError.ServerUnreachable()
        } catch (e: Exception) {
            throw AgentError.NetworkError(e.message ?: "Unknown", e)
        }
    }

    @PublishedApi
    internal inline fun <reified T> decodeResponse(data: String): T {
        try {
            val element = Json.parseToJsonElement(data)
            val obj = element.jsonObject
            val ok = obj["ok"]?.jsonPrimitive?.booleanOrNull ?: false
            if (!ok) {
                throw AgentError.ServerError(obj["error"]?.jsonPrimitive?.contentOrNull ?: "Unknown error")
            }
            val dataElement = obj["data"] ?: throw AgentError.DecodingError("Response ok but data is null")
            return json.decodeFromJsonElement(dataElement)
        } catch (e: AgentError) {
            throw e
        } catch (e: Exception) {
            throw AgentError.DecodingError(e.message ?: "Unknown decoding error")
        }
    }

    internal fun unwrapResponse(data: String): Map<String, Any?> {
        val element = Json.parseToJsonElement(data)
        val obj = element.jsonObject
        val ok = obj["ok"]?.jsonPrimitive?.booleanOrNull ?: false
        if (!ok) throw AgentError.ServerError(obj["error"]?.jsonPrimitive?.contentOrNull ?: "Unknown error")
        val dataElement = obj["data"]
        if (dataElement is JsonObject && identity.observe(dataElement)) _identityRevision.update { it + 1 }
        return when (dataElement) {
            is JsonObject -> dataElement.toMap()
            else -> emptyMap()
        }
    }

    private fun mapToJsonString(map: Map<String, Any?>): String {
        return buildJsonObject {
            for ((key, value) in map) {
                putAny(key, value)
            }
        }.toString()
    }

    private fun apiHttp(): OkHttpClient = clients().first

    private fun pingHttp(): OkHttpClient = clients().second

    private fun clients(): Pair<OkHttpClient, OkHttpClient> {
        val network = appContext?.let(::wifiNetwork)
        appContext?.let { bindProcessToWifi(it, network) }
        val key = network?.toString() ?: "unbound"
        synchronized(clientsLock) {
            val api = httpClient
            val ping = pingClient
            if (api != null && ping != null && boundKey == key) return api to ping
            val builtApi = buildClient(network, connectSeconds = 5, readSeconds = 20, writeSeconds = 10, callSeconds = 30)
            val builtPing = buildClient(network, connectSeconds = 3, readSeconds = 3, writeSeconds = 3, callSeconds = 6)
            httpClient = builtApi
            pingClient = builtPing
            boundKey = key
            return builtApi to builtPing
        }
    }

    private fun buildClient(
        network: Network?,
        connectSeconds: Long,
        readSeconds: Long,
        writeSeconds: Long,
        callSeconds: Long,
    ): OkHttpClient {
        val builder = OkHttpClient.Builder()
            .connectTimeout(connectSeconds, TimeUnit.SECONDS)
            .readTimeout(readSeconds, TimeUnit.SECONDS)
            .writeTimeout(writeSeconds, TimeUnit.SECONDS)
            .callTimeout(callSeconds, TimeUnit.SECONDS)
            .retryOnConnectionFailure(true)
            .addInterceptor(LimitedRetryInterceptor(maxRetries = 2))
        if (network != null) {
            builder.socketFactory(network.socketFactory)
        }
        return builder.build()
    }

    private fun wifiNetwork(context: Context): Network? {
        val manager = context.applicationContext.getSystemService(ConnectivityManager::class.java) ?: return null
        return manager.allNetworks.firstOrNull { network ->
            val caps = manager.getNetworkCapabilities(network) ?: return@firstOrNull false
            caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI)
        }
    }

    private fun bindProcessToWifi(context: Context, network: Network?) {
        val manager = context.applicationContext.getSystemService(ConnectivityManager::class.java) ?: return
        try {
            manager.bindProcessToNetwork(network)
        } catch (_: SecurityException) {
            // The OkHttp socket factory still pins agent sockets to Wi-Fi.
        }
    }
}

internal class LimitedRetryInterceptor(private val maxRetries: Int) : Interceptor {
    override fun intercept(chain: Interceptor.Chain): Response {
        val request = chain.request()
        var attempt = 0
        while (true) {
            try {
                return chain.proceed(request)
            } catch (error: IOException) {
                if (attempt >= maxRetries || !shouldRetryAgentCall(request.method, error)) throw error
                attempt++
                try {
                    Thread.sleep(200L * attempt)
                } catch (interrupted: InterruptedException) {
                    Thread.currentThread().interrupt()
                    throw InterruptedIOException(interrupted.message)
                }
            }
        }
    }
}

internal fun shouldRetryAgentCall(method: String, error: IOException): Boolean {
    if (error is ConnectException || error is NoRouteToHostException || error is UnknownHostException) return true
    return error is SocketTimeoutException && method.equals("GET", ignoreCase = true)
}

// MARK: - JSON helpers

fun JsonObject.toMap(): Map<String, Any?> {
    return entries.associate { (key, value) ->
        key to value.toAny()
    }
}

fun JsonElement.toAny(): Any? = when (this) {
    is JsonNull -> null
    // JSON strings stay strings: kotlinx's intOrNull/longOrNull also parse the leading number of
    // "03:00", "2409:8a00::1" or "123456:ABC", and ICCIDs, IMSIs and phone numbers lose digits.
    is JsonPrimitive -> if (isString) content else (booleanOrNull ?: intOrNull ?: longOrNull ?: doubleOrNull ?: contentOrNull)
    is JsonObject -> toMap()
    is JsonArray -> map { it.toAny() }
}

@Suppress("UNCHECKED_CAST")
private fun JsonObjectBuilder.putAny(key: String, value: Any?) {
    when (value) {
        null -> put(key, JsonNull)
        is String -> put(key, value)
        is Int -> put(key, value)
        is Long -> put(key, value)
        is Double -> put(key, value)
        is Boolean -> put(key, value)
        is Map<*, *> -> put(key, buildJsonObject {
            for ((k, v) in value) {
                putAny(k as String, v)
            }
        })
        is List<*> -> put(key, buildJsonArray {
            for (item in value) {
                addAny(item)
            }
        })
        else -> put(key, value.toString())
    }
}

@Suppress("UNCHECKED_CAST")
private fun JsonArrayBuilder.addAny(value: Any?) {
    when (value) {
        null -> add(JsonNull)
        is String -> add(value)
        is Int -> add(value)
        is Long -> add(value)
        is Double -> add(value)
        is Boolean -> add(value)
        is Map<*, *> -> add(buildJsonObject {
            for ((k, v) in value) {
                putAny(k as String, v)
            }
        })
        is List<*> -> add(buildJsonArray {
            for (item in value) {
                addAny(item)
            }
        })
        else -> add(value.toString())
    }
}
