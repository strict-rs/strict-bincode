//! Support for serde integration. Enable this with the `serde` feature.
//!
//! To encode/decode type that implement serde's trait, you can use:
//! - [`borrow_decode_from_slice`]
//! - [`decode_from_slice`]
//! - [`encode_into_slice`]
//! - [`encode_to_vec`]
//!
//! For interop with bincode's [Decode]/[Encode], you can use:
//! - [Compat]
//! - [`BorrowCompat`]
//!
//! For interop with bincode's `derive` feature, you can use the `#[bincode(with_serde)]` attribute
//! on each field that implements serde's traits.
//!
//! ```
//! # #[cfg(feature = "derive")]
//! # mod foo {
//! # use bincode::{Decode, Encode};
//! # use serde_derive::{Deserialize, Serialize};
//! #[derive(Serialize, Deserialize)]
//! pub struct SerdeType {
//!   // ...
//! }
//!
//! #[derive(Decode, Encode)]
//! pub struct StructWithSerde {
//!   #[bincode(with_serde)]
//!   pub serde: SerdeType,
//! }
//!
//! #[derive(Decode, Encode)]
//! pub enum EnumWithSerde {
//!   Unit(#[bincode(with_serde)] SerdeType),
//!   Struct {
//!     #[bincode(with_serde)]
//!     serde: SerdeType,
//!   },
//! }
//! # }
//! ```
//!
//! # Known issues
//!
//! Because bincode is a format without meta data, there are several known issues with serde's
//! attributes. Please do not use any of the following attributes if you plan on using bincode, or
//! use bincode's own `derive` macros.
//! - `#[serde(flatten)]`
//! - `#[serde(skip)]`
//! - `#[serde(skip_deserializing)]`
//! - `#[serde(skip_serializing)]`
//! - `#[serde(skip_serializing_if = "path")]`
//! - `#[serde(tag = "...")]`
//! - `#[serde(untagged)]`
//!
//! **Using any of the above attributes can and will cause issues with bincode and will result in
//! lost data**. Consider using bincode's own derive macro instead.
//!
//! # Why move away from serde?
//!
//! Serde is a great library, but it has some issues that makes us want to be decoupled from serde:
//! - The issues documented above with attributes.
//! - Serde has chosen to not have a MSRV ([source](https://github.com/serde-rs/serde/pull/2257)).
//!   We think MSRV is important, bincode 1 still compiles with rust 1.18.
//! - Before serde we had rustc-serializer. Serde has more than replaced rustc-serializer, but we
//!   can imagine a future where serde is replaced by something else.
//! - With all features disabled, Bincode uses [`array-init`] for fallible fixed-array construction
//!   without allocation.
//!
//! **note:** just because we're making serde an optional dependency, it does not mean we're
//! dropping support for serde. Serde will still be fully supported, we're just giving you the
//! option to not use it.
//!
//! # Seeded decoding
//!
//! Serde's [`DeserializeSeed`](serde::de::DeserializeSeed) API is available for
//! every supported input source. The direct functions and v1-compatible
//! [`Options`] façade form the following matrix:
//!
//! | Source | Direct seeded API | `Options` façade |
//! |---|---|---|
//! | Borrowed slice | [`seed_decode_from_slice`] | `Options::deserialize_seed` |
//! | Bincode [`Reader`](crate::de::read::Reader) | [`seed_decode_from_reader`] | `Options::deserialize_from_reader_seed` |
//! | [`std::io::Read`] when `std` is enabled | [`seed_decode_from_std_read`] | `Options::deserialize_from_seed` |
//!
//! Each reader API consumes only the bytes needed by the seed and preserves the
//! underlying reader's error boundary. In particular, a truncated bincode
//! `Reader` reports [`DecodeError::UnexpectedEnd`](crate::error::DecodeError::UnexpectedEnd),
//! while a truncated `std::io::Read` reports [`DecodeError::Io`](crate::error::DecodeError::Io).
//!
//! [Decode]: ../de/trait.Decode.html
//! [Encode]: ../enc/trait.Encode.html
//! [`Options`]: compat::Options
//! [`array-init`]: https://crates.io/crates/array-init

use core::fmt::Debug;
use core::fmt::Display;
use core::fmt::Formatter;
use core::fmt::Result as FmtResult;

use ::serde::Serialize;
use ::serde::de::Deserialize;
use ::serde::de::DeserializeOwned;

