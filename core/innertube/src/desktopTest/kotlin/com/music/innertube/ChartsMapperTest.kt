package com.music.innertube

import com.music.innertube.mappers.ChartsMapper
import com.music.innertube.models.ArtistItem
import com.music.innertube.models.PlaylistItem
import com.music.innertube.models.response.BrowseResponse
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Test

class ChartsMapperTest {
    private val json = Json { ignoreUnknownKeys = true; explicitNulls = false }
    private val thumbnail = """{"musicThumbnailRenderer":{"thumbnail":{"thumbnails":[{"url":"https://example.org/chart.jpg"}]}}}"""

    private fun shelf(title: String, content: String) = """{"musicCarouselShelfRenderer":{
        "header":{"musicCarouselShelfBasicHeaderRenderer":{"title":{"runs":[{"text":"$title"}]}}},
        "contents":[$content],"itemSize":"MUSIC_CAROUSEL_SHELF_ITEM_SIZE_SMALL"
    }}"""

    @Test
    fun `guest charts include chart playlists and ranked artists`() {
        val playlist = """{"musicTwoRowItemRenderer":{
            "title":{"runs":[{"text":"Daily Top Videos"}]},
            "thumbnailRenderer":$thumbnail,
            "navigationEndpoint":{"browseEndpoint":{"browseId":"VLPL-test","browseEndpointContextSupportedConfigs":{
                "browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_PLAYLIST"}
            }}}
        }}"""
        val artist = """{"musicResponsiveListItemRenderer":{
            "thumbnail":$thumbnail,
            "flexColumns":[
                {"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"Chart artist"}]}}},
                {"musicResponsiveListItemFlexColumnRenderer":{"text":{"runs":[{"text":"100 subscribers"}]}}}
            ],
            "navigationEndpoint":{"browseEndpoint":{"browseId":"UC-test","browseEndpointContextSupportedConfigs":{
                "browseEndpointContextMusicConfig":{"pageType":"MUSIC_PAGE_TYPE_ARTIST"}
            }}}
        }}"""
        val videos = shelf("Video charts", playlist)
        val artists = shelf("Top artists", artist)
        val response = json.decodeFromString<BrowseResponse>("""{"responseContext":{},"contents":{"singleColumnBrowseResultsRenderer":{
            "tabs":[{"tabRenderer":{"content":{"sectionListRenderer":{"contents":[$videos,$artists]}}}}]
        }}}""")
        val page = ChartsMapper.parseCharts(response)
        assertEquals(listOf("Video charts", "Top artists"), page.sections.map { it.title })
        assertEquals("PL-test", (page.sections[0].items.single() as PlaylistItem).id)
        assertEquals("UC-test", (page.sections[1].items.single() as ArtistItem).id)
    }
}
