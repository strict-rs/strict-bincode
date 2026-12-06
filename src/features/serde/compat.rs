//! Bincode v1-compatible serde API surface.
//!
//! This module provides the convenience functions and `Options` builder pattern
//! from bincode v1.3.3, built on top of bincode's current native architecture.

#[cfg(feature = "alloc")]
use alloc::vec::Vec;
#[cfg(feature = "std")]
use std::io::Read;
#[cfg(feature = "std")]
use std::io::Write;

use ::serde::Serialize;
use ::serde::de::DeserializeOwned;
use ::serde::de::DeserializeSeed;

use super::de_borrowed::BorrowedSerdeDecoder;
use crate::config::Config;
use crate::config::Configuration;
use crate::config::LittleEndian;
use crate::config::NoLimit;
use crate::config::RejectTrailing;
use crate::config::Varint;
use crate::config::legacy;
use crate::config::standard;
use crate::de::BorrowDecoder as _;
use crate::de::read::Reader;
#[cfg(feature = "alloc")]
use crate::enc::unsigned_pointer_wire;
use crate::enc::write::SizeWriter;
use crate::error::DecodeError;
use crate::error::EncodeError;

// ---------------------------------------------------------------------------
// DefaultOptions and options()
// ---------------------------------------------------------------------------

/// The default options type, equivalent to bincode v1's `DefaultOptions`.
///
/// Uses variable integer encoding, little-endian byte order, no byte limit,
/// and rejects trailing bytes in slice deserialization.
pub type DefaultOptions = Configuration<LittleEndian, Varint, NoLimit, RejectTrailing>;

/// Returns the default options for the `Options` builder pattern.
///
/// This matches bincode v1's `bincode::options()`, which used varint encoding
/// and rejected trailing bytes.
///
/// # Example
///
/// ```
/// # #[cfg(feature = "alloc")]
/// # {
/// use bincode::Options;
///
/// let val: u32 = 42;
/// let bytes = bincode::options().with_big_endian().serialize(&val).unwrap();
/// # }
/// ```
#[must_use]
pub const fn options() -> DefaultOptions {
  standard().reject_trailing_bytes()
}

// ---------------------------------------------------------------------------
// Top-level convenience functions (legacy config: fixint + little-endian + allow trailing)
// ---------------------------------------------------------------------------

/// Serialize a value using the legacy configuration (fixint + little-endian).
///
/// This is equivalent to bincode v1's `bincode::serialize()`.
///
/// # Errors
/// Returns the Serde serialization error.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn serialize<T: Serialize>(payload: &T) -> Result<Vec<u8>, EncodeError> {
  super::encode_to_vec(payload, legacy())
}

/// Serialize a value into a writer using the legacy configuration.
///
/// This is equivalent to bincode v1's `bincode::serialize_into()`.
///
/// # Errors
/// Returns the first serialization or standard I/O write error.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn serialize_into<W: Write, T: Serialize>(mut writer: W, payload: &T) -> Result<(), EncodeError> {
  super::encode_into_std_write(payload, &mut writer, legacy()).map(drop)
}

/// Compute the serialized size of a value using the legacy configuration.
///
/// This is equivalent to bincode v1's `bincode::serialized_size()`.
///
/// # Errors
/// Returns a serialization error or an error if the encoded size exceeds the counter's range.
pub fn serialized_size<T: Serialize>(payload: &T) -> Result<u64, EncodeError> {
  let mut size_writer = SizeWriter::default();
  super::encode_into_writer(payload, &mut size_writer, legacy())?;
  Ok(unsigned_pointer_wire(size_writer.bytes_written))
}

/// Deserialize a value from a byte slice using the legacy configuration.
///
/// This is equivalent to bincode v1's `bincode::deserialize()`.
/// Trailing bytes are allowed (matching v1 behavior).
///
/// # Errors
/// Returns a decode error if the prefix does not contain a complete value of `T`.
pub fn deserialize<'a, T: ::serde::Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, DecodeError> {
  let (decoded, _) = super::borrow_decode_from_slice(bytes, legacy())?;
  Ok(decoded)
}

