package PKG

import android.content.Intent
import android.content.pm.PackageManager
import org.json.JSONObject
import java.io.File

/**
 * Trying an app that was just built: Android's own installer puts it on the phone, which the
 * person confirms there, then it is opened and its screen is looked at.
 */
object PilotTrial {
    private fun version(pkg: String): Long = try {
        Pilot.app.packageManager.getPackageInfo(pkg, 0).lastUpdateTime
    } catch (e: PackageManager.NameNotFoundException) {
        0
    }

    /** Reads the file and hands it to the installer. */
    fun install(path: String): JSONObject {
        val file = File(path)
        val pm = Pilot.app.packageManager
        val info = pm.getPackageArchiveInfo(file.path, 0) ?: throw PilotFail("this file is no app Android can read")
        val pkg = info.packageName
        // An app of the same name from elsewhere, above all this one, is not to be replaced unseen.
        if (pkg == Pilot.app.packageName) throw PilotFail("this app has the package name of Aureo itself; give it one of its own")
        val before = version(pkg)
        val said = AureoFiles.run(Pilot.front(), "open", file.path, "application/vnd.android.package-archive")
        if (said.startsWith("-")) throw PilotFail(said.drop(1))
        return JSONObject().put("package", pkg).put("before", before)
    }

    fun state(pkg: String): JSONObject = JSONObject().put("at", version(pkg))

    /** Opens the app and takes a picture once it had time to draw. */
    fun open(pkg: String): JSONObject {
        val start = Pilot.app.packageManager.getLaunchIntentForPackage(pkg)
            ?: throw PilotFail("the app is installed, but has no screen to open")
        start.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)
        Pilot.app.startActivity(start)
        Thread.sleep(4500)
        val service = Pilot.needService()
        val shown = service.rootInActiveWindow?.packageName?.toString().orEmpty()
        val shot = PilotShot.take(1280)
        val words = try { PilotReader.words(4000).optString("text") } catch (e: Exception) { "" }
        return shot.put("shown", shown).put("words", words)
    }
}
