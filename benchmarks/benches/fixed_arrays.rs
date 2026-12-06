//! Compare Bincode's fixed-array decoder with two fallible array builders and their hybrid.

use core::hint::black_box;

use bincode::BorrowDecode;
use bincode::Decode;
use bincode::borrow_decode_from_slice;
use bincode::config::Config;
use bincode::config::standard;
use bincode::decode_from_slice;
use bincode::error::DecodeError;
use bincode_benchmarks::ArrayBuilder;
use bincode_benchmarks::ArrayInit;
use bincode_benchmarks::CandidateArray;
use bincode_benchmarks::Hybrid;
use bincode_benchmarks::Itertools;
use bincode_benchmarks::fixtures::BULK_BYTES;
use bincode_benchmarks::fixtures::FIXED_LARGE;
use bincode_benchmarks::fixtures::FIXED_SMALL;
use bincode_benchmarks::fixtures::FIXED_STRINGS;
use bincode_benchmarks::fixtures::SHORT_STRINGS;
use bincode_benchmarks::fixtures::SINGLE_BYTE_VARINTS;
use bincode_benchmarks::fixtures::STRINGS;
use bincode_benchmarks::fixtures::VARINTS;
use criterion::BenchmarkGroup;
use criterion::Criterion;
use criterion::measurement::WallTime;

/// Return the decoded value and consumed byte count from a public Bincode entry point.
type DecodeOutcome<Decoded> = Result<(Decoded, usize), DecodeError>;

/// Time a decoder with its input and output visible to the benchmark barrier.
fn measure<Decoded>(group: &mut BenchmarkGroup<'_, WallTime>, name: &str, decode: impl Fn() -> DecodeOutcome<Decoded>) {
  let _group = group.bench_function(name, |bencher| bencher.iter(&decode));
}

/// Give each candidate the same observable output as the native array decoder.
fn measure_candidate<T, Builder: ArrayBuilder, const N: usize>(
  group: &mut BenchmarkGroup<'_, WallTime>,
  name: &str,
  decode: impl Fn() -> DecodeOutcome<CandidateArray<T, Builder, N>>,
) {
  measure(group, name, || decode().map(|(decoded, consumed)| (decoded.into_elements(), consumed)));
}

/// Register the same native and candidate codecs through either public decoder entry point.
macro_rules! compare_arrays {
  ($decode:ident, $criterion:ident, $case:ident, $bytes:ident, $config:ident, $element:ident, $len:ident) => {{
    let mut group = $criterion.benchmark_group($case);
    measure(&mut group, "current", || $decode::<[$element; $len], _>(black_box($bytes), $config));
    measure_candidate(&mut group, "array-init", || $decode::<CandidateArray<$element, ArrayInit, $len>, _>(black_box($bytes), $config));
    measure_candidate(&mut group, "itertools", || $decode::<CandidateArray<$element, Itertools, $len>, _>(black_box($bytes), $config));
    measure_candidate(&mut group, "hybrid", || $decode::<CandidateArray<$element, Hybrid, $len>, _>(black_box($bytes), $config));
    group.finish();
  }};
}

/// Compare owned decoding through all four statically dispatched implementations.
fn compare_owned<T: Decode<()>, C: Config, const N: usize>(criterion: &mut Criterion, case: &str, bytes: &[u8], config: C) {
  compare_arrays!(decode_from_slice, criterion, case, bytes, config, T, N);
}

/// Measure the native byte-array specializations against a shared payload.
#[allow(
  clippy::single_call_fn,
  reason = "isolates the native bulk-read group from the generic array candidate comparisons"
)]
fn measure_bulk_bytes(criterion: &mut Criterion) {
  let mut group = criterion.benchmark_group("bulk_u8_4096");
  measure(&mut group, "owned", || decode_from_slice::<[u8; 4096], _>(black_box(&BULK_BYTES), standard()));
  measure(&mut group, "borrowed", || borrow_decode_from_slice::<[u8; 4096], _>(black_box(&BULK_BYTES), standard()));
  group.finish();
}

/// Compare borrowing decoding with the same input lifetime for each implementation.
fn compare_borrowed<'input, T: BorrowDecode<'input, ()>, C: Config, const N: usize>(
  criterion: &mut Criterion,
  case: &str,
  bytes: &'input [u8],
  config: C,
) {
  compare_arrays!(borrow_decode_from_slice, criterion, case, bytes, config, T, N);
}

/// Register the fixed-array workloads and run the selected Criterion mode.
fn main() {
  let fixed = standard().with_fixed_int_encoding();
  let mut criterion = Criterion::default().configure_from_args();
  compare_owned::<u32, _, 8>(&mut criterion, "owned_fixed_u32_8", FIXED_SMALL.as_flattened(), fixed);
  compare_owned::<u32, _, 64>(&mut criterion, "owned_fixed_u32_64", FIXED_LARGE.as_flattened(), fixed);
  compare_owned::<u32, _, 64>(&mut criterion, "owned_varint_u32_64", VARINTS.as_flattened(), standard());
  compare_owned::<u32, _, 64>(&mut criterion, "owned_single_byte_varint_u32_64", &SINGLE_BYTE_VARINTS, standard());
  compare_owned::<String, _, 16>(&mut criterion, "owned_string_16", STRINGS.as_flattened(), standard());
  compare_owned::<String, _, 16>(&mut criterion, "owned_fixed_string_16", FIXED_STRINGS.as_flattened(), fixed);
  compare_owned::<String, _, 16>(&mut criterion, "owned_string_16_truncated", SHORT_STRINGS.as_flattened(), standard());
  compare_borrowed::<&str, _, 16>(&mut criterion, "borrowed_str_16", STRINGS.as_flattened(), standard());
  compare_borrowed::<&str, _, 16>(&mut criterion, "borrowed_fixed_str_16", FIXED_STRINGS.as_flattened(), fixed);
  measure_bulk_bytes(&mut criterion);
  criterion.final_summary();
}
