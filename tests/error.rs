//! Verify error sources and display across the public codec APIs.
#![cfg(test)]

use core::cell;
use core::cell::RefCell;
use core::error as core_error;
use core::error::Error as _;
use core::fmt::Debug;
use core::fmt::Display;
use core::str as core_str;
use core::time::Duration;
use std::error as std_error;
#[cfg(feature = "std")]
use std::io;

use bincode::config as bincode_config;
use bincode::error::AllowedEnumVariants;
use bincode::error::DecodeError;
use bincode::error::EncodeError;
use bincode::error::IntegerType;
#[cfg(feature = "serde")]
use bincode::serde as bincode_serde;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

fn assert_core_error<T: core_error::Error>() {}

/// Compare messages for public errors while retaining each native diagnostic.
fn displays_expected_messages<E: Display>(cases: &[(E, &str)]) -> bool {
  cases.iter().all(|case| {
    let (ref error, expected) = *case;
    error.to_string() == expected
  })
}

#[test]
fn encoding_messages_name_the_failing_operation() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let encoding = [
    (EncodeError::UnexpectedEnd, "writer ran out of storage"),
    (EncodeError::Other("custom writer diagnostic"), "custom writer diagnostic"),
    #[cfg(feature = "alloc")]
    (EncodeError::OtherString("custom owned message".into()), "custom owned message"),
    #[cfg(feature = "std")]
    (EncodeError::InvalidPathCharacters, "path cannot be represented as UTF-8"),
    #[cfg(feature = "std")]
    (
      EncodeError::Io {
        inner: io::Error::other("disk unavailable"), index: 4
      },
      "write failed at byte 4: disk unavailable",
    ),
    #[cfg(feature = "serde")]
    (
      EncodeError::Serde(bincode_serde::EncodeError::SequenceMustHaveLength),
      "Serde must supply a length before writing the sequence or map",
    ),
  ];
  ensure_that(encoding, "encode diagnostics identify the failed operation", |outcome| displays_expected_messages(outcome))
    .map(drop)
    .map_err(Box::new)
}

#[test]
fn decoding_messages_include_wire_values_and_read_progress() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let decoding = [
    (
      DecodeError::UnexpectedEnd {
        additional: 7
      },
      "input ended with 7 more bytes required",
    ),
    (DecodeError::LimitExceeded, "decode byte limit exceeded"),
    (
      DecodeError::InvalidIntegerType {
        expected: IntegerType::U16, found: IntegerType::U64
      },
      "expected u16 wire integer, found u64",
    ),
    (
      DecodeError::NonZeroTypeIsZero {
        non_zero_type: IntegerType::I32
      },
      "zero cannot be decoded as nonzero i32",
    ),
    (
      DecodeError::UnexpectedVariant {
        type_name: "Trail",
        allowed:   &AllowedEnumVariants::Range {
          min: 2, max: 5
        },
        found:     9,
      },
      "unexpected Trail discriminant 9, expected 2 through 5",
    ),
    (
      DecodeError::UnexpectedVariant {
        type_name: "Color", allowed: &AllowedEnumVariants::Allowed(&[3, 5, 7]), found: 9
      },
      "unexpected Color discriminant 9, expected 3, 5, 7",
    ),
    (
      DecodeError::UnexpectedVariant {
        type_name: "Empty", allowed: &AllowedEnumVariants::Allowed(&[]), found: 4
      },
      "unexpected Empty discriminant 4, expected no discriminants",
    ),
    (DecodeError::InvalidCharEncoding([0xd8, 0x0c, 0, 0]), "invalid character bytes d8 0c 00 00"),
    (DecodeError::InvalidBooleanValue(9), "invalid boolean byte 9"),
    (
      DecodeError::ArrayLengthMismatch {
        required: 8, found: 3
      },
      "array requires 8 elements, found 3",
    ),
    (DecodeError::OutsideUsizeRange(u64::MAX), "integer 18446744073709551615 exceeds this target's usize range"),
    (
      DecodeError::EmptyEnum {
        type_name: "Empty"
      },
      "enum Empty has no variants to decode",
    ),
  ];

  ensure_that(decoding, "decode diagnostics include their wire values and byte counts", |outcome| displays_expected_messages(outcome))
    .map(drop)
    .map_err(Box::new)
}

