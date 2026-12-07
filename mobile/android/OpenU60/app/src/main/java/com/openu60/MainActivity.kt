package com.openu60

import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.hilt.navigation.compose.hiltViewModel
import com.openu60.feature.settings.SettingsViewModel
import com.openu60.navigation.AppNavigation
import com.openu60.ui.theme.fontFamilyFor
import com.openu60.ui.theme.withFont
import com.openu60.core.network.AuthManager
import dagger.hilt.android.AndroidEntryPoint
import javax.inject.Inject

@AndroidEntryPoint
class MainActivity : AppCompatActivity() {
    @Inject lateinit var authManager: AuthManager

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        applySavedLanguage(authManager.appLanguage)
        enableEdgeToEdge()
        if (authManager.rememberPassword && authManager.savedPassword.isNotBlank()) {
            lifecycleScope.launch {
                var wait = 1_000L
                repeat(5) {
                    if (authManager.autoLogin()) return@launch
                    delay(wait)
                    wait = (wait * 2).coerceAtMost(15_000L)
                }
            }
        }
        setContent {
            val settingsViewModel: SettingsViewModel = hiltViewModel()
            val darkMode by settingsViewModel.darkMode.collectAsState()
            val appFont by settingsViewModel.appFont.collectAsState()
            val useDark = darkMode ?: isSystemInDarkTheme()
            val typography = remember(appFont) { Typography().withFont(fontFamilyFor(appFont)) }

            MaterialTheme(
                colorScheme = if (useDark) darkColorScheme() else lightColorScheme(),
                typography = typography,
            ) {
                Surface(
                    modifier = Modifier.fillMaxSize(),
                    color = MaterialTheme.colorScheme.background,
                ) {
                    AppNavigation()
                }
            }
        }
    }
}

internal fun applySavedLanguage(code: String) {
    val locales = when (code) {
        "en" -> LocaleListCompat.forLanguageTags("en")
        "system" -> LocaleListCompat.getEmptyLocaleList()
        else -> LocaleListCompat.forLanguageTags("fa")
    }
    AppCompatDelegate.setApplicationLocales(locales)
}
