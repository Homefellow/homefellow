package org.homefellow.app.home

import org.homefellow.app.settings.DeviceRequests
import org.homefellow.app.core.read
import java.time.LocalDate
import org.homefellow.app.core.Core

internal suspend fun Core.hasActiveDevice(person: String): Boolean =
    read(DeviceRequests.devices).any { it.person == person && it.isActive }

internal suspend fun Core.goneReasons(type: HomeEntityType) =
    HomeDetailRules.orderedReasons(read(HomeReads.goneReasons(type)))

internal suspend fun Core.editorChoices(detail: String): List<Pair<String, String>> =
    read(HomeReads.choices(detail)).map { it.id to HomeWords.word(it.id, it.label) }

internal suspend fun Core.provenance(
    entity: String, type: HomeEntityType, detail: HomeDetail?, custom: String?, today: LocalDate,
): String? {
    val (table, column) = HomeDetailRules.whoSetLine(detail, custom, type) ?: return null
    val set = read(HomeReads.setBy(table, entity, column)) ?: return null
    return HomeWords.setBy(set.how, set.name, set.on, today)
}

internal data class PageColour(val word: String?, val picked: Boolean)

internal suspend fun Core.pageColour(entity: String): PageColour {
    val palette = read(HomeReads.colours)
    return PageColour(palette.words[entity], entity in palette.picked)
}
