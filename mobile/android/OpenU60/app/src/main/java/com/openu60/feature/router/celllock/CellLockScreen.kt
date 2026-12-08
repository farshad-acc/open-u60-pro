package com.openu60.feature.router.celllock

import com.openu60.R
import androidx.compose.ui.res.stringResource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material3.*
import androidx.compose.material3.pulltorefresh.PullToRefreshBox
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun CellLockScreen(
    onBack: () -> Unit,
    viewModel: CellLockViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsState()

    LaunchedEffect(Unit) { viewModel.refresh() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(stringResource(R.string.t_cell_lock_3bcba4c1)) },
                navigationIcon = {
                    IconButton(onClick = onBack) {
                        Icon(Icons.AutoMirrored.Filled.ArrowBack, contentDescription = "Back")
                    }
                },
            )
        },
    ) { padding ->
        PullToRefreshBox(
            isRefreshing = state.isLoading,
            onRefresh = { viewModel.refresh() },
            modifier = Modifier.fillMaxSize().padding(padding),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxSize()
                    .verticalScroll(rememberScrollState())
                    .padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                state.message?.let { msg ->
                    Card(
                        colors = CardDefaults.cardColors(
                            containerColor = if (state.messageIsError) MaterialTheme.colorScheme.errorContainer
                            else MaterialTheme.colorScheme.primaryContainer,
                        ),
                    ) {
                        Text(
                            msg,
                            modifier = Modifier.padding(16.dp),
                            color = if (state.messageIsError) MaterialTheme.colorScheme.onErrorContainer
                            else MaterialTheme.colorScheme.onPrimaryContainer,
                        )
                    }
                }

                // Current status
                if (state.status.locked) {
                    Card(
                        modifier = Modifier.fillMaxWidth(),
                        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.tertiaryContainer),
                    ) {
                        Column(modifier = Modifier.padding(16.dp)) {
                            Text(stringResource(R.string.t_locked_cell_3d93e364), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                            Spacer(modifier = Modifier.height(8.dp))
                            if (state.status.nrPCI.isNotBlank()) {
                                InfoRow("NR PCI", state.status.nrPCI)
                                InfoRow("NR EARFCN", state.status.nrEARFCN)
                                InfoRow("NR Band", state.status.nrBand)
                            }
                            if (state.status.ltePCI.isNotBlank()) {
                                InfoRow("LTE PCI", state.status.ltePCI)
                                InfoRow("LTE EARFCN", state.status.lteEARFCN)
                            }
                        }
                    }
                }

                // Lock controls
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(16.dp)) {
                        Text(stringResource(R.string.t_lock_to_cell_cd21b4c3), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        Spacer(modifier = Modifier.height(8.dp))

                        Text(stringResource(R.string.t_nr_5g_c5ad985a), style = MaterialTheme.typography.labelLarge)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(
                                value = state.nrPCI,
                                onValueChange = { viewModel.updateField("nrPCI", it) },
                                label = { Text(stringResource(R.string.t_pci_eb178d7c)) },
                                modifier = Modifier.weight(1f),
                                singleLine = true,
                            )
                            OutlinedTextField(
                                value = state.nrEARFCN,
                                onValueChange = { viewModel.updateField("nrEARFCN", it) },
                                label = { Text(stringResource(R.string.t_earfcn_c3e41ec8)) },
                                modifier = Modifier.weight(1f),
                                singleLine = true,
                            )
                            OutlinedTextField(
                                value = state.nrBand,
                                onValueChange = { viewModel.updateField("nrBand", it) },
                                label = { Text(stringResource(R.string.t_band_895f49cf)) },
                                modifier = Modifier.weight(1f),
                                singleLine = true,
                            )
                        }

                        Spacer(modifier = Modifier.height(8.dp))
                        Text(stringResource(R.string.t_lte_5e997a47), style = MaterialTheme.typography.labelLarge)
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            OutlinedTextField(
                                value = state.ltePCI,
                                onValueChange = { viewModel.updateField("ltePCI", it) },
                                label = { Text(stringResource(R.string.t_pci_eb178d7c)) },
                                modifier = Modifier.weight(1f),
                                singleLine = true,
                            )
                            OutlinedTextField(
                                value = state.lteEARFCN,
                                onValueChange = { viewModel.updateField("lteEARFCN", it) },
                                label = { Text(stringResource(R.string.t_earfcn_c3e41ec8)) },
                                modifier = Modifier.weight(1f),
                                singleLine = true,
                            )
                        }

                        Spacer(modifier = Modifier.height(12.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Button(
                                onClick = { viewModel.lockCell() },
                                enabled = !state.isLoading,
                                modifier = Modifier.weight(1f),
                            ) { Text(stringResource(R.string.t_lock_891ebccd)) }
                            OutlinedButton(
                                onClick = { viewModel.unlockCell() },
                                enabled = !state.isLoading && state.status.locked,
                                modifier = Modifier.weight(1f),
                                colors = ButtonDefaults.outlinedButtonColors(contentColor = MaterialTheme.colorScheme.error),
                            ) { Text(stringResource(R.string.t_unlock_1526a17e)) }
                        }
                    }
                }

                // Neighbor scan
                Card(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(16.dp)) {
                        Text(stringResource(R.string.t_neighbor_cells_66520b9d), style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold)
                        Spacer(modifier = Modifier.height(8.dp))
                        Button(
                            onClick = { viewModel.scanNeighbors() },
                            enabled = !state.isLoading,
                            modifier = Modifier.fillMaxWidth(),
                        ) { Text(stringResource(R.string.t_scan_neighbors_b86128b1)) }

                        if (state.neighbors.isNotEmpty()) {
                            Spacer(modifier = Modifier.height(8.dp))
                            state.neighbors.forEach { cell ->
                                Card(
                                    modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
                                    colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceVariant),
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth().padding(8.dp),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                    ) {
                                        Column {
                                            Text("PCI: ${cell.pci}  EARFCN: ${cell.earfcn}", fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                                            Text("Band: ${cell.band}  RSRP: ${cell.rsrp}", fontFamily = FontFamily.Monospace, style = MaterialTheme.typography.bodySmall)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun InfoRow(label: String, value: String) {
    Row(
        modifier = Modifier.fillMaxWidth().padding(vertical = 2.dp),
        horizontalArrangement = Arrangement.SpaceBetween,
    ) {
        Text(label, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        Text(value.ifBlank { "--" }, style = MaterialTheme.typography.bodyMedium, fontFamily = FontFamily.Monospace)
    }
}
