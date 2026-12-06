//! Serde decoders that can return values borrowing their input.

use core::marker::PhantomData;

use serde::de::Deserialize;
use serde::de::DeserializeSeed;
use serde::de::Deserializer;

use super::de::Borrowed;
use super::de::SerdeDecoder;
use crate::config::Config;
use crate::de::BorrowDecoder;
use crate::de::DecoderImpl;
use crate::de::read::SliceReader;
use crate::error::DecodeError;

/// Serde decoder encapsulating a borrowed reader.
#[derive(Debug)]
pub struct BorrowedSerdeDecoder<'de, DE: BorrowDecoder<'de>> {
  /// Native decoder carrying the source and its byte budget.
  pub(crate) de: DE,
  /// Input lifetime shared by values returned from the decoder.
  pub(crate) pd: PhantomData<&'de ()>,
}

impl<'de, DE: BorrowDecoder<'de>> BorrowedSerdeDecoder<'de, DE> {
  /// Return a type implementing `serde::Deserializer`.
  pub fn as_deserializer<'a>(&'a mut self) -> impl Deserializer<'de, Error = DecodeError> + 'a {
    SerdeDecoder::<_, Borrowed>::new(&mut self.de)
  }
}

impl<'de, C: Config, Context> BorrowedSerdeDecoder<'de, DecoderImpl<SliceReader<'de>, C, Context>> {
  /// Creates the decoder from a borrowed slice.
  pub const fn from_slice(slice: &'de [u8], config: C, context: Context) -> Self
  where
    C: Config,
  {
    let reader = SliceReader::new(slice);
    let decoder = DecoderImpl::new(reader, config, context);
    Self {
      de: decoder, pd: PhantomData
    }
  }
}

/// Attempt to decode a given type `D` from the given slice. Returns the decoded output and the
/// amount of bytes read.
///
/// See the [config](../config/index.html) module for more information on configurations.
///
/// # Errors
/// Returns the borrowed value's deserialization error or a read failure.
pub fn borrow_decode_from_slice<'de, D, C>(slice: &'de [u8], config: C) -> Result<(D, usize), DecodeError>
where
  D: Deserialize<'de>,
  C: Config,
{
  seed_decode_from_slice(PhantomData::<D>, slice, config)
}

/// Decode a borrowed type from the given slice using a seed. Some parts of the decoded type are
/// expected to refer to the original slice.
///
/// # Errors
/// Returns the first error reported by the seed or the slice reader.
#[allow(
  clippy::single_call_fn,
  reason = "public seeded decoder that reports the consumed byte count from a borrowing slice"
)]
pub fn seed_decode_from_slice<'de, D, C>(seed: D, slice: &'de [u8], config: C) -> Result<(D::Value, usize), DecodeError>
where
  D: DeserializeSeed<'de>,
  C: Config,
{
  let mut serde_decoder = BorrowedSerdeDecoder::<DecoderImpl<SliceReader<'de>, C, ()>>::from_slice(slice, config, ());
  let result = seed.deserialize(serde_decoder.as_deserializer())?;
  let bytes_read = slice.len().saturating_sub(serde_decoder.de.borrow_reader().slice.len());
  Ok((result, bytes_read))
}
