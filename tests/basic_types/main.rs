//! Verify native codecs for scalar types and feature-gated collections.
#![cfg(test)]

/// Run each fixture as its own test so failures keep the original input and observations.
macro_rules! roundtrip_cases {
  ($($(#[$availability:meta])* $name:ident => $input:expr $(, $compare:expr)?;)+) => {
    $(
      $(#[$availability])*
      #[test]
      fn $name() -> Result<(), Box<strict_test_support::PredicateFailure<impl core::fmt::Debug>>> {
        crate::utils::observe_roundtrip($input, roundtrip_cases!(@compare $($compare)?)).map(drop)
      }
    )+
  };
  (@compare $compare:expr) => { $compare };
  (@compare) => { PartialEq::eq };
}

#[cfg(feature = "alloc")]
mod alloc_types;
mod atomic;
mod boundaries;
#[cfg(feature = "std")]
mod std_types;
pub mod utils;

use core::cell::Cell;
use core::cell::RefCell;
use core::cmp::Reverse;
use core::fmt::Debug;
use core::ops::Bound;
use core::time::Duration;
use std::num::*;

use bincode::config as bincode_config;
use bincode::error as bincode_error;
use bincode::error::DecodeError;
use utils::observe_roundtrip;

roundtrip_cases! {
  roundtrip_unsigned_widths => (5_u8, 5_u16, 5_u32, 5_u64, 5_u128, 5_usize);
  roundtrip_signed_widths => (5_i8, 5_i16, 5_i32, 5_i64, 5_i128, 5_isize);
  roundtrip_f32 => 5.0_f32, |expected, actual| expected.to_bits() == actual.to_bits();
  roundtrip_f64 => 5.0_f64, |expected, actual| expected.to_bits() == actual.to_bits();
  roundtrip_boolean_true => true;
  roundtrip_boolean_false => false;
  roundtrip_tuple_1 => (1_u8,);
  roundtrip_tuple_2 => (1_u8, 2_u8);
  roundtrip_tuple_3 => (1_u8, 2_u8, 3_u8);
  roundtrip_tuple_4 => (1_u8, 2_u8, 3_u8, 4_u8);
  roundtrip_tuple_5 => (1_u8, 2_u8, 3_u8, 4_u8, 5_u8);
  roundtrip_tuple_6 => (1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8);
  roundtrip_tuple_7 => (1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8, 7_u8);
  roundtrip_tuple_8 => (1_u8, 2_u8, 3_u8, 4_u8, 5_u8, 6_u8, 7_u8, 8_u8);
  roundtrip_empty_option => Option::<u32>::None;
  roundtrip_present_option => Option::<u32>::Some(1234);
  roundtrip_success_result => Result::<u32, u8>::Ok(1555);
  roundtrip_failure_result => Result::<u32, u8>::Err(15);
  roundtrip_cell => Cell::<u32>::new(15);
  roundtrip_refcell => RefCell::<u32>::new(15);
  roundtrip_duration => Duration::new(5, 730_023_852);
  roundtrip_exclusive_range => 5_u8..10_u8;
  roundtrip_inclusive_range => 5_u8..=10_u8;
  roundtrip_unbounded => Bound::<usize>::Unbounded;
  roundtrip_included_bound => Bound::<usize>::Included(105);
  roundtrip_excluded_bound => Bound::<usize>::Excluded(5);
  roundtrip_nonzero_u8_absent => NonZeroU8::new(0);
  roundtrip_nonzero_u8_present => NonZeroU8::new(123);
  roundtrip_nonzero_u16_absent => NonZeroU16::new(0);
  roundtrip_nonzero_u16_present => NonZeroU16::new(12345);
  roundtrip_nonzero_u32_absent => NonZeroU32::new(0);
  roundtrip_nonzero_u32_present => NonZeroU32::new(12345);
  roundtrip_nonzero_u64_absent => NonZeroU64::new(0);
  roundtrip_nonzero_u64_present => NonZeroU64::new(12345);
  roundtrip_nonzero_u128_absent => NonZeroU128::new(0);
  roundtrip_nonzero_u128_present => NonZeroU128::new(12345);
  roundtrip_nonzero_usize_absent => NonZeroUsize::new(0);
  roundtrip_nonzero_usize_present => NonZeroUsize::new(12345);
  roundtrip_nonzero_i8_absent => NonZeroI8::new(0);
  roundtrip_nonzero_i8_present => NonZeroI8::new(123);
  roundtrip_nonzero_i16_absent => NonZeroI16::new(0);
  roundtrip_nonzero_i16_present => NonZeroI16::new(12345);
  roundtrip_nonzero_i32_absent => NonZeroI32::new(0);
  roundtrip_nonzero_i32_present => NonZeroI32::new(12345);
  roundtrip_nonzero_i64_absent => NonZeroI64::new(0);
  roundtrip_nonzero_i64_present => NonZeroI64::new(12345);
  roundtrip_nonzero_i128_absent => NonZeroI128::new(0);
  roundtrip_nonzero_i128_present => NonZeroI128::new(12345);
  roundtrip_nonzero_isize_absent => NonZeroIsize::new(0);
  roundtrip_nonzero_isize_present => NonZeroIsize::new(12345);
  roundtrip_wrapping_u8 => Wrapping(5_u8);
  roundtrip_wrapping_u16 => Wrapping(5_u16);
  roundtrip_wrapping_u32 => Wrapping(5_u32);
  roundtrip_wrapping_u64 => Wrapping(5_u64);
  roundtrip_wrapping_u128 => Wrapping(5_u128);
  roundtrip_wrapping_usize => Wrapping(5_usize);
  roundtrip_wrapping_i8 => Wrapping(5_i8);
  roundtrip_wrapping_i16 => Wrapping(5_i16);
  roundtrip_wrapping_i32 => Wrapping(5_i32);
  roundtrip_wrapping_i64 => Wrapping(5_i64);
  roundtrip_wrapping_i128 => Wrapping(5_i128);
  roundtrip_wrapping_isize => Wrapping(5_isize);
  roundtrip_reverse_u8 => Reverse(5_u8);
  roundtrip_reverse_u16 => Reverse(5_u16);
  roundtrip_reverse_u32 => Reverse(5_u32);
  roundtrip_reverse_u64 => Reverse(5_u64);
  roundtrip_reverse_u128 => Reverse(5_u128);
  roundtrip_reverse_usize => Reverse(5_usize);
  roundtrip_reverse_i8 => Reverse(5_i8);
  roundtrip_reverse_i16 => Reverse(5_i16);
  roundtrip_reverse_i32 => Reverse(5_i32);
  roundtrip_reverse_i64 => Reverse(5_i64);
  roundtrip_reverse_i128 => Reverse(5_i128);
  roundtrip_reverse_isize => Reverse(5_isize);
  #[cfg(not(feature = "serde"))]
  roundtrip_large_integer_array => core::array::from_fn::<_, 256, _>(|index| i32::try_from(index).unwrap_or_default());
}

#[test]
fn utf8_character_roundtrips() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  "a\u{c0}\u{c1}\u{c2}\u{c3}\u{c4}\u{c5}\u{c6}\u{c7}\u{c8}\u{c9}\u{ca}\u{cb}\u{cc}\u{cd}\u{ce}\u{cf}\u{d0}\u{d1}\u{d2}\u{d3}\\
               u{d4}\u{d5}\u{d6}\u{d7}\u{d8}\u{d9}\u{da}\u{db}\u{dc}\u{dd}\u{de}\u{df}\u{e0}\u{e1}\u{e2}\u{e3}\u{e4}\u{e5}\u{e6}\u{e7}\\
               u{e8}\u{e9}\u{ea}\u{eb}\u{ec}\u{ed}\u{ee}\u{ef}\u{f0}\u{f1}\u{f2}\u{f3}\u{f4}\u{f5}\u{f6}\u{6587}\u{1f600}\u{1f601}\\
               u{1f602}\u{1f603}"
    .chars()
    .try_for_each(|character| observe_roundtrip(character, PartialEq::eq).map(drop))
}

#[test]
fn encoding_a_mutably_borrowed_refcell_returns_the_borrow_error() -> Result<(), strict_test_support::PredicateFailure<impl Debug>> {
  let cell = RefCell::new(5_u32);
  let mut buffer = [0; 1];
  let while_borrowed = cell
    .try_borrow_mut()
    .map(|_guard| bincode::encode_into_slice(&cell, &mut buffer, bincode_config::standard()));
  let after_release = bincode::encode_into_slice(&cell, &mut buffer, bincode_config::standard());
  strict_test_support::ensure_that((while_borrowed, after_release, buffer), "only an active mutable borrow prevents encoding", |observed| {
    matches!(observed, (Ok(Err(bincode_error::EncodeError::RefCellAlreadyBorrowed { .. })), Ok(1), [5]))
  })
  .map(drop)
}

/// Exercise bytes and UTF-8 with and without the option discriminator.
fn borrowed_length_prefix<T: bincode::Encode + bincode::BorrowDecode<'static, ()> + Debug + PartialEq>(
  payload: T,
  wire: &'static [u8],
) -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let mut buffer = [0; 32];
  let encoded = bincode::encode_into_slice(&payload, &mut buffer, config);
  let decoded = bincode::borrow_decode_from_slice::<T, _>(wire, config);
  strict_test_support::ensure_that(
    (payload, buffer, encoded, decoded),
    "borrowed codec preserves wire bytes and consumed length",
    |closure_subject| {
      let (ref original, ref output_bytes, ref encoding_result, ref decode_result) = *closure_subject;
      encoding_result.as_ref().is_ok_and(|&len| output_bytes.get(..len) == Some(wire))
        && decode_result.as_ref().is_ok_and(|trial_subject| {
          let (ref restored_payload, ref len) = *trial_subject;
          restored_payload == original && *len == wire.len()
        })
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn borrowed_bytes_match_the_wire_format() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  borrowed_length_prefix(&[1, 2, 3, 4, 5, 6, 7][..], &[7, 1, 2, 3, 4, 5, 6, 7])
}

#[test]
fn borrowed_byte_option_matches_the_wire_format() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  borrowed_length_prefix((Some(&[1, 2, 3, 4, 5, 6, 7][..]), None::<&[u8]>), &[1, 7, 1, 2, 3, 4, 5, 6, 7, 0])
}

#[test]
fn borrowed_text_matches_the_wire_format() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  borrowed_length_prefix("Hello world", b"\x0bHello world")
}

