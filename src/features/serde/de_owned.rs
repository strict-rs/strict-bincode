//! Serde decoders that return values independent of their input.

use core::marker::PhantomData;
#[cfg(feature = "std")]
use std::io::Read;

use serde::de::DeserializeOwned;
use serde::de::DeserializeSeed;
use serde::de::Deserializer;

use super::de::Owned;
use super::de::SerdeDecoder;
use super::de_borrowed::borrow_decode_from_slice;
use crate::config::Config;
use crate::de::Decoder;
use crate::de::DecoderImpl;
#[cfg(feature = "std")]
use crate::de::read::IoReader;
use crate::de::read::Reader;
use crate::error::DecodeError;

/// Serde decoder encapsulating an owned reader.
#[derive(Debug)]
pub struct OwnedSerdeDecoder<DE: Decoder> {
  /// Native decoder carrying the source and its byte budget.
  pub(crate) de: DE,
}

impl<DE: Decoder> OwnedSerdeDecoder<DE> {
  /// Return a type implementing `serde::Deserializer`.
  pub fn as_deserializer<'a>(&'a mut self) -> impl for<'de> Deserializer<'de, Error = DecodeError> + 'a {
    SerdeDecoder::<_, Owned>::new(&mut self.de)
  }
}

#[cfg(feature = "std")]
impl<'r, C: Config, R: Read> OwnedSerdeDecoder<DecoderImpl<IoReader<&'r mut R>, C, ()>> {
  /// Creates the decoder from an `std::io::Read` implementor.
  #[allow(
    clippy::single_call_fn,
    reason = "public constructor that adapts standard I/O to the owned Serde decoder"
  )]
  pub const fn from_std_read(src: &'r mut R, config: C) -> Self
  where
    C: Config,
  {
    let reader = IoReader::new(src);
    let decoder = DecoderImpl::new(reader, config, ());
    Self {
      de: decoder
    }
  }
}

impl<C: Config, R: Reader> OwnedSerdeDecoder<DecoderImpl<R, C, ()>> {
  /// Creates the decoder from a [`Reader`] implementor.
  #[allow(
    clippy::single_call_fn,
    reason = "public constructor for callers supplying a native reader"
  )]
  pub const fn from_reader(reader: R, config: C) -> Self
  where
    C: Config,
  {
    let decoder = DecoderImpl::new(reader, config, ());
    Self {
      de: decoder
    }
  }
}

/// Attempt to decode a given type `D` from the given slice. Returns the decoded output and the
/// amount of bytes read.
///
/// Note that this does not work with borrowed types like `&str` or `&[u8]`. For that use
/// [`borrow_decode_from_slice`].
///
/// See the [config] module for more information on configurations.
///
/// [borrow_decode_from_slice]: fn.borrow_decode_from_slice.html
/// [config]: ../config/index.html
///
/// # Errors
/// Returns a read or validation error while decoding the owned value.
pub fn decode_from_slice<D, C>(slice: &[u8], config: C) -> Result<(D, usize), DecodeError>
where
  D: DeserializeOwned,
  C: Config,
{
  borrow_decode_from_slice(slice, config)
}

/// Decode type `D` from the given reader with the given `Config`. The reader can be any type that
/// implements `std::io::Read`, e.g. `std::fs::File`.
///
/// See the [config] module for more information about config options.
///
/// [config]: ../config/index.html
///
/// # Errors
/// Returns the first I/O or deserialization error.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn decode_from_std_read<D: DeserializeOwned, C: Config, R: Read>(src: &mut R, config: C) -> Result<D, DecodeError> {
  seed_decode_from_std_read(PhantomData::<D>, src, config)
}

/// Decode from an [`std::io::Read`] implementation with the given [`Config`]
/// using a [`DeserializeSeed`].
///
/// The reader is left immediately after the decoded value. This function is
/// useful when deserialization requires caller-provided state or constructs a
/// value that does not implement [`DeserializeOwned`].
///
/// # Errors
/// Returns the seed's decode error or the standard reader's I/O error.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
#[allow(
  clippy::single_call_fn,
  reason = "public seeded decoder for callers using standard I/O readers"
)]
pub fn seed_decode_from_std_read<'de, 'r, D, C, R>(seed: D, src: &'r mut R, config: C) -> Result<D::Value, DecodeError>
where
  D: DeserializeSeed<'de>,
  C: Config,
  R: Read,
{
  let mut serde_decoder = OwnedSerdeDecoder::<DecoderImpl<IoReader<&'r mut R>, C, ()>>::from_std_read(src, config);
  seed.deserialize(serde_decoder.as_deserializer())
}

/// Attempt to decode a given type `D` from the given [Reader].
///
/// See the [config] module for more information on configurations.
///
/// [config]: ../config/index.html
///
/// # Errors
/// Returns the first read failure or Serde error for the requested type.
pub fn decode_from_reader<D: DeserializeOwned, R: Reader, C: Config>(reader: R, config: C) -> Result<D, DecodeError> {
  seed_decode_from_reader(PhantomData::<D>, reader, config)
}

/// Decode from a bincode [`Reader`] with the given [`Config`] using a
/// [`DeserializeSeed`].
///
/// Pass the reader by mutable reference when it needs to be reused after the
/// decoded value. The blanket [`Reader`] implementation for `&mut R` preserves
/// the caller's reader state.
///
/// # Errors
/// Returns the first error from the native reader or the seed.
#[allow(
  clippy::single_call_fn,
  reason = "public seeded decode entry point for Bincode Reader implementations"
)]
pub fn seed_decode_from_reader<'de, D, R, C>(seed: D, reader: R, config: C) -> Result<D::Value, DecodeError>
where
  D: DeserializeSeed<'de>,
  R: Reader,
  C: Config,
{
  let mut serde_decoder = OwnedSerdeDecoder::<DecoderImpl<R, C, ()>>::from_reader(reader, config);
  seed.deserialize(serde_decoder.as_deserializer())
}
