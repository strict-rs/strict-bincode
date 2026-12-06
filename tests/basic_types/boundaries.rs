//! Native wire invariants tested through public codecs.

use core::any;
use core::array::from_fn;
use core::fmt::Debug;
use core::num::NonZeroU16;
use core::ops::Bound;
use core::ops::Range;
use core::ops::RangeInclusive;
use core::ptr::eq as ptr_eq;

use bincode::Decode;
use bincode::config as bincode_config;
use bincode::config::standard;
use bincode::de::read::BorrowReader;
use bincode::de::read::Reader;
use bincode::de::read::SliceReader;
use bincode::error::AllowedEnumVariants;
use bincode::error::DecodeError;
use bincode::error::EncodeError;
use bincode::error::IntegerType;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

/// Check the full decoder result, retaining the native success or error for diagnostics.
type DecodeOutcome<T> = Result<(T, usize), DecodeError>;
/// Preserve each observation from a fixed-length series of reads.
type StreamOutcomes<T, const N: usize> = [Result<T, DecodeError>; N];
/// Retain the whole read series on success and in the diagnostic.
type StreamCheck<T, const N: usize> = Result<StreamOutcomes<T, N>, Box<PredicateFailure<StreamOutcomes<T, N>>>>;

/// Expose the full buffer only after the first read, as a streaming reader would after a refill.
struct RefillReader<'a> {
  input:          SliceReader<'a>,
  initial_buffer: Option<usize>,
}

impl<'a> RefillReader<'a> {
  fn new(input: &'a [u8], initial_buffer: usize) -> Self {
    Self {
      input: SliceReader::new(input), initial_buffer: Some(initial_buffer)
    }
  }
}

impl Reader for RefillReader<'_> {
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    self.input.read(bytes)?;
    self.initial_buffer = None;
    Ok(())
  }

  fn peek_read(&mut self, count: usize) -> Option<&[u8]> {
    self
      .input
      .peek_read(self.initial_buffer.map_or(count, |available| count.min(available)))
  }

  fn consume(&mut self, count: usize) {
    self.input.consume(count);
  }
}

/// Retain all sequential decode outcomes and require the reader to end exactly after the expected
/// prefix.
fn verify_stream_end<T: Decode<()> + Debug, const N: usize, R: Reader>(
  reader: &mut R,
  context: &'static str,
  matches_prefix: impl FnOnce(&[Result<T, DecodeError>]) -> bool,
) -> StreamCheck<T, N> {
  let decoded = from_fn(|_| bincode::decode_from_reader::<T, _, _>(&mut *reader, standard()));
  ensure_that(decoded, context, |observed| {
    observed.split_last().is_some_and(|(end, prefix)| {
      matches!(
        end,
        Err(DecodeError::UnexpectedEnd {
          additional: 1
        })
      ) && matches_prefix(prefix)
    })
  })
  .map_err(Box::new)
}

