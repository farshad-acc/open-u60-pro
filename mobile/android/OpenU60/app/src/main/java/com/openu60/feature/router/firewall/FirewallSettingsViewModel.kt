package com.openu60.feature.router.firewall

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.openu60.core.model.DeviceParser
import com.openu60.core.model.FirewallConfig
import com.openu60.core.model.FirewallParser
import com.openu60.core.model.PortForwardRule
import com.openu60.core.network.AgentClient
import com.openu60.core.network.AgentError
import com.openu60.core.network.AuthManager
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

data class FirewallSettingsState(
    val config: FirewallConfig = FirewallConfig.empty,
    val portForwardRules: List<PortForwardRule> = emptyList(),
    val isLoading: Boolean = false,
    val message: String? = null,
    val messageIsError: Boolean = false,
    val showPortForwardForm: Boolean = false,
)

@HiltViewModel
class FirewallSettingsViewModel @Inject constructor(
    private val agentClient: AgentClient,
    private val authManager: AuthManager,
) : ViewModel() {

    private val _state = MutableStateFlow(FirewallSettingsState())
    val state: StateFlow<FirewallSettingsState> = _state.asStateFlow()

    fun refresh() {
        viewModelScope.launch {
            _state.value = _state.value.copy(isLoading = true, message = null)
            try {
                val configData = agentClient.getJSON("/api/router/firewall")
                var config = FirewallParser.parseConfig(configData)
                val upnp = runCatching { agentClient.getJSON("/api/router/firewall/upnp") }.getOrNull()
                if (upnp != null) {
                    config = config.copy(upnpSupported = upnp["supported"] as? Boolean ?: true, upnp = DeviceParser.asBool(upnp["upnp_switch"] ?: upnp["enable_upnp"]))
                }
                val pfData = agentClient.getJSON("/api/router/firewall/port-forward")
                val rules = FirewallParser.parsePortForwardRules(pfData)

                _state.value = _state.value.copy(config = config, portForwardRules = rules, isLoading = false)
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) refresh() else setError(e.message)
            } catch (e: Exception) {
                setError(e.message)
            }
        }
    }

    fun toggleFirewall(enabled: Boolean) = updateConfig(mapOf("firewall_switch" to if (enabled) "1" else "0"))
    fun toggleNAT(enabled: Boolean) = updateConfig(mapOf("nat_switch" to if (enabled) "1" else "0"))
    fun toggleUPnP(enabled: Boolean) = updateConfig(mapOf("upnp_switch" to if (enabled) "1" else "0"))
    fun togglePortForward(enabled: Boolean) = updateConfig(mapOf("port_forward_switch" to if (enabled) "1" else "0"))

    fun setFirewallLevel(level: String) = updateConfig(mapOf("firewall_level" to level))

    fun setDMZ(enabled: Boolean, host: String) = updateConfig(mapOf(
        "dmz_enabled" to if (enabled) "1" else "0",
        "dmz_ip" to host,
    ))

    fun addPortForwardRule(name: String, protocol: String, wanPort: String, lanIP: String, lanPort: String, enabled: Boolean) {
        viewModelScope.launch {
            _state.value = _state.value.copy(isLoading = true, message = null)
            try {
                agentClient.postJSON("/api/router/firewall/port-forward", mapOf(
                    "action" to "add",
                    "comment" to name,
                    "proto" to protocol,
                    "src_dport" to wanPort,
                    "dest_ip" to lanIP,
                    "dest_port" to lanPort,
                    "enabled" to if (enabled) "1" else "0",
                ))
                _state.value = _state.value.copy(
                    showPortForwardForm = false,
                    message = "Rule added",
                    messageIsError = false,
                )
                refresh()
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) addPortForwardRule(name, protocol, wanPort, lanIP, lanPort, enabled)
                else setError(e.message)
            } catch (e: Exception) {
                setError(e.message)
            }
        }
    }

    fun deletePortForwardRule(id: String) {
        viewModelScope.launch {
            _state.value = _state.value.copy(isLoading = true, message = null)
            try {
                agentClient.postJSON("/api/router/firewall/port-forward", mapOf(
                    "action" to "delete",
                    "id" to id,
                    "section_id" to id,
                ))
                _state.value = _state.value.copy(message = "Rule deleted", messageIsError = false)
                refresh()
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) deletePortForwardRule(id) else setError(e.message)
            } catch (e: Exception) {
                setError(e.message)
            }
        }
    }

    fun showAddForm() {
        _state.value = _state.value.copy(showPortForwardForm = true)
    }

    fun hideAddForm() {
        _state.value = _state.value.copy(showPortForwardForm = false)
    }

    private fun updateConfig(params: Map<String, Any?>) {
        viewModelScope.launch {
            _state.value = _state.value.copy(isLoading = true, message = null)
            try {
                when {
                    params.containsKey("firewall_switch") ->
                        agentClient.putJSON("/api/router/firewall/switch", mapOf("enable" to params["firewall_switch"]))
                    params.containsKey("nat_switch") ->
                        agentClient.putJSON("/api/router/firewall/nat", mapOf("enable" to params["nat_switch"]))
                    params.containsKey("upnp_switch") -> {
                        val data = agentClient.putJSON("/api/router/firewall/upnp", mapOf("upnp_switch" to params["upnp_switch"], "enable_upnp" to params["upnp_switch"]))
                        if (data["supported"] == false || data["reason"] == "unsupported") {
                            setError("Not supported on this firmware")
                            return@launch
                        }
                    }
                    params.containsKey("port_forward_switch") ->
                        agentClient.putJSON("/api/router/firewall/port-forward/switch", mapOf("portforward_enable" to params["port_forward_switch"]))
                    params.containsKey("firewall_level") ->
                        agentClient.putJSON("/api/router/firewall/level", mapOf("level" to params["firewall_level"]))
                    params.containsKey("dmz_enabled") ->
                        agentClient.putJSON("/api/router/firewall/dmz", mapOf("dmz_enable" to params["dmz_enabled"], "dmz_ip" to params["dmz_ip"]))
                    else -> setError("Nothing to update")
                }
                _state.value = _state.value.copy(message = "Settings updated", messageIsError = false)
                refresh()
            } catch (e: AgentError.Unauthorized) {
                if (authManager.reauthenticate()) updateConfig(params) else setError(e.message)
            } catch (e: Exception) {
                setError(e.message)
            }
        }
    }

    private fun setError(msg: String?) {
        _state.value = _state.value.copy(isLoading = false, message = msg ?: "Unknown error", messageIsError = true)
    }
}