use self::de::Borrowed;
use self::de::Owned;
use self::de::SerdeDecoder;
use self::ser::SerdeEncoder;
use crate::de::BorrowDecode;
use crate::de::BorrowDecoder;
use crate::de::Decode;
use crate::de::Decoder;
use crate::enc::Encode;
use crate::enc::Encoder;
use crate::error::DecodeError as NativeDecodeError;
use crate::error::EncodeError as NativeEncodeError;

/// Map Serde scalar entry points to Bincode's matching native codec.
macro_rules! serde_scalars {
  ($emit:ident) => {
    $emit! {
      bool => serialize_bool, deserialize_bool, visit_bool;
      i8 => serialize_i8, deserialize_i8, visit_i8;
      i16 => serialize_i16, deserialize_i16, visit_i16;
      i32 => serialize_i32, deserialize_i32, visit_i32;
      i64 => serialize_i64, deserialize_i64, visit_i64;
      i128 => serialize_i128, deserialize_i128, visit_i128;
      u8 => serialize_u8, deserialize_u8, visit_u8;
      u16 => serialize_u16, deserialize_u16, visit_u16;
      u32 => serialize_u32, deserialize_u32, visit_u32;
      u64 => serialize_u64, deserialize_u64, visit_u64;
      u128 => serialize_u128, deserialize_u128, visit_u128;
      f32 => serialize_f32, deserialize_f32, visit_f32;
      f64 => serialize_f64, deserialize_f64, visit_f64;
      char => serialize_char, deserialize_char, visit_char;
    }
  };
}

pub mod compat;
mod de;
mod de_borrowed;
mod de_owned;
mod ser;

pub use self::compat::DefaultOptions;
pub use self::compat::Options;
pub use self::compat::deserialize;
#[cfg(feature = "std")]
pub use self::compat::deserialize_from;
pub use self::compat::deserialize_from_reader;
pub use self::compat::deserialize_in_place;
pub use self::compat::options;
#[cfg(feature = "alloc")]
pub use self::compat::serialize;
#[cfg(feature = "std")]
pub use self::compat::serialize_into;
pub use self::compat::serialized_size;
pub use self::de_borrowed::*;
pub use self::de_owned::*;
pub use self::ser::*;

/// A serde-specific error that occurred while decoding.
#[derive(Debug)]
#[non_exhaustive]
pub enum DecodeError {
  /// Bincode does not support serde's `any` decoding feature.
  ///
  /// See the "known issues" list in the serde module for more information on this.
  AnyNotSupported,

  /// Bincode does not support serde identifiers
  IdentifierNotSupported,

  /// Bincode does not support serde's `ignored_any`.
  ///
  /// See the "known issues" list in the serde module for more information on this.
  IgnoredAnyNotSupported,

  /// Serde tried decoding a borrowed value from an owned reader. Use `serde_decode_borrowed_from_*`
  /// instead
  CannotBorrowOwnedData,

  /// Could not allocate data like `String` and `Vec<u8>`
  #[cfg(not(feature = "alloc"))]
  CannotAllocate,

  /// Custom serde error but bincode is unable to allocate a string. Set a breakpoint where this is
  /// thrown for more information.
  #[cfg(not(feature = "alloc"))]
  CustomError,
}

impl Display for DecodeError {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    formatter.write_str(match *self {
      Self::AnyNotSupported => "Serde's deserialize_any requires a self-describing format",
      Self::IdentifierNotSupported => "Serde identifier decoding is unsupported",
      Self::IgnoredAnyNotSupported => "Serde cannot skip an untyped value in this format",
      Self::CannotBorrowOwnedData => "an owned Serde reader cannot return borrowed data",
      #[cfg(not(feature = "alloc"))]
      Self::CannotAllocate => "Serde decoding requires the alloc feature for this value",
      #[cfg(not(feature = "alloc"))]
      Self::CustomError => "custom Serde decode error requires the alloc feature for its message",
    })
  }
}

/// Adapt Serde errors to Bincode's available diagnostic storage.
macro_rules! serde_custom_error {
  ($module:ident, $error:ident) => {
    impl serde::$module::Error for crate::error::$error {
      fn custom<T: Display>(message: T) -> Self {
        #[cfg(feature = "alloc")]
        {
          use alloc::string::ToString;
          Self::OtherString(message.to_string())
        }
        #[cfg(not(feature = "alloc"))]
        {
          let _ = message;
          Self::Serde($error::CustomError)
        }
      }
    }
  };
}

