package ai.rustanything.rsmotion

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Button
import android.widget.LinearLayout
import android.widget.TextView
import java.io.File

/**
 * Minimal demo: embeds a project, renders a GIF with the Rust engine,
 * then hands the file to whatever viewer the device has.
 */
class MainActivity : Activity() {
    private val demoXml = """
        <scene width="720" height="720" duration="1600" fps="30" background="#0b0f19">
          <element id="card" type="rect" width="300" height="300" cornerRadius="40"
                   gradientFrom="#d97757" gradientTo="#7c3aed" gradientAngle="45">
            <animator property="scale_x" easing="out_elastic">
              <keyframe time="0" value="0.2"/><keyframe time="1200" value="1"/>
            </animator>
            <animator property="scale_y" easing="out_elastic">
              <keyframe time="0" value="0.2"/><keyframe time="1200" value="1"/>
            </animator>
            <animator property="rotation">
              <keyframe time="0" value="-20"/><keyframe time="1600" value="0" easing="out_bounce"/>
            </animator>
          </element>
          <element id="t" type="text" text="RUST" fontSize="96" textColor="#ffffff" y="260">
            <animator property="opacity">
              <keyframe time="300" value="0"/><keyframe time="1200" value="1" easing="smoothstep"/>
            </animator>
          </element>
        </scene>
    """.trimIndent()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val info = TextView(this).apply {
            text = "engine: ${NativeBridge.engineVersion()}"
            textSize = 18f
        }
        val render = Button(this).apply {
            text = "Render demo GIF"
            setOnClickListener {
                val out = File(filesDir, "demo.gif")
                val n = NativeBridge.renderProjectGif(demoXml, 50, 0.6f, out.absolutePath)
                info.text = if (n > 0) "rendered $n frames -> ${out.name}" else "render failed"
                if (n > 0) {
                    startActivity(Intent(Intent.ACTION_VIEW).apply {
                        setDataAndType(Uri.fromFile(out), "image/gif")
                        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                    })
                }
            }
        }
        setContentView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(48, 96, 48, 48)
            addView(info)
            addView(render)
        })
    }
}
