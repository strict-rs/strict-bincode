//! Measure variable-width integer decoding from slices and buffered readers.

use core::hint::black_box;
use std::io::BufReader;

use bincode::Decode;
use bincode::Encode;
use bincode::config;
use bincode::error::EncodeError;
use criterion::Criterion;
use rand::RngExt as _;
use rand::distr::uniform;

/// Compare the slice and buffered reader using the same encoded integer distribution.
fn integer_readers<T: Decode<()> + Encode + uniform::SampleUniform + PartialOrd + Copy>(
  criterion: &mut Criterion,
  label: &str,
  limit: T,
  zero: T,
) -> Result<(), EncodeError> {
  let mut rng = rand::rng();
  let input: Vec<T> = (0..10_000).map(|_| rng.random_range(zero..limit)).collect();
  let config = config::standard();
  let bytes = bincode::encode_to_vec(input, config)?;
  let _: &mut Criterion = criterion
    .bench_function(&format!("slice_varint_{label}"), |bencher| {
      bencher.iter(|| black_box(bincode::decode_from_slice::<Vec<T>, _>(black_box(&bytes), config)));
    })
    .bench_function(&format!("bufreader_varint_{label}"), |bencher| {
      bencher.iter(|| black_box(bincode::decode_from_reader::<Vec<T>, _, _>(BufReader::new(black_box(bytes.as_slice())), config)));
    });
  Ok(())
}

fn main() -> Result<(), EncodeError> {
  let mut criterion = Criterion::default().configure_from_args();
  integer_readers(&mut criterion, "u8", u8::MAX, 0)?;
  integer_readers(&mut criterion, "u16", u16::MAX, 0)?;
  integer_readers(&mut criterion, "u32", u32::MAX, 0)?;
  integer_readers(&mut criterion, "u64", u64::MAX, 0)?;
  criterion.final_summary();
  drop(criterion);
  Ok(())
}
