# 0.5 progress — where to pick up

Working file, beside the spec (`specs/0.5-3d.md`). Delete it with the
spec once 0.5 lands.

## Done (reviewed, merged to `main`)

Stages 132–148 — built, cold-reviewed and fixed, merged with PR #168.
Each stage has its README roadmap row, its CHANGELOG notes under
Unreleased and its decision in `docs/decisions/`; the guide's 3D chapters
are `docs/guide/13-3d.md` and `14-models.md`.

## Built, pending cold review: stage 149

3D physics II: compounds, sleeping, events, the editor — on branch
`feature/3d-149`, its decision
`docs/decisions/149-a-collider-joins-the-nearest-body-above-it.md`.
Waiting for the cold reviewer, then fixes and the merge.

## Next: stage 150

Fixed-step pose interpolation, both dimensions — the spec's "### 150".
Branch `feature/3d-150` off `main` once 149 is merged. Then the rest of
the spec in order.

Per stage, as "## Execution" says: implementer → cold reviewer → fixes
→ docs (the decision, CHANGELOG, the README and website roadmap row,
this file, the guide chapter the stage names).

## Building in the container

Build with `CARGO_PROFILE_DEV_DEBUG=line-tables-only CARGO_INCREMENTAL=0`:
the container's disk is a fixed allowance and a full debug `target/`
filled it once.
