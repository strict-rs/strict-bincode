//! Native decoders for primitive and core data types.

#[cfg(feature = "alloc")]
use alloc::vec;
#[cfg(feature = "alloc")]
use alloc::vec::Vec;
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
use core::slice::from_mut;
use core::str::from_utf8;
use core::time::Duration;

use super::BorrowDecode;
use super::BorrowDecoder;
use super::Decode;
use super::Decoder;
use super::decode_array_elements;
use super::read::BorrowReader as _;
use super::read::Reader as _;
use super::read::SliceReader;
use super::signed_pointer_native;
use crate::VarintWire;
use crate::config::Endianness;
use crate::config::IntEncoding;
use crate::config::InternalEndianConfig as _;
use crate::config::InternalIntEncodingConfig as _;
use crate::config::InternalLimitConfig as _;
use crate::error::DecodeError;
use crate::error::IntegerType;
use crate::impl_borrow_decode;

impl<Context> Decode<Context> for bool {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    match u8::decode(decoder)? {
      0 => Ok(false),
      1 => Ok(true),
      x => Err(DecodeError::InvalidBooleanValue(x)),
    }
  }
}
impl_borrow_decode!(bool);

impl<Context> Decode<Context> for u8 {
  #[inline]
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decoder.claim_bytes_read(1)?;
    if let Some(&byte) = decoder.reader().peek_read(1).and_then(<[Self]>::first) {
      decoder.reader().consume(1);
      Ok(byte)
    } else {
      let mut bytes = [0_u8; 1];
      decoder.reader().read(&mut bytes)?;
      Ok(bytes[0])
    }
  }

  #[inline]
  fn decode_array<const N: usize, D: Decoder<Context = Context>>(decoder: &mut D) -> Result<[Self; N], DecodeError> {
    decoder.claim_bytes_read(N)?;
    decoder.reader().read_array()
  }

  #[cfg(feature = "alloc")]
  #[inline]
  fn decode_vec<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Vec<Self>, DecodeError> {
    let len = super::decode_slice_len(decoder)?;
    decoder.claim_bytes_read(len)?;
    let reader = decoder.reader();
    if let Some(source) = reader.peek_read(len).and_then(|view| view.get(..len)) {
      let bytes = source.to_vec();
      reader.consume(len);
      return Ok(bytes);
    }
    let mut bytes = vec![0; len];
    reader.read(&mut bytes)?;
    Ok(bytes)
  }
}

impl<'de, Context> BorrowDecode<'de, Context> for u8 {
  #[inline]
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Self::decode(decoder)
  }

  #[inline]
  fn borrow_decode_array<const N: usize, D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<[Self; N], DecodeError> {
    Self::decode_array(decoder)
  }

  #[cfg(feature = "alloc")]
  #[inline]
  fn borrow_decode_vec<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Vec<Self>, DecodeError> {
    Self::decode_vec(decoder)
  }
}

/// Read a fixed-width value after its bytes have been claimed.
#[inline]
fn read_fixed<T, D: Decoder, const N: usize>(
  decoder: &mut D,
  from_little: impl FnOnce([u8; N]) -> T,
  from_big: impl FnOnce([u8; N]) -> T,
) -> Result<T, DecodeError> {
  let bytes = decoder.reader().read_array()?;
  Ok(match D::C::ENDIAN {
    Endianness::Little => from_little(bytes),
    Endianness::Big => from_big(bytes),
  })
}

/// Decode contiguous fixed-width integers in one read, retaining scalar reads for short buffers.
#[inline]
fn read_fixed_integer_array<T: Decode<D::Context>, D: Decoder, const N: usize, const WIDTH: usize>(
  decoder: &mut D,
  from_little: impl FnMut([u8; WIDTH]) -> T,
  from_big: impl FnMut([u8; WIDTH]) -> T,
) -> Result<[T; N], DecodeError> {
  let byte_count = size_of::<[T; N]>();
  decoder.claim_bytes_read(byte_count)?;
  let reader = decoder.reader();
  let Some(chunks) = reader
    .peek_read(byte_count)
    .and_then(|bytes| bytes.as_chunks::<WIDTH>().0.first_chunk::<N>())
  else {
    return super::decode_claimed_array_elements(decoder, T::decode);
  };
  let integers = match D::C::ENDIAN {
    Endianness::Little => chunks.map(from_little),
    Endianness::Big => chunks.map(from_big),
  };
  reader.consume(byte_count);
  Ok(integers)
}

