package org.homefellow.app.photos

import org.homefellow.app.core.ClientLimits
import org.homefellow.app.core.CoreRead
import java.time.LocalDate
import org.homefellow.app.core.CoreOperation
import org.homefellow.app.core.CoreRefusal
import org.homefellow.app.core.RefusalCode
import org.homefellow.app.core.jsonObjects
import org.homefellow.app.core.nonBlankString
import org.homefellow.app.core.optIntOrNull
import org.homefellow.app.core.refusalCode
import org.homefellow.app.core.stringList
import org.homefellow.app.hub.HomeHub
import org.json.JSONObject

/**
 * The home hub's photo library (docs/ffi.md, "Home hub photos"): its albums, an album's photos, a photo at a size, the
 * people it knows by face, and a search of it by people, year, favorites and words, a page at a time.
 * Every request is signed and every answer opened in Rust, so nothing here holds a key; each is a read, changing
 * nothing in the household. A photo's bytes are written by the core to the file named, never sent as JSON.
 */

/** The sizes the hub gives a photo at. */
enum class HubPhotoSize(val wire: String) {
    Thumb("thumb"),
    Display("display"),
    Original("original"),
}

/** One of the hub's albums. */
data class HubPhotoAlbum(val id: String, val name: String, val assetCount: Long, val feedUrl: String)

/** A photo in the hub's library. [sourceRef] (`immich:<id>`) is the `ref_key` a pick of it is saved with. */
data class HubPhoto(
    val assetId: String,
    val sourceRef: String,
    val takenAt: String? = null,
    val width: Int? = null,
    val height: Int? = null,
    val entityIds: List<String> = emptyList(),
    val albumIds: List<String> = emptyList(),
    val thumbUrl: String = "",
    val displayUrl: String = "",
    val originalUrl: String = "",
    /** Starred in the home library; false when the hub doesn't say (an older hub's feed). */
    val isFavorite: Boolean = false,
) {
    /** The day it was taken (`2026-07-04`), as a pick keeps it; null when the hub doesn't say. */
    val takenOn: String?
        get() = takenAt?.take(10)?.let { day -> runCatching { LocalDate.parse(day).toString() }.getOrNull() }
}

/**
 * Someone the home library knows by face: "Nora". [id] is the library's own (a search's `people` takes it); [entityId]
 * their page in the household, when the library's person is one of the family.
 */
data class HubPhotoPerson(val id: String, val name: String, val entityId: String? = null, val isFavorite: Boolean = false)

/** `hub_photo_people`'s reply: the people, and whether the whole library can be searched, by words too. */
data class HubPhotoPeopleReply(val people: List<HubPhotoPerson>, val librarySearchEnabled: Boolean = false)

/**
 * A search of the home library (`hub_photo_search`): the photos with all of [people] in them, from [year] (four digits),
 * starred, matching [query] ("snow", "beach"), in one album. Anything empty narrows nothing; only what's set is sent.
 */
data class HubPhotoSearchQuery(
    val people: List<String> = emptyList(),
    val year: String? = null,
    val favorites: Boolean = false,
    val query: String? = null,
    val albumId: String? = null,
    val page: Int = 1,
    val limit: Int = ClientLimits.DEFAULT_HUB_PHOTO_SEARCH_LIMIT,
) {
    /** Something narrows it beyond an album. */
    val isFiltered: Boolean get() = people.any { it.isNotBlank() } || year.given() != null || favorites || query.given() != null

    /** The command's fields beside the hub's own: what's set, trimmed, within the hub's limits. */
    fun toArgs(): Map<String, Any?> = buildMap {
        put("page", page.coerceAtLeast(1))
        put("limit", limit.coerceIn(1, MAX_LIMIT))
        val named = people.mapNotNull { it.given() }.distinct().take(MAX_PEOPLE)
        if (named.isNotEmpty()) put("people", named)
        year.given()?.let { put("year", it) }
        if (favorites) put("favorites", true)
        query.given()?.let { words ->
            // Count Unicode code points just as the core does. Never split a surrogate pair.
            val count = words.codePointCount(0, words.length).coerceAtMost(MAX_QUERY)
            words.substring(0, words.offsetByCodePoints(0, count)).given()?.let { put("query", it) }
        }
        albumId.given()?.let { put("album_id", it) }
    }

    companion object {
        /** The most people one search names. */
        const val MAX_PEOPLE = ClientLimits.MAX_HUB_PHOTO_SEARCH_PEOPLE

        /** The longest words a search sends, in characters. */
        const val MAX_QUERY = ClientLimits.MAX_HUB_PHOTO_SEARCH_QUERY

        /** The most photos one page holds. */
        const val MAX_LIMIT = ClientLimits.MAX_HUB_PHOTO_SEARCH_LIMIT
    }
}

/** A page of a search's photos, newest first, and whether there are more. */
data class HubPhotoSearchReply(
    val assets: List<HubPhoto>,
    val page: Int = 1,
    val hasMore: Boolean = false,
    val librarySearchEnabled: Boolean = false,
)

/** An album's photos (or every album's, [album] null), newest first. */
data class HubPhotoFeed(val album: String?, val assets: List<HubPhoto>)

/** A photo the core wrote: where, what kind of image, and how big. */
data class HubPhotoSaved(val path: String, val contentType: String, val bytes: Long)

/** Pure parsers for the hub's replies. */
object HubPhotosJson {
    fun album(o: JSONObject): HubPhotoAlbum = HubPhotoAlbum(
        id = o.getString("id"),
        name = o.optString("name"),
        assetCount = o.optLong("asset_count", 0L),
        feedUrl = o.optString("feed_url"),
    )

