//! Serde deserialization shared by owned readers and borrowed slices.

use core::marker::PhantomData;

use serde::de::DeserializeSeed;
use serde::de::Deserializer;
use serde::de::EnumAccess;
use serde::de::IntoDeserializer as _;
use serde::de::MapAccess;
use serde::de::SeqAccess;
use serde::de::VariantAccess;
use serde::de::Visitor;

use super::DecodeError as SerdeDecodeError;
use crate::de::BorrowDecode as _;
use crate::de::BorrowDecoder;
use crate::de::Decode;
use crate::de::Decoder;
use crate::de::decode_option_variant;
use crate::error::DecodeError;

/// A source that copies text and bytes out of a sequential reader.
pub(super) struct Owned;

/// A source that can lend text and bytes from its input.
pub(super) struct Borrowed;

/// Select how a visitor receives text and bytes. All other wire operations use the same decoder.
trait Input<'de, D: Decoder> {
  #[cfg(not(feature = "alloc"))]
  const OWNED_DATA_ERROR: SerdeDecodeError;

  /// Decode UTF-8 text and hand it to the visitor using the selected ownership mode.
  fn visit_str<V: Visitor<'de>>(decoder: &mut D, visitor: V) -> Result<V::Value, DecodeError>;
  /// Decode bytes and hand them to the visitor using the selected ownership mode.
  fn visit_bytes<V: Visitor<'de>>(decoder: &mut D, visitor: V) -> Result<V::Value, DecodeError>;
}

/// Bridge the allocation and no-allocation parts of a Serde visitor method.
macro_rules! visit_owned {
  ($decoder:expr, $visitor:ident, $visit:ident, $error:expr) => {{
    #[cfg(feature = "alloc")]
    {
      $visitor.$visit(Decode::decode($decoder)?)
    }
    #[cfg(not(feature = "alloc"))]
    {
      let _ = ($decoder, $visitor);
      Err(DecodeError::Serde($error))
    }
  }};
}

impl<'de, D: Decoder> Input<'de, D> for Owned {
  #[cfg(not(feature = "alloc"))]
  const OWNED_DATA_ERROR: SerdeDecodeError = SerdeDecodeError::CannotAllocate;

  fn visit_str<V: Visitor<'de>>(decoder: &mut D, visitor: V) -> Result<V::Value, DecodeError> {
    visit_owned!(decoder, visitor, visit_string, SerdeDecodeError::CannotBorrowOwnedData)
  }

  fn visit_bytes<V: Visitor<'de>>(decoder: &mut D, visitor: V) -> Result<V::Value, DecodeError> {
    visit_owned!(decoder, visitor, visit_byte_buf, SerdeDecodeError::CannotBorrowOwnedData)
  }
}

impl<'de, D: BorrowDecoder<'de>> Input<'de, D> for Borrowed {
  #[cfg(not(feature = "alloc"))]
  const OWNED_DATA_ERROR: SerdeDecodeError = SerdeDecodeError::CannotBorrowOwnedData;

  fn visit_str<V: Visitor<'de>>(decoder: &mut D, visitor: V) -> Result<V::Value, DecodeError> {
    visitor.visit_borrowed_str(<&str>::borrow_decode(decoder)?)
  }

  fn visit_bytes<V: Visitor<'de>>(decoder: &mut D, visitor: V) -> Result<V::Value, DecodeError> {
    visitor.visit_borrowed_bytes(<&[u8]>::borrow_decode(decoder)?)
  }
}

/// Adapter between a native decoder and Serde's visitor methods.
pub(super) struct SerdeDecoder<'a, D, M> {
  /// Native decoder supplying Serde's scalar and aggregate entries.
  de:   &'a mut D,
  /// Selects whether the visitor receives borrowed data.
  mode: PhantomData<M>,
}

impl<'a, D, M> SerdeDecoder<'a, D, M> {
  /// Select the visitor input mode without changing the underlying decoder.
  pub(super) const fn new(decoder: &'a mut D) -> Self {
    Self {
      de: decoder, mode: PhantomData
    }
  }
}

/// Decode native primitives before dispatching to their Serde visitor.
macro_rules! visit_primitives {
  ($($primitive:ty => $serialize:ident, $deserialize:ident, $visit:ident);+ $(;)?) => {
    $(
      fn $deserialize<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.$visit(Decode::decode(self.de)?)
      }
    )+
  };
}

impl<'de, DE: Decoder, M: Input<'de, DE>> Deserializer<'de> for SerdeDecoder<'_, DE, M> {
  type Error = DecodeError;

  fn deserialize_any<V>(self, _: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    Err(DecodeError::Serde(SerdeDecodeError::AnyNotSupported))
  }

  serde_scalars!(visit_primitives);

  fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    M::visit_str(self.de, visitor)
  }

  fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    visit_owned!(self.de, visitor, visit_string, M::OWNED_DATA_ERROR)
  }

  fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    M::visit_bytes(self.de, visitor)
  }

  fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
    visit_owned!(self.de, visitor, visit_byte_buf, M::OWNED_DATA_ERROR)
  }

  fn deserialize_option<V>(self, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    let variant = decode_option_variant(self.de, "Option<T>")?;
    if variant.is_some() {
      visitor.visit_some(self)
    } else {
      visitor.visit_none()
    }
  }

  fn deserialize_unit<V>(self, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    visitor.visit_unit()
  }

  fn deserialize_unit_struct<V>(self, _name: &'static str, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    visitor.visit_unit()
  }

  fn deserialize_newtype_struct<V>(self, _name: &'static str, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    visitor.visit_newtype_struct(self)
  }

  fn deserialize_seq<V>(self, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    let len = usize::decode(self.de)?;
    self.deserialize_tuple(len, visitor)
  }

  fn deserialize_tuple<V>(self, len: usize, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    visitor.visit_seq(Access {
      decoder: self, remaining: len
    })
  }

  fn deserialize_tuple_struct<V>(self, _name: &'static str, len: usize, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    self.deserialize_tuple(len, visitor)
  }

  fn deserialize_map<V>(self, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    let len = usize::decode(self.de)?;
    visitor.visit_map(Access {
      decoder: self, remaining: len
    })
  }

  fn deserialize_struct<V>(self, _name: &'static str, fields: &'static [&'static str], visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    self.deserialize_tuple(fields.len(), visitor)
  }

  fn deserialize_enum<V>(self, _name: &'static str, _variants: &'static [&'static str], visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    visitor.visit_enum(self)
  }

  fn deserialize_identifier<V>(self, _visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    Err(DecodeError::Serde(SerdeDecodeError::IdentifierNotSupported))
  }

  fn deserialize_ignored_any<V>(self, _: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    Err(DecodeError::Serde(SerdeDecodeError::IgnoredAnyNotSupported))
  }

  fn is_human_readable(&self) -> bool {
    false
  }
}

impl<'de, DE: Decoder, M: Input<'de, DE>> EnumAccess<'de> for SerdeDecoder<'_, DE, M> {
  type Error = DecodeError;
  type Variant = Self;

  fn variant_seed<V>(self, seed: V) -> Result<(V::Value, Self::Variant), Self::Error>
  where
    V: DeserializeSeed<'de>,
  {
    let idx = u32::decode(self.de)?;
    let variant = seed.deserialize(idx.into_deserializer())?;
    Ok((variant, self))
  }
}

impl<'de, DE: Decoder, M: Input<'de, DE>> VariantAccess<'de> for SerdeDecoder<'_, DE, M> {
  type Error = DecodeError;

  fn unit_variant(self) -> Result<(), Self::Error> {
    Ok(())
  }

  fn newtype_variant_seed<T>(self, seed: T) -> Result<T::Value, Self::Error>
  where
    T: DeserializeSeed<'de>,
  {
    DeserializeSeed::deserialize(seed, self)
  }

  fn tuple_variant<V>(self, len: usize, visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    Deserializer::deserialize_tuple(self, len, visitor)
  }

  fn struct_variant<V>(self, fields: &'static [&'static str], visitor: V) -> Result<V::Value, Self::Error>
  where
    V: Visitor<'de>,
  {
    Deserializer::deserialize_tuple(self, fields.len(), visitor)
  }
}

/// A counted sequence or map. A map counts keys, with each value decoded using the same adapter.
struct Access<'a, D, M> {
  /// Decoder shared by elements of the aggregate.
  decoder:   SerdeDecoder<'a, D, M>,
  /// Sequence elements or map keys that are still available.
  remaining: usize,
}

impl<D: Decoder, M> Access<'_, D, M> {
  /// Decode one sequence element or map key.
  fn next<'de, S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, DecodeError>
  where
    M: Input<'de, D>,
  {
    let Some(remaining) = self.remaining.checked_sub(1) else {
      return Ok(None);
    };
    self.remaining = remaining;
    seed.deserialize(SerdeDecoder::<_, M>::new(self.decoder.de)).map(Some)
  }
}

impl<'de, D: Decoder, M: Input<'de, D>> SeqAccess<'de> for Access<'_, D, M> {
  type Error = DecodeError;

  fn next_element_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, Self::Error> {
    self.next(seed)
  }

  fn size_hint(&self) -> Option<usize> {
    Some(self.remaining)
  }
}

impl<'de, D: Decoder, M: Input<'de, D>> MapAccess<'de> for Access<'_, D, M> {
  type Error = DecodeError;

  fn next_key_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<Option<S::Value>, Self::Error> {
    self.next(seed)
  }

  fn next_value_seed<S: DeserializeSeed<'de>>(&mut self, seed: S) -> Result<S::Value, Self::Error> {
    seed.deserialize(SerdeDecoder::<_, M>::new(self.decoder.de))
  }

  fn size_hint(&self) -> Option<usize> {
    Some(self.remaining)
  }
}
