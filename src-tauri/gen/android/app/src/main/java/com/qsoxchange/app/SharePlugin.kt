package com.qsoxchange.app

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.net.Uri
import androidx.core.content.FileProvider
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.io.File

@InvokeArg
class ShareArgs {
  lateinit var paths: Array<String>
  var title: String? = null
}

/** Files handed to another app through Android's share sheet: email, Drive, the POTA site in a browser. The files are
 * in the app's cache, which the FileProvider in the manifest serves (res/xml/file_paths.xml). */
@TauriPlugin
class SharePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun share(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(ShareArgs::class.java)
      val authority = "${activity.packageName}.fileprovider"
      val uris = ArrayList(args.paths.map { FileProvider.getUriForFile(activity, authority, File(it)) })
      if (uris.isEmpty()) return invoke.reject("No files to share")
      val intent = if (uris.size == 1) {
        Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0])
      } else {
        Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
      }
      intent.type = "text/plain"
      args.title?.let { intent.putExtra(Intent.EXTRA_SUBJECT, it) }
      // Every file readable by the app chosen: the grant covers what's in the clip, not only the first stream.
      val clip = ClipData.newUri(activity.contentResolver, args.title ?: "QSOXchange", uris[0])
      uris.drop(1).forEach { clip.addItem(ClipData.Item(it)) }
      intent.clipData = clip
      intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      activity.startActivity(Intent.createChooser(intent, args.title))
      invoke.resolve()
    } catch (ex: Exception) {
      invoke.reject(ex.message)
    }
  }
}
