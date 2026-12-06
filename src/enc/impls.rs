//! Native encoders for primitive and core data types.

use core::any::type_name;
use core::cell::Cell;
use core::cell::RefCell;
use core::cmp::Reverse;
use core::marker::PhantomData;
use core::num::NonZeroI8;
use core::num::NonZeroI16;
use core::num::NonZeroI32;
use core::num::NonZeroI64;
use core::num::NonZeroI128;
use core::num::NonZeroIsize;
use core::num::NonZeroU8;
use core::num::NonZeroU16;
use core::num::NonZeroU32;
use core::num::NonZeroU64;
use core::num::NonZeroU128;
use core::num::NonZeroUsize;
use core::num::Wrapping;
use core::ops::Bound;
use core::ops::Range;
use core::ops::RangeInclusive;
use core::time::Duration;

use super::Encode;
use super::Encoder;
use super::signed_pointer_wire;
use super::unsigned_pointer_wire;
use super::write::Writer as _;
use crate::VarintWire;
use crate::config::Endianness;
use crate::config::IntEncoding;
use crate::config::InternalEndianConfig as _;
use crate::config::InternalIntEncodingConfig as _;
use crate::error::EncodeError;

impl Encode for () {
  fn encode<E: Encoder>(&self, _: &mut E) -> Result<(), EncodeError> {
    Ok(())
  }
}

impl<T> Encode for PhantomData<T> {
  fn encode<E: Encoder>(&self, _: &mut E) -> Result<(), EncodeError> {
    Ok(())
  }
}

impl Encode for bool {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    u8::from(*self).encode(encoder)
  }
}

impl Encode for u8 {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    encoder.writer().write(&[*self])
  }

  fn encode_elements<E: Encoder>(elements: &[Self], encoder: &mut E) -> Result<(), EncodeError> {
    encoder.writer().write(elements)
  }
}

/// Write a fixed-width numeric representation in the configured byte order.
#[inline]
fn write_fixed<E: Encoder, const N: usize>(encoder: &mut E, little: [u8; N], big: [u8; N]) -> Result<(), EncodeError> {
  let bytes = match E::C::ENDIAN {
    Endianness::Little => little,
    Endianness::Big => big,
  };
  encoder.writer().write(&bytes)
}

/// Select variable or fixed encoding for each multi-byte integer.
macro_rules! integer_encoders {
  ($($primitive:ty => $varint:ident $(with $convert:ident)?),+ $(,)?) => {
    $(
      impl Encode for $primitive {
        #[inline]
        fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
          match E::C::INT_ENCODING {
            IntEncoding::Variable => VarintWire::$varint(encoder.writer(), E::C::ENDIAN, *self),
            IntEncoding::Fixed => {
              let wire = *self;
              $(let wire = $convert(wire);)?
              write_fixed(encoder, wire.to_le_bytes(), wire.to_be_bytes())
            }
          }
        }
      }
    )+
  };
}

integer_encoders! {
  u16 => encode_u16,
  u32 => encode_u32,
  u64 => encode_u64,
  u128 => encode_u128,
  i16 => encode_i16,
  i32 => encode_i32,
  i64 => encode_i64,
  i128 => encode_i128,
  usize => encode_usize with unsigned_pointer_wire,
  isize => encode_isize with signed_pointer_wire,
}

impl Encode for i8 {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    encoder.writer().write(&self.to_le_bytes())
  }
}

/// Nonzero integers have the same wire representation as their primitive.
macro_rules! nonzero_encoders {
  ($($nonzero:ty),+ $(,)?) => {
    $(
      impl Encode for $nonzero {
        fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
          self.get().encode(encoder)
        }
      }
    )+
  };
}

nonzero_encoders!(NonZeroU8, NonZeroU16, NonZeroU32, NonZeroU64, NonZeroU128, NonZeroUsize);
nonzero_encoders!(NonZeroI8, NonZeroI16, NonZeroI32, NonZeroI64, NonZeroI128, NonZeroIsize);

impl Encode for f32 {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    write_fixed(encoder, self.to_le_bytes(), self.to_be_bytes())
  }
}

impl Encode for f64 {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    write_fixed(encoder, self.to_le_bytes(), self.to_be_bytes())
  }
}

impl<T: Encode> Encode for Wrapping<T> {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.0.encode(encoder)
  }
}

impl<T: Encode> Encode for Reverse<T> {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.0.encode(encoder)
  }
}

impl Encode for char {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    let mut bytes = [0; 4];
    encoder.writer().write(self.encode_utf8(&mut bytes).as_bytes())
  }
}

impl<T> Encode for [T]
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    super::encode_slice_len(encoder, self.len())?;

    T::encode_elements(self, encoder)
  }
}

impl Encode for str {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_bytes().encode(encoder)
  }
}

impl<T, const N: usize> Encode for [T; N]
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    T::encode_elements(self, encoder)
  }
}

impl<T> Encode for Option<T>
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    super::encode_option_variant(encoder, self.is_some())?;
    if let Some(payload) = self.as_ref() {
      payload.encode(encoder)?;
    }
    Ok(())
  }
}

impl<T, U> Encode for Result<T, U>
where
  T: Encode,
  U: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    match self.as_ref() {
      Ok(payload) => {
        0_u32.encode(encoder)?;
        payload.encode(encoder)
      }
      Err(err) => {
        1_u32.encode(encoder)?;
        err.encode(encoder)
      }
    }
  }
}

impl<T> Encode for Cell<T>
where
  T: Encode + Copy,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    T::encode(&self.get(), encoder)
  }
}

impl<T> Encode for RefCell<T>
where
  T: Encode + ?Sized,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    let borrow_guard = self.try_borrow().map_err(|inner| EncodeError::RefCellAlreadyBorrowed {
      inner,
      type_name: type_name::<Self>(),
    })?;
    T::encode(&borrow_guard, encoder)
  }
}

impl Encode for Duration {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_secs().encode(encoder)?;
    self.subsec_nanos().encode(encoder)?;
    Ok(())
  }
}

impl<T> Encode for Range<T>
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.start.encode(encoder)?;
    self.end.encode(encoder)?;
    Ok(())
  }
}

impl<T> Encode for RangeInclusive<T>
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.start().encode(encoder)?;
    self.end().encode(encoder)?;
    Ok(())
  }
}

impl<T> Encode for Bound<T>
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    match self.as_ref() {
      Bound::Unbounded => {
        0_u32.encode(encoder)?;
      }
      Bound::Included(payload) => {
        1_u32.encode(encoder)?;
        payload.encode(encoder)?;
      }
      Bound::Excluded(payload) => {
        2_u32.encode(encoder)?;
        payload.encode(encoder)?;
      }
    }
    Ok(())
  }
}

impl<T> Encode for &T
where
  T: Encode + ?Sized,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    T::encode(self, encoder)
  }
}
