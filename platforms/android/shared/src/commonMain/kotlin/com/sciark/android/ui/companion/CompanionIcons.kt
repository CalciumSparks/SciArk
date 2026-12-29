package com.sciark.android.ui.companion

import androidx.compose.ui.graphics.vector.ImageVector
import com.sciark.android.ui.theme.SciArkIcons

val CompanionSpace.icon: ImageVector
    get() = when (this) {
        CompanionSpace.DESK -> SciArkIcons.Compass
        CompanionSpace.DISCOVER -> SciArkIcons.Search
        CompanionSpace.READING -> SciArkIcons.Book
        CompanionSpace.SYNTHESIS -> SciArkIcons.Network
        CompanionSpace.DRAFT -> SciArkIcons.Pen
        CompanionSpace.REVIEW -> SciArkIcons.Review
        CompanionSpace.MODELS -> SciArkIcons.Sliders
    }
