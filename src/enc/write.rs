//! This module contains writer-based structs and traits.
//!
//! Because `std::io::Write` is only limited to `std` and not `core`, we provide our own [Writer].

#[cfg(feature = "alloc")]
use alloc::vec::Vec;
#[cfg(feature = "std")]
use std::io::Write;

use crate::copy_byte_range;
use crate::error::EncodeError;

/// Trait that indicates that a struct can be used as a destination to encode data too. This is used
/// by [Encode]
///
/// [Encode]: ../trait.Encode.html
pub trait Writer {
  /// Write `bytes` to the underlying writer. Exactly `bytes.len()` bytes must be written, or else
  /// an error should be returned.
  ///
  /// # Errors
  /// Returns the underlying writer's error when it cannot accept the complete slice.
  fn write(&mut self, bytes: &[u8]) -> Result<(), EncodeError>;
}

impl<T: Writer> Writer for &mut T {
  #[inline]
  fn write(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
    (**self).write(bytes)
  }
}

/// A helper struct that implements `Writer` for a `&[u8]` slice.
///
/// ```
/// use bincode::enc::write::SliceWriter;
/// use bincode::enc::write::Writer;
///
/// let destination = &mut [0u8; 100];
/// let mut writer = SliceWriter::new(destination);
/// writer.write(&[1, 2, 3, 4, 5]).unwrap();
///
/// assert_eq!(writer.bytes_written(), 5);
/// assert_eq!(destination[0..6], [1, 2, 3, 4, 5, 0]);
/// ```
#[derive(Debug)]
pub struct SliceWriter<'storage> {
  /// Remaining writable tail of the destination.
  slice:           &'storage mut [u8],
  /// Capacity before any writes, used to report progress.
  original_length: usize,
}

impl<'storage> SliceWriter<'storage> {
  /// Create a new instance of `SliceWriter` with the given byte array.
  pub const fn new(bytes: &'storage mut [u8]) -> Self {
    let original = bytes.len();
    SliceWriter {
      slice: bytes, original_length: original
    }
  }

  /// Return the amount of bytes written so far.
  #[must_use]
  pub const fn bytes_written(&self) -> usize {
    self.original_length.saturating_sub(self.slice.len())
  }
}

impl Writer for SliceWriter<'_> {
  #[inline]
  fn write(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
    let Some(destination) = self.slice.split_off_mut(..bytes.len()) else {
      return Err(EncodeError::UnexpectedEnd);
    };
    copy_byte_range(destination, bytes);

    Ok(())
  }
}

/// A writer that counts how many bytes were written. This is useful for e.g. pre-allocating buffers
/// bfeore writing to them.
#[derive(Clone, Copy, Debug, Default)]
pub struct SizeWriter {
  /// the amount of bytes that were written so far
  pub bytes_written: usize,
}
impl Writer for SizeWriter {
  #[inline]
  fn write(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
    self.bytes_written = self
      .bytes_written
      .checked_add(bytes.len())
      .ok_or(EncodeError::Other("encoded size exceeds usize"))?;
    Ok(())
  }
}

/// Append encoded bytes to an owned vector.
#[cfg(feature = "alloc")]
#[derive(Default)]
pub(crate) struct VecWriter {
  /// Bytes from completed writes.
  inner: Vec<u8>,
}

#[cfg(feature = "alloc")]
impl VecWriter {
  /// Preallocate the space calculated by the encoder's sizing pass.
  #[allow(
    clippy::single_call_fn,
    reason = "keeps the preallocated native writer separate from the dynamically growing Serde writer"
  )]
  pub(crate) fn with_capacity(capacity: usize) -> Self {
    Self {
      inner: Vec::with_capacity(capacity)
    }
  }

  /// Transfer the encoded bytes to the caller.
  #[allow(
    clippy::single_call_fn,
    reason = "transfers the encoded vector without exposing the writer's storage field"
  )]
  pub(crate) fn collect(self) -> Vec<u8> {
    self.inner
  }
}

#[cfg(feature = "alloc")]
impl Writer for VecWriter {
  #[inline]
  fn write(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
    self.inner.extend_from_slice(bytes);
    Ok(())
  }
}

/// Adapt a standard I/O writer and track completed writes.
#[cfg(feature = "std")]
pub(crate) struct IoWriter<'a, W: Write> {
  /// Destination at the caller's current position.
  writer:        &'a mut W,
  /// Bytes accepted by successful writes through this adapter.
  bytes_written: usize,
}

#[cfg(feature = "std")]
impl<'a, W: Write> IoWriter<'a, W> {
  /// Wrap the destination and start a fresh count for this encode.
  pub(crate) const fn new(writer: &'a mut W) -> Self {
    Self {
      writer,
      bytes_written: 0,
    }
  }

  /// Return this adapter's completed byte count.
  pub(crate) const fn bytes_written(&self) -> usize {
    self.bytes_written
  }
}

#[cfg(feature = "std")]
impl<W: Write> Writer for IoWriter<'_, W> {
  #[inline]
  fn write(&mut self, bytes: &[u8]) -> Result<(), EncodeError> {
    let total = self
      .bytes_written
      .checked_add(bytes.len())
      .ok_or(EncodeError::Other("encoded size exceeds usize"))?;
    self.writer.write_all(bytes).map_err(|inner| EncodeError::Io {
      inner,
      index: self.bytes_written,
    })?;
    self.bytes_written = total;
    Ok(())
  }
}

/// Standard I/O writer boundaries.
#[cfg(test)]
#[cfg(feature = "std")]
mod tests {
  use alloc::vec::Vec;
  use core::fmt::Debug;

  use strict_test_support::PredicateFailure;
  use strict_test_support::ensure_that;

  use super::IoWriter;
  use super::Writer as _;
  use crate::error::EncodeError;

  #[test]
  fn byte_counter_overflow_keeps_the_last_completed_write() -> Result<(), PredicateFailure<impl Debug>> {
    let mut output = Vec::new();
    let (complete, overflow, count) = {
      let mut writer = IoWriter {
        writer: &mut output, bytes_written: usize::MAX.saturating_sub(1)
      };
      let complete = writer.write(&[7]);
      let overflow = writer.write(&[9]);
      (complete, overflow, writer.bytes_written())
    };
    ensure_that(
      (complete, overflow, count, output),
      "a write which would overflow the count leaves the destination unchanged",
      |observed| matches!(observed, (Ok(()), Err(EncodeError::Other("encoded size exceeds usize")), usize::MAX, bytes) if bytes == &[7]),
    )
    .map(drop)
  }
}
