//! Verify the Serde compatibility options and legacy convenience APIs.
#![cfg(test)]
#![cfg(all(feature = "serde", feature = "alloc"))]

use core::fmt::Debug;
use core::ptr::eq as ptr_eq;

use bincode::Options as _;
use bincode::config as bincode_config;
use bincode::error::DecodeError;
use bincode::serde as bincode_serde;
use serde_derive::Deserialize;
use serde_derive::Serialize;

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
struct TestStruct {
  number:  u32,
  message: String,
  bytes:   Vec<u8>,
}

fn sample() -> TestStruct {
  TestStruct {
    number: 42, message: "hello".to_owned(), bytes: vec![1, 2, 3]
  }
}

#[test]
fn options_readers_preserve_remaining_bytes_and_short_reads() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use bincode::de::read::Reader as _;
  use bincode::de::read::SliceReader;
  use bincode::error::DecodeError;

  let config = bincode_config::standard().with_fixed_int_encoding();
  let mut reader = SliceReader::new(&[42, 0, 0, 0, 0xa5]);
  let decoded = config.deserialize_from_reader::<_, u32>(&mut reader);
  let mut suffix = [0; 1];
  let trailing = reader.read(&mut suffix);
  let truncated = bincode::deserialize_from_reader::<_, u32>(SliceReader::new(&[42, 0]));
  strict_test_support::ensure_that(
    (decoded, trailing, suffix, truncated),
    "unseeded readers consume only their value and expose read failures",
    |observed| {
      matches!(
        observed,
        (
          Ok(42),
          Ok(()),
          [0xa5],
          Err(DecodeError::UnexpectedEnd {
            additional: 2
          })
        )
      )
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn in_place_options_apply_the_same_trailing_policy_to_complete_values() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>>
{
  use bincode::error::DecodeError;
  let config = bincode_config::standard();
  let mut from_prefix = 0_u32;
  let mut exact = 0_u32;
  let mut rejected = 0_u32;
  let accept_prefix = config
    .allow_trailing_bytes()
    .deserialize_in_place(&[42, 0xa5], &mut from_prefix);
  let accept_exact = config.reject_trailing_bytes().deserialize_in_place(&[42], &mut exact);
  let reject_suffix = config.reject_trailing_bytes().deserialize_in_place(&[42, 0xa5], &mut rejected);
  strict_test_support::ensure_that(
    (accept_prefix, accept_exact, reject_suffix, from_prefix, exact),
    "in-place decoding enforces the caller's slice boundary after reading the value",
    |observed| matches!(observed, (Ok(()), Ok(()), Err(DecodeError::Other("Slice had bytes remaining after deserialization")), 42, 42)),
  )
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "std")]
#[test]
fn options_std_writer_and_reader_observe_the_selected_byte_order() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use std::io::Cursor;

  let config = bincode_config::legacy().with_big_endian();
  let mut bytes = Vec::new();
  let encoded = config.serialize_into(&mut bytes, &42_u32);
  let mut cursor = Cursor::new(bytes.as_slice());
  let decoded = config.deserialize_from::<_, u32>(&mut cursor);
  let position = cursor.position();
  strict_test_support::ensure_that(
    (encoded, decoded, bytes, position),
    "the std adapters apply the Options wire format in both directions",
    |observed| matches!(observed, (Ok(()), Ok(42), captured_bytes, 4) if captured_bytes == &[0, 0, 0, 42]),
  )
  .map(drop)
  .map_err(Box::new)
}

/// The legacy encoding of `sample`, including its fixed-width length prefixes.
const LEGACY_SAMPLE: &[u8] = b"\x2a\0\0\0\x05\0\0\0\0\0\0\0hello\x03\0\0\0\0\0\0\0\x01\x02\x03";

/// The standard encoding of `sample`, using one-byte lengths and integers.
const STANDARD_SAMPLE: &[u8] = b"\x2a\x05hello\x03\x01\x02\x03";

