//! Errors encountered during encoding and decoding.

#[cfg(feature = "alloc")]
use alloc::string::String;
use core::cell::BorrowError;
use core::error::Error;
use core::fmt::Display;
use core::fmt::Formatter;
use core::fmt::Result as FmtResult;
use core::str::Utf8Error;
use core::time::Duration;
#[cfg(feature = "std")]
use std::boxed::Box;
#[cfg(feature = "std")]
use std::io::Error as IoError;
#[cfg(feature = "std")]
use std::time::SystemTime;
#[cfg(feature = "std")]
use std::time::SystemTimeError;

#[cfg(feature = "serde")]
use crate::serde::DecodeError as SerdeDecodeError;
#[cfg(feature = "serde")]
use crate::serde::EncodeError as SerdeEncodeError;

/// Errors that can be encountered by encoding a type
#[non_exhaustive]
#[derive(Debug)]
pub enum EncodeError {
  /// The writer ran out of storage.
  UnexpectedEnd,

  /// The `RefCell<T>` is already borrowed
  RefCellAlreadyBorrowed {
    /// The inner borrow error
    inner:     BorrowError,
    /// the type name of the `RefCell` being encoded that is currently borrowed.
    type_name: &'static str,
  },

  /// An uncommon error occurred, see the inner text for more information
  Other(&'static str),

  /// An uncommon error occurred, see the inner text for more information
  #[cfg(feature = "alloc")]
  OtherString(String),

  /// A `std::path::Path` was being encoded but did not contain a valid `&str` representation
  #[cfg(feature = "std")]
  InvalidPathCharacters,

  /// The targeted writer encountered an `std::io::Error`
  #[cfg(feature = "std")]
  Io {
    /// The encountered error
    inner: IoError,
    /// The amount of bytes that were written before the error occurred
    index: usize,
  },

  /// The encoder tried to encode a `SystemTime`, but it was before `SystemTime::UNIX_EPOCH`
  #[cfg(feature = "std")]
  InvalidSystemTime {
    /// The error that was thrown by the `SystemTime`
    inner: SystemTimeError,
    /// The `SystemTime` that caused the error
    time:  Box<SystemTime>,
  },

  #[cfg(feature = "serde")]
  /// A serde-specific error that occurred while decoding.
  Serde(SerdeEncodeError),
}

impl Display for EncodeError {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    match *self {
      Self::UnexpectedEnd => formatter.write_str("writer ran out of storage"),
      Self::RefCellAlreadyBorrowed {
        ref inner,
        type_name,
      } => write!(formatter, "RefCellAlreadyBorrowed while encoding {type_name}: {inner}"),
      Self::Other(message) => formatter.write_str(message),
      #[cfg(feature = "alloc")]
      Self::OtherString(ref message) => formatter.write_str(message),
      #[cfg(feature = "std")]
      Self::InvalidPathCharacters => formatter.write_str("path cannot be represented as UTF-8"),
      #[cfg(feature = "std")]
      Self::Io {
        ref inner,
        index,
      } => write!(formatter, "write failed at byte {index}: {inner}"),
      #[cfg(feature = "std")]
      Self::InvalidSystemTime {
        ref inner, ..
      } => write!(formatter, "system time precedes the Unix epoch: {inner}"),
      #[cfg(feature = "serde")]
      Self::Serde(ref error) => Display::fmt(error, formatter),
    }
  }
}

impl Error for EncodeError {
  fn source(&self) -> Option<&(dyn Error + 'static)> {
    match *self {
      Self::RefCellAlreadyBorrowed {
        ref inner, ..
      } => Some(inner),
      #[cfg(feature = "std")]
      Self::Io {
        ref inner, ..
      } => Some(inner),
      #[cfg(feature = "std")]
      Self::InvalidSystemTime {
        ref inner, ..
      } => Some(inner),
      Self::UnexpectedEnd | Self::Other(_) => None,
      #[cfg(feature = "alloc")]
      Self::OtherString(_) => None,
      #[cfg(feature = "std")]
      Self::InvalidPathCharacters => None,
      #[cfg(feature = "serde")]
      Self::Serde(_) => None,
    }
  }
}

