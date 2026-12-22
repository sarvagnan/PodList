package app.podlist

import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsPropertyKey
import androidx.compose.ui.semantics.SemanticsPropertyReceiver
import androidx.compose.ui.semantics.semantics

internal val FlowSlotKey = SemanticsPropertyKey<String>("FlowSlot")
internal var SemanticsPropertyReceiver.flowSlot by FlowSlotKey
internal fun Modifier.flowSlot(slot: String): Modifier = semantics { flowSlot = slot }