serde_custom_error!(de, DecodeError);

/// A serde-specific error that occurred while encoding.
#[derive(Debug)]
#[non_exhaustive]
pub enum EncodeError {
  /// Serde provided bincode with a sequence without a length, which is not supported in bincode
  SequenceMustHaveLength,

  /// [Serializer::collect_str] got called but bincode was unable to allocate memory.
  #[cfg(not(feature = "alloc"))]
  CannotCollectStr,

  /// Custom serde error but bincode is unable to allocate a string. Set a breakpoint where this is
  /// thrown for more information.
  #[cfg(not(feature = "alloc"))]
  CustomError,
}

impl Display for EncodeError {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    formatter.write_str(match *self {
      Self::SequenceMustHaveLength => "Serde must supply a length before writing the sequence or map",
      #[cfg(not(feature = "alloc"))]
      Self::CannotCollectStr => "Serde cannot collect a string without the alloc feature",
      #[cfg(not(feature = "alloc"))]
      Self::CustomError => "custom Serde encode error requires the alloc feature for its message",
    })
  }
}

serde_custom_error!(ser, EncodeError);

/// Wrapper struct that implements [Decode] and [Encode] on any type that implements serde's
/// [DeserializeOwned] and [Serialize] respectively.
///
/// This works for most types, but if you're dealing with borrowed data consider using
/// [`BorrowCompat`] instead.
///
/// [Decode]: ../de/trait.Decode.html
/// [Encode]: ../enc/trait.Encode.html
/// [DeserializeOwned]: https://docs.rs/serde/1/serde/de/trait.DeserializeOwned.html
/// [Serialize]: https://docs.rs/serde/1/serde/trait.Serialize.html
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Compat<T>(pub T);

impl<Context, T> Decode<Context> for Compat<T>
where
  T: DeserializeOwned,
{
  fn decode<D: Decoder>(decoder: &mut D) -> Result<Self, NativeDecodeError> {
    let serde_decoder = SerdeDecoder::<_, Owned>::new(decoder);
    T::deserialize(serde_decoder).map(Compat)
  }
}
impl<'de, T, Context> BorrowDecode<'de, Context> for Compat<T>
where
  T: DeserializeOwned,
{
  fn borrow_decode<D: BorrowDecoder<'de>>(decoder: &mut D) -> Result<Self, NativeDecodeError> {
    Decode::decode(decoder)
  }
}

/// Expose Serde serialization and the wrapped value's formatting through native wrappers.
macro_rules! serde_wrapper {
  ($wrapper:ident) => {
    impl<T> Encode for $wrapper<T>
    where
      T: Serialize,
    {
      fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), NativeEncodeError> {
        let serializer = SerdeEncoder {
          enc: encoder
        };
        self.0.serialize(serializer)
      }
    }

    impl<T> Debug for $wrapper<T>
    where
      T: Debug,
    {
      fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.debug_tuple(stringify!($wrapper)).field(&self.0).finish()
      }
    }

    impl<T> Display for $wrapper<T>
    where
      T: Display,
    {
      fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        self.0.fmt(formatter)
      }
    }
  };
}

serde_wrapper!(Compat);

/// Use Serde to encode or borrow-decode a wrapped type.
///
/// This wrapper implements [`BorrowDecode`](crate::BorrowDecode) and [Encode] using Serde's
/// [Deserialize] and [Serialize] traits. Common borrowed types include `&[u8]` and `&str`.
/// Use [Compat] when the decoded value owns its data.
///
/// [Encode]: ../enc/trait.Encode.html
/// [Deserialize]: https://docs.rs/serde/1/serde/de/trait.Deserialize.html
/// [Serialize]: https://docs.rs/serde/1/serde/trait.Serialize.html
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct BorrowCompat<T>(pub T);

impl<'de, T, Context> BorrowDecode<'de, Context> for BorrowCompat<T>
where
  T: Deserialize<'de>,
{
  fn borrow_decode<D: BorrowDecoder<'de>>(decoder: &mut D) -> Result<Self, NativeDecodeError> {
    let serde_decoder = SerdeDecoder::<_, Borrowed>::new(decoder);
    T::deserialize(serde_decoder).map(BorrowCompat)
  }
}

serde_wrapper!(BorrowCompat);
