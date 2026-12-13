package ai.rustanything.rsmotion

/** JNI surface of the rsmotion Rust engine (see src/android.rs). */
object NativeBridge {
    init { System.loadLibrary("rsmotion") }

    /** Render one frame of an XML/JSON project to a PNG file. */
    external fun renderProject(xml: String, tMs: Int, outPath: String): Boolean

    /** Render the whole animation to a GIF; returns frame count or -1. */
    external fun renderProjectGif(xml: String, delayMs: Int, scale: Float, outPath: String): Int

    external fun engineVersion(): String
}
