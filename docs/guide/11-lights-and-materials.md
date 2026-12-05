# 11. Lights, post-processing and materials

Two sample scenes show what this chapter builds:

```sh
cargo run -p fanalor-player -- assets/scenes/lights.ron      # lights, shadows, a normal map
cargo run -p fanalor-player -- assets/scenes/materials.ron   # plain, hit-flashed and outlined coins
```

Everything here is a component or a field on one, edited in the inspector
and saved in the scene. Lighting multiplies what was drawn; it does not
change the painter's order.

## Lit or unlit

A frame is lit when the camera it is seen through has an **ambient**
colour: in the inspector, `Camera2D ▸ Lighting ▸ lit`, then pick the
ambient. Every pixel gets the ambient, and every light in view adds to it.
Without one the frame is drawn as is and lights cost nothing, so a scene
that never asked for lighting does not go dark when a light is added.

```ron
"Camera2D": (size: 4.0, priority: 0, active: true, ambient: Some((0.06, 0.07, 0.12))),
```

Colours here are linear. A dark blue ambient and warm lights is the usual
night scene.

## Lights

Scene ▸ Spawn light adds a `PointLight2D`: a colour, an `intensity`, a
`radius` (where it gives nothing, scaled with the entity) and a `falloff`
(`1` a straight ramp, `2` soft, higher kept close in). An intensity past
one pushes what it lights past white, into the bloom (below).

```ron
"PointLight2D": (color: (1.0, 0.8, 0.55), intensity: 1.6, radius: 10.0, falloff: 1.5),
```

Optional fields, each off until set:

- **`cone`** makes it a spot light, shining along the entity's +x axis:
  turn the entity to aim it. `angle` is the whole angle across, in
  radians; `softness` how much of the edge fades.
- **`height`** puts the light above the scene, so it shades what it
  reaches by the angle. A sprite with a `normal_map` (a tangent-space
  normal texture, OpenGL convention, laid out as the sprite's texture) is
  shaded by its bumps; a tilemap layer takes one laid out as its sheet.
  Low lights rake across the bumps, high ones light from the front.
- **`cookie`** is an image laid over the light that tints and shapes it —
  a window frame, a flashlight's ring. It spans the square the radius
  reaches and turns with the entity.

```ron
"PointLight2D": (
    color: (0.5, 0.7, 1.0), intensity: 1.4, radius: 9.0, falloff: 1.5,
    cone: Some((angle: 1.22, softness: 0.3)),
    height: Some(3.5),
),
```

## Shadows

A light casts shadows when its `shadows` are set — `strength` (`1` takes
all the light away) and `softness` (an angle around the light, `0` a hard
edge) — and something in its way has a `ShadowCaster2D`. In the inspector
that is `Shadows ▸ casts shadows`; the caster's shape is one of:

- **`Collider`**, the default: the entity's collider, or a solid tilemap
  layer's generated boxes. **Use collider** picks it.
- **`Polygon`**: points in the entity's own space, closed or open (an open
  one is a line that blocks from both sides). **Use own polygon** starts
  one; **Edit shape** edits it in the viewport — drag a point, press an
  edge's middle to add one, right-click one to remove it.
- **`Sprite`**: the outline of the sprite's opaque texels, traced for the
  frame it shows, so an animated sprite's shadow moves with it. **Use
  sprite silhouette** picks it.

`self shadow` darkens the caster's own near side; off, a wall's lit face
stays lit and its shadow starts behind it.

```ron
"PointLight2D": (color: (1.0, 0.8, 0.55), intensity: 1.6, radius: 10.0, falloff: 1.5,
                 shadows: Some((strength: 1.0, softness: 0.02))),
"ShadowCaster2D": (shape: Collider, self_shadow: false),
```

`Camera2D ▸ Lighting ▸ shadow texels` trades sharper shadow edges for memory.

## Light layers

Each light, and each thing it can light, carries light layers: bits, as
collision layers are. A light lights only what shares one of its layers,
and a caster blocks only the lights it shares one with.