/// Errors that can be encountered by decoding a type
#[non_exhaustive]
#[derive(Debug)]
pub enum DecodeError {
  /// The reader reached its end but more bytes were expected.
  UnexpectedEnd {
    /// The additional bytes required by the current read operation.
    additional: usize,
  },

  /// The given configuration limit was exceeded
  LimitExceeded,

  /// Invalid type was found. The decoder tried to read type `expected`, but found type `found`
  /// instead.
  InvalidIntegerType {
    /// The type that was being read from the reader
    expected: IntegerType,
    /// The type that was encoded in the data
    found:    IntegerType,
  },

  /// The decoder tried to decode any of the `NonZero*` types but the value is zero
  NonZeroTypeIsZero {
    /// The type that was being read from the reader
    non_zero_type: IntegerType,
  },

  /// Invalid enum variant was found. The decoder tried to decode variant index `found`, but the
  /// variant index should be between `min` and `max`.
  UnexpectedVariant {
    /// The type name that was being decoded.
    type_name: &'static str,

    /// The variants that are allowed
    allowed: &'static AllowedEnumVariants,

    /// The index of the enum that the decoder encountered
    found: u32,
  },

  /// The decoder tried to decode a `str`, but an utf8 error was encountered.
  Utf8 {
    /// The inner error
    inner: Utf8Error,
  },

  /// The decoder tried to decode a `char` and failed. The given buffer contains the bytes that are
  /// read at the moment of failure.
  InvalidCharEncoding([u8; 4]),

  /// The decoder tried to decode a `bool` and failed. The given value is what is actually read.
  InvalidBooleanValue(u8),

  /// The decoder tried to decode an array of length `required`, but the binary data contained an
  /// array of length `found`.
  ArrayLengthMismatch {
    /// The length of the array required by the rust type.
    required: usize,
    /// The length of the array found in the binary format.
    found:    usize,
  },

  /// The encoded value is outside of the range of the target usize type.
  ///
  /// This can happen if an usize was encoded on an architecture with a larger
  /// usize type and then decoded on an architecture with a smaller one. For
  /// example going from a 64 bit architecture to a 32 or 16 bit one may
  /// cause this error.
  OutsideUsizeRange(u64),

  /// Tried to decode an enum with no variants.
  ///
  /// The derive-generated decoders report the enum's type before attempting to read its
  /// discriminant.
  ///
  /// ```
  /// # #[cfg(feature = "derive")]
  /// # fn main() -> Result<(), Box<strict_test_support::PredicateFailure<impl core::fmt::Debug>>> {
  /// use bincode::config::standard;
  /// use bincode::error::DecodeError;
  /// use core::any::type_name;
  /// use strict_test_support::ensure_that;
  ///
  /// #[derive(bincode::Encode, bincode::Decode, Debug)]
  /// enum Empty {}
  ///
  /// #[derive(bincode::Encode, bincode::BorrowDecode, Debug)]
  /// enum BorrowedEmpty {}
  ///
  /// let owned = bincode::decode_from_slice::<Empty, _>(&[], standard());
  /// let borrowed = bincode::borrow_decode_from_slice::<BorrowedEmpty, _>(&[], standard());
  /// ensure_that((owned, borrowed), "each decoder reports its empty input type", |outcome| {
  ///   matches!(outcome, (Err(DecodeError::EmptyEnum { type_name: owned }), Err(DecodeError::EmptyEnum { type_name: borrowed }))
  ///     if *owned == type_name::<Empty>() && *borrowed == type_name::<BorrowedEmpty>())
  /// }).map(drop).map_err(Box::new)
  /// # }
  /// # #[cfg(not(feature = "derive"))]
  /// # fn main() {}
  /// ```
  EmptyEnum {
    /// The type that was being decoded
    type_name: &'static str,
  },