/// Decode a contiguous array of uniformly represented short unsigned varints.
#[inline]
fn read_short_unsigned_array<T: From<u8> + From<u16>, D: Decoder, const N: usize>(
  decoder: &mut D,
  decode_element: impl FnMut(&mut D) -> Result<T, DecodeError>,
) -> Result<[T; N], DecodeError> {
  decoder.claim_bytes_read(size_of::<[T; N]>())?;
  if N != 0
    && let Some(integers) = VarintWire::take_uniform_short_array(decoder.reader(), D::C::ENDIAN)
  {
    return Ok(integers);
  }
  super::decode_claimed_array_elements(decoder, decode_element)
}

/// Claim each integer's width before dispatching to its configured wire representation.
macro_rules! integer_decoders {
  ($($primitive:ty => $varint:ident, $variable_array:ident;)+) => {
    $(
      impl<Context> Decode<Context> for $primitive {
        #[inline]
        fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          decoder.claim_bytes_read(core::mem::size_of::<Self>())?;
          match D::C::INT_ENCODING {
            IntEncoding::Variable => VarintWire::$varint(decoder.reader(), D::C::ENDIAN),
            IntEncoding::Fixed => read_fixed(decoder, Self::from_le_bytes, Self::from_be_bytes),
          }
        }

        #[inline]
        fn decode_array<const N: usize, D: Decoder<Context = Context>>(decoder: &mut D) -> Result<[Self; N], DecodeError> {
          match D::C::INT_ENCODING {
            IntEncoding::Variable => $variable_array(decoder, Self::decode),
            IntEncoding::Fixed => read_fixed_integer_array(decoder, Self::from_le_bytes, Self::from_be_bytes),
          }
        }
      }
      impl_borrow_decode!($primitive);
    )+
  };
}

integer_decoders! {
  u16 => decode_u16, read_short_unsigned_array;
  u32 => decode_u32, read_short_unsigned_array;
  u64 => decode_u64, read_short_unsigned_array;
  u128 => decode_u128, read_short_unsigned_array;
  i16 => decode_i16, decode_array_elements;
  i32 => decode_i32, decode_array_elements;
  i64 => decode_i64, decode_array_elements;
  i128 => decode_i128, decode_array_elements;
}

impl<Context> Decode<Context> for usize {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decoder.claim_bytes_read(8)?;
    match D::C::INT_ENCODING {
      IntEncoding::Variable => VarintWire::decode_usize(decoder.reader(), D::C::ENDIAN),
      IntEncoding::Fixed => {
        let wire = read_fixed(decoder, u64::from_le_bytes, u64::from_be_bytes)?;
        wire.try_into().or(Err(DecodeError::OutsideUsizeRange(wire)))
      }
    }
  }
}
impl_borrow_decode!(usize);

impl<Context> Decode<Context> for isize {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decoder.claim_bytes_read(8)?;
    match D::C::INT_ENCODING {
      IntEncoding::Variable => VarintWire::decode_isize(decoder.reader(), D::C::ENDIAN),
      IntEncoding::Fixed => read_fixed(decoder, i64::from_le_bytes, i64::from_be_bytes).map(signed_pointer_native),
    }
  }
}
impl_borrow_decode!(isize);

impl<Context> Decode<Context> for i8 {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decoder.claim_bytes_read(1)?;
    let mut bytes = [0; 1];
    decoder.reader().read(&mut bytes)?;
    Ok(Self::from_le_bytes(bytes))
  }
}
impl_borrow_decode!(i8);

