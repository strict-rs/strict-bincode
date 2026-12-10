//! Verify explicit decoder contexts and arena-backed decoding.
#![cfg(test)]
#![cfg(all(feature = "alloc", feature = "derive"))]

use core::fmt::Debug;
use core::fmt::Formatter;
use core::fmt::Result as FmtResult;
use std::vec::Vec as OwnedVec;

use bincode::BorrowDecode;
use bincode::Decode;
use bincode::Encode;
use bincode::borrow_decode_from_slice_with_context;
use bincode::config;
use bincode::de::BorrowDecoder;
use bincode::de::Decoder;
use bincode::decode_from_slice;
use bincode::decode_from_slice_with_context;
use bincode::enc;
use bincode::encode_to_vec;
use bincode::error as bincode_error;
use bincode::error::DecodeError;
use bumpalo::Bump;
use bumpalo::collections::Vec;
use bumpalo::vec;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;
use yoke::Yoke;

#[derive(PartialEq, Eq, Debug)]
struct CodableVec<'bump, T>(Vec<'bump, T>);

impl<T: Encode> Encode for CodableVec<'_, T> {
  fn encode<E: enc::Encoder>(&self, encoder: &mut E) -> Result<(), bincode_error::EncodeError> {
    self.0.as_slice().encode(encoder)
  }
}

impl<'bump, T> CodableVec<'bump, T> {
  fn decode_elements<D: Decoder<Context = &'bump Bump>>(
    decoder: &mut D,
    mut decode_element: impl FnMut(&mut D) -> Result<T, DecodeError>,
  ) -> Result<Self, DecodeError> {
    let wire_len = u64::decode(decoder)?;
    let len = usize::try_from(wire_len).or(Err(DecodeError::OutsideUsizeRange(wire_len)))?;
    decoder.claim_container_read::<T>(len)?;
    let mut vec = Vec::with_capacity_in(len, decoder.context());
    for _ in 0..len {
      decoder.unclaim_bytes_read(size_of::<T>());
      vec.push(decode_element(decoder)?);
    }
    Ok(Self(vec))
  }
}

impl<'bump, T: Decode<&'bump Bump>> Decode<&'bump Bump> for CodableVec<'bump, T> {
  fn decode<D: Decoder<Context = &'bump Bump>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Self::decode_elements(decoder, T::decode)
  }
}

impl<'de, 'bump, T: BorrowDecode<'de, &'bump Bump>> BorrowDecode<'de, &'bump Bump> for CodableVec<'bump, T> {
  fn borrow_decode<D: BorrowDecoder<'de, Context = &'bump Bump>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Self::decode_elements(decoder, T::borrow_decode)
  }
}

#[derive(Encode, Decode, PartialEq, Eq, Debug)]
#[bincode(decode_context = "&'bump Bump")]
struct Container<'bump> {
  vec: CodableVec<'bump, u32>,
}

#[derive(Encode, Decode, PartialEq, Eq, Debug)]
#[bincode(decode_context = "&'bump Bump")]
enum EnumContainer<'bump> {
  Vec(CodableVec<'bump, u32>),
}

/// An array backed by an arena owned by the decoded result.
#[derive(Debug)]
struct ArenaOwned(Yoke<&'static [u32], Box<Bump>>);

impl<Context> Decode<Context> for ArenaOwned {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    Yoke::try_attach_to_cart(Box::new(Bump::new()), |arena| {
      let destination = Container::decode(&mut decoder.with_context(arena))?;
      Ok(destination.vec.0.into_bump_slice())
    })
    .map(Self)
  }
}

/// Elements copied out of a caller-supplied arena and the number of input bytes consumed.
type PayloadObservation = Result<(OwnedVec<u32>, usize), DecodeError>;

/// Keep the native encoder error or the full observed enum decode outcome.
enum ContextFailure {
  Encode(bincode_error::EncodeError),
  Decode(Box<PredicateFailure<PayloadObservation>>),
}

impl Debug for ContextFailure {
  fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
    match *self {
      Self::Encode(ref error) => formatter.debug_tuple("Encode").field(error).finish(),
      Self::Decode(ref error) => formatter.debug_tuple("Decode").field(error).finish(),
    }
  }
}

