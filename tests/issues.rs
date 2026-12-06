//! Exercise historical wire-format and derive regressions.
#![cfg(test)]
#![no_std]

#[cfg(all(feature = "derive", feature = "alloc"))]
extern crate alloc;

#[cfg(all(feature = "derive", feature = "alloc"))]
use alloc::boxed::Box;

#[path = "issues/issue_431.rs"]
mod issue_431;

#[path = "issues/issue_427.rs"]
mod issue_427;

#[path = "issues/issue_467.rs"]
mod issue_467;

#[path = "issues/issue_459.rs"]
mod issue_459;

#[path = "issues/issue_474.rs"]
mod issue_474;

#[path = "issues/issue_498.rs"]
mod issue_498;

#[path = "issues/issue_500.rs"]
mod issue_500;

#[path = "issues/issue_523.rs"]
mod issue_523;

#[path = "issues/issue_537.rs"]
mod issue_537;

#[path = "issues/issue_547.rs"]
mod issue_547;

#[path = "issues/issue_570.rs"]
mod issue_570;

#[path = "issues/issue_592.rs"]
mod issue_592;

#[path = "issues/issue_614.rs"]
mod issue_614;

#[cfg(all(feature = "derive", feature = "alloc"))]
use fixture::generic_fixture_roundtrip;

/// Fixtures shared by the derive regressions in this integration test target.
#[cfg(all(feature = "derive", feature = "alloc"))]
pub mod fixture {
  use alloc::boxed::Box;
  use alloc::vec::Vec;
  use core::fmt::Debug;

  use bincode::config as bincode_config;
  use bincode::error::DecodeError;
  use bincode::error::EncodeError;
  use strict_test_support::PredicateFailure;

  type FixtureRoundtrip<T> = (T, &'static [u8], Result<Vec<u8>, EncodeError>, [Result<(T, usize), DecodeError>; 2]);
  /// Preserve the wire fixture, both observed decodes, and the original encoded result.
  type FixtureCheck<T> = Result<FixtureRoundtrip<T>, Box<PredicateFailure<FixtureRoundtrip<T>>>>;

  /// Compare encoded bytes and both complete decodes against the original fixture.
  #[allow(
    clippy::single_call_fn,
    reason = "keeps the fixture comparison separate from running the codecs"
  )]
  fn matches_generic_fixture<T: PartialEq>(trial: &FixtureRoundtrip<T>) -> bool {
    let (ref input_fixture, expected_wire, ref encoding_result, ref read_outcomes) = *trial;
    encoding_result.as_ref().is_ok_and(|bytes| bytes.as_slice() == expected_wire)
      && read_outcomes.iter().all(|read| {
        read.as_ref().is_ok_and(|observation| {
          let (ref restored, consumed) = *observation;
          restored == input_fixture && consumed == expected_wire.len()
        })
      })
  }

  /// Check both decode modes for a derived generic fixture, including encoded byte count.
  pub(super) fn generic_fixture_roundtrip<T>(original: T, wire: &'static [u8]) -> FixtureCheck<T>
  where
    T: bincode::Encode + bincode::Decode<()> + for<'de> bincode::BorrowDecode<'de, ()> + PartialEq + Debug,
  {
    let config = bincode_config::standard();
    let encoded = bincode::encode_to_vec(&original, config);
    let decoded = [
      bincode::decode_from_slice::<T, _>(wire, config),
      bincode::borrow_decode_from_slice(wire, config),
    ];
    strict_test_support::ensure_that(
      (original, wire, encoded, decoded),
      "the derive matches the generic fixture's wire representation",
      matches_generic_fixture,
    )
    .map_err(Box::new)
  }
}
