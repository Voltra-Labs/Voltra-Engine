# `glam` instead of a `fanalor-math` crate

The no-frameworks rule targets engine architecture — ECS, scene graph, render
graph — not leaf libraries. `glam` is a leaf: SIMD vectors and matrices with no
opinion about how a game is structured, so depending on it costs no design
freedom. Hand-written matrix maths would teach nothing and is prime territory
for silent sign and transpose errors.

It is used directly in `fanalor-render` and re-exported from there. A
`fanalor-math` facade wrapping it would be a crate with no code in it.
