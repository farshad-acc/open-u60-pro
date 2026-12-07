package com.openu60.feature.data

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Scaffold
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
class DataUsageViewModel @Inject constructor(private val client: AgentClient) : ViewModel() {
    private val _text = MutableStateFlow("…")
    val text = _text.asStateFlow()
    fun saveLimit() {
        viewModelScope.launch {
            try {
                client.putJSON(
                    "/api/data-usage/limit",
                    mapOf("enabled" to true, "bytes" to 5_000_000_000L, "warning_percent" to 80, "auto_disconnect" to false),
                )
                refresh()
            } catch (e: Exception) {
                _text.value = e.message ?: "Not supported on this firmware"
            }
        }
    }

    fun refresh() {
        viewModelScope.launch {
            try {
                val data = client.getJSON("/api/data-usage")
                val month = data["month"] as? Map<*, *>
                val used = month?.get("tx_bytes") ?: month?.get("bytes") ?: data["month"]
                _text.value = used?.toString() ?: data.toString()
            } catch (e: Exception) {
                _text.value = e.message ?: "Not supported on this firmware"
            }
        }
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DataUsageScreen(onBack: () -> Unit, viewModel: DataUsageViewModel = hiltViewModel()) {
    val text by viewModel.text.collectAsState()
    LaunchedEffect(Unit) { viewModel.refresh() }
    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.topic_data)) },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = null) } },
            )
        },
    ) { padding ->
        Column(Modifier.fillMaxSize().padding(padding).padding(16.dp)) {
            Text(text, style = MaterialTheme.typography.bodyLarge)
            Button(onClick = { viewModel.saveLimit() }, modifier = Modifier.fillMaxWidth()) {
                Text("Save monthly cap")
            }
        }
    }
}