/// Deserialize a value from a `Read` implementor using the legacy configuration.
///
/// This is equivalent to bincode v1's `bincode::deserialize_from()`.
///
/// # Errors
/// Returns the first deserialization or standard I/O read error.
#[cfg(feature = "std")]
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn deserialize_from<R: Read, T: DeserializeOwned>(mut reader: R) -> Result<T, DecodeError> {
  super::decode_from_std_read(&mut reader, legacy())
}

/// Deserialize a value from a [`Reader`] using the legacy configuration.
///
/// This is the bincode [`Reader`] counterpart to v1's `bincode::deserialize_from_custom()`.
///
/// # Errors
/// Returns the first deserialization error or error reported by the native reader.
pub fn deserialize_from_reader<R: Reader, T: DeserializeOwned>(reader: R) -> Result<T, DecodeError> {
  super::decode_from_reader(reader, legacy())
}

/// Deserialize a value in place from a byte slice using the legacy configuration.
///
/// Trailing bytes are allowed (matching v1 behavior).
///
/// # Errors
/// Returns the Serde decode error if decoding into `place` fails.
pub fn deserialize_in_place<'a, T: ::serde::Deserialize<'a>>(bytes: &'a [u8], place: &mut T) -> Result<(), DecodeError> {
  let mut serde_decoder = BorrowedSerdeDecoder::from_slice(bytes, legacy(), ());
  ::serde::Deserialize::deserialize_in_place(serde_decoder.as_deserializer(), place)
}

// ---------------------------------------------------------------------------
// Options trait
// ---------------------------------------------------------------------------

/// Trait providing bincode v1-compatible `serialize`/`deserialize` methods.
///
/// This trait is blanket-implemented for all types implementing [`Config`].
/// Use [`options()`] to get a `DefaultOptions` value, or
/// [`config::legacy()`](crate::config::legacy) for the v1-default configuration (fixint +
/// little-endian).
///
/// # Trailing bytes
///
/// Slice-based deserialization methods (`deserialize`, `deserialize_seed`,
/// `deserialize_in_place`) check the trailing bytes policy from the config.
/// Use [`.reject_trailing_bytes()`](Configuration::reject_trailing_bytes) or
/// [`.allow_trailing_bytes()`](Configuration::allow_trailing_bytes) to control this.
///
/// # Example
///
/// ```
/// # #[cfg(feature = "alloc")]
/// # {
/// use bincode::Options;
///
/// let val: u32 = 42;
/// let bytes = bincode::options()
///   .with_big_endian()
///   .with_fixed_int_encoding()
///   .serialize(&val)
///   .unwrap();
///
/// let decoded: u32 = bincode::options()
///   .with_big_endian()
///   .with_fixed_int_encoding()
///   .deserialize(&bytes)
///   .unwrap();
///
/// assert_eq!(val, decoded);
/// # }
/// ```
pub trait Options: Config + Sized {
  /// Serialize a value to a `Vec<u8>`.
  ///
  /// # Errors
  /// Returns any serialization failure produced while encoding the value with these options.
  #[cfg(feature = "alloc")]
  fn serialize<T: Serialize>(&self, payload: &T) -> Result<Vec<u8>, EncodeError> {
    super::encode_to_vec(payload, *self)
  }

  /// Serialize a value into a `Write` implementor.
  ///
  /// # Errors
  /// Returns the error from the serializer or the destination writer.
  #[cfg(feature = "std")]
  fn serialize_into<W: Write, T: Serialize>(&self, mut writer: W, payload: &T) -> Result<(), EncodeError> {
    super::encode_into_std_write(payload, &mut writer, *self).map(drop)
  }

  /// Compute the serialized size of a value in bytes.
  ///
  /// # Errors
  /// Returns a serializer error or an overflow in the byte counter.
  fn serialized_size<T: Serialize>(&self, payload: &T) -> Result<u64, EncodeError> {
    let mut size_writer = SizeWriter::default();
    super::encode_into_writer(payload, &mut size_writer, *self)?;
    Ok(unsigned_pointer_wire(size_writer.bytes_written))
  }

