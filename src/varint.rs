//! Variable-width signed and unsigned integer codecs.

#[cfg(test)]
mod tests;

use crate::VarintWire;
use crate::config::Endianness;
use crate::de::read::Reader;
use crate::de::signed_pointer_native;
use crate::enc::signed_pointer_wire;
use crate::enc::unsigned_pointer_wire;
use crate::enc::write::Writer;
use crate::error::DecodeError;
use crate::error::EncodeError;
use crate::error::IntegerType;

/// Highest unsigned payload that takes no additional bytes.
const SINGLE_BYTE_MAX: u8 = 250;
/// Discriminant for a two-byte payload.
const U16_BYTE: u8 = 251;
/// Discriminant for a four-byte payload.
const U32_BYTE: u8 = 252;
/// Discriminant for an eight-byte payload.
const U64_BYTE: u8 = 253;
/// Discriminant for a sixteen-byte payload.
const U128_BYTE: u8 = 254;

/// Decode the payload immediately following a discriminator without advancing the reader.
#[inline]
fn peek_payload<T, const N: usize>(
  payload: &[u8],
  endian: Endianness,
  big: impl FnOnce([u8; N]) -> T,
  little: impl FnOnce([u8; N]) -> T,
) -> Option<T> {
  let bytes = payload.first_chunk::<N>()?;
  Some(match endian {
    Endianness::Big => big(*bytes),
    Endianness::Little => little(*bytes),
  })
}

/// Read exactly one primitive payload from a reader that cannot supply a full peek.
#[inline]
fn read_payload<T, R: Reader, const N: usize>(
  read: &mut R,
  endian: Endianness,
  big: impl FnOnce([u8; N]) -> T,
  little: impl FnOnce([u8; N]) -> T,
) -> Result<T, DecodeError> {
  let mut bytes = [0; N];
  read.read(&mut bytes)?;
  Ok(match endian {
    Endianness::Big => big(bytes),
    Endianness::Little => little(bytes),
  })
}

/// Preserve the expected and found integer types on an invalid discriminator.
#[inline(never)]
#[cold]
const fn invalid_varint_discriminant<T>(expected: IntegerType, found: IntegerType) -> Result<T, DecodeError> {
  Err(DecodeError::InvalidIntegerType {
    expected,
    found,
  })
}

/// Keep the discriminator and payload as separate writes so a failed payload preserves the writer's
/// progress.
#[inline]
fn write_tagged<W: Writer, const N: usize>(
  writer: &mut W,
  tag: u8,
  endian: Endianness,
  little: [u8; N],
  big: [u8; N],
) -> Result<(), EncodeError> {
  writer.write(&[tag])?;
  match endian {
    Endianness::Big => writer.write(&big),
    Endianness::Little => writer.write(&little),
  }
}

/// Declare the accepted widths once for both peek-based and sequential reads.
macro_rules! varint_decoder {
  (
    $visibility:vis $decode:ident, $cold:ident, $output:ty, $peek:literal;
    $stream_kind:ident, $peek_kind:ident;
    $($tag:ident => $primitive:ty, $bytes:literal);+;
    @rejected: $($reject:ident => $found:ident),* $(,)?
  ) => {
    #[cold]
    #[inline(never)]
    fn $cold<R: Reader>(read: &mut R, endian: Endianness) -> Result<$output, DecodeError> {
      let mut tag = [0_u8; 1];
      read.read(&mut tag)?;
      match tag {
        [byte @ 0..=SINGLE_BYTE_MAX] => Ok(<$output>::from(byte)),
        $([$tag] => read_payload(read, endian, <$primitive>::from_be_bytes, <$primitive>::from_le_bytes)
          .map(<$output>::from),)+
        $([$reject] => invalid_varint_discriminant(IntegerType::$stream_kind, IntegerType::$found),)*
        _ => invalid_varint_discriminant(IntegerType::$stream_kind, IntegerType::Reserved),
      }
    }

    #[inline]
    $visibility fn $decode<R: Reader>(read: &mut R, endian: Endianness) -> Result<$output, DecodeError> {
      let Some((&tag, payload)) = read.peek_read($peek).and_then(<[u8]>::split_first) else {
        return Self::$cold(read, endian);
      };
      let (integer, consumed) = match tag {
        byte @ 0..=SINGLE_BYTE_MAX => (<$output>::from(byte), 1),
        $($tag => {
          let Some(integer) = peek_payload(payload, endian, <$primitive>::from_be_bytes, <$primitive>::from_le_bytes) else {
            return Self::$cold(read, endian);
          };
          (<$output>::from(integer), $bytes)
        },)+
        $($reject => return invalid_varint_discriminant(IntegerType::$peek_kind, IntegerType::$found),)*
        _ => return invalid_varint_discriminant(IntegerType::$peek_kind, IntegerType::Reserved),
      };
      read.consume(consumed);
      Ok(integer)
    }
  };
}

