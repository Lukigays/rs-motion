# rsmotion — mesin motion-graphics Rust (inti Alight Motion, versi Rust)

Implementasi ulang **inti** Alight Motion (scene graph + keyframe + easing +
render) dalam Rust murni. Bukan port penuh aplikasi Android-nya; lihat
[`docs/PORT-NOTES.md`](docs/PORT-NOTES.md) untuk hasil bedah APK 5.0.273 dan
alasan cakupan.

## Fitur

- Scene graph berjenjang (group → child, transformasi & opacity diwariskan)
- Elemen: `rect` (corner radius), `ellipse`, `text`, `media`, `group`
- **Teks sungguhan**: glyph outline via ttf-parser + font DejaVu embedded (19 KB), multi-line, letter spacing
- **Gradient fill**: dua stop linear (from/to/angle)
- **Blend modes**: normal, add, screen, multiply, overlay, darken, lighten
- **Path shapes**: SVG path data (`d=`) — M/L/H/V/C/Q/Z, absolut & relatif
- **Efek pasca-render**: blur (box≈gaussian) & vignette, per elemen/layer
- **Kamera**: `type="camera"` menggeser dunia (pan + zoom)
- **Precomp**: sub-scene bernama yang dirujuk elemen `type="scene"`
- Animator keyframe per properti: `position_x position_y scale_x scale_y rotation opacity`
- 16 kurva easing: linear, quad/cubic, sine, smoothstep, bounce, elastic, cyclic, random, reversed
- Format project: XML ala Alight Motion **atau** JSON ringkas
- Output: PNG (frame tertentu) & GIF (animasi utuh, `--scale`), renderer tiny-skia
- **Android**: modul JNI (`--features android`) + shell Kotlin di `android/`
- CLI: render, gif, tambah keyframe, validate, info

## Build & test

```bash
cargo build --release
cargo test          # 18 unit test
```

## Pakai

```bash
rsmotion new demo.xml          # project contoh
rsmotion info demo.xml
rsmotion validate demo.xml
rsmotion render demo.xml --time 900 frame.png
rsmotion gif demo.xml --delay 50 demo.gif
rsmotion keyframe demo.xml card rotation 500 15 --easing out_elastic demo.xml
```

## Format project (XML)

```xml
<scene width="1080" height="1080" duration="2000" fps="30" background="#0d1117">
  <element id="card" type="rect" width="420" height="420" cornerRadius="48" fill="#d97757">
    <animator property="position_x" easing="out_cubic">
      <keyframe time="0" value="-540"/>
      <keyframe time="1200" value="0"/>
    </animator>
  </element>
</scene>
```

JSON setara:

```json
{"scene": {"width":1080,"height":1080,"duration":2000,"fps":30,"background":"#0d1117"},
 "elements":[
   {"id":"card","type":"rect","width":420,"height":420,"cornerRadius":48,"fill":"#d97757",
    "position_x":[{"time":0,"value":-540},{"time":1200,"value":0,"easing":"out_cubic"}]}
 ]}
```

Nilai properti berupa angka = statis; berupa array = keyframe (tiap keyframe
boleh punya `easing`, berlaku untuk segmen yang **berakhir** di keyframe itu).

## Struktur kode

| File | Isi |
|---|---|
| `src/scene.rs` | model scene, animator, transform affine, opacity |
| `src/easing.rs` | 16 kurva easing |
| `src/render.rs` | rasterizer tiny-skia (fill path) |
| `src/project.rs` | parser project XML & JSON |
| `src/xml.rs`, `src/json.rs` | parser minimal tanpa dependency |
| `src/font.rs` | font embedded + metrik teks |
| `src/gifenc.rs` | encoder GIF + PNG (+ downscale) |
| `src/path.rs` | parser SVG path → tiny-skia |
| `src/effects.rs` | blur & vignette |
| `src/android.rs` | JNI bridge (fitur `android`) |
| `android/` | shell Kotlin + catatan build cargo-ndk |
| `src/main.rs` | CLI |

## Contoh output

- `examples/showcase.gif` + `examples/showcase-frame.png` — **semua fitur**: path bintang, blur, vignette, kamera, precomp
- `examples/hero.gif` + `examples/hero-frame.png` — teks, gradient, blend
- `examples/demo.gif` — kartu + titik + fade teks
- `examples/elastic-demo.gif` — scale elastis + rotasi

Dokumentasi format lengkap: [`docs/format.md`](docs/format.md)

## Status

| Area | Status |
|---|---|
| Engine desktop (CLI, PNG/GIF) | ✅ stabil, 22 test |
| CI GitHub Actions (fmt, clippy -D warnings, test, smoke) | ✅ |
| JNI Android | ✅ CI membuild `lib rsmotion.so` (arm64/armv7/x86_64) sebagai artifact |
| Path shape, blur, vignette, kamera, precomp | ✅ |
| Video (MP4) & font kustom | ⏳ roadmap |

## Lisensi

MIT. Alight Motion adalah merek Alight Creative, Inc.; proyek ini tidak
berafiliasi dan tidak menyertakan kode atau aset dari aplikasi aslinya.
