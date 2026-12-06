//! Encoder-based structs and traits.

mod encoder;
mod impls;

use self::write::Writer;
use crate::config::Config;
use crate::error::EncodeError;
use crate::utils::Sealed;

pub mod write;

pub use self::encoder::EncoderImpl;

/// Any source that can be encoded. This trait should be implemented for all types that you want to
/// be able to use with any of the `encode_with` methods.
///
/// This trait will be automatically implemented if you enable the `derive` feature and add
/// `#[derive(bincode::Encode)]` to your trait.
///
/// # Implementing this trait manually
///
/// If you want to implement this trait for your type, the easiest way is to add a
/// `#[derive(bincode::Encode)]`, build and check your `target/generated/bincode/` folder. This
/// should generate a `<Struct name>_Encode.rs` file.
///
/// For this struct:
///
/// ```
/// struct Entity {
///   pub x: f32,
///   pub y: f32,
/// }
/// ```
/// It will look something like:
///
/// ```
/// # struct Entity {
/// #     pub x: f32,
/// #     pub y: f32,
/// # }
/// impl bincode::Encode for Entity {
///   fn encode<E: bincode::enc::Encoder>(
///     &self,
///     encoder: &mut E,
///   ) -> core::result::Result<(), bincode::error::EncodeError> {
///     bincode::Encode::encode(&self.x, encoder)?;
///     bincode::Encode::encode(&self.y, encoder)?;
///     Ok(())
///   }
/// }
/// ```
///
/// From here you can add/remove fields, or add custom logic.
pub trait Encode {
  /// Encode a given type.
  ///
  /// # Errors
  /// Returns the first error from converting the value or writing its representation.
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError>;

  /// Encode the elements of an already-sized collection in wire order.
  ///
  /// # Errors
  /// Returns the first element encode or write error.
  #[inline]
  fn encode_elements<E: Encoder>(elements: &[Self], encoder: &mut E) -> Result<(), EncodeError>
  where
    Self: Sized,
  {
    elements.iter().try_for_each(|element| element.encode(encoder))
  }
}

/// Helper trait to encode basic types into.
pub trait Encoder: Sealed {
  /// The concrete [Writer] type
  type W: Writer;

  /// The concrete [Config] type
  type C: Config;

  /// Returns a mutable reference to the writer
  fn writer(&mut self) -> &mut Self::W;

  /// Returns a reference to the config
  fn config(&self) -> &Self::C;
}

impl<T> Encoder for &mut T
where
  T: Encoder,
{
  type W = T::W;

  type C = T::C;

  fn writer(&mut self) -> &mut Self::W {
    T::writer(self)
  }

  fn config(&self) -> &Self::C {
    T::config(self)
  }
}

/// Encode the variant of the given option. Will not encode the option itself.
#[inline]
#[allow(
  clippy::single_call_fn,
  reason = "keeps the wire discriminant separate from encoding the optional payload"
)]
pub(crate) fn encode_option_variant<E: Encoder>(encoder: &mut E, present: bool) -> Result<(), EncodeError> {
  u8::from(present).encode(encoder)
}

/// Encodes the length of any slice, container, etc into the given encoder
#[inline]
pub(crate) fn encode_slice_len<E: Encoder>(encoder: &mut E, len: usize) -> Result<(), EncodeError> {
  unsigned_pointer_wire(len).encode(encoder)
}

/// Widen a native unsigned pointer-sized integer to the 64-bit wire representation.
#[inline]
pub(crate) fn unsigned_pointer_wire(integer: usize) -> u64 {
  let mut wire = [0; size_of::<u64>()];
  for (out, byte) in wire.iter_mut().zip(integer.to_le_bytes()) {
    *out = byte;
  }
  u64::from_le_bytes(wire)
}

/// Sign-extend a native pointer-sized integer to the 64-bit wire representation.
#[inline]
pub(crate) fn signed_pointer_wire(integer: isize) -> i64 {
  let mut wire = [if integer < 0 { u8::MAX } else { 0 }; size_of::<i64>()];
  for (out, byte) in wire.iter_mut().zip(integer.to_le_bytes()) {
    *out = byte;
  }
  i64::from_le_bytes(wire)
}
