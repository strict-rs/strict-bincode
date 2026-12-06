//! Fixed-array decoder candidates for the Bincode benchmark.

pub mod fixtures;

use core::marker::PhantomData;
use core::mem::needs_drop;
use core::mem::size_of;

use bincode::BorrowDecode;
use bincode::Decode;
use bincode::config::Config;
use bincode::config::IntEncoding;
use bincode::de::BorrowDecoder;
use bincode::de::Decoder;
use bincode::error::DecodeError;
use itertools::Itertools as _;

/// Initializes a fixed array from exactly the number of element decodes it requires.
pub trait ArrayBuilder {
  /// Decode elements in order and transfer the completed array.
  ///
  /// # Errors
  /// Returns the original error from the first failing element.
  fn build<T, const N: usize>(config: impl Config, decode_element: impl FnMut() -> Result<T, DecodeError>) -> Result<[T; N], DecodeError>;
}

/// Construct an array using `array-init`'s fallible initializer.
#[derive(Clone, Copy, Debug)]
pub struct ArrayInit;

impl ArrayBuilder for ArrayInit {
  fn build<T, const N: usize>(
    _config: impl Config,
    mut decode_element: impl FnMut() -> Result<T, DecodeError>,
  ) -> Result<[T; N], DecodeError> {
    array_init::try_array_init(|_| decode_element())
  }
}

/// Construct an array using `itertools`' fallible iterator adapter.
#[derive(Clone, Copy, Debug)]
pub struct Itertools;

impl ArrayBuilder for Itertools {
  fn build<T, const N: usize>(
    _config: impl Config,
    mut decode_element: impl FnMut() -> Result<T, DecodeError>,
  ) -> Result<[T; N], DecodeError> {
    let elements = (0..N).map(|_| decode_element());
    itertools::process_results(elements, |mut decoded| decoded.next_array())?.ok_or(DecodeError::Other("fixed-array iterator ended early"))
  }
}

/// Use `itertools` for variable-integer encoding or elements with drop glue, and `array-init`
/// otherwise.
#[derive(Clone, Copy, Debug)]
pub struct Hybrid;

/// Select the measured hybrid builder from the element's cleanup and wire settings.
#[inline]
#[allow(
  clippy::single_call_fn,
  reason = "keeps the benchmark selection rule independent of the two array builders"
)]
fn hybrid_uses_itertools(needs_cleanup: bool, encoding: &IntEncoding) -> bool {
  needs_cleanup || *encoding == IntEncoding::Variable
}

impl ArrayBuilder for Hybrid {
  fn build<T, const N: usize>(config: impl Config, decode_element: impl FnMut() -> Result<T, DecodeError>) -> Result<[T; N], DecodeError> {
    if hybrid_uses_itertools(needs_drop::<T>(), &config.int_encoding()) {
      Itertools::build(config, decode_element)
    } else {
      ArrayInit::build(config, decode_element)
    }
  }
}

/// Run an array builder through Bincode's native fixed-array decode paths.
#[derive(Debug)]
pub struct CandidateArray<T, Builder, const N: usize> {
  /// Decoded elements in wire order.
  elements: [T; N],
  /// Selects the builder at compile time.
  builder:  PhantomData<Builder>,
}

impl<Context, T: Decode<Context>, Builder: ArrayBuilder, const N: usize> Decode<Context> for CandidateArray<T, Builder, N> {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Self::decode_elements(decoder, T::decode)
  }
}

impl<'de, Context, T: BorrowDecode<'de, Context>, Builder: ArrayBuilder, const N: usize> BorrowDecode<'de, Context>
  for CandidateArray<T, Builder, N>
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Self::decode_elements(decoder, T::borrow_decode)
  }
}

impl<T, Builder: ArrayBuilder, const N: usize> CandidateArray<T, Builder, N> {
  /// Extract the decoded elements in wire order.
  pub fn into_elements(self) -> [T; N] {
    self.elements
  }

  /// Preserve the native array decoder's byte-limit accounting for either form of element decode.
  fn decode_elements<D: Decoder>(decoder: &mut D, mut decode: impl FnMut(&mut D) -> Result<T, DecodeError>) -> Result<Self, DecodeError> {
    decoder.claim_bytes_read(size_of::<[T; N]>())?;
    let elements = Builder::build(*decoder.config(), || {
      decoder.unclaim_bytes_read(size_of::<T>());
      decode(decoder)
    })?;
    Ok(Self {
      elements,
      builder: PhantomData,
    })
  }
}

#[cfg(test)]
mod tests;
