//! Native codecs and in-memory encoding backed by allocation.

use alloc::borrow::Cow;
use alloc::borrow::ToOwned;
use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use alloc::collections::BinaryHeap;
use alloc::collections::VecDeque;
use alloc::rc::Rc;
use alloc::string::String;
#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use alloc::vec::Vec;

use crate::BorrowDecode;
use crate::Config;
use crate::de::BorrowDecoder;
use crate::de::Decode;
use crate::de::Decoder;
use crate::de::decode_collection;
use crate::enc::Encode;
use crate::enc::Encoder;
use crate::enc::EncoderImpl;
use crate::enc::encode_slice_len;
use crate::enc::write::SizeWriter;
use crate::enc::write::VecWriter;
use crate::error::DecodeError;
use crate::error::EncodeError;
use crate::impl_borrow_decode;

/// Encode the given value into a `Vec<u8>` with the given `Config`. See the [config] module for
/// more information.
///
/// # Errors
/// Returns the first error reported by either the sizing pass or the encoding pass.
///
/// [config]: config/index.html
#[cfg_attr(docsrs, doc(cfg(feature = "alloc")))]
#[allow(
  clippy::single_call_fn,
  reason = "public allocation-backed encoder used independently of the slice and writer adapters"
)]
pub fn encode_to_vec<E: Encode, C: Config>(payload: E, config: C) -> Result<Vec<u8>, EncodeError> {
  let size = {
    let mut size_writer = EncoderImpl::<_, C>::new(SizeWriter::default(), config);
    payload.encode(&mut size_writer)?;
    size_writer.into_writer().bytes_written
  };
  let writer = VecWriter::with_capacity(size);
  let mut encoder = EncoderImpl::<_, C>::new(writer, config);
  payload.encode(&mut encoder)?;
  Ok(encoder.into_writer().collect())
}

impl<Context, T> Decode<Context> for BinaryHeap<T>
where
  T: Decode<Context> + Ord,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Ok(Vec::<T>::decode(decoder)?.into())
  }
}
impl<'de, T, Context> BorrowDecode<'de, Context> for BinaryHeap<T>
where
  T: BorrowDecode<'de, Context> + Ord,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Ok(Vec::<T>::borrow_decode(decoder)?.into())
  }
}

impl<T> Encode for BinaryHeap<T>
where
  T: Encode + Ord,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    // BLOCKEDTODO(https://github.com/rust-lang/rust/issues/83659): we can u8 optimize this with `.as_slice()`
    encode_slice_len(encoder, self.len())?;
    self.iter().try_for_each(|element| element.encode(encoder))
  }
}

/// Decode map entries in key-value order, retaining each map's insertion semantics.
pub(super) fn decode_map<K, V, D: Decoder, C>(
  decoder: &mut D,
  create: impl FnOnce(usize) -> C,
  pair: impl FnMut(&mut D) -> Result<(K, V), DecodeError>,
  mut insert: impl FnMut(&mut C, K, V) -> Option<V>,
) -> Result<C, DecodeError> {
  decode_collection(decoder, create, pair, |map, (key, entry)| insert(map, key, entry))
}

impl<Context, K, V> Decode<Context> for BTreeMap<K, V>
where
  K: Decode<Context> + Ord,
  V: Decode<Context>,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_map(decoder, |_| Self::new(), <(K, V)>::decode, Self::insert)
  }
}
impl<'de, K, V, Context> BorrowDecode<'de, Context> for BTreeMap<K, V>
where
  K: BorrowDecode<'de, Context> + Ord,
  V: BorrowDecode<'de, Context>,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_map(decoder, |_| Self::new(), <(K, V)>::borrow_decode, Self::insert)
  }
}

encode_iterable_collection!(impl<K, V> for BTreeMap<K, V> where K: Encode + Ord, V: Encode);

impl<Context, T> Decode<Context> for BTreeSet<T>
where
  T: Decode<Context> + Ord,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_collection(decoder, |_| Self::new(), T::decode, Self::insert)
  }
}
impl<'de, T, Context> BorrowDecode<'de, Context> for BTreeSet<T>
where
  T: BorrowDecode<'de, Context> + Ord,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_collection(decoder, |_| Self::new(), T::borrow_decode, Self::insert)
  }
}

encode_iterable_collection!(impl<T> for BTreeSet<T> where T: Encode + Ord);

impl<Context, T> Decode<Context> for VecDeque<T>
where
  T: Decode<Context>,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Ok(Vec::<T>::decode(decoder)?.into())
  }
}
impl<'de, T, Context> BorrowDecode<'de, Context> for VecDeque<T>
where
  T: BorrowDecode<'de, Context>,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Ok(Vec::<T>::borrow_decode(decoder)?.into())
  }
}

