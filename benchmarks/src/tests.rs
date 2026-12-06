//! Check that the candidates exercise the same decoding contract as the baseline.

use core::cell::Cell;
use std::rc::Rc;

use bincode::BorrowDecode;
use bincode::Decode;
use bincode::borrow_decode_from_slice;
use bincode::config::Config;
use bincode::config::Configuration;
use bincode::config::IntEncoding;
use bincode::config::Limit;
use bincode::config::LittleEndian;
use bincode::config::Varint;
use bincode::config::standard;
use bincode::de::BorrowDecoder;
use bincode::de::Decoder;
use bincode::de::DecoderImpl;
use bincode::de::read::BorrowReader;
use bincode::de::read::Reader;
use bincode::de::read::SliceReader;
use bincode::decode_from_slice;
use bincode::error::DecodeError;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

use super::ArrayBuilder;
use super::ArrayInit;
use super::CandidateArray;
use super::Hybrid;
use super::Itertools;
use super::hybrid_uses_itertools;

/// Outcomes from the baseline, each individual builder, and the hybrid.
type DecodedArrays<T, const N: usize> = [Result<([T; N], usize), DecodeError>; 4];

/// A failed test retains its native subject without putting large arrays on the error stack.
type Assertion<Subject> = Result<(), Box<PredicateFailure<Subject>>>;

/// The hybrid candidate selects its builder from both measured axes.
#[test]
fn hybrid_selects_array_init_only_for_fixed_elements_without_cleanup() -> Assertion<[bool; 4]> {
  let observed = [
    hybrid_uses_itertools(false, &IntEncoding::Fixed),
    hybrid_uses_itertools(true, &IntEncoding::Fixed),
    hybrid_uses_itertools(false, &IntEncoding::Variable),
    hybrid_uses_itertools(true, &IntEncoding::Variable),
  ];
  ensure_that(observed, "the hybrid rule selects the documented builder for every work class", |result| {
    *result == [false, true, true, true]
  })
  .map(drop)
  .map_err(Box::new)
}

/// Decode identical input with each implementation, retaining all outcomes for comparison.
fn decode_owned_arrays<T: Decode<()>, const N: usize>(input: &[u8], config: impl Config) -> DecodedArrays<T, N> {
  [
    decode_from_slice::<[T; N], _>(input, config),
    decode_from_slice::<CandidateArray<T, ArrayInit, N>, _>(input, config).map(|(decoded, consumed)| (decoded.into_elements(), consumed)),
    decode_from_slice::<CandidateArray<T, Itertools, N>, _>(input, config).map(|(decoded, consumed)| (decoded.into_elements(), consumed)),
    decode_from_slice::<CandidateArray<T, Hybrid, N>, _>(input, config).map(|(decoded, consumed)| (decoded.into_elements(), consumed)),
  ]
}