  /// The decoder tried to decode a Duration and overflowed the number of seconds.
  InvalidDuration {
    /// The number of seconds in the duration.
    secs: u64,

    /// The number of nanoseconds in the duration, which when converted to seconds and added to
    /// `secs`, overflows a `u64`.
    nanos: u32,
  },

  /// The decoder tried to decode a `SystemTime` and overflowed
  InvalidSystemTime {
    /// The duration which could not have been added to
    /// [`UNIX_EPOCH`](std::time::SystemTime::UNIX_EPOCH)
    duration: Duration,
  },

  /// The decoder tried to decode a `CString`, but the incoming data contained a 0 byte
  #[cfg(feature = "std")]
  CStringNulError {
    /// Nul byte position
    position: usize,
  },

  /// The reader encountered an IO error but more bytes were expected.
  #[cfg(feature = "std")]
  Io {
    /// The IO error expected
    inner: IoError,

    /// Gives an estimate of how many extra bytes are needed.
    ///
    /// **Note**: this is only an estimate and not indicative of the actual bytes needed.
    ///
    /// **Note**: Bincode has no look-ahead mechanism. This means that this will only return the
    /// amount of bytes to be read for the current action, and not take into account the entire data
    /// structure being read.
    additional: usize,
  },

  /// An uncommon error occurred, see the inner text for more information
  Other(&'static str),

  /// An uncommon error occurred, see the inner text for more information
  #[cfg(feature = "alloc")]
  OtherString(String),

  #[cfg(feature = "serde")]
  /// A serde-specific error that occurred while decoding.
  Serde(SerdeDecodeError),
}

impl Display for DecodeError {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    match *self {
      Self::UnexpectedEnd {
        additional,
      } => write!(formatter, "input ended with {additional} more bytes required"),
      Self::LimitExceeded => formatter.write_str("decode byte limit exceeded"),
      Self::InvalidIntegerType {
        ref expected,
        ref found,
      } => write!(formatter, "expected {expected} wire integer, found {found}"),
      Self::NonZeroTypeIsZero {
        ref non_zero_type,
      } => write!(formatter, "zero cannot be decoded as nonzero {non_zero_type}"),
      Self::UnexpectedVariant {
        type_name,
        allowed,
        found,
      } => write!(formatter, "unexpected {type_name} discriminant {found}, expected {allowed}"),
      Self::Utf8 {
        inner,
      } => write!(formatter, "Utf8 validation failed: {inner}"),
      Self::InvalidCharEncoding([first, second, third, fourth]) => {
        write!(formatter, "invalid character bytes {first:02x} {second:02x} {third:02x} {fourth:02x}")
      }
      Self::InvalidBooleanValue(byte) => write!(formatter, "invalid boolean byte {byte}"),
      Self::ArrayLengthMismatch {
        required,
        found,
      } => write!(formatter, "array requires {required} elements, found {found}"),
      Self::OutsideUsizeRange(integer) => write!(formatter, "integer {integer} exceeds this target's usize range"),
      Self::EmptyEnum {
        type_name,
      } => write!(formatter, "enum {type_name} has no variants to decode"),
      Self::InvalidDuration {
        secs,
        nanos,
      } => write!(formatter, "duration of {secs} seconds and {nanos} nanoseconds overflows"),
      Self::InvalidSystemTime {
        duration,
      } => write!(
        formatter,
        "Unix epoch plus {} seconds and {} nanoseconds is outside the system clock range",
        duration.as_secs(),
        duration.subsec_nanos()
      ),
      #[cfg(feature = "std")]
      Self::CStringNulError {
        position,
      } => write!(formatter, "C string contains a nul byte at position {position}"),
      #[cfg(feature = "std")]
      Self::Io {
        ref inner,
        additional,
      } => write!(formatter, "read failed with {additional} more bytes required: {inner}"),
      Self::Other(message) => formatter.write_str(message),
      #[cfg(feature = "alloc")]
      Self::OtherString(ref message) => formatter.write_str(message),
      #[cfg(feature = "serde")]
      Self::Serde(ref error) => Display::fmt(error, formatter),
    }
  }
}

