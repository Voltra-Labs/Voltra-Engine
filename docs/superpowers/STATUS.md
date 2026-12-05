# 0.5 progress — where to pick up

Working file, beside the spec (`specs/0.5-3d.md`). Delete it with the
spec once 0.5 lands.

## Done (reviewed, merged to `main`)

Stages 132–148 — built, cold-reviewed and fixed, merged with PR #168.
Each stage has its README roadmap row, its CHANGELOG notes under
Unreleased and its decision in `docs/decisions/`; the guide's 3D chapters
are `docs/guide/13-3d.md` and `14-models.md`.

## Next: stage 149

3D physics II: compounds, sleeping, events, the editor — the spec's
"### 149". It builds on `crates/fanalor-physics3d` (stage 148) and the
`parry3d` 0.31 notes in `docs/api-notes/parry3d.md`. Branch `feature/3d-149` off
`main`. Then the rest of the spec in order.

Per stage, as "## Execution" says: implementer → cold reviewer → fixes
→ docs (the decision, CHANGELOG, the README and website roadmap row,
this file, the guide chapter the stage names).

## Building in the container

Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.
