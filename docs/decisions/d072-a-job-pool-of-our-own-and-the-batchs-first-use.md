# A job pool of our own, and the batch's first use of it

Stage 46. `fanalor-jobs`: a fixed set of workers made with the window, and
`JobPool::scope` — `std::thread::scope`'s borrowing rule (a job may borrow
anything that outlives the call) without a thread per job. The shape of
Bevy's `ComputeTaskPool::scope` and Godot's `WorkerThreadPool` groups.

- **Safety argument**, in `scope.rs`: a job's lifetime is erased to sit in
  the queue (`Job::erase`, the crate's one `unsafe` transmute), and `scope`
  does not return — normally or unwinding, via a drop guard — until every
  job it spawned has run. A job cannot borrow a scope-local: a
  `compile_fail` doctest pins it.
- **The caller works while it waits**, so `n` workers run `n + 1` jobs and
  a job that opens its own scope cannot deadlock the pool. A panicking job
  is caught; the scope finishes the rest and resumes the first panic.
- **No work stealing, one queue.** Frame jobs are a few dozen chunks; a
  mutex-guarded deque is not where the time goes. Revisit with a profile.
- **The batch tried it and lost** (stage 48, measured, then removed): a
  pre-pass placing sprites on the pool was 5–20 % *slower* than one thread
  at 5 000, 50 000 and 200 000 sprites, with the pre-pass buffer reused.
  Placing a sprite is a few dozen nanoseconds; writing and re-reading its
  four vertices through a side buffer costs more than the work saved, and
  the ordered append is the bulk. The batch is single-threaded again. The
  pool waits for a consumer whose work per item is compute, not copying —
  asset decoding — and is wired in only once a measurement says it wins.
  `TextureSizes: Sync` stays; it costs nothing. (The physics step was
  measured too: 0.2–0.8 ms for 270–500 contacts, too little to split.)
- **Its consumer: decoding textures** (stage 49). `Textures::preload` reads
  and inflates PNGs across the pool (`decode_png` needs no device) and
  uploads them on the caller in the paths' order, so handles are the ones
  loading in a loop would give — pinned, with broken and duplicate paths.
  `resolve_world_textures` (Open, undo, start) preloads every texture the
  scene names first, on a pool made for the occasion and joined after, so
  no thread idles between scenes. `decode_stress`: 48 noisy 512² sheets,
  58 ms → 32 ms on 12 threads — the uploads, serial, are the rest.
- **What did win, both by profiling first:** the sort recomputed each
  key's sorting-layer rank (a name lookup) on every comparison — keyed
  once per entity, the 5 000-sprite level went 4.1 ms → 1.8 ms (stage 46);
  and `WorldTransforms` copied locals and parents into hash maps before
  composing — read straight from the sparse sets into a dense array
  indexed by `Entity::index` (generation-checked), composing went
  0.94 ms → 0.20 ms and the level 1.8 ms → **0.85 ms** (stage 48).
