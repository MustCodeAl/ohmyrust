# Build Caching & `./target` Disk Hygiene

Choose **one** build-cache / wrapper strategy (`mbx`, `kache`, `sccache`, or `cargo-steward`). Stacking wrappers or manually setting `CARGO_TARGET_DIR` under `mbx` breaks builds, causes lock contention, or silently bypasses caching.

## Compatibility & Conflict Matrix

| Tool | Mechanism | Can combine with `mbx`? | Can combine with `kache`? | Best For |
| :--- | :--- | :--- | :--- | :--- |
| **`mbx` (`mr-boxington`)** | Cargo shim (`mise` `[wrappers.cargo]` / `mr_boxington = true`) + shared action store + symlinked managed `./target` | — | **No** (`mbx` manages its own `mbx-rustc` shim) | Zero-daemon cross-checkout / multi-worktree sharing + automatic `./target` budgets |
| **`kache`** | `RUSTC_WRAPPER` (content-addressed BLAKE3, hardlinks/reflinks, S3) | **No** (double-wraps `rustc`) | — | Cross-checkout, cross-machine, & CI artifact sharing |
| **`cargo-steward`** | `cargo` subcommand + `rustc-wrapper` + CoW worktree warm starts | **No** (both wrap Cargo & manage `target/`) | **No** (both set `RUSTC_WRAPPER`) | Parallel AI agents across multiple `git` worktrees |
| **`cargo-gc`** | `cargo` subcommand wrapper (`cargo gc <cmd>`) | **Not needed** (`mbx` auto-prunes managed targets) | **Yes** (global cache + local `./target` compaction) | Single-worktree long agent loops where `./target` swells |
| **`Swatinem/rust-cache`** | GitHub Actions step (`v2`) | **No** (use `mbx` remote/export cache if using `mbx` in CI) | **No** (use `kache-action@v1` if using `kache` in CI) | Standard GitHub Actions CI without external S3 |
| **`mold` / `lld`** | Linker (`-C link-arg=-fuse-ld=mold`) | **Yes** | **Yes** | Cutting link time on Linux/macOS |

---

## 1. `mr-boxington` (`mbx`) — <https://mr-boxington.jdx.dev>

Zero-daemon Cargo build cache and managed-target coordinator that shares compiled artifacts across checkouts and git worktrees while pruning symlinked `./target` directories to disk budgets automatically.

- **Install & Activate (standalone Cargo or `mise`):**
  ```bash
  cargo install mbx --locked
  mbx setup
  mbx doctor

  # Or via mise (native Rust option or [wrappers.cargo]):
  mise use -g --tool-option mr_boxington=true rust mr-boxington
  ```
- **Inspect, Adopt & Prune:**
  ```bash
  mbx doctor --json
  mbx stats
  mbx explain --last
  mbx adopt --dry-run
  mbx clean              # remove this workspace's managed target & symlink cleanly
  mbx gc --dry-run       # preview cache & target eviction against size budgets
  mbx gc
  ```
- **Conflict Guardrails:**
  - Leave `RUSTC_WRAPPER` and `[build] rustc-wrapper` unset when `mbx` is active (or run `ohmyrust fix --apply --resolve-wrapper mbx` to strip project `rustc-wrapper` entries).
  - Do not set manual `CARGO_TARGET_DIR` / `[build] target-dir`; allow `mbx` to manage `./target` symlinks.
  - `ohmyrust clean` detects `mbx`-managed `./target` symlinks and preserves them safely instead of unlinking or deleting into the shared cache.

---

## 2. `kache` (`kunobi-ninja/kache`)

Zero-copy, content-addressed build cache for Rust, C/C++, and CUDA using BLAKE3 hashes of normalized compiler invocations.

- **Install:**
  ```bash
  mise use -g github:kunobi-ninja/kache@latest
  # or (requires Rust 1.95+):
  cargo install kache --locked
  ```
- **Setup & Verify:**
  ```bash
  kache init
  kache doctor --probe
  ```
- **Inspect & Maintain:**
  ```bash
  kache stats --full
  kache explain
  kache clean
  ```
- **CI (`kache-action`):**
  ```yaml
  - uses: kunobi-ninja/kache-action@v1
  ```

---

## 3. `cargo-steward` (`0xdoublesharp/cargo-steward`)

Bounded-disk Cargo subcommand + `rustc-wrapper` built for developers and AI agents operating across multiple `git` worktrees (CoW warm starts, scratch volumes, automatic cleanup).

- **Install & Setup (requires Rust 1.89+):**
  ```bash
  cargo install cargo-steward
  cargo steward setup
  cargo steward doctor
  cargo steward skill install   # installs agent skill
  ```
- **Worktree Lifecycle:**
  ```bash
  cargo steward status --sizes
  cargo steward gc --apply
  cargo steward pin /path/to/build-dir
  cargo steward remove --worktree ../app-fix --apply
  git worktree remove ../app-fix
  ```

---

## 4. `cargo-gc` (`leostera/cargo-gc`)

Autocompactable `./target` manager that purges obsolete build units across repeated commits (up to 92% disk savings in multi-commit agent loops). Includes `skills/cargo-gc/SKILL.md`.

- **Install (requires Rust 1.89+):**
  ```bash
  cargo install --git https://github.com/leostera/cargo-gc --locked
  ```
- **Usage (prepend `cargo gc` to Cargo commands):**
  ```bash
  cargo gc build --release
  cargo gc test
  cargo gc clippy --all-targets
  cargo gc nextest run
  ```
- **Reclaim bloated `./target`:**
  ```bash
  cargo gc --unused --dry-run
  cargo gc --unused
  ```
  Control retention with `-k, --keep <N>` or `CARGO_GC_KEEP`.

---

## 5. `Swatinem/rust-cache` (GitHub Actions CI)

Standard GitHub Actions cache for `~/.cargo` and `target/` keyed on `Cargo.lock`, `Cargo.toml`, and `rustc` version.

```yaml
steps:
  - uses: actions/checkout@v4
  - uses: dtolnay/rust-toolchain@stable
  - uses: Swatinem/rust-cache@v2
  - run: cargo test --locked
```

*Rule:* Always place `Swatinem/rust-cache@v2` **after** `dtolnay/rust-toolchain` so the cache key captures the active `rustc` version. Pin nightly dates if using nightly.

---

## 6. Fast Linker (`mold` / `lld`)

In `.cargo/config.toml` (Linux x86_64/ARM64 with `mold` installed):

```toml
[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=mold"]
```