impl<T> Encode for VecDeque<T>
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    encode_slice_len(encoder, self.len())?;
    let (front, back) = self.as_slices();
    T::encode_elements(front, encoder)?;
    T::encode_elements(back, encoder)
  }
}

impl<Context, T> Decode<Context> for Vec<T>
where
  T: Decode<Context>,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    T::decode_vec(decoder)
  }
}

impl<'de, T, Context> BorrowDecode<'de, Context> for Vec<T>
where
  T: BorrowDecode<'de, Context>,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    T::borrow_decode_vec(decoder)
  }
}

impl<T> Encode for Vec<T>
where
  T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_slice().encode(encoder)
  }
}

impl<Context> Decode<Context> for String {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let bytes = Vec::<u8>::decode(decoder)?;
    Self::from_utf8(bytes).map_err(|invalid| DecodeError::Utf8 {
      inner: invalid.utf8_error()
    })
  }
}
impl_borrow_decode!(String);

impl Encode for String {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_bytes().encode(encoder)
  }
}

impl<Context, T> Decode<Context> for Cow<'_, T>
where
  T: ToOwned + ?Sized,
  <T as ToOwned>::Owned: Decode<Context>,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    T::Owned::decode(decoder).map(Cow::Owned)
  }
}
impl<'cow, T, Context> BorrowDecode<'cow, Context> for Cow<'cow, T>
where
  T: ToOwned + ?Sized,
  &'cow T: BorrowDecode<'cow, Context>,
{
  fn borrow_decode<D: BorrowDecoder<'cow, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    <&T>::borrow_decode(decoder).map(Cow::Borrowed)
  }
}

impl<T> Encode for Cow<'_, T>
where
  T: ToOwned + ?Sized,
  for<'a> &'a T: Encode,
{
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_ref().encode(encoder)
  }
}

/// Exercise the native ownership modes of allocation-backed codecs.
#[cfg(test)]
mod tests {
  use alloc::borrow::Cow;
  use alloc::boxed::Box;
  use core::fmt::Debug;
  use core::ptr::eq;

  use strict_test_support::PredicateFailure;
  use strict_test_support::ensure_that;

  use super::encode_to_vec;
  use crate::borrow_decode_from_slice;
  use crate::config::standard;
  use crate::decode_from_slice;

  #[test]
  fn cow_text_uses_the_callers_decode_mode() -> Result<(), Box<PredicateFailure<impl Debug>>> {
    let config = standard();
    let wire = b"\x03Foo";
    let encoded = encode_to_vec(Cow::Borrowed("Foo"), config);
    let borrowed = borrow_decode_from_slice::<Cow<'_, str>, _>(wire, config);
    let owned = decode_from_slice::<Cow<'_, str>, _>(wire, config);
    ensure_that((encoded, borrowed, owned), "Cow preserves the wire payload and the selected ownership mode", |observed| {
      matches!(observed, (Ok(bytes), Ok((Cow::Borrowed(text), 4)), Ok((Cow::Owned(owned_text), 4)))
      if bytes.as_slice() == wire && owned_text == "Foo" && wire.get(1..).is_some_and(|payload| eq(payload, text.as_bytes())))
    })
    .map(drop)
    .map_err(Box::new)
  }
}

/// Implement the same representation for owning smart pointers.
macro_rules! pointer_codecs {
  ($(#[$availability:meta])* $pointer:ident, $slice:expr) => {
    $(#[$availability])*
    impl<Context, T: Decode<Context>> Decode<Context> for $pointer<T> {
      fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
        T::decode(decoder).map(Self::new)
      }
    }

    $(#[$availability])*
    impl<'de, T: BorrowDecode<'de, Context>, Context> BorrowDecode<'de, Context> for $pointer<T> {
      fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
        T::borrow_decode(decoder).map(Self::new)
      }
    }

    $(#[$availability])*
    impl<T: Encode + ?Sized> Encode for $pointer<T> {
      fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
        T::encode(self, encoder)
      }
    }

    $(#[$availability])*
    impl<Context> Decode<Context> for $pointer<str> {
      fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
        String::decode(decoder).map(Into::into)
      }
    }

    $(#[$availability])*
    impl_borrow_decode!($pointer<str>);

    $(#[$availability])*
    impl<Context, T: Decode<Context> + 'static> Decode<Context> for $pointer<[T]> {
      fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
        Vec::decode(decoder).map($slice)
      }
    }

    $(#[$availability])*
    impl<'de, T: BorrowDecode<'de, Context> + 'de, Context> BorrowDecode<'de, Context> for $pointer<[T]> {
      fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
        Vec::borrow_decode(decoder).map($slice)
      }
    }
  };
}

pointer_codecs!(Box, Vec::into_boxed_slice);
pointer_codecs!(Rc, Into::into);
pointer_codecs!(
  #[cfg(target_has_atomic = "ptr")]
  Arc,
  Into::into
);
