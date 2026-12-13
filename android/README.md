# Struktur Android (opsional)

Folder ini adalah *shell* Android minimal yang memanggil engine Rust lewat JNI.
Engine tidak butuh Android untuk dikembangkan: CLI dan test tetap jalan di
desktop. Untuk build APK, buka folder ini sebagai project di Android Studio
di mesinmu (butuh Android SDK + NDK).

```
android/
├── NativeBridge.kt          # deklarasi JNI
├── MainActivity.kt          # activity contoh: render GIF lalu buka
├── AndroidManifest.xml
└── build.gradle.kts.snippet # potongan gradle (cargo-ndk)
```

## Cara build

1. Di mesin dengan Android Studio + NDK:
   ```bash
   rustup target add aarch64-linux-android armv7-linux-androideabi
   cargo install cargo-ndk
   cd rs-motion
   cargo ndk -t arm64-v8a -t armeabi-v7a -o android/app/src/main/jniLibs build --release --features android
   ```
2. Gradle: lihat `build.gradle.kts.snippet` (packaging jniLibs, minSdk 24).
3. Salin `NativeBridge.kt` + `MainActivity.kt` ke source set-mu.

Simbol JNI yang diekspor engine (nama method = `NativeBridge` di package
`ai.rustanything.rsmotion`):

| Method | Signature | Fungsi |
|---|---|---|
| `renderProject` | `(String xml, int tMs, String outPath): boolean` | render satu frame PNG |
| `renderProjectGif` | `(String xml, int delayMs, float scale, String outPath): int` | render GIF, balikan jumlah frame |
| `engineVersion` | `(): String` | info versi engine |

Kalau kamu memakai package lain, ganti nama simbol di `src/android.rs`
(pola `Java_<package>_<class>_<method>`).
