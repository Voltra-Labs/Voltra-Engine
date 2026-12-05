# A thumbnail is registered before the layout, and sampled raw

A panel cannot hand egui a texture while it is being laid out: the layout
callback runs *inside* `EguiLayer::prepare`, which already holds the layer
mutably. So `App` walks `Textures::loaded` before every layout and registers
whatever is new, and `UiFrame::thumbnail` hands the panel a finished
`TextureId`. The cost is that a texture named during a layout is drawable on the
*next* frame — the same lag, for the same reason, as "The viewport is one frame
behind" above. A blank tile for one frame is the whole of it.

Hot reload swaps a texture's contents under a stable handle, which leaves the id
correct and the view stale, addressing a texture that no longer exists. So
`reload_changed_assets` calls `update_view` for the handle whose file changed.

Sprite textures are `Rgba8UnormSrgb`, because the sprite pipeline does not
convert gamma and the sampler must. egui does convert, at the end of its own
shader, so a thumbnail sampled through that same view is converted twice and
every mid-tone darkens — the failure the viewport already had. `Texture`
therefore carries a second, non-sRGB view exactly as `RenderTarget` does, and
`Texture::raw_view` is what egui gets. Pinned by
`a_loaded_texture_keeps_its_colour_as_a_thumbnail` in `tests/headless_egui.rs`.
