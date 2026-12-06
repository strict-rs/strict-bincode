//! Verify seeded Serde decoding across the slice, native reader, and standard I/O APIs.
#![cfg(test)]
#![cfg(feature = "serde")]

use core::fmt::Debug;

use bincode::Options as _;
use bincode::config as bincode_config;
use bincode::de::read::Reader as _;
use bincode::de::read::SliceReader;
use bincode::error::DecodeError;
use bincode::serde as bincode_serde;
use serde::Deserialize as _;
use serde::de as serde_de;
use serde::de::DeserializeSeed;

const SEEDED_MESSAGE: [u8; 2] = [42, 0xA5];

#[derive(Copy, Clone)]
struct AddToDecoded(u32);

impl<'de> DeserializeSeed<'de> for AddToDecoded {
  type Value = u32;

  fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error>
  where
    D: serde::Deserializer<'de>,
  {
    u32::deserialize(deserializer)?
      .checked_add(self.0)
      .ok_or_else(|| serde_de::Error::custom("seed addition overflowed"))
  }
}

#[test]
fn seeded_slice_and_reader_apis_apply_the_seed() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let seed = AddToDecoded(8);
  let direct_slice = bincode_serde::seed_decode_from_slice(seed, &SEEDED_MESSAGE, config);
  let options_slice = config.allow_trailing_bytes().deserialize_seed(seed, &SEEDED_MESSAGE);
  let mut direct_reader = SliceReader::new(&SEEDED_MESSAGE);
  let mut options_reader = SliceReader::new(&SEEDED_MESSAGE);
  let reader_outcomes = [
    (bincode_serde::seed_decode_from_reader(seed, &mut direct_reader, config), direct_reader.read_array::<1>()),
    (config.deserialize_from_reader_seed(seed, &mut options_reader), options_reader.read_array::<1>()),
  ];
  strict_test_support::ensure_that(
    (direct_slice, options_slice, reader_outcomes),
    "seeded decoders apply the seed and consume only the message",
    |observed| matches!(observed, (Ok((50, 1)), Ok(50), [(Ok(50), Ok([0xA5])), (Ok(50), Ok([0xA5]))])),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn seeded_slice_options_preserve_trailing_byte_policy() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let rejected = config
    .reject_trailing_bytes()
    .deserialize_seed(AddToDecoded(0), &SEEDED_MESSAGE);
  let accepted = config.allow_trailing_bytes().deserialize_seed(AddToDecoded(0), &SEEDED_MESSAGE);
  strict_test_support::ensure_that((rejected, accepted), "seeded slice options honor the trailing-byte policy", |observed| {
    matches!(observed, (Err(DecodeError::Other(_)), Ok(42)))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn seeded_reader_reports_truncated_input() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard().with_fixed_int_encoding();
  let fixture = [1, 2];
  let outcomes = [
    bincode_serde::seed_decode_from_reader(AddToDecoded(0), SliceReader::new(&fixture), config),
    config.deserialize_from_reader_seed(AddToDecoded(0), SliceReader::new(&fixture)),
  ];
  strict_test_support::ensure_that(outcomes, "both seeded readers report the same missing fixed-width bytes", |observed| {
    observed.iter().all(|outcome| {
      matches!(
        outcome,
        Err(DecodeError::UnexpectedEnd {
          additional: 2
        })
      )
    })
  })
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "std")]
#[test]
fn seeded_std_read_apis_apply_the_seed_and_preserve_position() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use std::io::Cursor;
  use std::io::Read as _;

  let config = bincode_config::standard();
  let seed = AddToDecoded(8);
  let mut direct = Cursor::new(SEEDED_MESSAGE);
  let mut options = Cursor::new(SEEDED_MESSAGE);
  let decoded = [
    bincode_serde::seed_decode_from_std_read(seed, &mut direct, config),
    config.deserialize_from_seed(seed, &mut options),
  ];
  let remainder = [direct, options].map(|mut cursor| {
    let position = cursor.position();
    let mut sentinel = [0];
    let read = cursor.read_exact(&mut sentinel);
    (position, read, sentinel)
  });
  strict_test_support::ensure_that((decoded, remainder), "seeded std decoders leave their cursors at the next message", |observed| {
    matches!(observed, ([Ok(50), Ok(50)], [(1, Ok(()), [0xA5]), (1, Ok(()), [0xA5])]))
  })
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "std")]
#[test]
fn seeded_std_read_reports_truncated_input() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use std::io::Cursor;
  use std::io::ErrorKind;

  let config = bincode_config::standard().with_fixed_int_encoding();
  let fixture = [1, 2];
  let outcomes = [
    bincode_serde::seed_decode_from_std_read(AddToDecoded(0), &mut Cursor::new(fixture), config),
    config.deserialize_from_seed(AddToDecoded(0), &mut Cursor::new(fixture)),
  ];
  strict_test_support::ensure_that(outcomes, "both seeded std I/O entry points retain the native short-read error", |read_results| {
    read_results.iter().all(|observed| {
      matches!(observed,
        Err(DecodeError::Io { inner, additional: 4 }) if inner.kind() == ErrorKind::UnexpectedEof
      )
    })
  })
  .map(drop)
  .map_err(Box::new)
}
