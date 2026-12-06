//! Wire-format cases shared by the primitive varint codecs.

use core::fmt::Debug;
use core::fmt::Formatter;
use core::fmt::Result as FmtResult;
use core::iter::once;
use core::iter::repeat_n;
use std::boxed::Box;
use std::vec::Vec;

use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

use super::SINGLE_BYTE_MAX;
use super::U16_BYTE;
use super::U32_BYTE;
use super::U64_BYTE;
use super::U128_BYTE;
use crate::VarintWire;
use crate::config::Endianness;
use crate::de::read::Reader as _;
use crate::de::read::SliceReader;
use crate::enc::write::SliceWriter;
use crate::error::DecodeError;
use crate::error::EncodeError;
use crate::error::IntegerType;

/// The native input and the expected and actual outcomes of one wire trial.
struct Trial<Input, Expected, Actual> {
  input:    Input,
  order:    Endianness,
  expected: Expected,
  actual:   Actual,
}

impl<Input: Debug, Expected: Debug, Actual: Debug> Debug for Trial<Input, Expected, Actual> {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    formatter
      .debug_struct("Trial")
      .field("input", &self.input)
      .field("order", &self.order)
      .field("expected", &self.expected)
      .field("actual", &self.actual)
      .finish()
  }
}

type Encoding<T> = Trial<T, Vec<u8>, Result<Option<Vec<u8>>, EncodeError>>;

type EncodingAssertion<T> = Result<Vec<Encoding<T>>, Box<PredicateFailure<Vec<Encoding<T>>>>>;

/// Compare native writer output and length to explicit little-endian wire cases in both byte
/// orders.
fn verify_encodings<T: Copy>(
  cases: impl IntoIterator<Item = (T, Vec<u8>)>,
  encode: impl Fn(&mut SliceWriter<'_>, Endianness, T) -> Result<(), EncodeError>,
) -> EncodingAssertion<T> {
  let mut observations = Vec::new();
  for (input, little_endian) in cases {
    let mut big_endian = little_endian.clone();
    if let Some((_, payload)) = big_endian.split_first_mut() {
      payload.reverse();
    }
    for (endian, expected) in [(Endianness::Big, big_endian), (Endianness::Little, little_endian)] {
      let order = endian;
      let mut buffer = [0; 17];
      let mut writer = SliceWriter::new(&mut buffer);
      let actual = encode(&mut writer, endian, input).map(|()| writer.bytes_written());
      observations.push(Encoding {
        input,
        order,
        expected,
        actual: actual.map(|written| buffer.get(..written).map(<[u8]>::to_vec)),
      });
    }
  }
  ensure_that(observations, "all varint encoders emit the specified tag, payload and length", |trials| {
    trials.iter().all(|trial| {
      trial
        .actual
        .as_ref()
        .is_ok_and(|actual| actual.as_ref() == Some(&trial.expected))
    })
  })
  .map_err(Box::new)
}

/// Select the exact wire words representable by each unsigned input type.
fn unsigned_wire_cases<T: TryFrom<u128>>() -> impl Iterator<Item = (T, Vec<u8>)> {
  type TaggedValues = (u8, usize, &'static [u128]);
  const TAGGED: &[TaggedValues] = &[
    (U16_BYTE, 2, &[251, 300, 500, 700, 888, 1_234, 65_535]),
    (U32_BYTE, 4, &[65_536, 100_000, 1_000_000, 4_294_967_295]),
    (U64_BYTE, 8, &[4_294_967_296, 5_000_000_000, 18_446_744_073_709_551_615]),
    (U128_BYTE, 16, &[18_446_744_073_709_551_616, u128::MAX]),
  ];
  let single_byte = (0..=SINGLE_BYTE_MAX).filter_map(|byte| T::try_from(u128::from(byte)).ok().map(|word| (word, std::vec![byte])));
  single_byte.chain(TAGGED.iter().flat_map(|&(tag, width, integers)| {
    integers.iter().filter_map(move |&integer| {
      let narrowed = T::try_from(integer).ok()?;
      let wire = once(tag).chain(integer.to_le_bytes().into_iter().take(width)).collect();
      Some((narrowed, wire))
    })
  }))
}

/// Keep one table of signed payloads, including both ends of the signed range.
fn signed_wire_cases<T: TryFrom<i128>>() -> impl Iterator<Item = (T, Vec<u8>)> {
  const CASES: &[(i128, &[u8])] = &[
    (0, &[0]),
    (2, &[4]),
    (-1, &[1]),
    (-2, &[3]),
    (256, &[U16_BYTE, 0, 2]),
    (16_000, &[U16_BYTE, 0, 125]),
    (32_766, &[U16_BYTE, 252, 255]),
    (32_767, &[U16_BYTE, 254, 255]),
    (-32_768, &[U16_BYTE, 255, 255]),
    (40_000, &[U32_BYTE, 128, 56, 1, 0]),
    (2_147_483_646, &[U32_BYTE, 252, 255, 255, 255]),
    (2_147_483_647, &[U32_BYTE, 254, 255, 255, 255]),
    (-2_147_483_648, &[U32_BYTE, 255, 255, 255, 255]),
    (3_000_000_000, &[U64_BYTE, 0, 188, 160, 101, 1, 0, 0, 0]),
    (9_223_372_036_854_775_806, &[U64_BYTE, 252, 255, 255, 255, 255, 255, 255, 255]),
    (9_223_372_036_854_775_807, &[U64_BYTE, 254, 255, 255, 255, 255, 255, 255, 255]),
    (-9_223_372_036_854_775_808, &[U64_BYTE, 255, 255, 255, 255, 255, 255, 255, 255]),
    (11_000_000_000_000_000_000, &[U128_BYTE, 0, 0, 152, 98, 112, 179, 79, 49, 1, 0, 0, 0, 0, 0, 0, 0]),
    (i128::MAX.saturating_sub(1), &[
      U128_BYTE, 252, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    ]),
    (i128::MAX, &[
      U128_BYTE, 254, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    ]),
    (i128::MIN, &[
      U128_BYTE, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    ]),
  ];
  CASES
    .iter()
    .filter_map(|&(integer, wire)| T::try_from(integer).ok().map(|narrowed| (narrowed, wire.to_vec())))
}

macro_rules! encode_tests {
  ($($name:ident, $primitive:ty => $encode:ident, $cases:ident);+ $(;)?) => {
    $(
      #[test]
      fn $name() -> Result<(), Box<PredicateFailure<Vec<Encoding<$primitive>>>>> {
        verify_encodings($cases::<$primitive>(), |writer, endian, input| VarintWire::$encode(writer, endian, input)).map(drop)
      }
    )+
  };
}

encode_tests! {
  encode_u16, u16 => encode_u16, unsigned_wire_cases;
  encode_u32, u32 => encode_u32, unsigned_wire_cases;
  encode_u64, u64 => encode_u64, unsigned_wire_cases;
  encode_u128, u128 => encode_u128, unsigned_wire_cases;
  encode_usize, usize => encode_usize, unsigned_wire_cases;
  encode_i16, i16 => encode_i16, signed_wire_cases;
  encode_i32, i32 => encode_i32, signed_wire_cases;
  encode_i64, i64 => encode_i64, signed_wire_cases;
  encode_i128, i128 => encode_i128, signed_wire_cases;
  encode_isize, isize => encode_isize, signed_wire_cases;
}

type DecodeAt<T> = (Result<T, DecodeError>, Option<u8>);
type Decoding<T> = Trial<Vec<u8>, DecodeAt<T>, DecodeAt<T>>;

impl<T: PartialEq> Decoding<T> {
  /// Compare the native success or the full fields of the tested decode error, and observe reader
  /// position.
  #[allow(
    clippy::single_call_fn,
    reason = "checks both decoded output and cursor position for each reader observation"
  )]
  fn matches_wire_contract(&self) -> bool {
    self.actual.1 == self.expected.1
      && match (self.actual.0.as_ref(), self.expected.0.as_ref()) {
        (Ok(actual), Ok(expected)) => actual == expected,
        (Err(actual), Err(expected)) => same_varint_error(actual, expected),
        _ => false,
      }
  }
}