/// Reject a zero payload with the precise integer type that required a nonzero value.
macro_rules! nonzero_decoders {
  ($($nonzero:ty => $kind:ident),+ $(,)?) => {
    $(
      impl<Context> Decode<Context> for $nonzero {
        fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          Self::new(Decode::decode(decoder)?).ok_or(DecodeError::NonZeroTypeIsZero {
            non_zero_type: IntegerType::$kind,
          })
        }
      }
      impl_borrow_decode!($nonzero);
    )+
  };
}

nonzero_decoders! {
  NonZeroU8 => U8, NonZeroU16 => U16, NonZeroU32 => U32, NonZeroU64 => U64, NonZeroU128 => U128, NonZeroUsize => Usize,
  NonZeroI8 => I8, NonZeroI16 => I16, NonZeroI32 => I32, NonZeroI64 => I64, NonZeroI128 => I128, NonZeroIsize => Isize,
}

/// Floating-point values use their fixed-width representation in both integer encodings.
macro_rules! float_decoders {
  ($($primitive:ty),+ $(,)?) => {
    $(
      impl<Context> Decode<Context> for $primitive {
        fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          decoder.claim_bytes_read(core::mem::size_of::<Self>())?;
          read_fixed(decoder, Self::from_le_bytes, Self::from_be_bytes)
        }
      }
      impl_borrow_decode!($primitive);
    )+
  };
}

float_decoders!(f32, f64);

/// Add a transparent wrapper after decoding the wrapped payload.
macro_rules! wrapper_decoders {
  ($($wrapper:ident => $constructor:expr),+ $(,)?) => {
    $(
      impl<Context, T: Decode<Context>> Decode<Context> for $wrapper<T> {
        fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          T::decode(decoder).map($constructor)
        }
      }

      impl<'de, Context, T: BorrowDecode<'de, Context>> BorrowDecode<'de, Context> for $wrapper<T> {
        fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          T::borrow_decode(decoder).map($constructor)
        }
      }
    )+
  };
}

wrapper_decoders! {
  Wrapping => Wrapping,
  Reverse => Reverse,
  Cell => Cell::new,
  RefCell => RefCell::new,
}

impl<Context> Decode<Context> for char {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let mut array = [0_u8; 4];
    let [ref mut lead, ref mut tail @ ..] = array;
    decoder.reader().read(from_mut(lead))?;
    let (width, suffix) = match *lead {
      0x00..=0x7f => {
        decoder.claim_bytes_read(1)?;
        return Ok(Self::from(*lead));
      }
      0xc2..=0xdf => (2, &mut tail[..1]),
      0xe0..=0xef => (3, &mut tail[..2]),
      0xf0..=0xf4 => (4, &mut tail[..]),
      _ => return Err(DecodeError::InvalidCharEncoding(array)),
    };
    // The leading byte determines the claim, so it must be read before reserving the budget.
    decoder.claim_bytes_read(width)?;
    decoder.reader().read(suffix)?;
    array
      .get(..width)
      .and_then(|bytes| from_utf8(bytes).ok())
      .and_then(|text| text.chars().next())
      .ok_or(DecodeError::InvalidCharEncoding(array))
  }
}
impl_borrow_decode!(char);

impl<'a, 'de: 'a, Context> BorrowDecode<'de, Context> for &'a [u8] {
  #[inline]
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let len = super::decode_slice_len(decoder)?;
    decoder.claim_bytes_read(len)?;
    decoder.borrow_reader().take_bytes(len)
  }
}

