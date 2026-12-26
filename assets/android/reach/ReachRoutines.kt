package PKG

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.view.View
import android.widget.RemoteViews
import com.aureo.ai.R
import org.json.JSONArray

/** The person's routines on the home screen; a tap runs one. */
class ReachRoutines : AppWidgetProvider() {
    companion object {
        private val ROWS = intArrayOf(R.id.reach_r1, R.id.reach_r2, R.id.reach_r3, R.id.reach_r4)

        private fun prefs(c: Context) = c.getSharedPreferences("aureo_widget", Context.MODE_PRIVATE)

        /** The routines changed. */
        fun set(c: Context, list: JSONArray) {
            prefs(c).edit().putString("list", list.toString()).apply()
            val manager = AppWidgetManager.getInstance(c)
            draw(c, manager, manager.getAppWidgetIds(ComponentName(c, ReachRoutines::class.java)))
        }

        private fun draw(c: Context, manager: AppWidgetManager, ids: IntArray) {
            if (ids.isEmpty()) return
            val list = JSONArray(prefs(c).getString("list", "[]"))
            val views = RemoteViews(c.packageName, R.layout.reach_routines)
            views.setViewVisibility(R.id.reach_none, if (list.length() == 0) View.VISIBLE else View.GONE)
            val app = c.packageManager.getLaunchIntentForPackage(c.packageName)?.putExtra("go", "page:routines")
            if (app != null) {
                views.setOnClickPendingIntent(R.id.reach_none, PendingIntent.getActivity(c, 79, app, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
            }
            ROWS.forEachIndexed { i, row ->
                val one = list.optJSONObject(i)
                views.setViewVisibility(row, if (one == null) View.GONE else View.VISIBLE)
                if (one != null) {
                    views.setTextViewText(row, one.getString("name"))
                    // The same way a tap on the notice of a late routine takes.
                    val run = Intent(c, PilotAssist::class.java).setData(PilotRoutines.uri(one.getString("id"))).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                    views.setOnClickPendingIntent(row, PendingIntent.getActivity(c, 80 + i, run, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
                }
            }
            manager.updateAppWidget(ids, views)
        }
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = draw(context, manager, ids)
}

/** One button that has Flora listen. */
class ReachFlora : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val views = RemoteViews(context.packageName, R.layout.reach_flora)
        val ask = Intent(context, PilotAssist::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        views.setOnClickPendingIntent(R.id.reach_flora, PendingIntent.getActivity(context, 90, ask, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT))
        manager.updateAppWidget(ids, views)
    }
}
