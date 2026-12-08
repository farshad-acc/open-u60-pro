package com.openu60.feature.router.esim

import com.openu60.R
import androidx.compose.ui.res.stringResource
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import androidx.compose.ui.window.SecureFlagPolicy
import com.google.mlkit.vision.barcode.BarcodeScanning
import com.google.mlkit.vision.barcode.BarcodeScannerOptions
import com.google.mlkit.vision.barcode.common.Barcode
import com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions
import com.google.mlkit.vision.codescanner.GmsBarcodeScanning
import com.google.mlkit.vision.common.InputImage
import com.openu60.core.model.RouterESimConnectionPhase
import com.openu60.core.model.RouterESimActivationCode
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RouterESimAddScreen(viewModel: RouterESimViewModel, onClose: () -> Unit) {
    val state by viewModel.state.collectAsState()
    val context = LocalContext.current
    val haptic = LocalHapticFeedback.current
    val scope = rememberCoroutineScope()
    // Secrets intentionally use remember, never rememberSaveable or SavedStateHandle.
    var code by remember { mutableStateOf("") }
    var confirmationCode by remember { mutableStateOf("") }
    var manual by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    var reading by remember { mutableStateOf(false) }
    var alive by remember { mutableStateOf(true) }
    val parsed = remember(code) { RouterESimActivationCode.parse(code) }
    val accept: (String) -> Unit = { value ->
        val result = RouterESimActivationCode.parse(value)
        if (result == null) error = RouterESimActivationCode.INVALID_MESSAGE
        else {
            code = result.value; confirmationCode = ""; manual = true; error = null
            haptic.performHapticFeedback(HapticFeedbackType.LongPress)
        }
    }
    val close = { code = ""; confirmationCode = ""; onClose() }
    DisposableEffect(Unit) {
        onDispose { alive = false; code = ""; confirmationCode = "" }
    }
    LaunchedEffect(state.download.state) {
        if (state.download.state == "done") { code = ""; confirmationCode = "" }
        if (state.download.state == "cancelled") viewModel.resetDownloadResult()
    }
    val photoPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        if (uri != null) {
            reading = true
            scope.launch {
                try {
                    val image = withContext(Dispatchers.IO) { InputImage.fromFilePath(context, uri) }
                    val scanner = BarcodeScanning.getClient(BarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).build())
                    scanner.process(image).addOnSuccessListener { barcodes ->
                        if (alive) {
                            val valid = barcodes.mapNotNull { it.rawValue }.filter { RouterESimActivationCode.parse(it) != null }.distinct()
                            if (valid.size == 1) accept(valid.first())
                            else error = if (valid.isEmpty()) RouterESimActivationCode.INVALID_MESSAGE else "Choose a photo with one eSIM QR code."
                        }
                    }.addOnFailureListener { if (alive) error = "Couldn’t read this photo. Choose another image or enter the code manually." }
                        .addOnCompleteListener { scanner.close(); if (alive) reading = false }
                } catch (_: Exception) { if (alive) { error = "Couldn’t read this photo. Choose another image or enter the code manually."; reading = false } }
            }
        }
    }
    val scan = {
        reading = true
        val scanner = GmsBarcodeScanning.getClient(context, GmsBarcodeScannerOptions.Builder().setBarcodeFormats(Barcode.FORMAT_QR_CODE).enableAutoZoom().build())
        scanner.startScan().addOnSuccessListener { if (alive) accept(it.rawValue.orEmpty()) }
            .addOnFailureListener { if (alive) error = "Couldn’t open the scanner. Try again, choose a photo, or enter the code manually." }
            .addOnCompleteListener { if (alive) reading = false }
        Unit
    }

    Dialog(onDismissRequest = close, properties = DialogProperties(usePlatformDefaultWidth = false, securePolicy = SecureFlagPolicy.SecureOn)) {
        Scaffold(topBar = {
            TopAppBar(title = { Text(stringResource(R.string.t_add_esim_1933e3cb)) }, actions = { TextButton(onClick = close) { Text(if (state.download.isBusy) "Close" else "Done") } })
        }) { padding ->
            Column(Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(20.dp)) {
                if (state.download.state !in setOf("idle", "cancelled") || state.operationInFlight) {
                    DownloadContent(state, viewModel, { viewModel.resetDownloadResult(); manual = true }, close)
                } else {
                    Icon(Icons.Default.QrCodeScanner, null, Modifier.size(40.dp), tint = MaterialTheme.colorScheme.primary)
                    Text(stringResource(R.string.t_add_a_profile_to_your_ro_a7f193a8), style = MaterialTheme.typography.headlineSmall)
                    Text(stringResource(R.string.t_use_the_esim_qr_code_fro_d6943979), color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (state.connectionPhase == RouterESimConnectionPhase.DISCONNECTED || state.connectionPhase == RouterESimConnectionPhase.WAITING) {
                        Surface(color = MaterialTheme.colorScheme.tertiaryContainer.copy(alpha = 0.35f), shape = RoundedCornerShape(12.dp)) {
                            Text(stringResource(R.string.t_your_router_has_no_mobil_b8096a92), Modifier.padding(14.dp), style = MaterialTheme.typography.bodyMedium)
                        }
                    }
                    Card(Modifier.fillMaxWidth()) {
                        Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            Button(onClick = scan, enabled = !reading, modifier = Modifier.fillMaxWidth()) { Icon(Icons.Default.CameraAlt, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.t_scan_qr_code_e7d8c306)) }
                            OutlinedButton(onClick = { photoPicker.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly)) }, enabled = !reading, modifier = Modifier.fillMaxWidth()) {
                                Icon(Icons.Default.Photo, null); Spacer(Modifier.width(8.dp)); Text(if (reading) "Reading…" else "Choose QR from Photos")
                            }
                            TextButton(onClick = { manual = true }, modifier = Modifier.fillMaxWidth()) { Icon(Icons.Default.Keyboard, null); Spacer(Modifier.width(8.dp)); Text(stringResource(R.string.t_enter_code_manually_988cc2a1)) }
                        }
                    }
                    if (manual || code.isNotEmpty()) {
                        Card(Modifier.fillMaxWidth()) {
                            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                                Text(stringResource(R.string.t_activation_code_e0a37243), style = MaterialTheme.typography.titleSmall)
                                OutlinedTextField(code, { code = it; confirmationCode = ""; error = null }, label = { Text("LPA:1$…") }, modifier = Modifier.fillMaxWidth(),
                                    visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, autoCorrectEnabled = false, keyboardType = KeyboardType.Password))
                                parsed?.let { Text("Code ready · From ${it.server}", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.primary) }
                                if (parsed?.needsConfirmationCode == true) {
                                    OutlinedTextField(confirmationCode, { confirmationCode = it }, label = { Text(stringResource(R.string.t_operator_confirmation_co_9ea3cfbb)) }, modifier = Modifier.fillMaxWidth(),
                                        visualTransformation = PasswordVisualTransformation(), keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = KeyboardType.Password),
                                        supportingText = { Text(stringResource(R.string.t_the_separate_code_suppli_25861288)) })
                                }
                                Button(onClick = {
                                    if (parsed == null) error = RouterESimActivationCode.INVALID_MESSAGE
                                    else if (parsed.needsConfirmationCode && !RouterESimActivationCode.validConfirmationCode(confirmationCode)) error = "Enter the confirmation code from your operator (up to 64 characters)."
                                    else viewModel.startDownload(parsed.value, confirmationCode)
                                }, enabled = code.isNotBlank() && !state.blocksSwitching && !reading) { Text(stringResource(R.string.t_read_profile_details_f4563de6)) }
                            }
                        }
                    }
                    error?.let { Text(it, color = MaterialTheme.colorScheme.error) }
                    state.downloadNote?.let { note ->
                        Card(Modifier.fillMaxWidth()) {
                            Column(Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                Text(stringResource(R.string.t_can_t_start_this_downloa_35352b3b), style = MaterialTheme.typography.titleSmall)
                                Text(note, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
                                if (note.contains("agent password required", true)) Text(stringResource(R.string.t_set_the_router_agent_pas_1e14bacf), style = MaterialTheme.typography.bodySmall)
                            }
                        }
                    }
                    Text(stringResource(R.string.t_your_router_needs_intern_84d91298), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    Text(stringResource(R.string.t_your_activation_code_is__34705d5a), style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

@Composable
private fun DownloadContent(state: RouterESimState, viewModel: RouterESimViewModel, retry: () -> Unit, close: () -> Unit) {
    val download = state.download
    Card(Modifier.fillMaxWidth()) {
        Column(Modifier.padding(20.dp), verticalArrangement = Arrangement.spacedBy(18.dp)) {
            if (download.state in setOf("running", "cancelling") || state.operationInFlight) CircularProgressIndicator(Modifier.size(32.dp))
            else Icon(if (download.state == "confirm") Icons.Default.SimCard else if (download.state == "done") Icons.Default.CheckCircle else Icons.Default.ErrorOutline, null, Modifier.size(40.dp), tint = MaterialTheme.colorScheme.primary)
            Text(download.progressText, style = MaterialTheme.typography.titleLarge, modifier = Modifier.semantics { liveRegion = LiveRegionMode.Polite })
            when (download.state) {
                "confirm" -> {
                    Text("Install ${download.displayName}?", style = MaterialTheme.typography.titleMedium)
                    download.name?.takeIf { it != download.displayName }?.let { Text(it) }
                    Text(stringResource(R.string.t_the_profile_will_be_inst_f765a05f))
                    Button(onClick = viewModel::confirmDownload, enabled = !state.operationInFlight) { Text(stringResource(R.string.t_install_profile_55f6d430)) }
                }
                "done" -> {
                    Text(stringResource(R.string.t_added_to_your_router_you_56e3262e))
                    val profile = state.profiles.firstOrNull { it.iccid == download.iccid }
                    if (profile?.canEnable == true) {
                        Button(onClick = { viewModel.requestSwitch(profile); close() }, enabled = !state.blocksSwitching) { Text(stringResource(R.string.t_switch_to_it_now_7bbf9880)) }
                    } else TextButton(onClick = viewModel::refresh, enabled = !state.blocksSwitching) { Text(stringResource(R.string.t_refresh_profiles_18a1b37c)) }
                    OutlinedButton(onClick = close) { Text(stringResource(R.string.t_later_56e2f5d3)) }
                }
                "failed" -> {
                    Text(download.error ?: "The operator couldn’t add this profile.", color = MaterialTheme.colorScheme.error)
                    Button(onClick = retry) { Text(stringResource(R.string.t_try_again_042c862e)) }
                }
                else -> Text(if (download.step == "es10b_load_bound_profile_package") "Keep the router powered on. Installation can’t be cancelled at this stage." else "Keep your router connected to the internet. You can close this screen and return to check progress.")
            }
            state.downloadNote?.let {
                Text(it, color = MaterialTheme.colorScheme.error)
                TextButton(onClick = viewModel::retryDownloadStatus, enabled = !state.operationInFlight) { Text(stringResource(R.string.t_check_status_07adf97a)) }
            }
            if (download.canCancel) OutlinedButton(onClick = viewModel::cancelDownload, enabled = !state.operationInFlight) { Text(stringResource(R.string.t_cancel_download_67bb11d0), color = MaterialTheme.colorScheme.error) }
        }
    }
}

