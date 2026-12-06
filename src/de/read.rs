//! This module contains reader-based structs and traits.
//!
//! Because `std::io::Read` is only limited to `std` and not `core`, we provide 2 alternative
//! readers.
//!
//! [Reader] is a reader for sources that do not own their data. It is assumed that the reader's
//! data is dropped after the `read` method is called. This reader is incapable of reading borrowed
//! data, like `&str` and `&[u8]`.
//!
//! [`BorrowReader`] is an extension of `Reader` that also allows returning borrowed data. A
//! `BorrowReader` allows reading `&str` and `&[u8]`.
//!
//! Specifically the `Reader` trait is used by [Decode] and the `BorrowReader` trait is used by
//! `[BorrowDecode]`.
//!
//! [Decode]: ../trait.Decode.html
//! [BorrowDecode]: ../trait.BorrowDecode.html

#[cfg(feature = "std")]
use std::io::Read;

use crate::copy_byte_range;
use crate::error::DecodeError;

/// A reader for owned data. See the module documentation for more information.
pub trait Reader {
  /// Fill the given `bytes` argument with values. Exactly the length of the given slice must be
  /// filled, or else an error must be returned.
  ///
  /// # Errors
  /// Returns the underlying read error if the buffer cannot be filled completely.
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError>;

  /// Read exactly `N` bytes as a fixed-size array.
  ///
  /// # Errors
  /// Returns the reader's error if it cannot supply all `N` bytes.
  #[inline]
  fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError>
  where
    Self: Sized,
  {
    let mut bytes = [0; N];
    self.read(&mut bytes)?;
    Ok(bytes)
  }

  /// Look ahead at buffered bytes without advancing the reader.
  ///
  /// A reader may return fewer than `n` bytes or return `None` if lookahead is unavailable. A
  /// short view describes the current buffer. The decoder can call [`Reader::read`] for more data.
  #[inline]
  fn peek_read(&mut self, _n: usize) -> Option<&[u8]> {
    None
  }

  /// If an implementation of `peek_read` is provided, an implementation of this function
  /// must be provided so that subsequent reads or peek-reads do not return the same bytes
  #[inline]
  fn consume(&mut self, _: usize) {}
}

impl<T> Reader for &mut T
where
  T: Reader,
{
  #[inline]
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    (**self).read(bytes)
  }

  #[inline]
  fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
    (**self).read_array()
  }

  #[inline]
  fn peek_read(&mut self, n: usize) -> Option<&[u8]> {
    (**self).peek_read(n)
  }

  #[inline]
  fn consume(&mut self, n: usize) {
    (*self).consume(n);
  }
}

/// A reader for borrowed data. Implementors of this must also implement the [Reader] trait. See the
/// module documentation for more information.
pub trait BorrowReader<'storage>: Reader {
  /// View the entire unread input with its original storage lifetime when it is contiguous.
  ///
  /// Implementors that supply a view also advance past its bytes through [`Reader::consume`].
  #[inline]
  fn peek_borrowed(&self) -> Option<&'storage [u8]> {
    None
  }

  /// Read exactly `length` bytes and return a slice to this data. If not enough bytes could be
  /// read, an error should be returned.
  ///
  /// A successful return must contain exactly `length` bytes.
  ///
  /// # Errors
  /// Returns the reader's error when it cannot lend the complete requested range.
  fn take_bytes(&mut self, length: usize) -> Result<&'storage [u8], DecodeError>;
}

/// A reader type for `&[u8]` slices. Implements both [Reader] and [`BorrowReader`], and thus can be
/// used for borrowed data.
#[derive(Debug)]
pub struct SliceReader<'storage> {
  /// Bytes beyond the current cursor.
  pub(crate) slice: &'storage [u8],
}

impl<'storage> SliceReader<'storage> {
  /// Constructs a slice reader
  #[must_use]
  pub const fn new(bytes: &'storage [u8]) -> Self {
    SliceReader {
      slice: bytes
    }
  }

  /// Report the shortfall using the bytes still at the reader's cursor.
  #[cold]
  const fn short_read(&self, requested: usize) -> DecodeError {
    DecodeError::UnexpectedEnd {
      additional: requested.saturating_sub(self.slice.len())
    }
  }
}

impl<'storage> Reader for SliceReader<'storage> {
  #[inline]
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    let source = self.take_bytes(bytes.len())?;
    copy_byte_range(bytes, source);
    Ok(())
  }

  #[inline]
  fn read_array<const N: usize>(&mut self) -> Result<[u8; N], DecodeError> {
    let Some((bytes, remaining)) = self.slice.split_first_chunk::<N>() else {
      return Err(self.short_read(N));
    };
    self.slice = remaining;
    Ok(*bytes)
  }

  #[inline]
  fn peek_read(&mut self, n: usize) -> Option<&'storage [u8]> {
    self.slice.get(..n)
  }

  #[inline]
  fn consume(&mut self, n: usize) {
    self.slice = self.slice.get(n..).unwrap_or_default();
  }
}

impl<'storage> BorrowReader<'storage> for SliceReader<'storage> {
  #[inline]
  fn peek_borrowed(&self) -> Option<&'storage [u8]> {
    Some(self.slice)
  }

  #[inline]
  fn take_bytes(&mut self, length: usize) -> Result<&'storage [u8], DecodeError> {
    let Some((read_slice, remaining)) = self.slice.split_at_checked(length) else {
      return Err(self.short_read(length));
    };
    self.slice = remaining;
    Ok(read_slice)
  }
}

/// Adapt a standard I/O reader to Bincode's exact-read contract.
#[cfg(feature = "std")]
pub(crate) struct IoReader<R> {
  /// Input used by the standard library's exact read.
  reader: R,
}

#[cfg(feature = "std")]
impl<R> IoReader<R> {
  /// Capture the reader at its current position.
  pub(crate) const fn new(reader: R) -> Self {
    Self {
      reader,
    }
  }
}

#[cfg(feature = "std")]
impl<R: Read> Reader for IoReader<R> {
  #[inline]
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    self.reader.read_exact(bytes).map_err(|inner| DecodeError::Io {
      inner,
      additional: bytes.len(),
    })
  }
}
