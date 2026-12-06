//! Compare legacy and native encodings on shared compatibility fixtures.
#![cfg(test)]

use core::fmt::Debug;

use ::rand::RngExt;
use bincode::Options as _;
use bincode::config as bincode_config;
use bincode::config::Config;
use bincode::config::Endianness;
use bincode::config::IntEncoding;
use bincode::error::DecodeError;
use bincode::error::EncodeError;
use bincode::serde as bincode_serde;
use serde::de as serde_de;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

mod membership;
mod misc;
mod rand;
mod sway;

/// Native outcomes for a single API compatibility trial and its selected wire format.
type Trial<T> = (
  Endianness,
  IntEncoding,
  [Result<Vec<u8>, EncodeError>; 3],
  Option<Result<T, DecodeError>>,
  Option<[Result<(T, usize), DecodeError>; 3]>,
);

/// Keep the fixture and the full outcomes for every supported endianness and integer encoding.
type Checks<T> = (T, [Trial<T>; 4]);

pub(crate) type CompatibilityResult<T> = Result<Checks<T>, Box<PredicateFailure<Checks<T>>>>;

/// A fixture that can report all API outcomes for one wire configuration.
pub(crate) trait Compatible: Debug + PartialEq + Sized {
  fn observe(&self, config: impl Config) -> Trial<Self>;
}

impl<T> Compatible for T
where
  T: bincode::Encode
    + bincode::Decode<()>
    + for<'de> bincode::BorrowDecode<'de, ()>
    + serde::Serialize
    + serde_de::DeserializeOwned
    + Debug
    + PartialEq,
{
  fn observe(&self, config: impl Config) -> Trial<Self> {
    let encoded = [
      config.serialize(self),
      bincode::encode_to_vec(self, config),
      bincode_serde::encode_to_vec(self, config),
    ];
    let wire = encoded.first().and_then(|outcome| outcome.as_ref().ok());
    let compat = wire.map(|bytes| config.deserialize(bytes));
    let decodes = wire.map(|bytes| {
      [
        bincode::decode_from_slice(bytes, config),
        bincode::borrow_decode_from_slice(bytes, config),
        bincode_serde::decode_from_slice(bytes, config),
      ]
    });
    (config.endianness(), config.int_encoding(), encoded, compat, decodes)
  }
}

/// Require successful, equal encodings and complete reads of the original value.
#[allow(
  clippy::single_call_fn,
  reason = "keeps the full wire compatibility predicate independent of the configuration matrix"
)]
fn agrees<T: PartialEq>(fixture: &T, trial: &Trial<T>) -> bool {
  let (_, _, ref encoded, ref compat, ref decoded) = *trial;
  let [Ok(ref v1), Ok(ref native), Ok(ref serde)] = *encoded else { return false };
  let Some(Ok(ref compatible)) = *compat else { return false };
  let Some(read_results) = decoded.as_ref() else { return false };
  v1 == native
    && native == serde
    && compatible == fixture
    && read_results.iter().all(|outcome| {
      outcome.as_ref().is_ok_and(|trial_subject| {
        let (ref payload, ref consumed) = *trial_subject;
        payload == fixture && *consumed == v1.len()
      })
    })
}

/// Require the v1-compatible, native and Serde APIs to agree on bytes, payloads and consumption.
pub(crate) fn test_same<T: Compatible>(fixture: T) -> CompatibilityResult<T> {
  let config = bincode_config::legacy();
  let trials = [
    fixture.observe(config),
    fixture.observe(config.with_big_endian()),
    fixture.observe(config.with_variable_int_encoding()),
    fixture.observe(config.with_variable_int_encoding().with_big_endian()),
  ];
  ensure_that((fixture, trials), "native, Serde and v1-compatible APIs share the same wire format", |trial_subject| {
    let (ref original_fixture, ref recorded_trials) = *trial_subject;
    recorded_trials.iter().all(|trial| agrees(original_fixture, trial))
  })
  .map_err(Box::new)
}

pub(crate) fn gen_string(rng: &mut impl RngExt) -> String {
  let len = rng.random_range(0..100_usize);
  let mut result = String::with_capacity(len.saturating_mul(4));
  for _ in 0..len {
    result.push(rng.random_range('\0'..char::MAX));
  }
  result
}
