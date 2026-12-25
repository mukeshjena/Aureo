package PKG

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.View
import android.widget.RemoteViews
import com.aureo.ai.R

/** The message box of the app on the home screen. It never changes by itself. */
class ReachWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        ids.forEach { draw(context, manager, it) }
    }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) {
        draw(context, manager, id)
    }

    private fun draw(context: Context, manager: AppWidgetManager, id: Int) {
        val views = RemoteViews(context.packageName, R.layout.reach_widget)
        // The largest height is the one with the phone held upright.
        val high = manager.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT)
        views.setViewVisibility(R.id.reach_row, if (high >= 116) View.VISIBLE else View.GONE)
        views.setOnClickPendingIntent(R.id.reach_box, door(context, "new"))
        views.setOnClickPendingIntent(R.id.reach_mic, door(context, "voice"))
        views.setOnClickPendingIntent(R.id.reach_pilot, door(context, "pilot"))
        views.setOnClickPendingIntent(R.id.reach_code, door(context, "code"))
        views.setOnClickPendingIntent(R.id.reach_photo, door(context, "photo"))
        manager.updateAppWidget(id, views)
    }

    private fun door(context: Context, name: String): PendingIntent {
        val open = Intent(context, ReachDoor::class.java)
            .setAction("aureo.reach.$name")
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
}
