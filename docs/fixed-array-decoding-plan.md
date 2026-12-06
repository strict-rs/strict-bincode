# Fixed-array decoding implementation plan

## Production decoder

- Adopt workspace-pinned `array-init 2.1.0` as the sole production fixed-array builder. Keep the direct `itertools` candidate and the hybrid in `bincode-benchmarks`. The hybrid took 718–771 ns per array of 64 three-byte `u32` varints across four runs. Direct `itertools` took 207–233 ns, and direct `array-init` took 158–197 ns. `array-init` supplies a fallible, allocation-free initializer with zero transitive dependencies.
- Add provided methods to `Decode` and `BorrowDecode` for decoding an array of the implementing element. Existing implementations use the generic default. The blanket array implementations delegate to these methods. One private helper claims the full array size, unclaims each element’s share immediately before decoding it, and calls `array_init::try_array_init`. Preserve wire order, the original error, and exactly-once cleanup for initialized elements. Remove the existing collector, its guard, and the module that owns them.
- Keep `[u8; N]` on its existing bulk-read contract by overriding the provided methods for `u8`. Claim `N` bytes and fill the array in one reader call, preserving the error from a short read. Share the owned bulk path with borrowed decoding. Remove the pointer casts from fixed-array decoding.
- Decode contiguous fixed-width primitive integer arrays with one lookahead and one cursor advance. Reserve the same byte budget as scalar decoding, apply the configured endianness, and fall back to scalar reads for segmented or truncated input so the first incomplete element determines the error.
- Decode contiguous arrays of uniform one-byte unsigned varints or tagged two-byte unsigned payloads with one cursor advance. Use the existing element decoders for mixed widths, invalid tags, truncated input, and readers without contiguous data.
- Decode unlimited borrowed string arrays from contiguous input. Validate a fixed-prefix array's UTF-8 as a group when ASCII length prefixes separate the payloads. Validate variable-prefix strings individually and preserve the consumed cursor on errors. Use the scalar decoder for bounded configurations and when whole-array validation cannot establish the result.

## Verification

- Save a Criterion baseline with the native codec before editing it. Compare the completed implementation through the same public entry points, inputs, host, toolchain, and optimized profile. Report the fixed-width result explicitly. Measure the bulk `u8` path separately.
- Require parity or better against the pre-migration decoder for every tracked native workload. Use paired measurements under comparable conditions. Any measured slowdown or comparison that cannot rule one out leaves this requirement open.
- Exercise empty arrays, exact and insufficient byte limits, borrowed input identity, truncation, and exactly-once cleanup on a partial decode. Verify that the native owned and borrowed byte-array entry points make a single bulk read and preserve the short-read error.
- Run the workspace format, lint, test, and feature-matrix workflows. Confirm that the main crate builds with neither default features nor `alloc`. Reread this plan after implementation and match each requirement to the finished source, executed tests, or saved benchmarks.

The [paired benchmark results](../benchmarks/README.md#native-decoder-with-encoding-specific-string-paths) record both run medians and the combined intervals for all 11 workloads. The same document retains the earlier Criterion comparison.

## Workspace CI remediation

- Remove forbidden lint suppressions at their source. Document public error types, keep feature-specific helpers in their owning feature, and exercise derive resolution with fixtures that compile under the shared policy. Keep a reasoned `clippy::single_call_fn` allowance where a single-caller function owns a meaningful boundary. Preserve `Encoder::{C, W}` and `Decoder::{C, R}` with the approved identifier entries in `clippy.toml`.
- Inherit the workspace lint catalog in the native, derive, and compatibility packages. Preserve packed `u8` collection behavior through typed element encoding and vector decode hooks so the native crate can forbid unsafe code without removing bulk I/O.
- Keep fuzz build artifacts under the workspace build directory. Preserve the fuzz source and corpus while correcting build output discovery.
- Consolidate confirmed Rust and cross-language clone findings at their owning algorithms, generated-code emitters, or test fixtures. Preserve the wire representation, the ordered typed errors, and the behavior asserted by existing tests.
- Apply caller-owned synchronization to native codecs and migrate the arena fixture from `ouroboros` to dev-only `yoke`. Keep the caller’s ability to encode a guarded payload and decode it into an application-owned lock. Prove that the arena-backed decoded payload stays usable after its decoder and input go out of scope.
- Close both aggregate and per-file coverage gaps with positive and negative behavior through the owning APIs. Use both the default and feature-union coverage results and keep the workspace thresholds intact. Run the canonical `just ci` on the final source and reread this plan against the completed code and executed evidence.
