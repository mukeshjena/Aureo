package PKG

import android.graphics.Bitmap
import android.graphics.Color
import org.json.JSONArray
import org.json.JSONObject

/** Words on photos that cannot be read, found in the picture of the page: its styles do not tell. */
object AureoEyePale {
    /** As large as headings, where less difference will do. */
    private const val LARGE = 24.0
    /** This much of the ground around the words is too much like them. */
    private const val TOO_MUCH = 0.55
    private const val ACROSS = 40

    /** `told` with a line for each of them. `shots` are the screens from the top down. */
    fun with(told: String, shots: List<Bitmap>): String {
        try {
            val page = JSONObject(told)
            val lie = page.optJSONArray("lie") ?: return told
            val wrong = page.optJSONArray("wrong") ?: JSONArray()
            var found = 0
            for (i in 0 until lie.length()) {
                if (found >= 3) break
                val one = lie.getJSONArray(i)
                if (alike(one, page.getInt("wide"), page.getInt("high"), shots) < TOO_MUCH) continue
                found++
                wrong.put("hard to read, ${one.getString(5)} on the photo behind it: \"${one.getString(0)}\". Darken the photo there or change the colour of the words")
            }
            page.remove("lie")
            return page.put("wrong", wrong).toString()
        } catch (e: Exception) {
            return told
        }
    }

    /** How much of the ground right above and below the words is too close to their colour. */
    private fun alike(one: JSONArray, wide: Int, high: Int, shots: List<Bitmap>): Double {
        if (shots.isEmpty()) return 0.0
        val scale = shots[0].width / wide.toDouble()
        val screen = shots[0].height / scale
        val x = one.getInt(1)
        val y = one.getInt(2)
        val across = one.getInt(3)
        val tall = one.getInt(4)
        val at = (y / screen).toInt()
        if (at !in shots.indices) return 0.0
        val shot = shots[at]
        // The last screen ends with the page.
        val top = y - minOf(at * screen, maxOf(0.0, high - screen))
        val mine = light(Color.parseColor(one.getString(5)))
        val need = if (one.getDouble(6) >= LARGE) 2.2 else 3.0
        var seen = 0
        var bad = 0
        for (row in listOf(top - 2, top + 1, top + tall - 2, top + tall + 1)) {
            val down = (row * scale).toInt()
            if (down !in 0 until shot.height) continue
            for (k in 0 until ACROSS) {
                val right = ((x + (k + 0.5) * across / ACROSS) * scale).toInt()
                if (right !in 0 until shot.width) continue
                val ground = light(shot.getPixel(right, down))
                seen++
                if ((maxOf(ground, mine) + 0.05) / (minOf(ground, mine) + 0.05) < need) bad++
            }
        }
        return if (seen < ACROSS) 0.0 else bad / seen.toDouble()
    }

    private fun light(c: Int) = Color.luminance(c).toDouble()
}