/// Observe values and byte counts for the benchmark's owned fixed-integer input.
#[test]
fn owned_values_and_byte_counts_match() -> Assertion<DecodedArrays<u32, 8>> {
  let bytes = [42_u32.to_le_bytes(); 8];
  let input = bytes.as_flattened();
  let config = standard().with_fixed_int_encoding().with_limit::<32>();
  ensure_that(
    decode_owned_arrays::<u32, 8>(input, config),
    "each array decoder returns the same elements and consumes the same bytes within the limit",
    |outcomes| {
      outcomes
        .iter()
        .all(|outcome| outcome.as_ref().is_ok_and(|decoded| decoded == &([42; 8], input.len())))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// An empty generic array needs neither input nor any byte budget.
#[test]
fn empty_arrays_consume_zero_bytes() -> Assertion<DecodedArrays<u32, 0>> {
  ensure_that(
    decode_owned_arrays::<u32, 0>(&[42], standard().with_limit::<0>()),
    "each empty array decodes without consuming the next byte",
    |outcomes| {
      outcomes
        .iter()
        .all(|outcome| outcome.as_ref().is_ok_and(|decoded| decoded == &([], 0)))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Initial array size must fit the limit even when the input is also too short.
#[test]
fn array_limit_is_checked_before_decoding_an_element() -> Assertion<DecodedArrays<u32, 8>> {
  ensure_that(
    decode_owned_arrays::<u32, 8>(&[], standard().with_fixed_int_encoding().with_limit::<31>()),
    "the full array claim takes precedence over a later read error",
    |outcomes| {
      outcomes
        .iter()
        .all(|outcome| matches!(outcome, &Err(DecodeError::LimitExceeded)))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Check the timed failure case reaches the missing sixteenth string.
#[test]
fn truncated_strings_report_the_missing_length() -> Assertion<DecodedArrays<String, 16>> {
  let text = [[3, b'a', b'b', b'c']; 15];
  ensure_that(
    decode_owned_arrays::<String, 16>(text.as_flattened(), standard()),
    "all array decoders report one missing length byte after the fifteenth string",
    |outcomes| {
      outcomes.iter().all(|outcome| {
        matches!(
          outcome,
          &Err(DecodeError::UnexpectedEnd {
            additional: 1
          })
        )
      })
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Observe that the borrowing decoders return views of the input rather than copies.
#[test]
fn borrowed_strings_retain_input_identity() -> Assertion<DecodedArrays<&'static str, 2>> {
  const INPUT: &[u8] = b"\x03abc\x03def";
  let config = standard();
  ensure_that(
    [
      borrow_decode_from_slice::<[&str; 2], _>(INPUT, config),
      borrow_decode_from_slice::<CandidateArray<&str, ArrayInit, 2>, _>(INPUT, config)
        .map(|(decoded, consumed)| (decoded.into_elements(), consumed)),
      borrow_decode_from_slice::<CandidateArray<&str, Itertools, 2>, _>(INPUT, config)
        .map(|(decoded, consumed)| (decoded.into_elements(), consumed)),
      borrow_decode_from_slice::<CandidateArray<&str, Hybrid, 2>, _>(INPUT, config)
        .map(|(decoded, consumed)| (decoded.into_elements(), consumed)),
    ],
    "each decoded string points into the input and the decoder consumes both strings",
    |outcomes| {
      outcomes.iter().all(|outcome| {
        outcome.as_ref().is_ok_and(|&(strings, consumed)| {
          strings == ["abc", "def"]
            && consumed == INPUT.len()
            && strings
              .iter()
              .zip([1, 5])
              .all(|(string, offset)| INPUT.get(offset..).is_some_and(|suffix| string.as_ptr() == suffix.as_ptr()))
        })
      })
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Record drops from an unfinished array.
#[derive(Debug)]
struct TrackedDrop(Rc<Cell<usize>>);

impl Drop for TrackedDrop {
  fn drop(&mut self) {
    self.0.set(self.0.get().saturating_add(1));
  }
}

/// Track each element separately so a count alone cannot mask a double drop.
#[derive(Default)]
struct DropTracker {
  /// Number of decode attempts, including the failed element.
  calls: Cell<usize>,
  /// A counter shared with each successfully initialized element.
  drops: [Rc<Cell<usize>>; 4],
}

impl DropTracker {
  /// Fail at the third element with a distinctive error.
  fn decode_element(&self) -> Result<TrackedDrop, DecodeError> {
    let index = self.calls.get();
    self.calls.set(index.saturating_add(1));
    if index == 2 {
      return Err(DecodeError::UnexpectedEnd {
        additional: 7
      });
    }
    self
      .drops
      .get(index)
      .map(|counter| TrackedDrop(Rc::clone(counter)))
      .ok_or(DecodeError::Other("too many array element decodes"))
  }

  /// Retain the outcome beside the calls and drops observed before it returned.
  fn observe(&self, outcome: Result<[TrackedDrop; 4], DecodeError>) -> BuildObservation {
    BuildObservation {
      outcome,
      calls: self.calls.get(),
      drops: self.drops.each_ref().map(|counter| counter.get()),
    }
  }
}

impl<'tracker> Decode<&'tracker DropTracker> for TrackedDrop {
  fn decode<D: Decoder<Context = &'tracker DropTracker>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decoder.context().decode_element()
  }
}

impl<'tracker, 'input> BorrowDecode<'input, &'tracker DropTracker> for TrackedDrop {
  fn borrow_decode<D: BorrowDecoder<'input, Context = &'tracker DropTracker>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Self::decode(decoder)
  }
}

/// A failing build's typed result and the work observed before it returned.
#[derive(Debug)]
struct BuildObservation {
  /// The array or original element decoding failure.
  outcome: Result<[TrackedDrop; 4], DecodeError>,
  /// Number of times the builder called the decoder.
  calls:   usize,
  /// Number of elements the builder dropped before returning.
  drops:   [usize; 4],
}

/// Retain the original error and observe how far a failing builder ran.
fn observe_failure<Builder: ArrayBuilder>() -> BuildObservation {
  let tracker = DropTracker::default();
  tracker.observe(Builder::build(standard().with_fixed_int_encoding(), || tracker.decode_element()))
}

/// Decoder used to observe cleanup with a fresh context for each native call.
type TrackingDecoder<'tracker> = DecoderImpl<SliceReader<'static>, Configuration, &'tracker DropTracker>;

/// Observe cleanup through a native array decoder with a fresh tracker.
fn observe_native_failure(decode: impl FnOnce(&mut TrackingDecoder<'_>) -> Result<[TrackedDrop; 4], DecodeError>) -> BuildObservation {
  let tracker = DropTracker::default();
  let mut decoder = DecoderImpl::new(SliceReader::new(&[]), standard(), &tracker);
  tracker.observe(decode(&mut decoder))
}

/// Check early return and cleanup through both native array entry points and all candidates.
#[test]
fn partial_arrays_drop_once_and_preserve_the_error() -> Assertion<[BuildObservation; 5]> {
  ensure_that(
    [
      observe_native_failure(|decoder| <[TrackedDrop; 4]>::decode(decoder)),
      observe_native_failure(|decoder| <[TrackedDrop; 4]>::borrow_decode(decoder)),
      observe_failure::<ArrayInit>(),
      observe_failure::<Itertools>(),
      observe_failure::<Hybrid>(),
    ],
    "each builder stops at the first error and drops both initialized elements",
    |outcomes| {
      outcomes.iter().all(|observed| {
        matches!(
          observed.outcome,
          Err(DecodeError::UnexpectedEnd {
            additional: 7
          })
        ) && observed.calls == 3
          && observed.drops == [1, 1, 0, 0]
      })
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Count calls to the copying reader interface while retaining native slice behavior.
struct CountingReader<'input> {
  /// Input cursor used by both reader interfaces.
  inner: SliceReader<'input>,
  /// Number of copying reads attempted by the decoder.
  reads: usize,
}

impl Reader for CountingReader<'_> {
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    self.reads = self.reads.saturating_add(1);
    self.inner.read(bytes)
  }
}

impl<'input> BorrowReader<'input> for CountingReader<'input> {
  fn take_bytes(&mut self, length: usize) -> Result<&'input [u8], DecodeError> {
    self.inner.take_bytes(length)
  }
}

/// Decoder that exposes read counts and has exactly enough byte budget for the byte array.
type BulkDecoder<'input> = DecoderImpl<CountingReader<'input>, Configuration<LittleEndian, Varint, Limit<4>>, ()>;

/// Decoded array or native error, together with the number of reads.
type BulkRead = (Result<[u8; 4], DecodeError>, usize);

/// Exercise the native array implementation and retain the outcome and reader calls.
fn observe_bulk_read(input: &[u8], decode: impl FnOnce(&mut BulkDecoder<'_>) -> Result<[u8; 4], DecodeError>) -> BulkRead {
  let reader = CountingReader {
    inner: SliceReader::new(input), reads: 0
  };
  let mut decoder = DecoderImpl::new(reader, standard().with_limit::<4>(), ());
  let outcome = decode(&mut decoder);
  (outcome, decoder.reader().reads)
}

/// Both byte-array paths perform a bulk read, including when the reader reports truncation.
#[test]
fn fixed_byte_arrays_read_once() -> Assertion<[BulkRead; 4]> {
  ensure_that(
    [
      observe_bulk_read(b"abcd", |decoder| <[u8; 4]>::decode(decoder)),
      observe_bulk_read(b"abcd", |decoder| <[u8; 4]>::borrow_decode(decoder)),
      observe_bulk_read(b"a", |decoder| <[u8; 4]>::decode(decoder)),
      observe_bulk_read(b"a", |decoder| <[u8; 4]>::borrow_decode(decoder)),
    ],
    "a single read fills the array or reports the exact shortfall",
    |outcomes| {
      let [owned, borrowed, short_owned, short_borrowed] = outcomes.each_ref();
      [owned, borrowed]
        .into_iter()
        .all(|&(ref outcome, reads)| outcome.as_ref().is_ok_and(|bytes| bytes == b"abcd") && reads == 1)
        && [short_owned, short_borrowed].into_iter().all(|observation| {
          matches!(
            observation,
            &(
              Err(DecodeError::UnexpectedEnd {
                additional: 3
              }),
              1
            )
          )
        })
    },
  )
  .map(drop)
  .map_err(Box::new)
}
