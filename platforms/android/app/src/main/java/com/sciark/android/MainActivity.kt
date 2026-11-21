package com.sciark.android

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import com.sciark.android.ui.AppViewModel
import com.sciark.android.ui.SciArkApp
import com.sciark.android.ui.theme.SciArkTheme

class MainActivity : ComponentActivity() {
    private val viewModel: AppViewModel by viewModels()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            SciArkTheme {
                SciArkApp(viewModel)
            }
        }
    }
}