  /// Deserialize a value from a byte slice.
  ///
  /// # Errors
  /// Returns a value decode error or rejects an unconsumed suffix when configured to do so.
  fn deserialize<'a, T: ::serde::Deserialize<'a>>(&self, bytes: &'a [u8]) -> Result<T, DecodeError> {
    let (decoded, bytes_read) = super::borrow_decode_from_slice(bytes, *self)?;
    check_trailing_bytes(self.reject_trailing(), bytes.len().saturating_sub(bytes_read))?;
    Ok(decoded)
  }

  /// Deserialize a value from a byte slice using a `DeserializeSeed`.
  ///
  /// # Errors
  /// Returns the seed's decode error or an error for trailing bytes under a rejecting
  /// configuration.
  fn deserialize_seed<'a, T: DeserializeSeed<'a>>(&self, seed: T, bytes: &'a [u8]) -> Result<T::Value, DecodeError> {
    let (decoded, bytes_read) = super::seed_decode_from_slice(seed, bytes, *self)?;
    check_trailing_bytes(self.reject_trailing(), bytes.len().saturating_sub(bytes_read))?;
    Ok(decoded)
  }

  /// Deserialize a value from a `Read` implementor.
  ///
  /// # Errors
  /// Returns the first standard I/O or Serde decode failure.
  #[cfg(feature = "std")]
  fn deserialize_from<R: Read, T: DeserializeOwned>(&self, mut reader: R) -> Result<T, DecodeError> {
    super::decode_from_std_read(&mut reader, *self)
  }

  /// Deserialize a value from a `Read` implementor using a `DeserializeSeed`.
  ///
  /// # Errors
  /// Returns a failure from the seed or its I/O source.
  #[cfg(feature = "std")]
  fn deserialize_from_seed<'a, R: Read, T: DeserializeSeed<'a>>(&self, seed: T, mut reader: R) -> Result<T::Value, DecodeError> {
    super::seed_decode_from_std_read(seed, &mut reader, *self)
  }

  /// Deserialize a value from a [`Reader`].
  ///
  /// This is the bincode [`Reader`] counterpart to v1's `deserialize_from_custom()`.
  ///
  /// # Errors
  /// Returns the native reader's error or the deserializer's rejection of the value.
  fn deserialize_from_reader<R: Reader, T: DeserializeOwned>(&self, reader: R) -> Result<T, DecodeError> {
    super::decode_from_reader(reader, *self)
  }

  /// Deserialize a value from a [`Reader`] using a `DeserializeSeed`.
  ///
  /// # Errors
  /// Returns a reader failure or an error reported by the seed.
  fn deserialize_from_reader_seed<'a, R: Reader, T: DeserializeSeed<'a>>(&self, seed: T, reader: R) -> Result<T::Value, DecodeError> {
    super::seed_decode_from_reader(seed, reader, *self)
  }

  /// Deserialize a value in place from a byte slice.
  ///
  /// # Errors
  /// Returns an in-place decode failure or rejects any suffix disallowed by the options.
  fn deserialize_in_place<'a, T: ::serde::Deserialize<'a>>(&self, bytes: &'a [u8], place: &mut T) -> Result<(), DecodeError> {
    let mut serde_decoder = BorrowedSerdeDecoder::from_slice(bytes, *self, ());
    ::serde::Deserialize::deserialize_in_place(serde_decoder.as_deserializer(), place)?;
    check_trailing_bytes(self.reject_trailing(), serde_decoder.de.borrow_reader().slice.len())
  }
}

impl<C: Config> Options for C {}

/// Apply the same remaining-input policy after plain, seeded, and in-place slice decoding.
const fn check_trailing_bytes(reject: bool, remaining: usize) -> Result<(), DecodeError> {
  if reject && remaining != 0 {
    return Err(DecodeError::Other("Slice had bytes remaining after deserialization"));
  }
  Ok(())
}

#[cfg(feature = "alloc")]
extern crate alloc;