#[test]
fn borrowed_text_option_matches_the_wire_format() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  borrowed_length_prefix((Some("Hello world"), None::<&str>), b"\x01\x0bHello world\x00")
}

#[test]
fn byte_arrays_consume_their_payload_without_a_length_prefix() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let standard = bincode_config::standard();
  let fixed = standard.with_fixed_int_encoding();
  let bytes = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
  let wire = [bytes, [255; 10]];
  let mut output = [0; 10];
  let mut single = [0; 1];
  let encoded = bincode::encode_into_slice(bytes, &mut output, standard);
  let encoded_fixed = bincode::encode_into_slice([1_u8], &mut single, fixed);
  let decoded = bincode::decode_from_slice::<[u8; 10], _>(wire.as_flattened(), standard);
  let decoded_fixed = bincode::decode_from_slice::<[u8; 1], _>(&[1, 255], fixed);
  strict_test_support::ensure_that(
    (encoded, encoded_fixed, output, single, decoded, decoded_fixed),
    "byte arrays preserve each byte and leave the suffix unread in both encodings",
    |observed| matches!(observed, (Ok(10), Ok(1), copied, [1], Ok((restored, 10)), Ok(([1], 1))) if *copied == bytes && *restored == bytes),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn duration_carries_nanoseconds_only_when_seconds_remain_in_range() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let observations = [u64::MAX, u64::MAX.saturating_sub(4)].map(|seconds| {
    let mut wire = [0; 14];
    let encoded = bincode::encode_into_slice((seconds, u32::MAX), &mut wire, config);
    let decoded = bincode::decode_from_slice::<Duration, _>(&wire, config);
    (encoded, decoded)
  });
  strict_test_support::ensure_that(
    observations,
    "duration rejects overflow and carries representable nanoseconds into seconds",
    |observed| {
      matches!(observed,
      [(Ok(14), Err(DecodeError::InvalidDuration { secs: u64::MAX, nanos: u32::MAX })), (Ok(14), Ok((duration, 14)))]
      if *duration == Duration::new(u64::MAX, 294_967_295))
    },
  )
  .map(drop)
  .map_err(Box::new)
}
