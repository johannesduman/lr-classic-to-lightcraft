# Dependency advisories

What the RustSec advisories reported by OpenSSF Scorecard mean for lr2lc.
State: December 2026.

| Advisory | Crate | Kind | State |
| --- | --- | --- | --- |
| RUSTSEC-2026-0724 | `zbus` | Vulnerability (denial of service) | Fixed by 5.19.1 |
| RUSTSEC-2026-0486 | `rustix` | Unsound (extended attribute functions) | Fixed by 1.1.7 |
| RUSTSEC-2020-0140 | `model` | Unsound | Not this code: name collision |
| RUSTSEC-2026-0543 | `chrono` | Unmaintained | Open |
| RUSTSEC-2026-0371 | `zbus_names` | Unmaintained | Open, waits for upstream |
| RUSTSEC-2026-0370 | `zvariant` | Unmaintained | Open, waits for upstream |
| RUSTSEC-2026-0372 | `zvariant_derive` | Unmaintained | Open, waits for upstream |

- **`model`**: the advisory is about the crate `model` on crates.io. lr2lc
  never depended on it. Its own crate in `crates/model` had the same name and is
  now the package `lr2lc-model` (in code still `model`).
- **`chrono`**: a maintenance notice, no known flaw. Only the desktop window
  uses it, for local times. Replacing it needs a new dependency (`jiff` or
  `time`), which needs the maintainer's approval.
- **`zbus_names`, `zvariant`, `zvariant_derive`**: maintenance notices, no
  known flaw. They were merged into `zbus` 6. lr2lc gets them on Linux through
  `eframe` → AccessKit (`accesskit_unix` 0.24 still requires `zbus` 5), so they
  go away when AccessKit and egui move to `zbus` 6.
