package org.homefellow.app.ask

import java.io.File
import java.net.URLClassLoader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * A process WorkManager starts to resume Ask's model download runs [AskModelDownloadWorker] before any activity has
 * given `AssetLists` a context, so the model catalogue reads as empty there. Nothing about a missing or unknown model
 * may throw: once `AskModelDownloader`'s static initializer threw ("Missing expected model 'botpsy-0.8b'"), every
 * later touch in that process crashed the app with `NoClassDefFoundError` when it opened.
 */
class AskModelCatalogueTest {

    /** Loads the app's classes afresh, as a newly started process would, with the model catalogue reading empty. */
    private fun freshProcessWithEmptyCatalogue(): ClassLoader {
        val urls = System.getProperty("java.class.path")
            .split(File.pathSeparator)
            .filter { it.isNotBlank() }
            .map { File(it).toURI().toURL() }
            .toTypedArray()
        val loader = URLClassLoader(urls, ClassLoader.getSystemClassLoader().parent)
        val lists = Class.forName("org.homefellow.app.core.AssetLists", true, loader)
        val empty = Class.forName("org.homefellow.app.core.ModelCatalog", true, loader).getConstructor().newInstance()
        lists.getDeclaredField("cachedModels").apply { isAccessible = true }.set(null, empty)
        return loader
    }

    @Test
    fun downloaderStartsQuietlyBeforeTheCatalogueCanBeRead() {
        val loader = freshProcessWithEmptyCatalogue()
        // Touching the downloader runs its static initializer, as `AskModelDownloadWorker.doWork` does first.
        val downloader = Class.forName("org.homefellow.app.ask.AskModelDownloader", true, loader)
        val instance = downloader.getField("INSTANCE").get(null)
        val model = downloader.getMethod("getModel").invoke(instance)
        val stateFlow = Class.forName("kotlinx.coroutines.flow.StateFlow", true, loader)
        assertNull("no model is chosen until init can read the catalogue", stateFlow.getMethod("getValue").invoke(model))

        val companion = Class.forName("org.homefellow.app.ask.SmallModel", true, loader).getField("Companion").get(null)
        assertNull(companion.javaClass.getMethod("getLookups").invoke(companion))
        assertNull(
            companion.javaClass.getMethod("chosen", String::class.java, Long::class.java, Boolean::class.java)
                .invoke(companion, "botpsy-0.8b-q4_k_m-imat.gguf", 8_000_000_000L, true),
        )
    }

    @Test
    fun aSavedModelTheCatalogueNoLongerHasFallsBackToTheRecommendedOne() {
        val gb = 1_000_000_000L
        val compact4b = SmallModel.compact4b
        val baseline = SmallModel.lookups
        assertNotNull(compact4b)
        assertNotNull(baseline)
        // A stale choice (a retired model's file) quietly becomes the recommended model for this device's RAM.
        assertEquals(compact4b, SmallModel.chosen("retired-model.gguf", 8 * gb, is64Bit = true))
        assertEquals(compact4b, SmallModel.chosen(null, 8 * gb, is64Bit = true))
        // A choice that still fits is kept.
        assertEquals(SmallModel.standard, SmallModel.chosen(SmallModel.standard!!.file, 8 * gb, is64Bit = true))
        // A choice that no longer fits this device's memory falls back to what does.
        assertEquals(baseline, SmallModel.chosen(SmallModel.standard!!.file, 3 * gb, is64Bit = true))
        // A device nothing fits still gets the universal baseline model, never a crash (iOS `?? .lookups`).
        assertEquals(baseline, SmallModel.chosen("retired-model.gguf", 1 * gb, is64Bit = false))
    }
}