impl<'a, 'de: 'a, Context> BorrowDecode<'de, Context> for &'a str {
  #[inline]
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let slice = <&[u8]>::borrow_decode(decoder)?;
    from_utf8(slice).map_err(|inner| DecodeError::Utf8 {
      inner,
    })
  }

  #[inline]
  fn borrow_decode_array<const N: usize, D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<[Self; N], DecodeError> {
    if N == 0 || D::C::LIMIT.is_some() {
      return decode_array_elements(decoder, Self::borrow_decode);
    }
    let reader = decoder.borrow_reader();
    let Some(input) = reader.peek_borrowed() else {
      return decode_array_elements(decoder, Self::borrow_decode);
    };
    match D::C::INT_ENCODING {
      IntEncoding::Variable => {
        let mut buffered = SliceReader::new(input);
        let strings = array_init::try_array_init(|_| read_buffered_varint_str(&mut buffered, D::C::ENDIAN));
        reader.consume(input.len().wrapping_sub(buffered.slice.len()));
        strings
      }
      IntEncoding::Fixed => {
        let Some((strings, consumed)) = buffered_fixed_str_array::<N>(input, D::C::ENDIAN) else {
          return decode_array_elements(decoder, Self::borrow_decode);
        };
        reader.consume(consumed);
        Ok(strings)
      }
    }
  }
}

/// Read one variable-length string with the scalar error and cursor semantics.
#[inline]
#[allow(
  clippy::single_call_fn,
  reason = "owns the scalar length and UTF-8 errors for the buffered variable-length array"
)]
fn read_buffered_varint_str<'de>(reader: &mut SliceReader<'de>, endian: Endianness) -> Result<&'de str, DecodeError> {
  let wire_length = VarintWire::decode_length(reader, endian)?;
  let len = usize::try_from(wire_length).or(Err(DecodeError::OutsideUsizeRange(wire_length)))?;
  let text = reader.take_bytes(len)?;
  from_utf8(text).map_err(|inner| DecodeError::Utf8 {
    inner,
  })
}

/// Validate an array's UTF-8 once when ASCII length prefixes separate its string payloads.
#[inline]
#[allow(
  clippy::single_call_fn,
  reason = "owns the multi-string validation that must finish before the borrowed reader can advance"
)]
fn buffered_fixed_str_array<const N: usize>(input: &[u8], endian: Endianness) -> Option<([&str; N], usize)> {
  let mut remaining = input;
  let spans: [Range<usize>; N] = array_init::try_array_init(|_| {
    let (len, payload) = split_ascii_fixed_length(remaining, endian).ok_or(())?;
    let tail = payload.get(len..).ok_or(())?;
    // Both lengths come from suffixes of the original input.
    let start = input.len().wrapping_sub(payload.len());
    let end = input.len().wrapping_sub(tail.len());
    remaining = tail;
    Ok::<_, ()>(start..end)
  })
  .ok()?;
  let consumed = input.len().wrapping_sub(remaining.len());
  // An ASCII prefix starts at a character boundary and cannot complete a preceding sequence.
  let text = from_utf8(input.get(..consumed)?).ok()?;
  let mut strings = [""; N];
  for (destination, span) in strings.iter_mut().zip(&spans) {
    *destination = text.get(span.start..span.end)?;
  }
  Some((strings, consumed))
}

/// Read one fixed length prefix whose ASCII bytes separate two UTF-8 payloads.
#[inline]
#[allow(
  clippy::single_call_fn,
  reason = "owns the byte-order and ASCII preconditions for whole-array UTF-8 validation"
)]
fn split_ascii_fixed_length(remaining: &[u8], endian: Endianness) -> Option<(usize, &[u8])> {
  let (prefix, payload) = remaining.split_first_chunk::<8>()?;
  if !prefix.is_ascii() {
    return None;
  }
  let length = match endian {
    Endianness::Little => u64::from_le_bytes(*prefix),
    Endianness::Big => u64::from_be_bytes(*prefix),
  };
  Some((usize::try_from(length).ok()?, payload))
}

impl<Context, T, const N: usize> Decode<Context> for [T; N]
where
  T: Decode<Context>,
{
  #[inline]
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    T::decode_array(decoder)
  }
}

