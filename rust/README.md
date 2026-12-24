# `rust/` — portable numeric core for openAPS

Stage 1 of moving the *arithmetic* of the openAPS algorithms into Rust. Not a rewrite. Read the
scope section before assuming anything in here can dose a patient.

## Why

The openAPS code already runs as Kotlin Multiplatform (`plugins/aps` is a KMP module with
`commonMain`), so a Rust port buys **no** cross-platform consistency that KMP does not already
give. What it does buy, and what this crate is actually after:

1. **A second, independent implementation** of the arithmetic that can be differentially tested
   against the Kotlin. Two implementations that must agree are a real check on both; one
   implementation tested against itself is not.
2. **Total functions.** Every function here takes plain values and returns plain values. No clock,
   no logger, no Dagger graph, no `consoleError`. That is what makes exact differential testing
   possible at all — the Kotlin originals are pure in practice but not in signature.
3. **A place where the non-finite guards cannot be optimised away.** Several comments in the
   Kotlin (`round()`, `setTempBasal()`, `zeroTempMinutes()`) describe bugs that were fixed with
   `isFinite()` checks. Rust's type system will not enforce them either, but `#[forbid(unsafe_code)]`
   plus a crate with no I/O gives those checks a small, auditable home.

Speed is not on the list. The algorithm runs every five minutes; it is not the bottleneck and
pretending otherwise would be the wrong reason to do this.

## Scope of v0.1.0

Ported, line by line, with the tie-breaking rules and NaN/±Inf behaviour preserved:

| module | Kotlin origin |
|---|---|
| `rounding` | `DetermineBasalSMB.round(value, digits)`, `round(value, label)`, `round_basal()`, `Constants.isAboveNormalTarget()` / `isBelowNormalTarget()` |
| `deltas` | `plugins/aps/.../openAPS/DeltaCalculator.calculateDeltas()` and its window constants |
| `safety` | `zeroTempMinutes()`, `getMaxSafeBasal()`, `calculate_expected_delta()`, the clamping and the neutral/cancel decision in `setTempBasal()` |
| `smb` | `enable_smb()` — every branch, in the same order |
| `types` | the `ProfileParams` / `GlucoseStatus` / `CurrentTemp` / `MealData` **subsets** those functions read |

Deliberately **not** ported yet, and not to be guessed at:

- `determine_basal()` itself — ~1275 lines of branching whose ordering *is* the safety property.
  It needs the parity harness from stage 2 before anyone touches it.
- The ISF / AutoISF / DynISF extensions (`DetermineBasalAutoISF.kt`, ~1252 lines).
- The IOB/COB evaluation curves. The treatment curve lives outside `plugins/aps` and has not been
  isolated yet; porting it from memory of oref0 would produce a plausible-looking wrong curve,
  which is the worst possible outcome.
- The low-glucose-suspend threshold formula (`min_bg - 0.5 * (min_bg - 40)`, optionally raised to
  `lgsThreshold`). The shape is known, the exact rounding in this branch has not been read line by
  line, so it stays out.
- Any Kotlin/Java FFI. Stage 3.

Nothing here is wired into the Gradle build, the APK, or the pump path. Adding this directory
changes no runtime behaviour of the app.

## Running it

```bash
cd rust
cargo test
cargo clippy --all-targets -- -D warnings
```

CI runs the same two commands in `.github/workflows/rust.yml`, filtered to changes under `rust/`
so the Android build is untouched.

## Staged plan

**Stage 1 (this PR).** Pure helpers + unit tests + CI. Zero risk: nothing calls them.

**Stage 2.** Parity harness. A JVM test that feeds the same fixture set through `DeltaCalculator`,
`enable_smb()`, `round()` and `setTempBasal()` in Kotlin and through this crate, and asserts field
by field. Fixtures come from the recorded runs already used by the existing APS tests. Stage 2 is
where the IOB curve and the LGS threshold get added, because the harness can prove them wrong.

**Stage 3.** Only if stage 2 passes cleanly: bind the crate into the app through UniFFI and let a
`--rust-core` preference switch call it in shadow mode (compute both, log differences, keep using
Kotlin). A shadow-mode disagreement rate of zero over a real CGM trace is the entry condition for
letting Rust compute anything that reaches a pump.

If stage 2 or 3 shows friction that KMP would not have, stop and keep the Kotlin. The value of
this crate is the second implementation, and that value survives even if the FFI never happens.

## License

AGPL-3.0-or-later, matching the AAPS source this is derived from. Each module names the Kotlin file
it was ported from so the derivation is traceable.
