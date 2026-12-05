# `fontdue` 0.9 notes

| Thing | 0.9.5 |
| --- | --- |
| `Layout` | does **not** kern, and `HorizontalAlign` does nothing without `max_width` — we lay out ourselves |
| Kerning | `Font::horizontal_kern_indexed(left, right, px) -> Option<f32>` |
| Bitmap | `rasterize_indexed(glyph, px) -> (Metrics, Vec<u8>)`: one coverage byte per pixel, rows from the top |
| `Metrics` | `xmin`/`ymin` are the bitmap's bottom-left from the pen on the baseline, y up |
| Errors | `Font::from_bytes` fails with a `&'static str`, not an error type |
| `Font` | `Clone`, not `Debug` |
| Glyph ids | `from_bytes` loads every glyph `cmap` reaches **and**, with `FontSettings::load_substitutions` (default `true`), every glyph a GSUB single/multiple/alternate/ligature/reverse-chain lookup produces — so ids a shaper hands out rasterize; an id it never loaded rasterizes empty |
| Data | `from_bytes` copies the bytes; the shaper keeps its own `Arc<[u8]>` beside it |