- Sprites, tilemap layers, text, lines, polygons, particle emitters and
  skinned sprites have `light_layers`; the first layer is the default.
- A `PointLight2D`'s `layers`, a `ShadowCaster2D`'s `layers` and a
  `GlobalLight2D`'s `layers` default to every layer.

A torch that lights the player and not the background is a light on layer
2 and a player whose sprite is on layers 1 and 2.

**Global lights.** Scene ▸ Spawn global light adds a `GlobalLight2D`: a
colour and intensity added to the ambient, only for the pixels on its
layers. Its position does not matter. It lifts the foreground without a
lamp while the background stays dim.

## Post-processing

The camera grades what it sees: `Camera2D ▸ Post-processing` in the inspector
(`post` in the file). Neutral by default, and not written while it is.

| Field | Neutral | What it does |
| --- | --- | --- |
| `exposure` | `1` | Multiplies every colour |
| `contrast` | `1` | Around a middle grey; `0` is flat |
| `saturation` | `1` | `0` is greyscale, above `1` more vivid |
| `tint` | white | Multiplies each channel |
| `vignette` | `0` | How far the corners darken, `0` to `1` |
| `bloom` | off | A glow around what is bright |

`bloom` has its own `intensity` (`0` is off), `threshold` (the linear
brightness where it begins, `0.8` by default), `softness` and `radius`.
Lights with an intensity past one are what it catches first.

```ron
"Camera2D": (size: 4.0, priority: 0, active: true, ambient: Some((0.06, 0.07, 0.12)),
           post: (contrast: 1.1, vignette: 0.3, bloom: (intensity: 0.8))),
```

The editor's viewport shows the grading while you edit.

## Sprite materials

A material draws a sprite or a tilemap layer through your own WGSL instead
of the plain sprite shader: a hit flash, an outline, a dissolve. It is two
files. `assets/materials/hit_flash.material.ron` names the shader and its
uniforms with their defaults:

```ron
(
    version: 1,
    shader: "materials/hit_flash.wgsl",
    uniforms: {
        "flash": Float(0.0),
        "flash_color": Color((1.0, 1.0, 1.0, 1.0)),
    },
)
```

Uniforms are `Float`, `Vec2` or `Color` (any four numbers). The shader
defines one function, `fragment`:

```wgsl
fn fragment(in: Fragment) -> vec4<f32> {
    let base = sprite_color(in);
    let flashed = mix(base.rgb, material.flash_color.rgb, clamp(material.flash, 0.0, 1.0));
    return vec4<f32>(flashed, base.a);
}
```

It sees `in.uv`, `in.color` (the sprite's tint) and `in.position`,
`sprite_color(in)` (what the plain shader would have drawn), the texture
as `albedo` and `albedo_sampler`, and its uniforms as `material.<name>`.
The engine adds the rest, so the same file runs on WebGPU, WebGL2 and every
native backend.

The sprite names the material, and its own values for any uniform; one it
does not name keeps the material's default. In the inspector, the sprite's
`material` field takes the file, and each uniform gets a row.

```ron
"Sprite2D": (color: (1.0, 1.0, 1.0, 1.0), texture: Some(Path("sprites/coin.png")),
           material: Some((path: Path("materials/hit_flash.material.ron"),
                           uniforms: {"flash": Float(1.0)}))),
```

The material is shared and the values are the entity's, so one enemy
flashes while the rest do not. From a tick:

```rust
use fanalor_render::material::Uniform;

if let Some(material) = tick
    .world
    .get_mut::<Sprite2D>(enemy)
    .and_then(|sprite| sprite.material.as_mut())
{
    material.set("flash", Uniform::Float(1.0));
}
```

Sprites sharing a material and its values still batch together; a run of
sprites splits only where the material or its values change. Editing the
`.wgsl` or the `.material.ron` reloads it. A shader that does not compile
is logged once and its error shown in the inspector, and its sprites draw
plainly until it does. Lighting still multiplies a material's colour;
sprites in screen space (the HUD) draw plainly.