/// Compare the native fields of each error the varint reader can produce on these inputs.
#[allow(
  clippy::single_call_fn,
  reason = "keeps typed read-error comparison independent of the cursor assertion"
)]
fn same_varint_error(actual: &DecodeError, expected: &DecodeError) -> bool {
  if let DecodeError::UnexpectedEnd {
    additional,
  } = *actual
  {
    return matches!(*expected, DecodeError::UnexpectedEnd { additional: expected_additional } if additional == expected_additional);
  }
  if let DecodeError::InvalidIntegerType {
    expected: ref width,
    found: ref tag,
  } = *actual
  {
    return matches!(*expected, DecodeError::InvalidIntegerType { expected: ref expected_width, found: ref expected_tag } if width == expected_width && tag == expected_tag);
  }
  false
}

/// Observe each typed result and an optional byte left at the reader cursor.
fn decode_trial<T>(
  decode: impl FnOnce(&mut SliceReader<'_>, Endianness) -> Result<T, DecodeError>,
  bytes: Vec<u8>,
  endian: Endianness,
  expected: Result<T, DecodeError>,
  expected_remaining: Option<u8>,
) -> Decoding<T> {
  let mut reader = SliceReader::new(&bytes);
  let order = endian;
  let actual = decode(&mut reader, endian);
  let remaining = reader.peek_read(1).and_then(|suffix| suffix.first().copied());
  Decoding {
    input: bytes,
    order,
    expected: (expected, expected_remaining),
    actual: (actual, remaining),
  }
}

type DecodingAssertion<T> = Result<Vec<Decoding<T>>, Box<PredicateFailure<Vec<Decoding<T>>>>>;

/// Check both native reader paths, every supported truncation, and rejection of wider encodings.
fn verify_unsigned_decoding<T: PartialEq + TryFrom<u128>>(
  decode: impl Fn(&mut SliceReader<'_>, Endianness) -> Result<T, DecodeError>,
  widest: usize,
  expected_kind: impl Fn() -> IntegerType,
  peek_kind: impl Fn() -> IntegerType,
) -> DecodingAssertion<T> {
  type PayloadWidth = (u8, usize, fn() -> IntegerType);
  let widths: [PayloadWidth; 5] = [
    (U16_BYTE, 2, || IntegerType::U16),
    (U32_BYTE, 4, || IntegerType::U32),
    (U64_BYTE, 8, || IntegerType::U64),
    (U128_BYTE, 16, || IntegerType::U128),
    (u8::MAX, 17, || IntegerType::Reserved),
  ];
  let mut trials = Vec::new();
  for byte in [0_u8, 10, 250] {
    for endian in [Endianness::Big, Endianness::Little] {
      if let Ok(expected) = T::try_from(u128::from(byte)) {
        trials.push(decode_trial(&decode, std::vec![byte], endian, Ok(expected), None));
      }
    }
  }
  for (tag, width, kind) in widths {
    if width > widest {
      trials.push(decode_trial(
        &decode,
        std::vec![tag],
        Endianness::Little,
        Err(DecodeError::InvalidIntegerType {
          expected: expected_kind(), found: kind()
        }),
        None,
      ));
      let mut peek = std::vec![tag];
      peek.resize(widest.saturating_add(1), 0);
      trials.push(decode_trial(
        &decode,
        peek,
        Endianness::Little,
        Err(DecodeError::InvalidIntegerType {
          expected: peek_kind(), found: kind()
        }),
        Some(tag),
      ));
      continue;
    }

    let wire: Vec<u8> = once(tag).chain(repeat_n(0, width.saturating_sub(1))).chain(once(10)).collect();
    for bytes_present in 0..width {
      let truncated: Vec<u8> = wire.iter().copied().take(bytes_present.saturating_add(1)).collect();
      let remaining = truncated.get(1).copied();
      trials.push(decode_trial(
        &decode,
        truncated,
        Endianness::Little,
        Err(DecodeError::UnexpectedEnd {
          additional: width.saturating_sub(bytes_present)
        }),
        remaining,
      ));
    }
    let shift = u32::try_from(width.saturating_sub(1).saturating_mul(8)).unwrap_or_default();
    for (endian, number) in [(Endianness::Big, 10), (Endianness::Little, 10_u128 << shift)] {
      if let (Ok(exact), Ok(padded)) = (T::try_from(number), T::try_from(number)) {
        trials.push(decode_trial(&decode, wire.clone(), endian, Ok(exact), None));
        let mut with_tail = wire.clone();
        with_tail.resize(widest.saturating_add(2), 0xa5);
        trials.push(decode_trial(&decode, with_tail, endian, Ok(padded), Some(0xa5)));
      }
    }
  }
  ensure_that(trials, "valid, truncated and wide varint outcomes preserve payloads, errors and reader position", |observations| {
    observations.iter().all(Decoding::matches_wire_contract)
  })
  .map_err(Box::new)
}

macro_rules! decode_tests {
  ($($name:ident, $primitive:ty, $bytes:literal, $stream:ident, $peek:ident => $decode:ident);+ $(;)?) => {
    $(
      #[test]
      fn $name() -> Result<(), Box<PredicateFailure<Vec<Decoding<$primitive>>>>> {
        verify_unsigned_decoding(|reader, endian| VarintWire::$decode(reader, endian), $bytes, || IntegerType::$stream, || IntegerType::$peek).map(drop)
      }
    )+
  };
}

decode_tests! {
  decode_u16, u16, 2, U16, U16 => decode_u16;
  decode_u32, u32, 4, U32, U32 => decode_u32;
  decode_u64, u64, 8, U64, U32 => decode_u64;
  decode_u128, u128, 16, U128, Usize => decode_u128;
  decode_usize, usize, 8, Usize, Usize => decode_usize;
}

#[test]
fn signed_varint_errors_preserve_signed_width_and_short_reads() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let unsupported = VarintWire::decode_isize(&mut SliceReader::new(&[U128_BYTE]), Endianness::Little);
  let truncated = VarintWire::decode_isize(&mut SliceReader::new(&[U64_BYTE]), Endianness::Little);
  ensure_that((unsupported, truncated), "signed pointer-sized decoding preserves the signed type and short-read errors", |outcome| {
    matches!(
      outcome,
      (
        Err(DecodeError::InvalidIntegerType {
          expected: IntegerType::Isize, found: IntegerType::I128
        }),
        Err(DecodeError::UnexpectedEnd {
          additional: 8
        }),
      )
    )
  })
  .map(drop)
  .map_err(Box::new)
}
