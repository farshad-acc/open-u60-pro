package com.openu60.feature.router.vpn

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.openu60.core.network.AgentClient
import com.openu60.core.network.AgentError
import com.openu60.core.network.AuthManager
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

data class XrayState(
    val configured: Boolean = false,
    val enabled: Boolean = false,
    val running: Boolean = false,
    val protocol: String = "",
    val endpoint: String = "",
    val remark: String = "",
    val binary: String? = null,
    val lastError: String? = null,
    val draft: String = "",
    val isLoading: Boolean = false,
    val message: String? = null,
    val messageIsError: Boolean = false,
)

@HiltViewModel
class XrayViewModel @Inject constructor(
    private val agentClient: AgentClient,
    private val authManager: AuthManager,
) : ViewModel() {

    private val _state = MutableStateFlow(XrayState())
    val state: StateFlow<XrayState> = _state.asStateFlow()

    fun updateDraft(value: String) {
        _state.update { it.copy(draft = value) }
    }

    fun refresh() {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, message = null) }
            try {
                applyStatus(agentClient.getJSON("/api/vpn/xray"))
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) refresh() else fail(e.message)
            } catch (e: Exception) {
                fail(e.message)
            }
        }
    }

    fun importConfig() {
        val draft = _state.value.draft
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, message = null) }
            try {
                val data = agentClient.putJSON(
                    "/api/vpn/xray",
                    mapOf("config" to draft, "enabled" to false),
                )
                applyStatus(data)
                _state.update { it.copy(message = "Xray config imported", messageIsError = false, draft = "") }
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) importConfig() else fail(e.message)
            } catch (e: Exception) {
                fail(e.message)
            }
        }
    }

    fun setEnabled(enabled: Boolean) {
        viewModelScope.launch {
            _state.update { it.copy(isLoading = true, message = null) }
            try {
                val path = if (enabled) "/api/vpn/xray/enable" else "/api/vpn/xray/disable"
                applyStatus(agentClient.postJSON(path))
                _state.update {
                    it.copy(
                        message = if (enabled) "Xray enabled" else "Xray disabled",
                        messageIsError = false,
                    )
                }
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) setEnabled(enabled) else fail(e.message)
            } catch (e: Exception) {
                fail(e.message)
            }
        }
    }

    private fun applyStatus(data: Map<String, Any?>) {
        _state.update {
            it.copy(
                configured = data["configured"] as? Boolean ?: false,
                enabled = data["enabled"] as? Boolean ?: false,
                running = data["running"] as? Boolean ?: false,
                protocol = data["protocol"] as? String ?: "",
                endpoint = data["endpoint"] as? String ?: "",
                remark = data["remark"] as? String ?: "",
                binary = data["binary"] as? String,
                lastError = data["last_error"] as? String,
                isLoading = false,
            )
        }
    }

    private fun fail(message: String?) {
        _state.update { it.copy(isLoading = false, message = message ?: "Unknown error", messageIsError = true) }
    }
}
