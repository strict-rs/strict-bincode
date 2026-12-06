//! Measure string-list decoding with a configured byte budget.

use std::hint::black_box;

use bincode::config;
use bincode::error::EncodeError;
use criterion::Criterion;

fn main() -> Result<(), EncodeError> {
  let config = config::standard().with_limit::<100_000>();
  let slice = bincode::encode_to_vec(vec![String::from("Hello world"); 1000], config)?;
  Criterion::default()
    .configure_from_args()
    .bench_function("inline_decoder_claim_bytes_read", |bencher| {
      bencher.iter(|| black_box(bincode::decode_from_slice::<Vec<String>, _>(black_box(&slice), config)));
    })
    .final_summary();
  Ok(())
}