impl Error for DecodeError {
  fn source(&self) -> Option<&(dyn Error + 'static)> {
    if let Self::Utf8 {
      ref inner,
    } = *self
    {
      Some(inner)
    } else {
      None
    }
  }
}

impl DecodeError {
  /// If the current error is `InvalidIntegerType`, change the `expected` and
  /// `found` values from `Ux` to `Ix`. This is needed to have correct error
  /// reporting when the signed varint codec delegates to an unsigned wire reader.
  pub(crate) fn change_integer_type_to_signed(self) -> Self {
    if let Self::InvalidIntegerType {
      expected,
      found,
    } = self
    {
      Self::InvalidIntegerType {
        expected: expected.into_signed(), found: found.into_signed()
      }
    } else {
      self
    }
  }
}

/// Indicates which enum variants are allowed
#[non_exhaustive]
#[derive(Debug, PartialEq, Eq)]
pub enum AllowedEnumVariants {
  /// All values between `min` and `max` (inclusive) are allowed
  Range {
    /// First allowed discriminant.
    min: u32,
    /// Last allowed discriminant.
    max: u32,
  },
  /// Each one of these values is allowed
  Allowed(&'static [u32]),
}

impl Display for AllowedEnumVariants {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    match *self {
      Self::Range {
        min,
        max,
      } => write!(formatter, "{min} through {max}"),
      Self::Allowed(indices) => {
        let Some((first, rest)) = indices.split_first() else {
          return formatter.write_str("no discriminants");
        };
        write!(formatter, "{first}")?;
        rest.iter().try_for_each(|index| write!(formatter, ", {index}"))
      }
    }
  }
}

/// Integer types. Used by [`DecodeError`]. These types have no purpose other than being shown in
/// errors.
#[non_exhaustive]
#[derive(Debug, PartialEq, Eq)]
pub enum IntegerType {
  /// Unsigned 8-bit integer.
  U8,
  /// Unsigned 16-bit integer.
  U16,
  /// Unsigned 32-bit integer.
  U32,
  /// Unsigned 64-bit integer.
  U64,
  /// Unsigned 128-bit integer.
  U128,
  /// Unsigned pointer-sized integer.
  Usize,

  /// Signed 8-bit integer.
  I8,
  /// Signed 16-bit integer.
  I16,
  /// Signed 32-bit integer.
  I32,
  /// Signed 64-bit integer.
  I64,
  /// Signed 128-bit integer.
  I128,
  /// Signed pointer-sized integer.
  Isize,

  /// Reserved variable-length integer discriminant.
  Reserved,
}

impl IntegerType {
  /// Change the `Ux` value to the associated `Ix` value.
  /// Returns the old value if `self` is already `Ix`.
  pub(crate) const fn into_signed(self) -> Self {
    match self {
      Self::U8 => Self::I8,
      Self::U16 => Self::I16,
      Self::U32 => Self::I32,
      Self::U64 => Self::I64,
      Self::U128 => Self::I128,
      Self::Usize => Self::Isize,

      Self::I8 | Self::I16 | Self::I32 | Self::I64 | Self::I128 | Self::Isize | Self::Reserved => self,
    }
  }
}

impl Display for IntegerType {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    formatter.write_str(match *self {
      Self::U8 => "u8",
      Self::U16 => "u16",
      Self::U32 => "u32",
      Self::U64 => "u64",
      Self::U128 => "u128",
      Self::Usize => "usize",
      Self::I8 => "i8",
      Self::I16 => "i16",
      Self::I32 => "i32",
      Self::I64 => "i64",
      Self::I128 => "i128",
      Self::Isize => "isize",
      Self::Reserved => "reserved",
    })
  }
}