/// Recover the sign from the low bit and report unsigned discriminator errors as signed types.
macro_rules! zigzag_decoders {
  ($($decode:ident, $signed:ty => $decode_unsigned:ident);+ $(;)?) => {
    $(
      #[allow(clippy::single_call_fn, reason = "owns a signed wire width and preserves its integer diagnostics")]
      pub(crate) fn $decode<R: Reader>(read: &mut R, endian: Endianness) -> Result<$signed, DecodeError> {
        let zigzag = Self::$decode_unsigned(read, endian).map_err(DecodeError::change_integer_type_to_signed)?;
        let magnitude = <$signed>::from_ne_bytes((zigzag >> 1).to_ne_bytes());
        Ok(if zigzag & 1 == 0 { magnitude } else { !magnitude })
      }
    )+
  };
}

/// Use the narrower codec when the integer fits and emit the selected tag otherwise.
macro_rules! wider_varint_encoders {
  ($($encode:ident, $primitive:ty, $tag:ident => $narrow:ty, $previous:ident);+ $(;)?) => {
    $(
      pub(crate) fn $encode<W: Writer>(writer: &mut W, endian: Endianness, integer: $primitive) -> Result<(), EncodeError> {
        if let Ok(narrower) = <$narrow>::try_from(integer) {
          return Self::$previous(writer, endian, narrower);
        }
        write_tagged(writer, $tag, endian, integer.to_le_bytes(), integer.to_be_bytes())
      }
    )+
  };
}

/// Store the sign in the low bit and use the unsigned codec for the packed integer.
macro_rules! zigzag_encoders {
  ($($encode:ident, $signed:ty, $unsigned:ty => $encode_unsigned:ident);+ $(;)?) => {
    $(
      #[allow(clippy::single_call_fn, reason = "owns the signed width's zigzag transformation and unsigned encoding dispatch")]
      pub(crate) fn $encode<W: Writer>(writer: &mut W, endian: Endianness, integer: $signed) -> Result<(), EncodeError> {
        let bits = <$unsigned>::from_ne_bytes(integer.to_ne_bytes());
        let zigzag = if integer < 0 { (!bits << 1) | 1 } else { bits << 1 };
        Self::$encode_unsigned(writer, endian, zigzag)
      }
    )+
  };
}

impl VarintWire {
  varint_decoder!(
    pub(crate) decode_u16, read_u16, u16, 3;
    U16, U16;
    U16_BYTE => u16, 3;
    @rejected: U32_BYTE => U32, U64_BYTE => U64, U128_BYTE => U128,
  );
  varint_decoder!(
    pub(crate) decode_u32, read_u32, u32, 5;
    U32, U32;
    U16_BYTE => u16, 3; U32_BYTE => u32, 5;
    @rejected: U64_BYTE => U64, U128_BYTE => U128,
  );
  // Preserve the error type already used by the peek-based u64 decoder.
  varint_decoder!(
    pub(crate) decode_u64, read_u64, u64, 9;
    U64, U32;
    U16_BYTE => u16, 3; U32_BYTE => u32, 5; U64_BYTE => u64, 9;
    @rejected: U128_BYTE => U128,
  );

