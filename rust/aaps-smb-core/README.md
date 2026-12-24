# aaps-smb-core

The Rust part of the SMB loop, and only the part that earns its place.

`oref-core` next door is the portable pure-function core. This crate is the thin Android adapter on
top of it: plain JNI entry points, scalars only, no `jni` crate, no `unsafe` block, no allocation in the hot
path. The only `unsafe` anywhere is the `#[unsafe(no_mangle)]` attribute that keeps the exported
symbols named the way Kotlin's `external fun` expects.

## What is in here

| Exported as | Does | Why Rust |
| --- | --- | --- |
| `clampRate` | `setTempBasal()` clamping: non-finite rate falls back to profile basal, negatives to 0, everything above `getMaxSafeBasal()` is pulled down | it decides the actual rate sent to the pump; getting the order of those three clamps wrong is a safety bug, and it is trivial to test exhaustively |
| `enableSmb` | `enable_smb()` | pure boolean algebra over profile switches, high temptarget veto included; one implementation, fully covered by tests |
| `zeroTempMinutes` | `zeroTempMinutes()` | how long a zero temp has to run; small, pure, safety relevant |
| `expectedDelta` | `calculate_expected_delta()` | rounding-exact, cheap to keep in one tested place |
| `tempCode` | the branch `setTempBasal()` picks (no temp / cancel / nothing / neutral / set) | exposed for the next stage; not wired into the loop yet |

## What is deliberately **not** in here

* `determine_basal()` itself: eventualBG projection, ISF shaping, dynamic ISF / AutoISF, SMB sizing,
  A52 risk shaping, reason strings. This is where the loop's behaviour lives. Porting it would
  change how the loop doses without producing a measurable win, and it cannot be validated without a
  large real-world comparison run. It stays in Kotlin.
* IOB curves, pump protocol codecs, database, UI, anything with a clock or I/O.
* Anything that would need `uniFFI`, an async runtime, or a serialization crate.

## How the app uses it

`RustSmbBridge` (`app/src/main/kotlin/app/aaps/rust/RustSmbBridge.kt`) attaches to
`RustSmbShadow` at startup **only if** `libaaps_smb_core.so` is in the APK and reports the expected
ABI version. Everything stays off in the JVM desktop build, on iOS, in unit tests, and in any CI job
that does not cross-compile the library.

Shadow mode is the default: the Kotlin answer is used, the Rust answer is compared, and a difference
is written to the APS console log as `rust-smb mismatch ...`. `RustSmbShadow.enforce` (backed by the
`rust_smb` / `enforce` preference) is what lets Rust win. Do not turn it on for a real loop until
that log has stayed empty over a long shadow run.

## Building

Host (tests only):

```sh
cd rust && cargo test -p aaps-smb-core
```

Android, all shipped ABIs:

```sh
cd rust && cargo ndk -p 24 -t arm64-v8a -t armeabi-v7a -t x86_64 \
  -o ../app/src/main/jniLibs build --release -p aaps-smb-core
```

`.github/workflows/rust-android.yml` does exactly that and uploads `app/src/main/jniLibs` as an
artifact. `.github/workflows/rust.yml` keeps running the host tests and `clippy -D warnings`.

## Size

`opt-level = "s"`, thin LTO and one codegen unit are set in the workspace release profile. A stripped
`libaaps_smb_core.so` for one ABI is tens of KB, not megabytes — this is why nothing else was moved
into Rust.
