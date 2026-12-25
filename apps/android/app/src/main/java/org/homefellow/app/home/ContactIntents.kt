package org.homefellow.app.home

/**
 * Opens a contact link (a call, an email, a website, a map). False when this device can't (a tablet that can't call,
 * nothing to open it with), so the caller offers Copy instead, as the iPhone does.
 */
internal fun openContact(context: android.content.Context, uri: String): Boolean {
    if (uri.startsWith("tel:") &&
        !context.packageManager.hasSystemFeature(android.content.pm.PackageManager.FEATURE_TELEPHONY)
    ) {
        return false
    }
    return runCatching {
        context.startActivity(
            android.content.Intent(
                if (uri.startsWith("tel:")) android.content.Intent.ACTION_DIAL else android.content.Intent.ACTION_VIEW,
                android.net.Uri.parse(uri),
            ).addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    }.isSuccess
}

/** Copies [text] to the clipboard. */
internal fun copyText(context: android.content.Context, text: String) {
    val clip = context.getSystemService(android.content.Context.CLIPBOARD_SERVICE) as? android.content.ClipboardManager ?: return
    clip.setPrimaryClip(android.content.ClipData.newPlainText("Homefellow", text))
}
