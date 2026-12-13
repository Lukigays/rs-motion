# Format project rsmotion

Dua dialek didukung: **XML** (gaya Alight Motion) dan **JSON** ringkas. Keduanya
menghasilkan scene yang identik.

## Struktur dasar

```xml
<scene width="1080" height="1080" duration="3000" fps="30" background="#080b14">
  <element .../>        <!-- layer, urut bawah → atas -->
  <scene id="nama" ...> <!-- (opsional) sub-scene untuk precomp -->
    <element .../>
  </scene>
</scene>
```

| Atribut scene | Arti | Default |
|---|---|---|
| `width`, `height` | ukuran kanvas px | 1080×1920 |
| `duration` | durasi ms | 3000 |
| `fps` | frame rate (metadata) | 30 |
| `background` | warna `#rrggbb[aa]` | hitam |
| `id` (sub-scene) | nama rujukan precomp | — |

## Elemen

```xml
<element id="card" type="rect" ...>
  <animator property="position_x" easing="out_cubic">
    <keyframe time="0" value="-540"/>
    <keyframe time="1200" value="0"/>
  </animator>
</element>
```

| Atribut | Berlaku untuk | Arti |
|---|---|---|
| `id` | semua | nama unik (untuk `rsmotion keyframe`) |
| `type` | semua | `group`, `rect`, `ellipse`, `text`, `media`, `path`, `scene`, `camera` |
| `width`, `height` | rect/ellipse/text/media/scene | ukuran px |
| `cornerRadius` | rect | radius sudut px |
| `fill` | shape | warna isi `#rrggbb[aa]` |
| `gradientFrom`, `gradientTo`, `gradientAngle` | shape | gradient linear 2 stop (menggantikan `fill`) |
| `blend` | semua | `normal`, `add`, `screen`, `multiply`, `overlay`, `darken`, `lighten` |
| `d` / `path` | path | data SVG path (M/L/H/V/C/Q/Z, absolut & relatif) |
| `scene` | scene | nama sub-scene (precomp) |
| `text`, `fontSize`, `textColor`, `letterSpacing` | text | isi & gaya teks; `\n` untuk baris baru |
| `blur` | semua | radius blur px (efek pasca-render) |
| `vignette`, `vignetteRadius` | semua | kekuatan 0..1 & awal falloff 0..1 |
| `x`, `y`, `scale`, `scaleX`, `scaleY`, `rotation`, `opacity`, `zoom` | semua | nilai awal (statis) properti animatable |

Elemen boleh bersarang (children mewarisi transform + opacity parent).

## Properti animatable

`position_x position_y scale_x scale_y rotation opacity zoom`

Nilai berupa **angka** = statis; berupa **array keyframe** = animasi.

Keyframe: `time` (ms, wajib), `value` (wajib), `easing` (opsional, default
`linear`). Easing berlaku untuk segmen yang **berakhir** di keyframe tersebut.

## Easing

`linear in_quad out_quad in_out_quad in_cubic out_cubic in_out_cubic
in_out_sine smoothstep in_bounce out_bounce in_out_bounce out_elastic
cyclic random reversed`

## Kamera

Elemen `type="camera"` menggeser seluruh dunia secara berlawanan:

```xml
<element id="cam" type="camera">
  <animator property="position_x">
    <keyframe time="0" value="0"/><keyframe time="3000" value="70"/>
  </animator>
</element>
```

Kamera tidak digambar. Zoom didukung lewat properti `zoom` (skala dunia
terhadap pusat kanvas). *Catatan:* konten tetap diposisikan dalam koordinat
kanvas, jadi zoom besar bisa memotong elemen dekat tepi — atur komposisi
dengan `x`/`y`.

## Precomp (sub-scene)

```xml
<element id="badge" type="scene" scene="bbadge" width="220" height="220" x="250" y="180"/>

<scene id="bbadge" width="220" height="220" background="#00000000">
  <element id="dot" type="ellipse" width="120" height="120" fill="#22d3ee"/>
</scene>
```

Sub-scene dirender pada resolusi aslinya lalu di-scale ke `width`×`height`
milik elemen rujukan.

## Dialek JSON

```json
{
  "scene": {"width":1080,"height":1080,"duration":3000,"fps":30,"background":"#080b14"},
  "elements": [
    {"id":"card","type":"rect","width":420,"height":420,"cornerRadius":48,
     "gradientFrom":"#d97757","gradientTo":"#7c3aed","gradientAngle":45,"blur":6,
     "position_x":[{"time":0,"value":-540},{"time":1200,"value":0,"easing":"out_cubic"}]}
  ],
  "scenes": {
    "bbadge": {"width":220,"height":220,"background":"#00000000",
      "elements":[{"id":"dot","type":"ellipse","width":120,"height":120,"fill":"#22d3ee"}]}
  }
}
```

Properti elemen JSON sama dengan nama atribut XML (`d`, `blend`, `blur`,
`vignette`, `scene`, `text`, `fontSize`, …).

## Ekspor

```bash
rsmotion render proj.xml --time 1500 out.png
rsmotion gif proj.xml --delay 60 --scale 0.4 out.gif
```

`--scale` mengecilkan output GIF (box filter) untuk menjaga ukuran file.
