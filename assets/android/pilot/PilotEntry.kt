package PKG

import android.app.Activity
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService

/** The assistant button and the tile's way in: wakes the pilot and is gone at once. */
class PilotAssist : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        try {
            val routine = intent?.data?.takeIf { it.host == "routine" }?.lastPathSegment
            if (routine == null) Pilot.wake(this) else PilotRoutines.tapped(this, routine)
        } catch (e: Throwable) {
        }
        finish()
    }
}

/** The Quick Settings tile: the same as a tap on the bubble. */
class PilotTile : TileService() {
    override fun onStartListening() {
        val tile = qsTile ?: return
        tile.state = Tile.STATE_INACTIVE
        tile.updateTile()
    }

    override fun onClick() {
        try {
            if (isLocked) unlockAndRun { open() } else open()
        } catch (e: Throwable) {
        }
    }

    // Going through an activity is what closes the panel on every Android version.
    @Suppress("DEPRECATION")
    private fun open() {
        val intent = Intent(this, PilotAssist::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 42, intent, PendingIntent.FLAG_IMMUTABLE))
        } else {
            startActivityAndCollapse(intent)
        }
    }
}