#[test]
fn decode_with_context() -> Result<(), ContextFailure> {
  let config = config::standard();
  let bump = Bump::new();
  let container = EnumContainer::Vec(CodableVec(vec![in &bump; 1, 2, 3]));
  let bytes = encode_to_vec(&container, config).map_err(ContextFailure::Encode)?;
  let decoder_arena = Bump::new();
  let observation = decode_from_slice_with_context::<_, EnumContainer<'_>, _>(&bytes, config, &decoder_arena)
    .map(|(EnumContainer::Vec(decoded), consumed)| (decoded.0.into_iter().collect(), consumed));
  ensure_that(observation, "the enum decodes in the caller's arena", |outcome| {
    outcome
      .as_ref()
      .is_ok_and(|&(ref payload, consumed)| payload == &[1, 2, 3] && consumed == bytes.len())
  })
  .map(drop)
  .map_err(|failure| ContextFailure::Decode(Box::new(failure)))
}

/// Decode a container through the borrowed entry point with `arena` as its context.
fn borrow_container(wire: &[u8], arena: &Bump) -> PayloadObservation {
  borrow_decode_from_slice_with_context::<_, Container<'_>, _>(wire, config::standard(), arena)
    .map(|(container, consumed)| (container.vec.0.into_iter().collect(), consumed))
}

/// Borrowed struct and enum outcomes with the bytes each one's own arena allocated.
type BorrowedObservation = ([PayloadObservation; 2], [usize; 2]);

#[test]
fn borrowed_decoding_allocates_in_the_callers_arena() -> Result<(), Box<PredicateFailure<BorrowedObservation>>> {
  let arenas = [Bump::new(), Bump::new()];
  let [ref struct_arena, ref enum_arena] = arenas;
  let structure = borrow_container(&[3, 1, 2, 3], struct_arena);
  let variant = borrow_decode_from_slice_with_context::<_, EnumContainer<'_>, _>(&[0, 3, 4, 5, 6], config::standard(), enum_arena)
    .map(|(EnumContainer::Vec(decoded), consumed)| (decoded.0.into_iter().collect(), consumed));
  let allocated = arenas.each_ref().map(Bump::allocated_bytes);
  ensure_that(([structure, variant], allocated), "derived borrowed decoders pass the caller's arena to their fields", |observed| {
    let (ref outcomes, ref arena_bytes) = *observed;
    matches!(*outcomes, [Ok((ref fields, 4)), Ok((ref elements, 5))] if *fields == [1, 2, 3] && *elements == [4, 5, 6])
      && arena_bytes.iter().all(|&bytes| bytes > 0)
  })
  .map(drop)
  .map_err(Box::new)
}

/// The original outcome of the public array decoder after input storage has gone out of scope.
type ArenaObservation = Result<(ArenaOwned, usize), DecodeError>;

#[test]
fn decoded_payload_owns_its_arena() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = config::standard();
  let encoded = {
    let original_arena = Bump::new();
    let container = Container {
      vec: CodableVec(vec![in &original_arena; 1, 2, 3])
    };
    encode_to_vec(container, config)
  };
  let decoded = encoded.as_ref().ok().map(|bytes| {
    let input = bytes.clone();
    decode_from_slice::<ArenaOwned, _>(&input, config)
  });
  ensure_that((encoded, decoded), "arena-backed bytes remain readable after the input and source arena are dropped", |observed| {
    matches!(observed, (Ok(bytes), Some(Ok((restored, 4))))
      if bytes == &[3, 1, 2, 3] && *restored.0.get() == [1, 2, 3])
  })
  .map(drop)
  .map_err(Box::new)
}

/// Owned and borrowed outcomes for the same input with its last element missing.
type TruncatedObservation = (ArenaObservation, PayloadObservation);

/// Recognize the decoder's own error for input that ends one byte early.
fn ends_one_byte_early<T>(outcome: &Result<T, DecodeError>) -> bool {
  matches!(
    *outcome,
    Err(DecodeError::UnexpectedEnd {
      additional: 1
    })
  )
}

#[test]
fn truncated_arena_payload_preserves_decode_error() -> Result<(), Box<PredicateFailure<TruncatedObservation>>> {
  let wire = [3, 1, 2];
  let owned = decode_from_slice(&wire, config::standard());
  let borrowed = borrow_container(&wire, &Bump::new());
  ensure_that((owned, borrowed), "both decode modes return the original error for a missing arena element", |observed| {
    ends_one_byte_early(&observed.0) && ends_one_byte_early(&observed.1)
  })
  .map(drop)
  .map_err(Box::new)
}
