# Hadeco Sketch

Aplikasi gambar raster Hadeco untuk Windows dan pen tablet, fokus trace glyph monoline.

## Download build Windows

1. Buka tab **Actions** di repo ini.
2. Pilih workflow **build-windows** yang terbaru dan sukses.
3. Scroll ke **Artifacts**, download **hadeco-sketch-windows-x64**.
4. Extract ZIP artifact.
5. Jalankan installer `Hadeco Sketch-0.1.0-win-x64.exe`, atau portable `Hadeco Sketch-0.1.0-portable-x64.exe` tanpa instal.

Build belum code-signed, jadi Windows SmartScreen bisa memberi peringatan. Pastikan file berasal dari repo `hadecotype/hadeco-sketch`, lalu pilih **More info > Run anyway** bila yakin.

## Tes XP-Pen

- Aktifkan Windows Ink di driver XP-Pen.
- Gambar dengan preset **Hadeco Monoline**.
- Cek pressure ringan vs berat, StreamLine, taper, QuickShape tahan pen, layer, undo/redo, Mode Trace Glyph, export PNG.

## Build lokal

```bash
npm install
npm run dist:win
```
