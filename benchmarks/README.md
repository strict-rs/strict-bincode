# Bincode benchmarks

Run `cargo bench -p bincode-benchmarks --bench fixed_arrays` from the workspace root. Criterion stores the estimates under `target/criterion/`.

The fixed-array benchmark compares the current Bincode decoder, `array-init`, `itertools`, and a hybrid through Bincode's public decode entry points. The hybrid selects `itertools` when `core::mem::needs_drop::<T>()` is true or the configuration uses variable-integer encoding. It selects `array-init` for the remaining fixed-encoding cases. The rule applies to both owned and borrowed decoding.

Each implementation receives the same prebuilt input and configuration. Timings include reader setup, decoding, and dropping the result. The integer workloads cover fixed-width integers and both one-byte and three-byte varints. The string workloads compare owned and borrowed strings under both encodings and include an owned array that runs out of input after fifteen strings. The fixed-encoding string pair exercises both hybrid branches on identical bytes. The `bulk_u8_4096` group measures native owned and borrowed bulk byte decoding separately.

## Paired native comparison

Use `paired.rs` to run baseline and candidate decoders in one process. Build both libraries with `cargo build --profile bench --lib -p bincode --no-default-features --features std` and use the same compiler for the runner. The baseline retains its codec source from `b913de3`. Copy each `.rlib` to its own path immediately after its build because both builds can write `target/release/libbincode.rlib`. Set `baseline_rlib` and `candidate_rlib` to those copies and keep the build dependencies under `target/release/`. The runner rejects a comparison that links the same crate twice. It alternates the order of 128 pairs for every workload and reports workload, pair index, iterations, baseline elapsed nanoseconds, and candidate elapsed nanoseconds as tab-separated values.

```sh
mapfile -t dependency_dirs < <(find target/release -name '*.rlib' -printf '%h\n' | sort -u)
dependency_args=()
for dependency_dir in "${dependency_dirs[@]}"
do
  dependency_args+=(-L "dependency=$dependency_dir")
done
rustc --edition=2024 -C opt-level=3 -C codegen-units=1 -C lto=fat -C debuginfo=1 \
  "${dependency_args[@]}" --extern "before=$baseline_rlib" --extern "after=$candidate_rlib" \
  -o target/paired-native benchmarks/paired.rs
target/paired-native > target/paired-native.tsv
```

## Native decoder baseline

Criterion medians compare `b913de3` with the checkpoint that uses typed bulk reads and an initialized array for borrowed strings. Both binaries use the same tracked harness and Rust 1.100.1 optimized benchmark profile. Each workload has 40 samples per run. The order was baseline, candidate, candidate, baseline on the same logical CPU. Process monitoring recorded zero overlapping Rust build or lint jobs. The sibling logical CPU was at least 97% idle in every observed interval.

| Native workload | Baseline first (ns) | Candidate second (ns) | Candidate first (ns) | Baseline second (ns) |
| --- | ---: | ---: | ---: | ---: |
| Owned fixed `[u32; 8]` | 7.59 | 4.19 | 4.16 | 7.27 |
| Owned fixed `[u32; 64]` | 50.59 | 26.80 | 26.30 | 48.74 |
| Owned three-byte varint `[u32; 64]` | 207.56 | 187.69 | 172.06 | 213.10 |
| Owned one-byte varint `[u32; 64]` | 153.02 | 146.50 | 137.33 | 151.47 |
| Owned variable-length `[String; 16]` | 1174.49 | 812.49 | 787.75 | 1147.29 |
| Owned fixed-length-prefix `[String; 16]` | 1175.87 | 746.42 | 779.55 | 1150.99 |
| Owned truncated `[String; 16]` | 1101.49 | 743.49 | 851.18 | 1068.20 |
| Borrowed variable-length `[&str; 16]` | 242.80 | 234.36 | 281.85 | 253.06 |
| Borrowed fixed-length-prefix `[&str; 16]` | 135.89 | 120.55 | 120.04 | 117.76 |
| Owned bulk `[u8; 4096]` | 244.15 | 241.34 | 233.06 | 242.27 |
| Borrowed bulk `[u8; 4096]` | 245.62 | 233.78 | 231.13 | 243.56 |

Both borrowed-string workloads exceeded the baseline in one of the two runs. The paired measurements below cover the decoder after further changes to each string path.

## Native decoder with encoding-specific string paths

Two paired runs compare the `b913de3` native baseline with the decoder that reads uniform short varint arrays, validates buffered fixed-prefix strings as a group, and validates buffered variable-prefix strings individually. Each run collected 128 alternating pairs per workload on the same pinned logical CPU. Process samples recorded no overlapping Rust builds or lint jobs. The sibling logical CPU was at least 96.97% idle in the observed intervals.

Each cell is the change in elapsed time relative to the baseline. The combined analysis takes medians over consecutive blocks of eight pairs, then uses exact sign-test intervals over the 32 block medians with a Bonferroni correction for the 11 workloads. This preserves alternation within each block and reduces sensitivity to nearby samples. Negative elapsed-time changes favor the candidate.

| Native workload | Run 1 median | Run 2 median | Combined block median | Simultaneous 95% interval |
| --- | ---: | ---: | ---: | ---: |
| Owned fixed `[u32; 8]` | -45.91% | -46.14% | -46.12% | [-46.24%, -45.86%] |
| Owned fixed `[u32; 64]` | -49.52% | -58.49% | -50.89% | [-59.10%, -49.43%] |
| Owned three-byte varint `[u32; 64]` | -86.50% | -87.28% | -87.01% | [-87.84%, -86.58%] |
| Owned one-byte varint `[u32; 64]` | -62.71% | -61.46% | -62.34% | [-62.92%, -61.21%] |
| Owned variable-prefix `[String; 16]` | -12.85% | -15.76% | -14.63% | [-15.57%, -12.34%] |
| Owned fixed-prefix `[String; 16]` | -15.50% | -13.51% | -14.01% | [-16.18%, -12.85%] |
| Owned truncated `[String; 16]` | -19.78% | -20.11% | -19.64% | [-20.50%, -19.07%] |
| Borrowed variable-prefix `[&str; 16]` | -10.29% | -11.50% | -11.12% | [-12.25%, -9.37%] |
| Borrowed fixed-prefix `[&str; 16]` | -12.82% | -13.46% | -13.23% | [-13.85%, -12.37%] |
| Owned bulk `[u8; 4096]` | -0.54% | -1.14% | -0.80% | [-1.45%, -0.20%] |
| Borrowed bulk `[u8; 4096]` | -2.29% | -1.13% | -1.55% | [-2.28%, -0.50%] |

All 11 workloads had lower medians in both runs, and all combined intervals were below zero. The closest result was the owned bulk-byte case. Its first run considered separately had an upper endpoint of `+0.019%`; the combined block interval was `[-1.45%, -0.20%]`.