#[test]
fn decoding_messages_retain_clock_values_and_delegated_diagnostics() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let decoding = [
    (
      DecodeError::InvalidDuration {
        secs: u64::MAX, nanos: 1_000_000_000
      },
      "duration of 18446744073709551615 seconds and 1000000000 nanoseconds overflows",
    ),
    (
      DecodeError::InvalidSystemTime {
        duration: Duration::new(5, 20)
      },
      "Unix epoch plus 5 seconds and 20 nanoseconds is outside the system clock range",
    ),
    #[cfg(feature = "std")]
    (
      DecodeError::CStringNulError {
        position: 3
      },
      "C string contains a nul byte at position 3",
    ),
    #[cfg(feature = "std")]
    (
      DecodeError::Io {
        inner: io::Error::other("short source"), additional: 7
      },
      "read failed with 7 more bytes required: short source",
    ),
    (DecodeError::Other("custom reader diagnostic"), "custom reader diagnostic"),
    #[cfg(feature = "alloc")]
    (DecodeError::OtherString("custom owned decode message".into()), "custom owned decode message"),
    #[cfg(feature = "serde")]
    (DecodeError::Serde(bincode_serde::DecodeError::AnyNotSupported), "Serde's deserialize_any requires a self-describing format"),
  ];

  ensure_that(decoding, "decode diagnostics preserve their clock details and delegated messages", |outcome| {
    displays_expected_messages(outcome)
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn integer_type_names_describe_the_native_wire_widths() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let names = [
    (IntegerType::U8, "u8"),
    (IntegerType::U16, "u16"),
    (IntegerType::U32, "u32"),
    (IntegerType::U64, "u64"),
    (IntegerType::U128, "u128"),
    (IntegerType::Usize, "usize"),
    (IntegerType::I8, "i8"),
    (IntegerType::I16, "i16"),
    (IntegerType::I32, "i32"),
    (IntegerType::I64, "i64"),
    (IntegerType::I128, "i128"),
    (IntegerType::Isize, "isize"),
    (IntegerType::Reserved, "reserved"),
  ];
  ensure_that(names, "integer type formatting distinguishes each width, sign and reserved tag", |outcome| {
    displays_expected_messages(outcome)
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn public_errors_implement_core_error() {
  assert_core_error::<EncodeError>();
  assert_core_error::<DecodeError>();
}

#[test]
fn core_error_sources_are_preserved() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let cell = RefCell::new(());
  let mut output = [0; 1];
  let config = bincode_config::standard();
  let borrowed_cell = cell
    .try_borrow_mut()
    .map(|_guard| bincode::encode_into_slice(&cell, &mut output, config));
  let invalid_text = bincode::borrow_decode_from_slice::<&str, _>(&[1, 0xff], config);
  ensure_that((borrowed_cell, invalid_text), "both errors expose their native core source and readable display", |observed| {
    matches!(observed,
      (Ok(Err(borrow_error)), Err(utf8_error))
        if borrow_error.source().is_some_and(<dyn std_error::Error + 'static>::is::<cell::BorrowError>)
          && utf8_error.source().is_some_and(<dyn std_error::Error + 'static>::is::<core_str::Utf8Error>)
          && borrow_error.to_string().contains("RefCellAlreadyBorrowed")
          && utf8_error.to_string().contains("Utf8"))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn errors_without_native_causes_have_no_source() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let encoding = [
    EncodeError::UnexpectedEnd,
    EncodeError::Other("opaque"),
    #[cfg(feature = "alloc")]
    EncodeError::OtherString("opaque".into()),
    #[cfg(feature = "serde")]
    EncodeError::Serde(bincode_serde::EncodeError::SequenceMustHaveLength),
  ];
  let decoding = [
    DecodeError::LimitExceeded,
    DecodeError::Other("opaque"),
    #[cfg(feature = "alloc")]
    DecodeError::OtherString("opaque".into()),
    #[cfg(feature = "serde")]
    DecodeError::Serde(bincode_serde::DecodeError::AnyNotSupported),
  ];
  ensure_that((encoding, decoding), "errors without a native cause terminate the source chain", |trial_subject| {
    let (ref encode_errors, ref decode_errors) = *trial_subject;
    encode_errors.iter().all(|error| error.source().is_none()) && decode_errors.iter().all(|error| error.source().is_none())
  })
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "std")]
#[test]
fn std_error_sources_are_preserved_through_core_error() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use std::time::SystemTime;
  use std::time::SystemTimeError;
  use std::time::UNIX_EPOCH;

  let encode_io = EncodeError::Io {
    inner: io::Error::other("io failure"), index: 0
  };
  let mut output = [0; 8];
  let encode_time = UNIX_EPOCH
    .checked_sub(Duration::from_secs(1))
    .map(|earlier: SystemTime| bincode::encode_into_slice(earlier, &mut output, bincode_config::standard()));
  let decode_io = DecodeError::Io {
    inner: io::Error::other("opaque decode I/O failure"), additional: 1
  };
  ensure_that(
    (encode_io, encode_time, decode_io),
    "encoding exposes I/O and clock sources and decoding keeps the I/O diagnostic opaque",
    |observed| {
      matches!(observed, (io, Some(Err(time)), decode)
      if io.source().is_some_and(<dyn std_error::Error + 'static>::is::<io::Error>)
        && time.source().is_some_and(<dyn std_error::Error + 'static>::is::<SystemTimeError>)
        && decode.source().is_none()
        && time.to_string().starts_with("system time precedes the Unix epoch"))
    },
  )
  .map(drop)
  .map_err(Box::new)
}