#[test]
fn borrowed_ranges_preserve_both_endpoints_and_detect_a_short_endpoint() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  type Ranges<'de> = (Range<&'de str>, RangeInclusive<&'de str>);
  let complete = bincode::borrow_decode_from_slice::<Ranges<'_>, _>(b"\x01a\x01b\x01c\x01d", standard());
  let truncated = bincode::borrow_decode_from_slice::<Ranges<'_>, _>(b"\x01a\x01b\x01c\x01", standard());
  ensure_that((complete, truncated), "range decoding preserves ordered borrowed endpoints and rejects missing endpoint bytes", |observed| {
    matches!(observed, (Ok(((exclusive, inclusive), 8)), Err(DecodeError::UnexpectedEnd { additional: 1 }))
      if *exclusive == ("a".."b") && *inclusive == ("c"..="d"))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn slice_array_read_keeps_input_available_after_a_short_read() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  type Read<const N: usize> = Result<[u8; N], DecodeError>;
  #[allow(
    clippy::single_call_fn,
    reason = "exercises the generic Reader contract with a borrowed reader as the input type"
  )]
  fn fixed_reads<R: Reader>(mut reader: R) -> (Read<4>, Read<2>, Read<1>, Read<0>) {
    (reader.read_array(), reader.read_array(), reader.read_array(), reader.read_array())
  }

  let mut reader = SliceReader::new(&[1, 2, 3]);
  let (too_long, prefix, tail, empty) = fixed_reads(&mut reader);
  let dynamic: &mut dyn Reader = &mut reader;
  let at_end = dynamic.read(&mut [0]);
  ensure_that((too_long, prefix, tail, empty, at_end), "fixed-size reads advance only when the whole request fits", |observed| {
    matches!(
      observed,
      (
        Err(DecodeError::UnexpectedEnd {
          additional: 1
        }),
        Ok([1, 2]),
        Ok([3]),
        Ok([]),
        Err(DecodeError::UnexpectedEnd {
          additional: 1
        })
      )
    )
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn fixed_string_prefix_preserves_byte_order_and_reports_a_short_prefix() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let big_endian = standard().with_fixed_int_encoding().with_big_endian();
  let wire = b"\0\0\0\0\0\0\0\x03foo\x09";
  let borrowed = bincode::borrow_decode_from_slice::<&str, _>(wire, big_endian);
  let short = bincode::borrow_decode_from_slice::<&str, _>(b"\0\0\0\0\0\0", big_endian);
  let limited = bincode::borrow_decode_from_slice::<&str, _>(wire, big_endian.with_limit::<7>());
  let mut stream = RefillReader::new(wire, 0);
  let owned_length = bincode::decode_from_reader::<u64, _, _>(&mut stream, big_endian);
  let tail = Reader::read_array::<4>(&mut stream);
  ensure_that((borrowed, short, limited, owned_length, tail), "the fixed prefix claims and reads exactly eight bytes", |observed| {
    matches!(
      observed,
      (Ok((decoded, 11)), Err(DecodeError::UnexpectedEnd { additional: 2 }), Err(DecodeError::LimitExceeded), Ok(3), Ok([b'f', b'o', b'o', 9]))
      if wire.get(8..11).is_some_and(|payload| ptr_eq(payload, decoded.as_bytes()))
    )
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn fixed_integer_arrays_preserve_endianness_and_limits_across_reader_paths() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let fixed = standard().with_fixed_int_encoding();
  let exact = fixed.with_limit::<4>();
  let wire = [1, 2, 3, 4, 9];
  let owned = bincode::decode_from_slice::<[u16; 2], _>(&wire, exact);
  let borrowed = bincode::borrow_decode_from_slice::<[u16; 2], _>(&wire, exact.with_big_endian());
  let limited = bincode::decode_from_slice::<[u16; 2], _>(&wire, fixed.with_limit::<3>());
  let mut stream = RefillReader::new(&wire, 1);
  let streamed = bincode::decode_from_reader::<[u16; 2], _, _>(&mut stream, exact);
  let tail = Reader::read_array::<1>(&mut stream);
  ensure_that(
    (owned, borrowed, limited, streamed, tail),
    "fixed integer arrays claim exactly their wire width and preserve the following field",
    |observed| {
      matches!(
        observed,
        (Ok(([0x0201, 0x0403], 4)), Ok(([0x0102, 0x0304], 4)), Err(DecodeError::LimitExceeded), Ok([0x0201, 0x0403]), Ok([9]))
      )
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn bulk_byte_arrays_claim_the_whole_budget_before_reading() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::BorrowDecode as _;
  use bincode::de::BorrowDecoder as _;
  use bincode::de::DecoderImpl;

  let wire = &[1, 2, 3, 4, 0xa5];
  let exact = bincode::decode_from_slice::<[u8; 4], _>(wire, standard().with_limit::<4>());
  let mut decoder = DecoderImpl::new(SliceReader::new(wire), standard().with_limit::<3>(), ());
  let rejected = <[u8; 4]>::borrow_decode(&mut decoder);
  let unread_wire = decoder.borrow_reader().take_bytes(wire.len());
  ensure_that((exact, rejected, unread_wire), "the bulk decoder rejects insufficient budget before consuming any input", |observed| {
    matches!(observed, (Ok(([1, 2, 3, 4], 4)), Err(DecodeError::LimitExceeded), Ok([1, 2, 3, 4, 0xa5])))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn truncated_fixed_integer_array_preserves_the_first_unread_byte() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let mut stream = SliceReader::new(&[1, 2, 3]);
  let outcome = bincode::decode_from_reader::<[u16; 2], _, _>(&mut stream, standard().with_fixed_int_encoding());
  let leftover = Reader::read_array::<1>(&mut stream);
  ensure_that((outcome, leftover), "a truncated array consumes only its complete integers", |observed| {
    matches!(
      observed,
      (
        Err(DecodeError::UnexpectedEnd {
          additional: 1
        }),
        Ok([3])
      )
    )
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn unsigned_varint_arrays_preserve_wire_widths_and_short_read_errors() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = standard().with_limit::<8>();
  let short = bincode::decode_from_slice::<[u32; 2], _>(&[7, 250, 0xa5], config);
  let wide = bincode::borrow_decode_from_slice::<[u32; 2], _>(&[7, 251, 44, 1, 0xa5], config);
  let truncated = bincode::decode_from_slice::<[u32; 2], _>(&[7, 251, 44], config);
  ensure_that(
    (short, wide, truncated),
    "the array fast path consumes precisely its one-byte values and wider values retain scalar behavior",
    |observed| {
      matches!(
        observed,
        (
          Ok(([7, 250], 2)),
          Ok(([7, 300], 4)),
          Err(DecodeError::UnexpectedEnd {
            additional: 1
          })
        )
      )
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn uniform_tagged_varint_arrays_preserve_endianness_and_the_suffix() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = standard().with_limit::<8>();
  let little = bincode::decode_from_slice::<[u32; 2], _>(&[251, 44, 1, 251, 240, 1, 0xa5], config);
  let big = bincode::borrow_decode_from_slice::<[u32; 2], _>(&[251, 1, 44, 251, 1, 240, 0xa5], config.with_big_endian());
  ensure_that((little, big), "uniform two-byte payloads decode in both byte orders and consume exactly six bytes", |trial_subject| {
    let (ref little_result, ref big_result) = *trial_subject;
    little_result.as_ref().is_ok_and(|&observed| observed == ([300, 496], 6))
      && big_result.as_ref().is_ok_and(|&observed| observed == ([300, 496], 6))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn tagged_varint_arrays_fall_back_when_payload_widths_differ() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let mixed_wire = [251, 44, 1, 7, 0xa5, 0xa5];
  let reserved_wire = [255, 0, 0, 0, 0, 0];
  let mixed = bincode::decode_from_slice::<[u32; 2], _>(&mixed_wire, standard());
  let reserved = bincode::decode_from_slice::<[u32; 2], _>(&reserved_wire, standard());
  ensure_that((mixed, reserved), "mixed widths preserve array order and reserved first tags keep their original error", |observed| {
    matches!(
      *observed,
      (
        Ok(([300, 7], 4)),
        Err(DecodeError::InvalidIntegerType {
          expected: IntegerType::U32, found: IntegerType::Reserved
        })
      )
    )
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn fixed_string_array_batches_validate_only_the_consumed_input() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = standard().with_fixed_int_encoding();
  let wire = b"\x01\0\0\0\0\0\0\0a\x02\0\0\0\0\0\0\0\xc3\xa9\xa5";
  let valid = bincode::borrow_decode_from_slice::<[&str; 2], _>(wire, config);
  let truncated = bincode::borrow_decode_from_slice::<[&str; 2], _>(wire.get(..18).unwrap_or_default(), config);
  let split_sequence = bincode::borrow_decode_from_slice::<[&str; 2], _>(b"\x01\0\0\0\0\0\0\0\xc3\x01\0\0\0\0\0\0\0\xa9", config);
  ensure_that(
    (valid, truncated, split_sequence),
    "a fixed string array validates the UTF-8 boundaries and leaves the suffix unread",
    |observed| {
      matches!(
        *observed,
        (
          Ok(([first, second], 19)),
          Err(DecodeError::UnexpectedEnd { additional: 1 }),
          Err(DecodeError::Utf8 { inner }),
        )
        if wire.get(8..9).is_some_and(|bytes| ptr_eq(bytes, first.as_bytes()))
          && wire.get(17..19).is_some_and(|bytes| ptr_eq(bytes, second.as_bytes()))
          && inner.valid_up_to() == 0
          && inner.error_len().is_none()
      )
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn a_non_ascii_length_prefix_uses_scalar_borrowed_string_decoding() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = b"\x80\0\0\0\0\0\0\0xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\0\0\0\0\0\0\0\0\xa5";
  let decoded = bincode::borrow_decode_from_slice::<[&str; 2], _>(wire, standard().with_fixed_int_encoding());
  ensure_that(decoded, "a valid binary length can contain a non-ASCII byte while its string stays borrowed", |observed| {
    matches!(*observed, Ok(([payload, ""], 144))
      if payload.len() == 128 && wire.get(8..136).is_some_and(|bytes| ptr_eq(bytes, payload.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}

/// A borrowing reader that exposes exact payloads and keeps the default optional lookahead.
struct ExactBorrowReader<'a>(SliceReader<'a>);

impl Reader for ExactBorrowReader<'_> {
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    self.0.read(bytes)
  }
}

impl<'a> BorrowReader<'a> for ExactBorrowReader<'a> {
  fn take_bytes(&mut self, length: usize) -> Result<&'a [u8], DecodeError> {
    self.0.take_bytes(length)
  }
}

#[test]
fn string_arrays_support_borrowing_readers_without_lookahead() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::BorrowDecode as _;
  use bincode::de::BorrowDecoder as _;
  use bincode::de::DecoderImpl;

  let mut decoder = DecoderImpl::new(ExactBorrowReader(SliceReader::new(b"\x01a\x01b\xa5")), standard(), ());
  let fields = <[&str; 2]>::borrow_decode(&mut decoder);
  let suffix = decoder.borrow_reader().take_bytes(1);
  ensure_that((fields, suffix), "a reader can return borrowed strings without exposing the entire buffer", |observed| {
    matches!(*observed, (Ok(["a", "b"]), Ok([0xa5])))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn bounded_and_empty_borrowed_string_arrays_use_the_same_byte_budget() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let empty = bincode::borrow_decode_from_slice::<[&str; 0], _>(&[0xff], standard().with_limit::<0>());
  let wire = b"\x01a\x01b";
  let bounded = bincode::borrow_decode_from_slice::<[&str; 2], _>(wire, standard().with_limit::<64>());
  let rejected = bincode::borrow_decode_from_slice::<[&str; 2], _>(wire, standard().with_limit::<1>());
  ensure_that((empty, bounded, rejected), "borrowed arrays enforce the byte reservation while empty arrays consume no input", |observed| {
    matches!(*observed, (Ok(([], 0)), Ok((["a", "b"], 4)), Err(DecodeError::LimitExceeded)))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn invalid_character_reports_the_read_bytes_and_truncation_keeps_its_shortfall() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let leading = bincode::decode_from_slice::<char, _>(&[0xff], standard());
  let continuation = bincode::decode_from_slice::<char, _>(&[0xc3, 0x28], standard());
  let truncated = bincode::decode_from_slice::<char, _>(&[0xf0, 0x9f], standard());
  ensure_that((leading, continuation, truncated), "character decoding distinguishes invalid UTF-8 from an incomplete read", |observed| {
    matches!(
      *observed,
      (
        Err(DecodeError::InvalidCharEncoding([0xff, 0, 0, 0])),
        Err(DecodeError::InvalidCharEncoding([0xc3, 0x28, 0, 0])),
        Err(DecodeError::UnexpectedEnd {
          additional: 2
        }),
      )
    )
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn borrowed_wrapper_codecs_preserve_input_storage_and_short_reads() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use core::cell::Cell;
  use core::cell::RefCell;
  use core::cmp::Reverse;
  use core::num::Wrapping;

  type Wrapped<'a> = (Wrapping<u8>, Reverse<&'a str>, Cell<&'a str>, RefCell<&'a str>);

  let wire = b"\x07\x01a\x01b\x01c\xa5";
  let decoded = bincode::borrow_decode_from_slice::<Wrapped<'_>, _>(wire, standard());
  let short = bincode::borrow_decode_from_slice::<Wrapped<'_>, _>(wire.get(..6).unwrap_or_default(), standard());
  ensure_that((decoded, short), "borrowed wrapper codecs keep their payloads in the input and preserve the last short read", |outcomes| {
    let (
      Ok(((Wrapping(7), Reverse(first), ref middle, ref last), 7)),
      Err(DecodeError::UnexpectedEnd {
        additional: 1,
      }),
    ) = *outcomes
    else {
      return false;
    };
    wire.get(2..3).is_some_and(|bytes| ptr_eq(bytes, first.as_bytes()))
      && wire.get(4..5).is_some_and(|bytes| ptr_eq(bytes, middle.get().as_bytes()))
      && last
        .try_borrow()
        .is_ok_and(|text| wire.get(6..7).is_some_and(|bytes| ptr_eq(bytes, text.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn fixed_big_endian_string_arrays_borrow_each_payload() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = b"\0\0\0\0\0\0\0\x01a\0\0\0\0\0\0\0\x02\xc3\xa9\xa5";
  let decoded = bincode::borrow_decode_from_slice::<[&str; 2], _>(wire, standard().with_fixed_int_encoding().with_big_endian());
  ensure_that(decoded, "big-endian fixed lengths identify the same borrowed UTF-8 ranges", |observed| {
    matches!(*observed, Ok(([first, second], 19))
      if wire.get(8..9).is_some_and(|bytes| ptr_eq(bytes, first.as_bytes()))
        && wire.get(17..19).is_some_and(|bytes| ptr_eq(bytes, second.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn borrowed_string_arrays_report_the_second_elements_decode_error() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::BorrowDecode as _;
  use bincode::de::BorrowDecoder as _;
  use bincode::de::DecoderImpl;
  use bincode::de::read::BorrowReader as _;

  let config = standard();
  let complete = bincode::borrow_decode_from_slice::<[&str; 2], _>(b"\x01a\x01b", config);
  let mut invalid = DecoderImpl::new(SliceReader::new(b"\x01a\x01\xff\xa5"), config, ());
  let invalid_text = <[&str; 2]>::borrow_decode(&mut invalid);
  let suffix = invalid.borrow_reader().take_bytes(1);
  let mut truncated = DecoderImpl::new(SliceReader::new(b"\x01a\x02b"), config, ());
  let short_text = <[&str; 2]>::borrow_decode(&mut truncated);
  let prefix = truncated.borrow_reader().take_bytes(1);
  ensure_that(
    (complete, invalid_text, suffix, short_text, prefix),
    "borrowed arrays preserve scalar decode errors and the reader position",
    |observed| {
      matches!(observed,
      (Ok((["a", "b"], 4)), Err(DecodeError::Utf8 { inner }), Ok([0xa5]), Err(DecodeError::UnexpectedEnd { additional: 1 }), Ok([b'b']))
        if inner.valid_up_to() == 0 && inner.error_len() == Some(1))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn borrowed_string_arrays_leave_the_suffix_after_a_reserved_length_tag() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::BorrowDecode as _;
  use bincode::de::BorrowDecoder as _;
  use bincode::de::DecoderImpl;

  let mut decoder = DecoderImpl::new(SliceReader::new(b"\x01a\xff\xa5"), standard(), ());
  let rejected = <[&str; 2]>::borrow_decode(&mut decoder);
  let suffix = decoder.borrow_reader().take_bytes(1);
  ensure_that((rejected, suffix), "a reserved second length tag is consumed and retains its integer-type error", |observed| {
    matches!(
      observed,
      (
        Err(DecodeError::InvalidIntegerType {
          expected: IntegerType::U64, found: IntegerType::Reserved
        }),
        Ok([0xa5])
      )
    )
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn native_writer_reports_when_the_next_field_does_not_fit() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let mut bytes = [0; 1];
  let mut writer = bincode::enc::write::SliceWriter::new(&mut bytes);
  let outcome = bincode::encode_into_writer((1_u8, 2_u8), &mut writer, standard());
  let written = writer.bytes_written();
  ensure_that((outcome, written, bytes), "the native Writer API retains the completed first field", |observed| {
    matches!(observed, (Err(EncodeError::UnexpectedEnd), 1, [1]))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn reborrowed_decoder_shares_the_read_cursor_and_budget_with_its_new_context() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::BorrowDecode as _;
  use bincode::config::Config as _;
  use bincode::de::BorrowDecoder;
  use bincode::de::Decoder as _;
  use bincode::de::DecoderImpl;

  type ContextReads<'de> = (Option<usize>, Result<&'de str, DecodeError>, Result<u8, DecodeError>);
  #[allow(
    clippy::single_call_fn,
    reason = "exercises contextual decoding through a generic borrowed decoder"
  )]
  fn contextual_reads<'de>(mut decoder: impl BorrowDecoder<'de>) -> ContextReads<'de> {
    let limit = decoder.config().limit();
    let text = <&str>::borrow_decode(&mut decoder);
    let byte = u8::decode(&mut decoder);
    (limit, text, byte)
  }

  let wire = b"\x03foo\x07\x09";
  let mut decoder = DecoderImpl::new(SliceReader::new(wire), standard().with_limit::<12>(), "outer");
  let (configured_limit, first, second) = contextual_reads(&mut decoder.with_context("inner"));
  let overflow = u8::decode(&mut decoder);
  let outer = *decoder.context();
  ensure_that((configured_limit, first, second, overflow, outer), "reborrowing retains the original budget and storage", |observed| {
    matches!(observed, (Some(12), Ok(text), Ok(7), Err(DecodeError::LimitExceeded), "outer")
      if wire.get(1..4).is_some_and(|prefix| ptr_eq(prefix, text.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn reborrowed_encoder_passes_the_callers_configuration_to_custom_codecs() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::Encode as _;
  use bincode::config::Config as _;
  use bincode::enc::Encoder;
  use bincode::enc::EncoderImpl;
  use bincode::enc::write::SliceWriter;
  use bincode::enc::write::Writer as _;

  type EncoderWrites = (bincode_config::Endianness, Result<(), EncodeError>, Result<(), EncodeError>);
  #[allow(
    clippy::single_call_fn,
    reason = "exercises a custom codec that receives an encoder reborrow as its generic encoder type"
  )]
  fn encode_fields(mut encoder: impl Encoder) -> EncoderWrites {
    let endian = encoder.config().endianness();
    let first = 0x0102_u16.encode(&mut encoder);
    let second = encoder.writer().write(&[3]);
    (endian, first, second)
  }

  let mut bytes = [0; 2];
  let mut encoder = EncoderImpl::new(SliceWriter::new(&mut bytes), standard().with_big_endian().with_fixed_int_encoding());
  let (endian, first, second) = encode_fields(&mut encoder);
  ensure_that((endian, first, second, bytes), "custom codec reborrows preserve the selected byte order and writer errors", |observed| {
    matches!(observed, (bincode_config::Endianness::Big, Ok(()), Err(EncodeError::UnexpectedEnd), [1, 2]))
  })
  .map(drop)
  .map_err(Box::new)
}

fn decode_rejection<T: Decode<()> + Debug>(
  bytes: &[u8],
  context: &'static str,
  rejects: impl FnOnce(&DecodeError) -> bool,
) -> Result<DecodeOutcome<T>, PredicateFailure<DecodeOutcome<T>>> {
  ensure_that(bincode::decode_from_slice::<T, _>(bytes, standard()), context, |outcome| outcome.as_ref().is_err_and(rejects))
}

#[test]
fn overflowing_budget_calculations_preserve_the_next_byte() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::de::Decoder as _;
  use bincode::de::DecoderImpl;

  let mut decoder = DecoderImpl::new(SliceReader::new(&[42, 43]), standard().with_limit::<{ usize::MAX }>(), ());
  let container_overflow = decoder.claim_container_read::<u16>(usize::MAX);
  let first = u8::decode(&mut decoder);
  let claim_overflow = decoder.claim_bytes_read(usize::MAX);
  let second = u8::decode(&mut decoder);
  ensure_that(
    (container_overflow, first, claim_overflow, second),
    "overflowing reservations leave the cursor and byte count intact",
    |observed| matches!(observed, (Err(DecodeError::LimitExceeded), Ok(42), Err(DecodeError::LimitExceeded), Ok(43))),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn invalid_boolean_retains_the_input_byte() -> Result<(), PredicateFailure<impl Debug>> {
  decode_rejection::<bool>(&[0xff], "invalid boolean bytes appear in the typed error", |error| {
    matches!(error, DecodeError::InvalidBooleanValue(0xff))
  })
  .map(drop)
}

#[test]
fn byte_decoder_recovers_when_a_reader_initially_has_no_buffered_bytes() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let mut reader = RefillReader::new(&[42, 43], 0);
  verify_stream_end::<u8, 3, _>(&mut reader, "an empty lookahead falls back to reading without skipping or repeating a byte", |prefix| {
    matches!(prefix, [Ok(42), Ok(43)])
  })
  .map(drop)
}

#[test]
fn varint_decoder_reads_the_remaining_payload_after_short_lookahead() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = [251, 0x34, 0x12, 0xa5];
  let mut complete = RefillReader::new(&wire, 2);
  let decoded = bincode::decode_from_reader::<u32, _, _>(&mut complete, standard());
  let suffix = bincode::decode_from_reader::<u8, _, _>(&mut complete, standard());
  let mut truncated = RefillReader::new(&[251, 0x34], 2);
  let rejected = bincode::decode_from_reader::<u32, _, _>(&mut truncated, standard());
  let unread_payload = truncated.peek_read(1).and_then(<[u8]>::first).copied();
  ensure_that(
    (decoded, suffix, rejected, unread_payload),
    "short lookahead retries through the reader and preserves real EOF",
    |observed| {
      matches!(
        observed,
        (
          Ok(0x1234),
          Ok(0xa5),
          Err(DecodeError::UnexpectedEnd {
            additional: 1
          }),
          Some(0x34)
        )
      )
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "alloc")]
#[test]
fn owned_string_uses_the_whole_payload_with_buffered_and_sequential_readers() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = b"\x03foo\x07";
  let buffered = bincode::decode_from_slice::<(String, u8), _>(wire, standard());
  let mut streamed = RefillReader::new(wire, 1);
  let sequential = bincode::decode_from_reader::<(String, u8), _, _>(&mut streamed, standard());
  let truncated = bincode::decode_from_slice::<String, _>(b"\x03fo", standard());
  ensure_that((buffered, sequential, truncated), "the byte vector decoder consumes exactly the string payload", |observed| {
    matches!(observed, (Ok(((first, 7), 5)), Ok((second, 7)), Err(DecodeError::UnexpectedEnd { additional: 1 }))
      if first == "foo" && first == second)
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn invalid_character_retains_the_read_prefix() -> Result<(), PredicateFailure<impl Debug>> {
  decode_rejection::<char>(&[0xc2, b'a'], "a malformed UTF-8 scalar preserves the read bytes", |error| {
    matches!(error, DecodeError::InvalidCharEncoding([0xc2, b'a', 0, 0]))
  })
  .map(drop)
}

#[test]
fn decoding_resumes_after_an_invalid_character_leading_byte() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = [b'A', 0xff, 0xc3, 0xa9];
  let mut reader = SliceReader::new(&wire);
  verify_stream_end::<char, 4, _>(
    &mut reader,
    "an invalid UTF-8 leader consumes one byte and decoding resumes at the next character",
    |prefix| matches!(prefix, [Ok('A'), Err(DecodeError::InvalidCharEncoding([0xff, 0, 0, 0])), Ok('é')]),
  )
  .map(drop)
}

#[test]
fn zero_rejects_the_requested_nonzero_type() -> Result<(), PredicateFailure<impl Debug>> {
  decode_rejection::<NonZeroU16>(&[0], "zero cannot decode as a nonzero u16", |error| {
    matches!(error, DecodeError::NonZeroTypeIsZero {
      non_zero_type: IntegerType::U16
    })
  })
  .map(drop)
}

/// Discriminator errors retain the relevant native type, tag, and accepted range.
fn rejects_variant<T: Decode<()> + Debug>(found: u8, max: u32) -> Result<(), PredicateFailure<impl Debug>> {
  decode_rejection::<T>(&[found], "discriminator exceeds the allowed range for the decoded type", |error| {
    matches!(error, DecodeError::UnexpectedVariant {
      allowed: AllowedEnumVariants::Range { min: 0, max: limit }, found: tag, type_name,
    } if *type_name == any::type_name::<T>() && *limit == max && *tag == u32::from(found))
  })
  .map(drop)
}

#[test]
fn invalid_result_tag_retains_the_range_and_type() -> Result<(), PredicateFailure<impl Debug>> {
  rejects_variant::<Result<u8, u8>>(2, 1)
}

#[test]
fn invalid_bound_tag_retains_the_range_and_type() -> Result<(), PredicateFailure<impl Debug>> {
  rejects_variant::<Bound<u8>>(3, 2)
}

#[test]
fn invalid_option_tag_does_not_reach_the_payload() -> Result<(), PredicateFailure<impl Debug>> {
  rejects_variant::<Option<u8>>(2, 1)
}

#[test]
fn borrowed_result_and_bound_keep_the_input_slice() -> Result<(), PredicateFailure<impl Debug>> {
  let wire = b"\0\x03foo\x02\x03bar";
  let actual = bincode::borrow_decode_from_slice::<(Result<&str, u8>, Bound<&str>), _>(wire, standard());
  ensure_that(actual, "a borrowed tuple returns its nested payloads from the original bytes", |decoded| {
    matches!(decoded, Ok(((Ok(first), Bound::Excluded(second)), 10))
      if wire.get(2..5).is_some_and(|bytes| ptr_eq(bytes, first.as_bytes()))
        && wire.get(7..).is_some_and(|bytes| ptr_eq(bytes, second.as_bytes())))
  })
  .map(drop)
}

#[test]
fn sixteen_field_tuple_preserves_order_and_requires_the_final_field() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  type WideTuple = (u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u8, u16);
  let input: WideTuple = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 256);
  let wire = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 251, 0, 1];
  let [short_wire @ .., _] = wire;
  let config = standard();
  let mut encoded = [0; 18];
  let written = bincode::encode_into_slice(input, &mut encoded, config);
  let mut short_destination = [0xa5; 17];
  let write_error = bincode::encode_into_slice(input, &mut short_destination, config);
  let [accepted_bytes @ .., unwritten] = short_destination;
  let [wire_prefix @ .., _] = short_wire;
  let fields = |((f01, f02, f03, f04, f05, f06, f07, f08, f09, f10, f11, f12, f13, f14, f15, last), consumed): (WideTuple, usize)| {
    ([f01, f02, f03, f04, f05, f06, f07, f08, f09, f10, f11, f12, f13, f14, f15], last, consumed)
  };
  let owned = bincode::decode_from_slice(&wire, config).map(fields);
  let borrowed = bincode::borrow_decode_from_slice(&wire, config).map(fields);
  let truncated =
    (bincode::decode_from_slice(&short_wire, config).map(fields), bincode::borrow_decode_from_slice(&short_wire, config).map(fields));
  ensure_that(
    ((written, encoded), [owned, borrowed], truncated, (write_error, accepted_bytes, unwritten)),
    "the maximum tuple arity preserves field order and propagates final-field errors",
    |trial_subject| {
      let ((ref write_result, ref bytes), ref decoded, ref short_result, ref short_write) = *trial_subject;
      let expected = ([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15], 256, 18);
      matches!(write_result, Ok(18))
        && *bytes == wire
        && decoded
          .iter()
          .all(|outcome| outcome.as_ref().is_ok_and(|actual| *actual == expected))
        && matches!(
          short_result,
          (
            Err(DecodeError::UnexpectedEnd {
              additional: 1
            }),
            Err(DecodeError::UnexpectedEnd {
              additional: 1
            })
          )
        )
        && matches!(short_write, (Err(EncodeError::UnexpectedEnd), completed_prefix, 0xa5) if *completed_prefix == wire_prefix)
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "serde")]
#[test]
fn native_borrow_compat_decodes_serde_text_from_the_input_slice() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::serde::BorrowCompat;

  let wire = b"\x03foo\x07";
  let decoded = bincode::borrow_decode_from_slice::<(BorrowCompat<&str>, u8), _>(wire, standard());
  let short = bincode::borrow_decode_from_slice::<(BorrowCompat<&str>, u8), _>(b"\x03fo", standard());
  ensure_that((decoded, short), "BorrowCompat keeps Serde text borrowed inside a native tuple", |observed| {
    matches!(observed, (Ok(((BorrowCompat(text), 7), 5)), Err(DecodeError::UnexpectedEnd { additional: 1 }))
      if wire.get(1..4).is_some_and(|payload| ptr_eq(payload, text.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn short_slice_write_keeps_the_cursor_at_the_previous_success() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::enc::write::SliceWriter;
  use bincode::enc::write::Writer as _;
  let mut buffer = [0; 3];
  let mut writer = SliceWriter::new(&mut buffer);
  let outcomes = [writer.write(&[1]), writer.write(&[2, 3, 4]), writer.write(&[5, 6])];
  let written = writer.bytes_written();
  ensure_that((outcomes, written, buffer), "a rejected write leaves capacity and completed bytes intact", |observed| {
    matches!(observed, ([Ok(()), Err(EncodeError::UnexpectedEnd), Ok(())], 3, [1, 5, 6]))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn size_writer_rejects_overflow_without_changing_its_count() -> Result<(), PredicateFailure<impl Debug>> {
  use bincode::enc::write::SizeWriter;
  use bincode::enc::write::Writer as _;
  let mut writer = SizeWriter {
    bytes_written: usize::MAX
  };
  let error = writer.write(&[0]);
  ensure_that((error, writer.bytes_written), "a size count that cannot fit stays intact", |observed| {
    matches!(observed, (Err(EncodeError::Other("encoded size exceeds usize")), usize::MAX))
  })
  .map(drop)
}

#[test]
fn slice_adapters_copy_full_blocks_and_the_final_byte() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use bincode::enc::write::SliceWriter;
  use bincode::enc::write::Writer as _;

  let source = from_fn::<_, 129, _>(|index| u8::try_from(index).unwrap_or_default());
  let mut written = [0; 129];
  let written_count = {
    let mut writer = SliceWriter::new(&mut written);
    writer.write(&source).map(|()| writer.bytes_written())
  };
  let mut copied = [0; 129];
  let read = SliceReader::new(&written).read(&mut copied);
  ensure_that(
    (source, written, copied, written_count, read),
    "both slice adapters retain the exact byte order across blocks and tail",
    |observed| matches!(observed, (source_bytes, bytes_written, copied_bytes, Ok(129), Ok(())) if source_bytes == bytes_written && bytes_written == copied_bytes),
  )
  .map(drop)
  .map_err(Box::new)
}