    fun photo(o: JSONObject): HubPhoto = HubPhoto(
        assetId = o.getString("asset_id"),
        sourceRef = o.nonBlankString("source_ref") ?: "immich:${o.getString("asset_id")}",
        takenAt = o.nonBlankString("taken_at"),
        width = o.optIntOrNull("width"),
        height = o.optIntOrNull("height"),
        entityIds = o.optJSONArray("entity_ids")?.stringList().orEmpty(),
        albumIds = o.optJSONArray("album_ids")?.stringList().orEmpty(),
        thumbUrl = o.optString("thumb_url"),
        displayUrl = o.optString("display_url"),
        originalUrl = o.optString("original_url"),
        isFavorite = o.optBoolean("is_favorite", false),
    )

    fun person(o: JSONObject): HubPhotoPerson = HubPhotoPerson(
        id = o.getString("id"),
        name = o.nonBlankString("name").orEmpty(),
        entityId = o.nonBlankString("entity_id"),
        isFavorite = o.optBoolean("is_favorite", false),
    )

    /** `hub_photo_people`'s reply. */
    fun people(reply: JSONObject): HubPhotoPeopleReply = HubPhotoPeopleReply(
        people = reply.optJSONArray("people")?.jsonObjects().orEmpty().map(::person),
        librarySearchEnabled = reply.optBoolean("library_search_enabled", false),
    )

    /** `hub_photo_search`'s reply. */
    fun search(reply: JSONObject): HubPhotoSearchReply = HubPhotoSearchReply(
        assets = reply.optJSONArray("assets")?.jsonObjects().orEmpty().map(::photo),
        page = reply.optInt("page", 1),
        hasMore = reply.optBoolean("has_more", false),
        librarySearchEnabled = reply.optBoolean("library_search_enabled", false),
    )

    /** `hub_photo_albums`'s reply. */
    fun albums(reply: JSONObject): List<HubPhotoAlbum> = reply.optJSONArray("albums")?.jsonObjects().orEmpty().map(::album)

    /** `hub_photo_feed`'s reply. */
    fun feed(reply: JSONObject): HubPhotoFeed = HubPhotoFeed(
        album = reply.nonBlankString("album"),
        assets = reply.optJSONArray("assets")?.jsonObjects().orEmpty().map(::photo),
    )

    /** `hub_photo_asset`'s reply. */
    fun saved(reply: JSONObject): HubPhotoSaved = HubPhotoSaved(
        path = reply.optString("path"),
        contentType = reply.nonBlankString("content_type") ?: "image/jpeg",
        bytes = reply.optLong("bytes", 0L),
    )
}

/** The home hub's photo commands, typed, for one hub at its address. Reads all: no command id. */
class HubPhotosCalls internal constructor(private val door: PhotosDoor, private val hubUrl: String, private val hubDevice: String) {
    internal constructor(door: PhotosDoor, hub: HomeHub) : this(door, hub.address.orEmpty(), hub.device)

    /** An album may reuse an asset identifier on another hub. Never share a local file across owners. */
    internal fun cacheName(assetId: String, size: HubPhotoSize): String {
        val id = org.json.JSONArray(listOf(door.accessRevision, hubDevice, assetId)).toString().toByteArray()
        val key = java.security.MessageDigest.getInstance("SHA-256").digest(id)
        return java.math.BigInteger(1, key).toString(16).padStart(64, '0') + "-" + size.wire
    }

    /** `hub_photo_albums`. */
    suspend fun albums(): List<HubPhotoAlbum> = door.read(CoreRead(CoreOperation.HubPhotoAlbums, albumsArgs(), HubPhotosJson::albums))

    /** `hub_photo_feed`: [albumId]'s photos, or every album's when null. */
    suspend fun feed(albumId: String? = null): HubPhotoFeed = door.read(CoreRead(CoreOperation.HubPhotoFeed, feedArgs(albumId), HubPhotosJson::feed))

    /** `hub_photo_asset`: the photo at [size], written by the core to [path]. */
    suspend fun asset(assetId: String, size: HubPhotoSize, path: String): HubPhotoSaved =
        door.read(CoreRead(CoreOperation.HubPhotoAsset, assetArgs(assetId, size, path), HubPhotosJson::saved))

    /** `hub_photo_people`: the people the library knows by face, and whether it can be searched whole. */
    suspend fun people(): HubPhotoPeopleReply = door.read(CoreRead(CoreOperation.HubPhotoPeople, peopleArgs(), HubPhotosJson::people))

    /** `hub_photo_search`: a page of the photos matching [query], newest first. */
    suspend fun search(query: HubPhotoSearchQuery): HubPhotoSearchReply =
        door.read(CoreRead(CoreOperation.HubPhotoSearch, searchArgs(query), HubPhotosJson::search))

    fun albumsArgs(): Map<String, Any?> = mapOf("hub_url" to hubUrl, "hub_device_id" to hubDevice)

    fun peopleArgs(): Map<String, Any?> = albumsArgs()

    fun searchArgs(query: HubPhotoSearchQuery): Map<String, Any?> = buildMap {
        putAll(albumsArgs())
        putAll(query.toArgs())
    }

    fun feedArgs(albumId: String?): Map<String, Any?> = buildMap {
        putAll(albumsArgs())
        albumId.given()?.let { put("album_id", it) }
    }

    fun assetArgs(assetId: String, size: HubPhotoSize, path: String): Map<String, Any?> = buildMap {
        putAll(albumsArgs())
        put("asset_id", assetId)
        put("size", size.wire)
        put("path", path)
    }

    companion object {
        /** The hub didn't answer: an ordinary wait (it's at home, this phone isn't), never said in red. */
        fun isUnreachable(e: CoreRefusal): Boolean =
            e.refusalCode == RefusalCode.NoAnswer || e.refusalCode == RefusalCode.Offline
    }
}
