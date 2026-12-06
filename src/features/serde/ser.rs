//! Serde's serializer backed by the native Bincode encoder.

#[cfg(feature = "alloc")]
use alloc::vec::Vec;
#[cfg(not(feature = "alloc"))]
use core::fmt::Display;
#[cfg(feature = "std")]
use std::io::Write;

use serde::ser::Serialize;
use serde::ser::SerializeMap;
use serde::ser::SerializeSeq;
use serde::ser::SerializeStruct;
use serde::ser::SerializeStructVariant;
use serde::ser::SerializeTuple;
use serde::ser::SerializeTupleStruct;
use serde::ser::SerializeTupleVariant;
use serde::ser::Serializer;

use super::EncodeError as SerdeEncodeError;
use crate::config::Config;
use crate::enc::Encode as _;
use crate::enc::Encoder;
use crate::enc::EncoderImpl;
#[cfg(feature = "std")]
use crate::enc::write::IoWriter;
use crate::enc::write::SliceWriter;
#[cfg(feature = "alloc")]
use crate::enc::write::VecWriter;
use crate::enc::write::Writer;
use crate::error::EncodeError;

/// Encode the given value into a `Vec<u8>` with the given `Config`. See the [config] module for
/// more information.
///
/// [config]: ../config/index.html
///
/// # Errors
/// Returns the serializer's error while encoding the value.
#[cfg(feature = "alloc")]
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
pub fn encode_to_vec<E, C>(payload: E, config: C) -> Result<Vec<u8>, EncodeError>
where
  E: Serialize,
  C: Config,
{
  serialize_to_writer(payload, VecWriter::default(), config).map(VecWriter::collect)
}

/// Encode the given value into the given slice. Returns the amount of bytes that have been written.
///
/// See the [config] module for more information on configurations.
///
/// [config]: ../config/index.html
///
/// # Errors
/// Returns the Serde error or a short destination error.
pub fn encode_into_slice<E, C>(payload: E, dst: &mut [u8], config: C) -> Result<usize, EncodeError>
where
  E: Serialize,
  C: Config,
{
  serialize_to_writer(payload, SliceWriter::new(dst), config).map(|writer| writer.bytes_written())
}

/// Encode the given value into a custom [Writer].
///
/// See the [config] module for more information on configurations.
///
/// [config]: ../config/index.html
///
/// # Errors
/// Returns the first error from Serde or the supplied native writer.
pub fn encode_into_writer<E: Serialize, W: Writer, C: Config>(payload: E, writer: W, config: C) -> Result<(), EncodeError> {
  serialize_to_writer(payload, writer, config).map(drop)
}

/// Encode the given value into any type that implements `std::io::Write`, e.g. `std::fs::File`,
/// with the given `Config`. See the [config] module for more information.
///
/// [config]: ../config/index.html
///
/// # Errors
/// Propagates the Serde failure or the first standard I/O write error.
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
#[cfg(feature = "std")]
pub fn encode_into_std_write<E: Serialize, C: Config, W: Write>(payload: E, dst: &mut W, config: C) -> Result<usize, EncodeError> {
  serialize_to_writer(payload, IoWriter::new(dst), config).map(|writer| writer.bytes_written())
}

/// Return the writer so the entry point can report its bytes or count.
fn serialize_to_writer<E: Serialize, W: Writer, C: Config>(payload: E, writer: W, config: C) -> Result<W, EncodeError> {
  let mut encoder = EncoderImpl::new(writer, config);
  let serializer = SerdeEncoder {
    enc: &mut encoder
  };
  payload.serialize(serializer)?;
  Ok(encoder.into_writer())
}

/// Adapter that sends Serde fields through one native encoder.
pub(super) struct SerdeEncoder<'a, ENC: Encoder> {
  /// Native encoder supplying configuration and output.
  pub(super) enc: &'a mut ENC,
}

/// Delegate Serde's primitive writes to their native implementations.
macro_rules! encode_primitives {
  ($($primitive:ty => $method:ident, $deserialize:ident, $visit:ident);+ $(;)?) => {
    $(
      fn $method(self, primitive: $primitive) -> Result<Self::Ok, Self::Error> {
        primitive.encode(self.enc)
      }
    )+
  };
}

/// Both tuple and named-field variants write their discriminant before handing out the field
/// adapter.
macro_rules! serialize_compound_variant {
  ($method:ident, $compound:ident) => {
    fn $method(self, _name: &'static str, variant_index: u32, _variant: &'static str, _len: usize) -> Result<Self::$compound, Self::Error> {
      variant_index.encode(self.enc)?;
      Ok(self)
    }
  };
}

