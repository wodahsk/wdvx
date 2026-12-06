package com.convx.music.client.desktop

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import dev.nucleusframework.macoscompose.components.SegmentedControl
import java.util.Locale

internal fun LazyListScope.listeningChartItems(
    stats: DesktopListeningStats,
    period: DesktopListeningPeriod,
    selectPeriod: (DesktopListeningPeriod) -> Unit,
    category: Int,
    select: (Int) -> Unit,
) {
    item(key = "chart-overview") {
        Column(Modifier.padding(vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            Text("Listening on this device", fontSize = 20.sp, fontWeight = FontWeight.Bold)
            SegmentedControl(
                options = DesktopListeningPeriod.entries.map { it.label },
                selectedIndex = period.ordinal,
                onSelectedIndexChange = { selectPeriod(DesktopListeningPeriod.entries[it]) },
            )
            FlowRow(horizontalArrangement = Arrangement.spacedBy(26.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                ChartTotal("Plays", stats.plays.toString())
                ChartTotal("Time listened", listeningDuration(stats.listenedMillis))
                ChartTotal("Songs played", stats.songs.size.toString())
                ChartTotal("Artists listened to", stats.artists.size.toString())
                ChartTotal("Albums listened to", stats.albums.size.toString())
            }
            SegmentedControl(listOf("Songs", "Artists", "Albums"), category, select)
        }
    }
    val rows = when (category) {
        1 -> stats.artists
        2 -> stats.albums
        else -> stats.songs
    }
    if (rows.isEmpty()) item(key = "empty-chart") {
        Text(if (stats.songs.isEmpty()) "Play music from your folders or downloads to start your charts."
            else "No listening data with this metadata yet.", color = DesktopMuted, fontSize = 14.sp)
    }
    itemsIndexed(rows, key = { _, row -> row.key }) { index, row ->
        Row(Modifier.fillMaxWidth().padding(vertical = 10.dp), verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Text("${index + 1}", Modifier.width(36.dp), color = DesktopMuted, fontSize = 13.sp)
            Column(Modifier.weight(1f)) {
                Text(row.title, maxLines = 1, overflow = TextOverflow.Ellipsis, fontWeight = FontWeight.Medium)
                if (row.subtitle.isNotEmpty()) Text(row.subtitle, color = DesktopMuted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Text("${row.plays} ${if (row.plays == 1L) "play" else "plays"} · ${listeningDuration(row.listenedMillis)}",
                color = DesktopMuted, fontSize = 13.sp)
        }
    }
}

@Composable
private fun ChartTotal(label: String, value: String) {
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(value, fontSize = 21.sp, fontWeight = FontWeight.SemiBold)
        Text(label, color = DesktopMuted, fontSize = 13.sp)
    }
}

internal fun listeningDuration(millis: Long): String = String.format(Locale.getDefault(), "%.1f min", millis / 60_000.0)