  /// Read the common short length prefix without requiring a full integer-sized buffer.
  #[inline]
  #[allow(
    clippy::single_call_fn,
    reason = "keeps the short length specialization separate from general-purpose integer decoding"
  )]
  pub(crate) fn decode_length<R: Reader>(reader: &mut R, endian: Endianness) -> Result<u64, DecodeError> {
    if let Some(byte @ 0..=SINGLE_BYTE_MAX) = reader.peek_read(1).and_then(<[u8]>::first).copied() {
      reader.consume(1);
      return Ok(u64::from(byte));
    }
    Self::decode_u64(reader, endian)
  }

  /// Decode uniformly short unsigned arrays without making a separate reader call per element.
  #[inline]
  #[allow(
    clippy::single_call_fn,
    reason = "owns whole-array wire validation and the single committed cursor advance"
  )]
  pub(crate) fn take_uniform_short_array<T: From<u8> + From<u16>, R: Reader, const N: usize>(
    reader: &mut R,
    endian: Endianness,
  ) -> Option<[T; N]> {
    let bytes = reader.peek_read(N).and_then(<[u8]>::first_chunk::<N>)?;
    let (&first, rest) = bytes.split_first()?;
    let (integers, consumed) = match first {
      0..=SINGLE_BYTE_MAX => {
        if rest.iter().any(|&byte| byte > SINGLE_BYTE_MAX) {
          return None;
        }
        (bytes.map(T::from), N)
      }
      U16_BYTE => {
        let size = N.checked_mul(3)?;
        let groups = reader.peek_read(size)?.as_chunks::<3>().0.first_chunk::<N>()?;
        if groups.iter().any(|&[tag, ..]| tag != U16_BYTE) {
          return None;
        }
        let integers = match endian {
          Endianness::Little => groups.map(|[_, low, high]| T::from(u16::from_le_bytes([low, high]))),
          Endianness::Big => groups.map(|[_, high, low]| T::from(u16::from_be_bytes([high, low]))),
        };
        (integers, size)
      }
      _ => return None,
    };
    reader.consume(consumed);
    Some(integers)
  }

  varint_decoder!(
    decode_wire_usize, read_usize, u64, 9;
    Usize, Usize;
    U16_BYTE => u16, 3; U32_BYTE => u32, 5; U64_BYTE => u64, 9;
    @rejected: U128_BYTE => U128,
  );

  /// Read the unsigned pointer-width representation and check that it fits the target.
  #[inline]
  #[allow(
    clippy::single_call_fn,
    reason = "owns target-width validation after the unsigned varint has been read"
  )]
  pub(crate) fn decode_usize<R: Reader>(read: &mut R, endian: Endianness) -> Result<usize, DecodeError> {
    let wire = Self::decode_wire_usize(read, endian)?;
    wire.try_into().or(Err(DecodeError::OutsideUsizeRange(wire)))
  }

  // Preserve the reserved-discriminator error type already used with a successful peek.
  varint_decoder!(
    pub(crate) decode_u128, read_u128, u128, 17;
    U128, Usize;
    U16_BYTE => u16, 3; U32_BYTE => u32, 5; U64_BYTE => u64, 9; U128_BYTE => u128, 17;
    @rejected:
  );

  zigzag_decoders! {
    decode_i16, i16 => decode_u16;
    decode_i32, i32 => decode_u32;
    decode_i64, i64 => decode_u64;
    decode_i128, i128 => decode_u128;
  }

  /// Decode an eight-byte wire integer using the native signed pointer width.
  #[allow(
    clippy::single_call_fn,
    reason = "owns the pointer-sized decode and its distinct integer diagnostic"
  )]
  pub(crate) fn decode_isize<R: Reader>(read: &mut R, endian: Endianness) -> Result<isize, DecodeError> {
    match Self::decode_i64(read, endian) {
      Ok(decoded) => Ok(signed_pointer_native(decoded)),
      Err(DecodeError::InvalidIntegerType {
        found, ..
      }) => Err(DecodeError::InvalidIntegerType {
        expected: IntegerType::Isize, found: found.into_signed()
      }),
      Err(error) => Err(error),
    }
  }

  /// Write an unsigned value as one byte or as a tagged two-byte payload.
  pub(crate) fn encode_u16<W: Writer>(writer: &mut W, endian: Endianness, integer: u16) -> Result<(), EncodeError> {
    if let Ok(single) = u8::try_from(integer)
      && single <= SINGLE_BYTE_MAX
    {
      return writer.write(&[single]);
    }
    write_tagged(writer, U16_BYTE, endian, integer.to_le_bytes(), integer.to_be_bytes())
  }

  wider_varint_encoders! {
    encode_u32, u32, U32_BYTE => u16, encode_u16;
    encode_u64, u64, U64_BYTE => u32, encode_u32;
    encode_u128, u128, U128_BYTE => u64, encode_u64;
  }

  /// Encode the native unsigned pointer width using the eight-byte wire type.
  #[allow(
    clippy::single_call_fn,
    reason = "keeps usize encoding consistent across pointer widths"
  )]
  pub(crate) fn encode_usize<W: Writer>(writer: &mut W, endian: Endianness, integer: usize) -> Result<(), EncodeError> {
    Self::encode_u64(writer, endian, unsigned_pointer_wire(integer))
  }

  zigzag_encoders! {
    encode_i16, i16, u16 => encode_u16;
    encode_i32, i32, u32 => encode_u32;
    encode_i64, i64, u64 => encode_u64;
    encode_i128, i128, u128 => encode_u128;
  }

  /// Encode the native signed pointer width using the eight-byte wire type.
  #[allow(
    clippy::single_call_fn,
    reason = "keeps pointer-sized integer encoding bound to the 64-bit wire representation"
  )]
  pub(crate) fn encode_isize<W: Writer>(writer: &mut W, endian: Endianness, integer: isize) -> Result<(), EncodeError> {
    Self::encode_i64(writer, endian, signed_pointer_wire(integer))
  }
}
