# Analisis APK Alight Motion 5.0.273 (XAPK, com.alightcreative.motion)

Dokumen ini merangkum hasil bedah APK yang menjadi dasar desain `rs-motion`.
Tool: jalur REA (inspect-artifact, jadx provider), parsing DEX langsung, plus
`androguard` untuk manifest. APK asli tidak disebar ulang; hanya fakta
struktural yang dicatat.

## Ringkasan paket

| Item | Nilai |
|---|---|
| Package | `com.alightcreative.motion` |
| Versi | 5.0.273.1028425 (versionCode 1028425) |
| minSdk / targetSdk | 24 / 36 |
| Format | XAPK: base APK 138 MB + split `config.arm64_v8a` (51 MB), `config.en`, `config.mdpi` |
| DEX | 10 file `classes*.dex` (±74 MB total) |
| Native libs | `libalight-nanovg.so` (renderer vektor), `libalight-giflib.so`, `libnative-filters.so`, `libjavet-v8-android` (V8/JS engine), `libpairipcore.so` (proteksi PairIP) |
| Main activity | `com.alightcreative.app.motion.activities.main.MainActivity` |
| License gate | `com.pairip.licensecheck.LicenseActivity` |

## Peta kode (2.652 class `com.alightcreative.*` dari 10 DEX)

| Paket | Jumlah class | Peran |
|---|---|---|
| `app.motion.activities` | 1.057 | UI edit, timeline, effect browser, media browser |
| `app.motion.scene` | 652 | **model scene**: elemen, keyframe, visual effect |
| `app.motion.easing` | 23 | keluarga easing |
| `app.motion.persist` | 37 | penyimpanan project |
| `app.motion.project` | 12 | model project |
| `widget`, `account`, `monetization/*`, `template/*` | ratusan | UI, akun, paywall, template |

## Model scene yang ditemukan (dasar desain rsmotion)

**Tipe elemen** (`app.motion.scene.*Element / *Type`):
`TextElement`, `ShapeElement`, `DrawingElement`, `AudioElement`, `CameraElement`,
`NestedSceneElement` (precomp), `NullObjectElement`, `SceneElement` (base), `UserElement`.
Ada `ISceneElementType` sebagai antarmuka tipe.

**Properti animatable** (dari interaksi `scene` + `animators`):
`position`, `scale`, `rotation`, `opacity`, `skew`, `anchor`, `width`, `height`,
`color`, `strokeColor`, `strokeWidth`, `blur`, `brightness`, `contrast`, `saturation`,
`temperature`, `tint`, `focus`, `zoom`, `volume`, `speed`, `pitch`, `letterSpacing`,
`lineHeight`, `fontSize`, `radius`.

Struktur serialisasi project memakai tag: `scene`, `elements`, `element`, `camera`,
`text`, `shape`, `image`, `video`, `audio`, `group`, `null_object`, `drawing`,
`keyframe`, `animator`, `easing`, `duration`, `background`, `width`, `height`.

**Kelas animator**: `scene.animators.Animator`, `AnimatorInfo`, `AnimatorKt.getParamValue`,
`AnimatorSerializerKt.serialize/unserializeAnimator`; nilai `KeyableFloat`,
`KeyableVector`, `OptionalKeyableVector`, `Quaternion`, `SolidColor`, `Vector`.

**Kelas easing (23)**: `LinearEasing`, `StepEasing`, `CubicBezierEasing`, `BounceEasing`,
`ElasticEasing`, `ElasticStepEasing`, `CyclicEasing`, `RandomEasing`, `ReversedEasing`,
`SplittableEasing`, `EasingHandle`, `HandleStyle`, dll.

**Fitur lain**: `scene.visualeffect.*` (EffectAffinity, EffectDigest), `BlendingMode`,
`CubicBSpline`/`CompoundCubicBSpline` (bentuk bebas), `keyframe timing` via
`TimeMappingKt.interpolatedKeyframes`, `LayerParentingKt`, `ElementGroupingKt`.
Encode/decode video memakai MediaCodec (h264/hevc); ada pipeline ExoPlayer.

## Interpretasi

Alight Motion = aplikasi Kotlin besar dengan inti motion-graphics berupa
**scene graph + keyframe animator per properti + fungsi easing**, dirender lewat
kanvas vektor native (`libalight-nanovg`, turunan NanoVG), dengan UI Android native.

## Yang diimplementasikan ulang di Rust (`rs-motion`)

Sesuai pola di atas, subset inti ditulis dari nol dalam Rust:

- scene graph berjenjang dengan transformasi affine (translate→rotate→scale)
- animator keyframe per properti dengan interpolasi easing (16 kurva)
- tipe elemen: group, rect, ellipse, text, media
- renderer CPU (tiny-skia) → PNG & GIF, plus CLI untuk menambah keyframe

Yang **tidak** diimplementasikan (di luar cakupan): codec video MediaCodec,
font rasterizer, efek visual lanjutan, UI Android, monetization, integrasi cloud.

## Metode & batasan

- jadx penuh-decompile tidak feasible di sandbox (RAM 2 GB; JVM OOM/slow),
  sehingga analisis memakai ekstraksi string DEX terstruktur + manifest
  parse + daftar native lib. Ini cukup untuk memetakan arsitektur, bukan
  untuk merekonstruksi kode sumber.
- Nama kelas persis (obfuscated sebagian) tidak direproduksi; hanya kosakata
  publik yang terlihat di DEX.
