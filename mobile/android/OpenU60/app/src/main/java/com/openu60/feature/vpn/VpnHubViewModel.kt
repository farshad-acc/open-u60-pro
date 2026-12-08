package com.openu60.feature.vpn

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.openu60.core.network.AgentClient
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class VpnHubViewModel @Inject constructor(
    private val client: AgentClient,
) : ViewModel() {
    private val _choices = MutableStateFlow<List<Map<String, Any?>>>(emptyList())
    val choices: StateFlow<List<Map<String, Any?>>> = _choices.asStateFlow()
    private val _message = MutableStateFlow<String?>(null)
    val message: StateFlow<String?> = _message.asStateFlow()

    fun refresh() {
        viewModelScope.launch {
            try {
                val data = client.getJSON("/api/vpn/catalog")
                @Suppress("UNCHECKED_CAST")
                val tunnels = data["tunnels"] as? List<Map<String, Any?>> ?: emptyList()
                @Suppress("UNCHECKED_CAST")
                val unsupported = data["unsupported"] as? List<Map<String, Any?>> ?: emptyList()
                _choices.value = tunnels + unsupported
                _message.value = null
            } catch (e: Exception) {
                _message.value = e.message
            }
        }
    }

    fun saveFirmware(id: String, server: String, username: String, password: String) {
        viewModelScope.launch {
            try {
                client.putJSON(
                    "/api/vpn/tunnels/$id",
                    mapOf("server_address" to server, "username" to username, "password" to password, "auto_start" to "0"),
                )
                select(id)
            } catch (e: Exception) {
                _message.value = e.message ?: "Not supported on this firmware"
            }
        }
    }

    fun select(id: String) {
        viewModelScope.launch {
            try {
                val data = client.postJSON("/api/vpn/select", mapOf("id" to id))
                _message.value = if (data["supported"] == false) {
                    data["reason"] as? String ?: "Not supported on this firmware"
                } else {
                    null
                }
                refresh()
            } catch (e: Exception) {
                _message.value = e.message ?: "Not supported on this firmware"
            }
        }
    }
}
