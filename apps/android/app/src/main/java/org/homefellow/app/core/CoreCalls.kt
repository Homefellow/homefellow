package org.homefellow.app.core


/**
 * `set_node_settings`'s fields: [device], and a `change` holding only what's set (the core refuses a field it
 * doesn't know). [node] says the device is the household's always-on home hub; each `write*` lets it write that kind.
 */
fun nodeSettingsFields(
    device: String,
    node: Boolean? = null,
    writeLists: Boolean? = null,
    writeCalendars: Boolean? = null,
    writeTodos: Boolean? = null,
    writeHome: Boolean? = null,
): Map<String, Any?> = mapOf(
    "device" to device,
    "change" to buildMap {
        node?.let { put("node", it) }
        writeLists?.let { put("write_lists", it) }
        writeCalendars?.let { put("write_calendars", it) }
        writeTodos?.let { put("write_todos", it) }
        writeHome?.let { put("write_home", it) }
    },
)

/** A single save and undo. Omitted values stay unchanged. Null explicitly clears a value. */
internal data class EntityPageEdit(
    val revision: String,
    val change: Map<String, Any?> = emptyMap(),
    val details: Map<String, Any?> = emptyMap(),
    val changeColour: Boolean = false,
    val colour: String? = null,
    val addNames: List<String> = emptyList(),
    val removeNames: List<String> = emptyList(),
    val custom: Map<String, String?>? = null,
) {
    fun fields(): Map<String, Any?> = buildMap {
        put("revision", revision)
        put("change", change.toMap())
        put("details", details.toMap())
        if (changeColour) put("colour", colour)
        put("add_names", addNames.toList())
        put("remove_names", removeNames.toList())
        custom?.let { put("custom", it.toMap()) }
    }
}

/** A missing local copy is a known state. A different file or a malformed answer cannot supply its path. */
internal fun filePathRequest(file: String) = CoreRead(CoreOperation.FilePath, mapOf("file" to file)) { reply ->
    if (reply.textField("file") != file) unreadable("file")
    if (!reply.has("path")) unreadable("path")
    if (reply.isNull("path")) null else reply.textField("path")
}

suspend fun Core.filePath(file: String): String? = read(filePathRequest(file))

// Diagnostic fields have a separate allowlist in the core.
suspend fun Core.askLogNote(note: Map<String, Any?>, modelsFolder: String): Boolean = perform(
    CoreEffect(CoreOperation.AskLogNote, mapOf("note" to note, "models_folder" to modelsFolder)) { it.flagField("kept") },
)
