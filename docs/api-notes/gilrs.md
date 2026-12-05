# `gilrs` 0.11 notes

| Thing | 0.11.2 |
| --- | --- |
| Names | `Button::LeftTrigger` is the **bumper**; `LeftTrigger2` is the analog trigger |
| Events | `next_event()` never blocks; `EventType::{ButtonPressed, ButtonReleased, ButtonChanged(_, value, _), AxisChanged(_, value, _), Connected, Disconnected, …}` — `#[non_exhaustive]`, so match with `_` |
| Ids | `GamepadId` → `usize::from(id)`; stable for a pad while connected, reused by UUID on reconnect |
| Errors | `Gilrs::new()` returns `Error::NotImplemented(dummy)` on unsupported platforms — usable, but we just skip pads |
| Filters | default filters apply a small stick dead zone and axis-to-button thresholds before we see values |
