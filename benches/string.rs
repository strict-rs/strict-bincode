//! Compare string-heavy messages on native and Serde APIs using the same fixtures.

use std::hint::black_box;

use bincode::Decode;
use bincode::Encode;
use bincode::config as bincode_config;
use bincode::error::EncodeError;
use criterion::Criterion;
use serde::Deserialize;
use serde::Serialize;

/// The mixed string and integer fields from the issue 618 workload.
#[derive(Serialize, Deserialize, Encode, Decode)]
struct Message {
  /// Variable-length repeated numeric strings.
  strings: Vec<String>,
  /// Common text field present on every record.
  title:   String,
  /// Common numeric field present on every record.
  number:  usize,
}

/// Produce messages with increasing string counts and matching scalar fields.
#[allow(
  clippy::single_call_fn,
  reason = "owns the common input distribution used by all string benchmark cases"
)]
fn build_messages(size: usize) -> Vec<Message> {
  (0..size)
    .map(|count| Message {
      strings: (0..count).map(|index| index.to_string().repeat(100)).collect(),
      title:   size.to_string(),
      number:  size,
    })
    .collect()
}

/// Retain each encoder's typed result if the benchmark inputs cannot share a wire representation.
type WireEncoding = Result<Vec<u8>, EncodeError>;

fn main() -> Result<(), Box<(WireEncoding, WireEncoding)>> {
  let messages = build_messages(100);
  let standard = bincode_config::standard();
  let legacy = bincode_config::legacy();
  let encoded = (bincode::serialize(&messages), bincode::encode_to_vec(&messages, legacy));
  let wire = match encoded {
    (Ok(serde_bytes), Ok(native_bytes)) if serde_bytes == native_bytes => serde_bytes,
    outcomes => return Err(Box::new(outcomes)),
  };
  Criterion::default()
    .configure_from_args()
    .bench_function("bench v1-compatible (legacy serde)", |bencher| bencher.iter(|| black_box(bincode::serialize(black_box(&messages)))))
    .bench_function("bench native (standard)", |bencher| {
      bencher.iter(|| black_box(bincode::encode_to_vec(black_box(&messages), standard)));
    })
    .bench_function("bench native (legacy)", |bencher| bencher.iter(|| black_box(bincode::encode_to_vec(black_box(&messages), legacy))))
    .bench_function("bench v1-compatible decode (legacy serde)", |bencher| {
      bencher.iter(|| black_box(bincode::deserialize::<Vec<Message>>(black_box(&wire))));
    })
    .bench_function("bench native decode (legacy)", |bencher| {
      bencher.iter(|| black_box(bincode::decode_from_slice::<Vec<Message>, _>(black_box(&wire), legacy)));
    })
    .final_summary();
  Ok(())
}
