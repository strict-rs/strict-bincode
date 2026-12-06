//! Alternate baseline and candidate batches in one process using the fixed-array fixtures.
//!
//! Compile with explicit `before` and `after` Bincode externs as described in `README.md`.

#[path = "src/fixtures.rs"]
mod fixtures;

use core::any::TypeId;
use core::hint::black_box;
use std::io::Error;
use std::io::Write;
use std::io::stdout;
use std::time::Duration;
use std::time::Instant;

/// Iterations used to estimate an appropriate batch length.
const PROBE: u64 = 4096;
/// Target duration for the slower implementation in each pair.
const BATCH_NANOS: u128 = 4_000_000;
/// Limit iteration batch sizes for very short workloads.
const MAX_BATCH_ITERATIONS: u64 = 1_000_000;
/// Number of alternated measurement pairs for each fixture.
const PAIRS: usize = 128;

/// Time repeated decodes and destruction of their results.
fn time_batch<T>(iterations: u64, decode: &impl Fn() -> T) -> Duration {
  let start = Instant::now();
  for _ in 0..iterations {
    drop(black_box(decode()));
  }
  start.elapsed()
}

/// Write the elapsed times and the shared iteration count for each pair as tab-separated values.
fn compare<Before, After>(
  output: &mut impl Write,
  name: &str,
  before: impl Fn() -> Before,
  after: impl Fn() -> After,
) -> std::io::Result<()> {
  let before_probe = time_batch(PROBE, &before);
  let after_probe = time_batch(PROBE, &after);
  let slowest = before_probe.max(after_probe).as_nanos().max(1);
  let iterations = u128::from(PROBE)
    .saturating_mul(BATCH_NANOS)
    .checked_div(slowest)
    .unwrap_or_default();
  let iterations = u64::try_from(iterations.clamp(128, u128::from(MAX_BATCH_ITERATIONS))).unwrap_or(MAX_BATCH_ITERATIONS);
  for _ in 0..8 {
    let _baseline_warmup = time_batch(iterations, &before);
    let _candidate_warmup = time_batch(iterations, &after);
  }
  for pair in 0..PAIRS {
    let (baseline, candidate) = if pair & 1 == 0 {
      (time_batch(iterations, &before), time_batch(iterations, &after))
    } else {
      let candidate = time_batch(iterations, &after);
      (time_batch(iterations, &before), candidate)
    };
    writeln!(output, "{name}\t{pair}\t{iterations}\t{}\t{}", baseline.as_nanos(), candidate.as_nanos())?;
  }
  Ok(())
}

/// Run the same public decoder entry point and configuration in both versions.
macro_rules! measure_native {
  ($output:ident, $name:literal, $decode:ident, $payload:ty, $wire:expr, $config:ident) => {{
    let bytes: &[u8] = $wire;
    compare(
      &mut $output,
      $name,
      || before::$decode::<$payload, _>(black_box(bytes), before::config::standard().$config()),
      || after::$decode::<$payload, _>(black_box(bytes), after::config::standard().$config()),
    )?
  }};
}

/// Measure each native workload also registered by the Criterion benchmark.
fn main() -> std::io::Result<()> {
  if TypeId::of::<before::error::DecodeError>() == TypeId::of::<after::error::DecodeError>() {
    return Err(Error::other("the paired comparison requires distinct Bincode builds"));
  }
  let mut output = stdout().lock();
  measure_native!(output, "owned_fixed_u32_8", decode_from_slice, [u32; 8], fixtures::FIXED_SMALL.as_flattened(), with_fixed_int_encoding);
  measure_native!(
    output,
    "owned_fixed_u32_64",
    decode_from_slice,
    [u32; 64],
    fixtures::FIXED_LARGE.as_flattened(),
    with_fixed_int_encoding
  );
  measure_native!(
    output,
    "owned_varint_u32_64",
    decode_from_slice,
    [u32; 64],
    fixtures::VARINTS.as_flattened(),
    with_variable_int_encoding
  );
  measure_native!(
    output,
    "owned_single_byte_varint_u32_64",
    decode_from_slice,
    [u32; 64],
    &fixtures::SINGLE_BYTE_VARINTS,
    with_variable_int_encoding
  );
  measure_native!(output, "owned_string_16", decode_from_slice, [String; 16], fixtures::STRINGS.as_flattened(), with_variable_int_encoding);
  measure_native!(
    output,
    "owned_fixed_string_16",
    decode_from_slice,
    [String; 16],
    fixtures::FIXED_STRINGS.as_flattened(),
    with_fixed_int_encoding
  );
  measure_native!(
    output,
    "owned_string_16_truncated",
    decode_from_slice,
    [String; 16],
    fixtures::SHORT_STRINGS.as_flattened(),
    with_variable_int_encoding
  );
  measure_native!(
    output,
    "borrowed_str_16",
    borrow_decode_from_slice,
    [&str; 16],
    fixtures::STRINGS.as_flattened(),
    with_variable_int_encoding
  );
  measure_native!(
    output,
    "borrowed_fixed_str_16",
    borrow_decode_from_slice,
    [&str; 16],
    fixtures::FIXED_STRINGS.as_flattened(),
    with_fixed_int_encoding
  );
  measure_native!(output, "bulk_u8_4096_owned", decode_from_slice, [u8; 4096], &fixtures::BULK_BYTES, with_variable_int_encoding);
  measure_native!(output, "bulk_u8_4096_borrowed", borrow_decode_from_slice, [u8; 4096], &fixtures::BULK_BYTES, with_variable_int_encoding);
  Ok(())
}
