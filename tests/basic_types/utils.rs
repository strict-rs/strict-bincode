//! Shared fixtures and typed native/Serde roundtrip observations.

use core::fmt::Debug;

use bincode::Decode;
use bincode::Encode;
use bincode::config::Config;
use bincode::config::Endianness;
use bincode::config::IntEncoding;
use bincode::config::standard;
#[cfg(feature = "alloc")]
use bincode::de::Decoder;
#[cfg(feature = "alloc")]
use bincode::enc::Encoder;
use bincode::error::DecodeError;
use bincode::error::EncodeError;
#[cfg(feature = "serde")]
use bincode::serde as bincode_serde;
#[cfg(feature = "serde")]
use serde::Serialize;
#[cfg(feature = "serde")]
use serde::de::DeserializeOwned;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

/// Manual codec fixture shared by the slice, allocation, and I/O adapters.
#[cfg(feature = "alloc")]
#[derive(Debug)]
pub(super) struct CoordinatePair {
  /// First coordinate on the wire.
  pub horizontal: u32,
  /// Second coordinate on the wire.
  pub vertical:   u32,
}

#[cfg(feature = "alloc")]
impl Encode for CoordinatePair {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.horizontal.encode(encoder)?;
    self.vertical.encode(encoder)
  }
}

#[cfg(feature = "alloc")]
impl<Context> Decode<Context> for CoordinatePair {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Ok(Self {
      horizontal: Decode::decode(decoder)?, vertical: Decode::decode(decoder)?
    })
  }
}

#[cfg(feature = "alloc")]
bincode::impl_borrow_decode!(CoordinatePair);

/// Keep the encoded bytes and the native decode result for a single codec pass.
#[derive(Debug)]
struct CodecObservation<T> {
  written: Result<usize, EncodeError>,
  wire:    Vec<u8>,
  decoded: Option<Decoded<T>>,
}

/// Native decode result with the count of bytes consumed.
type Decoded<T> = Result<(T, usize), DecodeError>;

impl<T> CodecObservation<T> {
  /// Check payload equality and consumption of the entire encoded prefix.
  fn preserves(&self, expected: &T, compare: &impl Fn(&T, &T) -> bool) -> bool {
    let Ok(written) = self.written else { return false };
    let Some(Ok((ref restored, consumed))) = self.decoded else { return false };
    written == self.wire.len() && written == consumed && compare(expected, restored)
  }
}

/// Run the chosen slice codec, preserving the exact bytes that its successful encode produced.
#[allow(
  clippy::single_call_fn,
  reason = "owns error-preserving encode and decode evidence for both codec implementations"
)]
fn observe_codec<T>(
  encode: impl FnOnce(&mut [u8]) -> Result<usize, EncodeError>,
  decode: impl FnOnce(&[u8]) -> Result<(T, usize), DecodeError>,
) -> CodecObservation<T> {
  let mut output = [0; 2048];
  let written = encode(&mut output);
  let prefix = written.as_ref().ok().and_then(|count| output.get(..*count));
  CodecObservation {
    written,
    wire: prefix.unwrap_or_default().to_vec(),
    decoded: prefix.map(decode),
  }
}

/// Keep each codec's outcomes alongside the wire settings that produced them.
#[derive(Debug)]
struct ConfigObservation<T> {
  endianness: Endianness,
  encoding:   IntEncoding,
  native:     CodecObservation<T>,
  #[cfg(feature = "serde")]
  serde:      CodecObservation<T>,
}

impl<T> ConfigObservation<T> {
  /// Observe the native codec and, when enabled, the distinct Serde codec.
  fn new(input: &T, config: impl Config) -> Self
  where
    T: RoundtripValue,
  {
    Self {
      endianness: config.endianness(),
      encoding: config.int_encoding(),
      native: observe_codec(|output| bincode::encode_into_slice(input, output, config), |wire| bincode::decode_from_slice(wire, config)),
      #[cfg(feature = "serde")]
      serde: observe_codec(
        |output| bincode_serde::encode_into_slice(input, output, config),
        |wire| bincode_serde::decode_from_slice(wire, config),
      ),
    }
  }

  /// Check both codec results under the selected settings.
  fn preserves(&self, expected: &T, compare: &impl Fn(&T, &T) -> bool) -> bool {
    self.native.preserves(expected, compare) && {
      #[cfg(feature = "serde")]
      {
        self.serde.preserves(expected, compare)
      }
      #[cfg(not(feature = "serde"))]
      {
        true
      }
    }
  }
}

/// Keep the full input and the outcomes for all four wire configurations.
#[derive(Debug)]
pub(super) struct RoundtripObservation<T> {
  input:   T,
  configs: [ConfigObservation<T>; 4],
}

/// Outcome of comparing all codec and configuration combinations for one input.
pub(super) type RoundtripCheck<T> = Result<RoundtripObservation<T>, Box<PredicateFailure<RoundtripObservation<T>>>>;

/// Compare an input against each roundtrip using its native equality contract.
pub(super) fn observe_roundtrip<T: RoundtripValue>(input: T, compare: impl Fn(&T, &T) -> bool) -> RoundtripCheck<T> {
  let config = standard();
  let configs = [
    ConfigObservation::new(&input, config),
    ConfigObservation::new(&input, config.with_big_endian()),
    ConfigObservation::new(&input, config.with_fixed_int_encoding()),
    ConfigObservation::new(&input, config.with_big_endian().with_fixed_int_encoding()),
  ];
  let expected_settings = [
    (Endianness::Little, IntEncoding::Variable),
    (Endianness::Big, IntEncoding::Variable),
    (Endianness::Little, IntEncoding::Fixed),
    (Endianness::Big, IntEncoding::Fixed),
  ];
  ensure_that(
    RoundtripObservation {
      input,
      configs,
    },
    "each codec preserves the input and consumes the full encoded prefix",
    |observation| {
      observation
        .configs
        .iter()
        .zip(expected_settings)
        .all(|(trial, (endianness, encoding))| {
          trial.endianness == endianness && trial.encoding == encoding && trial.preserves(&observation.input, &compare)
        })
    },
  )
  .map_err(Box::new)
}

/// Bound a fixture by every active codec.
#[cfg(feature = "serde")]
pub(super) trait RoundtripValue: Encode + Decode<()> + DeserializeOwned + Serialize + Debug {}
#[cfg(feature = "serde")]
impl<T> RoundtripValue for T where T: Encode + Decode<()> + DeserializeOwned + Serialize + Debug {}

/// Bound a fixture by the native codec.
#[cfg(not(feature = "serde"))]
pub(super) trait RoundtripValue: Encode + Decode<()> + Debug {}
#[cfg(not(feature = "serde"))]
impl<T> RoundtripValue for T where T: Encode + Decode<()> + Debug {}