impl<ENC> Serializer for SerdeEncoder<'_, ENC>
where
  ENC: Encoder,
{
  type Ok = ();

  type Error = EncodeError;

  type SerializeSeq = Self;
  type SerializeTuple = Self;
  type SerializeTupleStruct = Self;
  type SerializeTupleVariant = Self;
  type SerializeMap = Self;
  type SerializeStruct = Self;
  type SerializeStructVariant = Self;

  serde_scalars!(encode_primitives);

  fn serialize_str(self, text: &str) -> Result<Self::Ok, Self::Error> {
    text.encode(self.enc)
  }

  fn serialize_bytes(self, bytes: &[u8]) -> Result<Self::Ok, Self::Error> {
    bytes.encode(self.enc)
  }

  fn serialize_none(self) -> Result<Self::Ok, Self::Error> {
    0_u8.encode(self.enc)
  }

  fn serialize_some<T>(self, payload: &T) -> Result<Self::Ok, Self::Error>
  where
    T: Serialize + ?Sized,
  {
    1_u8.encode(self.enc)?;
    payload.serialize(self)
  }

  fn serialize_unit(self) -> Result<Self::Ok, Self::Error> {
    Ok(())
  }

  fn serialize_unit_struct(self, _name: &'static str) -> Result<Self::Ok, Self::Error> {
    Ok(())
  }

  fn serialize_unit_variant(self, _name: &'static str, variant_index: u32, _variant: &'static str) -> Result<Self::Ok, Self::Error> {
    variant_index.encode(self.enc)
  }

  fn serialize_newtype_struct<T>(self, _name: &'static str, payload: &T) -> Result<Self::Ok, Self::Error>
  where
    T: Serialize + ?Sized,
  {
    payload.serialize(self)
  }

  fn serialize_newtype_variant<T>(
    self,
    _name: &'static str,
    variant_index: u32,
    _variant: &'static str,
    payload: &T,
  ) -> Result<Self::Ok, Self::Error>
  where
    T: Serialize + ?Sized,
  {
    variant_index.encode(self.enc)?;
    payload.serialize(self)
  }

  fn serialize_seq(self, len: Option<usize>) -> Result<Self::SerializeSeq, Self::Error> {
    self.serialize_map(len)
  }

  fn serialize_tuple(self, _: usize) -> Result<Self::SerializeTuple, Self::Error> {
    Ok(self)
  }

  fn serialize_tuple_struct(self, _name: &'static str, _len: usize) -> Result<Self::SerializeTupleStruct, Self::Error> {
    Ok(self)
  }

  serialize_compound_variant!(serialize_tuple_variant, SerializeTupleVariant);

  fn serialize_map(self, declared_length: Option<usize>) -> Result<Self::SerializeMap, Self::Error> {
    let len = declared_length.ok_or(EncodeError::Serde(SerdeEncodeError::SequenceMustHaveLength))?;
    len.encode(self.enc)?;
    Ok(self)
  }

  fn serialize_struct(self, _name: &'static str, _len: usize) -> Result<Self::SerializeStruct, Self::Error> {
    Ok(self)
  }

  serialize_compound_variant!(serialize_struct_variant, SerializeStructVariant);

  #[cfg(not(feature = "alloc"))]
  fn collect_str<T>(self, _: &T) -> Result<Self::Ok, Self::Error>
  where
    T: Display + ?Sized,
  {
    Err(EncodeError::Serde(SerdeEncodeError::CannotCollectStr))
  }

  fn is_human_readable(&self) -> bool {
    false
  }
}

/// Write compound entries with the same encoder and no end marker.
macro_rules! encode_compound {
  ($trait:ident, $($method:ident $(($key:ident))?),+ $(,)?) => {
    impl<ENC: Encoder> $trait for SerdeEncoder<'_, ENC> {
      type Ok = ();
      type Error = EncodeError;

      $(
        fn $method<T: Serialize + ?Sized>(&mut self, $($key: &'static str,)? payload: &T) -> Result<(), Self::Error> {
          payload.serialize(SerdeEncoder { enc: self.enc })
        }
      )+

      fn end(self) -> Result<Self::Ok, Self::Error> {
        Ok(())
      }
    }
  };
}

encode_compound!(SerializeSeq, serialize_element);
encode_compound!(SerializeTuple, serialize_element);
encode_compound!(SerializeTupleStruct, serialize_field);
encode_compound!(SerializeTupleVariant, serialize_field);
encode_compound!(SerializeMap, serialize_key, serialize_value);
encode_compound!(SerializeStruct, serialize_field(_key));
encode_compound!(SerializeStructVariant, serialize_field(_key));