impl<'de, T, const N: usize, Context> BorrowDecode<'de, Context> for [T; N]
where
  T: BorrowDecode<'de, Context>,
{
  #[inline]
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    T::borrow_decode_array(decoder)
  }
}

impl<Context> Decode<Context> for () {
  fn decode<D: Decoder<Context = Context>>(_: &mut D) -> Result<Self, DecodeError> {
    Ok(())
  }
}
impl_borrow_decode!(());

impl<Context, T> Decode<Context> for PhantomData<T> {
  fn decode<D: Decoder<Context = Context>>(_: &mut D) -> Result<Self, DecodeError> {
    Ok(Self)
  }
}
impl_borrow_decode!(PhantomData<T>, T);

/// Decode a payload only when the option discriminant is present.
fn decode_option<T, D: Decoder>(decoder: &mut D, decode: impl FnOnce(&mut D) -> Result<T, DecodeError>) -> Result<Option<T>, DecodeError> {
  super::decode_option_variant(decoder, type_name::<Option<T>>())?
    .map(|()| decode(decoder))
    .transpose()
}

impl<Context, T: Decode<Context>> Decode<Context> for Option<T> {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_option(decoder, T::decode)
  }
}

impl<'de, Context, T: BorrowDecode<'de, Context>> BorrowDecode<'de, Context> for Option<T> {
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_option(decoder, T::borrow_decode)
  }
}

impl<Context, T, U> Decode<Context> for Result<T, U>
where
  T: Decode<Context>,
  U: Decode<Context>,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    super::decode_binary_variant(decoder, |source| T::decode(source).map(Ok), |source| U::decode(source).map(Err))
  }
}

impl<'de, T, U, Context> BorrowDecode<'de, Context> for Result<T, U>
where
  T: BorrowDecode<'de, Context>,
  U: BorrowDecode<'de, Context>,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    super::decode_binary_variant(decoder, |source| T::borrow_decode(source).map(Ok), |source| U::borrow_decode(source).map(Err))
  }
}

impl<Context> Decode<Context> for Duration {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let secs: u64 = Decode::decode(decoder)?;
    let nanos: u32 = Decode::decode(decoder)?;
    Self::from_secs(secs)
      .checked_add(Self::from_nanos(u64::from(nanos)))
      .ok_or(DecodeError::InvalidDuration {
        secs,
        nanos,
      })
  }
}
impl_borrow_decode!(Duration);

/// Construct a native range after reading its two endpoints in order.
macro_rules! range_decoders {
  ($($range:ident => $create:expr),+ $(,)?) => {
    $(
      impl<Context, T: Decode<Context>> Decode<Context> for $range<T> {
        fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          let (start, end) = <(T, T)>::decode(decoder)?;
          Ok(($create)(start, end))
        }
      }

      impl<'de, Context, T: BorrowDecode<'de, Context>> BorrowDecode<'de, Context> for $range<T> {
        fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          let (start, end) = <(T, T)>::borrow_decode(decoder)?;
          Ok(($create)(start, end))
        }
      }
    )+
  };
}

range_decoders! {
  Range => |start, end| start..end,
  RangeInclusive => RangeInclusive::new,
}

/// Decode the three range-bound discriminants shared by owned and borrowed codecs.
fn decode_bound<T, D: Decoder>(decoder: &mut D, decode: impl FnOnce(&mut D) -> Result<T, DecodeError>) -> Result<Bound<T>, DecodeError> {
  match u32::decode(decoder)? {
    0 => Ok(Bound::Unbounded),
    1 => decode(decoder).map(Bound::Included),
    2 => decode(decoder).map(Bound::Excluded),
    found => Err(super::unexpected_variant::<Bound<T>, 2>(found)),
  }
}

impl<Context, T: Decode<Context>> Decode<Context> for Bound<T> {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_bound(decoder, T::decode)
  }
}

impl<'de, Context, T: BorrowDecode<'de, Context>> BorrowDecode<'de, Context> for Bound<T> {
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_bound(decoder, T::borrow_decode)
  }
}