#[test]
fn top_level_serde_functions_match_the_legacy_wire_and_size() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use bincode::de::read::SliceReader;

  let input = sample();
  let encoded = bincode::serialize(&input);
  let direct = bincode_serde::encode_to_vec(&input, bincode_config::legacy());
  let size = bincode::serialized_size(&input);
  let decoded = [
    bincode::deserialize::<TestStruct>(LEGACY_SAMPLE),
    bincode::deserialize_from_reader::<_, TestStruct>(SliceReader::new(LEGACY_SAMPLE)),
  ];
  strict_test_support::ensure_that(
    (input, encoded, direct, size, decoded),
    "top-level slice and reader APIs use the legacy representation",
    |observed| {
      matches!(observed, (source_fixture, Ok(encoded_bytes), Ok(direct_bytes), Ok(28), [Ok(slice), Ok(reader)])
      if encoded_bytes == LEGACY_SAMPLE && direct_bytes == LEGACY_SAMPLE && source_fixture == slice && source_fixture == reader)
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn options_use_the_standard_wire_and_enforce_byte_limits() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use bincode::de::read::SliceReader;

  let input = sample();
  let options = bincode::options().with_big_endian();
  let encoded = options.allow_trailing_bytes().serialize(&input);
  let standard = bincode_serde::encode_to_vec(&input, bincode_config::standard());
  let size = options.serialized_size(&input);
  let decoded = options.deserialize_from_reader::<_, TestStruct>(SliceReader::new(STANDARD_SAMPLE));
  let limited = bincode::options().with_limit::<2>().deserialize::<TestStruct>(STANDARD_SAMPLE);
  strict_test_support::ensure_that(
    (input, encoded, standard, size, decoded, limited),
    "options preserve their wire layout and enforce the configured limit",
    |observed| {
      matches!(observed, (source_fixture, Ok(encoded_bytes), Ok(standard_bytes), Ok(11), Ok(decoded_payload), Err(DecodeError::LimitExceeded))
      if encoded_bytes == STANDARD_SAMPLE && standard_bytes == STANDARD_SAMPLE && source_fixture == decoded_payload)
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn fixed_integer_options_observe_each_byte_order() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let integer = 0x0102_0304_u32;
  let options = bincode::options().with_fixed_int_encoding();
  let encoded = [
    options.with_little_endian().serialize(&integer),
    options.with_big_endian().serialize(&integer),
    options.with_native_endian().serialize(&integer),
  ];
  strict_test_support::ensure_that(encoded, "the selected byte order controls fixed-width integer serialization", |observed| {
    matches!(observed, [Ok(little), Ok(big), Ok(native)]
      if little == &integer.to_le_bytes() && big == &integer.to_be_bytes() && native == &integer.to_ne_bytes())
  })
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "std")]
#[test]
fn top_level_serde_std_adapters_use_the_legacy_wire() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use std::io::Cursor;

  let input = sample();
  let mut bytes = Vec::new();
  let encoded = bincode::serialize_into(&mut bytes, &input);
  let decoded = bincode::deserialize_from::<_, TestStruct>(Cursor::new(LEGACY_SAMPLE));
  strict_test_support::ensure_that(
    (input, bytes, encoded, decoded),
    "top-level std adapters preserve the legacy wire",
    |observed| matches!(observed, (source_fixture, captured_bytes, Ok(()), Ok(decoded_payload)) if captured_bytes == LEGACY_SAMPLE && source_fixture == decoded_payload),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn legacy_and_options_slice_adapters_apply_their_trailing_policies() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let wire = [42, 0xff];
  let options = bincode::options().with_fixed_int_encoding();
  let rejected = options.deserialize::<u8>(&wire);
  let allowed = options.allow_trailing_bytes().deserialize::<u8>(&wire);
  let legacy = bincode::deserialize::<u8>(&wire);
  strict_test_support::ensure_that((rejected, allowed, legacy), "trailing-byte rejection follows the selected options", |observed| {
    matches!(observed, (Err(DecodeError::Other("Slice had bytes remaining after deserialization")), Ok(42), Ok(42)))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn legacy_primitive_and_fixed_seed_decode_their_integer() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use core::marker::PhantomData;

  let integer = 12345_u32;
  let wire = integer.to_le_bytes();
  let encoded = bincode::serialize(&integer);
  let decoded = bincode::deserialize::<u32>(&wire);
  let seeded = bincode::options()
    .with_fixed_int_encoding()
    .deserialize_seed(PhantomData::<u32>, &wire);
  strict_test_support::ensure_that(
    (encoded, decoded, seeded),
    "legacy and fixed seed APIs decode the selected integer",
    |observed| matches!(observed, (Ok(encoded_bytes), Ok(decoded_payload), Ok(seeded_payload)) if encoded_bytes == &wire && *decoded_payload == integer && *seeded_payload == integer),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn legacy_in_place_decoding_replaces_both_scalar_and_struct_contents() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>>
{
  let mut integer = 0_u32;
  let mut record = TestStruct {
    number: 0, message: String::new(), bytes: Vec::new()
  };
  let scalar = bincode::deserialize_in_place(&42_u32.to_le_bytes(), &mut integer);
  let compound = bincode::deserialize_in_place(LEGACY_SAMPLE, &mut record);
  strict_test_support::ensure_that(
    (scalar, compound, integer, record),
    "in-place decoding updates the supplied destination",
    |observed| matches!(observed, (Ok(()), Ok(()), 42, decoded_record) if *decoded_record == sample()),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn legacy_options_borrow_the_original_string_payload() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let wire = b"\x0b\0\0\0\0\0\0\0hello world";
  let decoded = bincode_config::legacy().deserialize::<&str>(wire);
  strict_test_support::ensure_that(decoded, "legacy string decoding borrows the original payload", |observed| {
    observed
      .as_ref()
      .is_ok_and(|text| wire.get(8..).is_some_and(|payload| ptr_eq(payload, text.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}
