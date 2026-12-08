package com.openu60.feature.router.ttl

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.Button
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.openu60.R
import com.openu60.core.network.AgentClient
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import javax.inject.Inject

@HiltViewModel
class TtlViewModel @Inject constructor(private val client: AgentClient) : ViewModel() {
    private val _enabled = MutableStateFlow(false)
    val enabled = _enabled.asStateFlow()
    private val _message = MutableStateFlow<String?>(null)
    val message = _message.asStateFlow()

    fun refresh() {
        viewModelScope.launch {
            try {
                val data = client.getJSON("/api/router/ttl")
                _enabled.value = data["enabled"] == true
                _message.value = data["last_error"] as? String
            } catch (e: Exception) {
                _message.value = e.message ?: "Not supported on this firmware"
            }
        }
    }

    fun setEnabled(on: Boolean) {
        viewModelScope.launch {
            try {
                client.putJSON("/api/router/ttl", mapOf("enabled" to on))
                _enabled.value = on
            } catch (e: Exception) {
                _message.value = e.message ?: "Not supported on this firmware"
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun TtlScreen(onBack: () -> Unit, viewModel: TtlViewModel = hiltViewModel()) {
    val enabled by viewModel.enabled.collectAsState()
    val message by viewModel.message.collectAsState()
    LaunchedEffect(Unit) { viewModel.refresh() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.ttl_title)) },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) } },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).padding(16.dp)) {
            Text(stringResource(R.string.ttl_title))
            Switch(checked = enabled, onCheckedChange = viewModel::setEnabled)
            if (message != null) Text(message!!)
            Button(onClick = viewModel::refresh, modifier = Modifier.fillMaxWidth()) { Text(stringResource(R.string.t_check_again_e185048c)) }
        }
    }
}
