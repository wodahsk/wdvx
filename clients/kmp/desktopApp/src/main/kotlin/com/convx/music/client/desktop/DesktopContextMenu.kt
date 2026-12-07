package com.convx.music.client.desktop

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.input.pointer.onPointerEvent
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import dev.nucleusframework.macoscompose.components.DropdownMenuItem
import kotlin.math.roundToInt

internal data class DesktopContextAction(val label: String, val enabled: Boolean = true, val run: () -> Unit)

internal class DesktopContextMenu {
    data class Selection(val anchor: Offset, val actions: List<DesktopContextAction>)

    var selection by mutableStateOf<Selection?>(null)
        private set
    var pointer = Offset.Zero
    var position = IntOffset.Zero

    fun show(actions: List<DesktopContextAction>) { selection = Selection(pointer, actions) }
    fun dismiss() { selection = null }
}

internal val LocalDesktopContextMenu = staticCompositionLocalOf<DesktopContextMenu> { error("Missing desktop context menu") }

@OptIn(ExperimentalComposeUiApi::class)
@Composable
internal fun DesktopContextMenuHost(content: @Composable () -> Unit) {
    val menu = remember { DesktopContextMenu() }
    val focus = remember { FocusRequester() }
    var size by remember { mutableStateOf(IntSize.Zero) }
    CompositionLocalProvider(LocalDesktopContextMenu provides menu) {
        // The menu stays inside the scene so an outside press still reaches the next card.
        BoxWithConstraints(Modifier.fillMaxSize().onPointerEvent(PointerEventType.Press, PointerEventPass.Initial) { event ->
            menu.pointer = event.changes.first().position
            val position = menu.position
            if (menu.pointer.x < position.x || menu.pointer.x >= position.x + size.width ||
                menu.pointer.y < position.y || menu.pointer.y >= position.y + size.height) menu.dismiss()
        }.onPreviewKeyEvent {
            if (menu.selection != null && it.key == Key.Escape && it.type == KeyEventType.KeyDown) {
                menu.dismiss()
                true
            } else false
        }) {
            content()
            menu.selection?.let { selection ->
                val available = constraints
                val palette = desktopPalette()
                val shape = RoundedCornerShape(10.dp)
                LaunchedEffect(selection) { focus.requestFocus() }
                Column(Modifier.offset {
                    IntOffset(
                        selection.anchor.x.roundToInt().coerceIn(0, (available.maxWidth - size.width).coerceAtLeast(0)),
                        selection.anchor.y.roundToInt().coerceIn(0, (available.maxHeight - size.height).coerceAtLeast(0)),
                    ).also { menu.position = it }
                }.onSizeChanged { size = it }.width(208.dp).heightIn(max = maxHeight)
                    .shadow(12.dp, shape).clip(shape).background(palette.surface)
                    .border(.5.dp, palette.separator, shape).focusRequester(focus).focusable()
                    .verticalScroll(rememberScrollState()).padding(4.dp)) {
                    selection.actions.forEach { action ->
                        DropdownMenuItem(enabled = action.enabled, onClick = {
                            menu.dismiss()
                            action.run()
                        }) { Text(action.label) }
                    }
                }
            }
        }
    }
}
