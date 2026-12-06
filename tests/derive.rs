//! Verify the derive macros' wire layout, bounds, and borrow behavior.
#![cfg(test)]
#![cfg(feature = "derive")]

use core::fmt::Debug;
use core::marker;
use core::ptr::eq as ptr_eq;

use bincode::Encode;
use bincode::config::standard;
use bincode::error::AllowedEnumVariants;
use bincode::error::DecodeError;
use bincode::error::EncodeError;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

type Assertion<T> = Result<T, Box<PredicateFailure<T>>>;
type Encoding<T, const N: usize> = (T, [u8; N], [u8; N], Result<usize, EncodeError>);

/// Compare the written bytes and the byte count, retaining the source and codec outcome.
fn verify_encoding<T: Encode + Debug, const N: usize>(fixture: T, wire: [u8; N]) -> Assertion<Encoding<T, N>> {
  let mut buffer = [0; N];
  let encoded = bincode::encode_into_slice(&fixture, &mut buffer, standard());
  ensure_that((fixture, wire, buffer, encoded), "the derived encoder writes the exact wire bytes", |trial_subject| {
    let (_, ref expected_wire, ref actual, ref encoding_result) = *trial_subject;
    matches!(encoding_result, Ok(written) if *written == N) && actual == expected_wire
  })
  .map_err(Box::new)
}

#[derive(bincode::Encode, PartialEq, Debug)]
pub(crate) struct Test<T> {
  first:  T,
  second: u32,
  third:  u8,
}

#[test]
fn test_encode() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  verify_encoding(
    Test {
      first: 5_i32, second: 10, third: 20
    },
    [10, 10, 20],
  )
  .map(drop)
}

#[derive(bincode::Decode, PartialEq, Debug, Eq)]
struct Test2<T> {
  first:  T,
  second: u32,
  third:  u32,
}

#[test]
fn test_decode() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = [5, 10, 251, 0, 4];
  let decoded = [
    bincode::decode_from_slice::<Test2<u32>, _>(&wire, standard()),
    bincode::borrow_decode_from_slice(&wire, standard()),
  ];
  ensure_that(decoded, "both derived decoders preserve named fields and consume the exact input", |decode_results| {
    decode_results.iter().all(|outcome| {
      matches!(
        outcome,
        Ok((
          Test2 {
            first: 5, second: 10, third: 1024
          },
          5
        ))
      )
    })
  })
  .map(drop)
  .map_err(Box::new)
}

#[derive(bincode::BorrowDecode, bincode::Encode, PartialEq, Debug, Eq)]
struct Test3<'a> {
  first:          &'a str,
  second:         u32,
  third:          u32,
  borrowed_bytes: Option<&'a [u8]>,
}

#[test]
fn test_encode_decode_str() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let fixture = Test3 {
    first: "Foo bar", second: 10_u32, third: 1024_u32, borrowed_bytes: Some(b"Foo bar")
  };
  let wire = b"\x07Foo bar\x0a\xfb\0\x04\x01\x07Foo bar";
  let trial = observe_wire_case(fixture, wire, |bytes| bincode::borrow_decode_from_slice(bytes, standard()));
  ensure_that(trial, "borrowed struct fields round trip in declaration order", preserves_wire_case)
    .map(drop)
    .map_err(Box::new)
}

#[derive(bincode::Encode, bincode::Decode, PartialEq, Debug, Eq)]
struct TestTupleStruct(u32, u32, u32);

#[test]
fn test_encode_tuple() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  verify_encoding(TestTupleStruct(5, 10, 1024), [5, 10, 251, 0, 4]).map(drop)
}

#[test]
fn test_decode_tuple() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = [5, 10, 251, 0, 4];
  let decoded = [
    bincode::decode_from_slice::<TestTupleStruct, _>(&wire, standard()),
    bincode::borrow_decode_from_slice(&wire, standard()),
  ];
  ensure_that(decoded, "both derived decoders preserve tuple fields and consume the exact input", |decode_results| {
    decode_results
      .iter()
      .all(|outcome| matches!(outcome, Ok((TestTupleStruct(5, 10, 1024), 5))))
  })
  .map(drop)
  .map_err(Box::new)
}

/// Exercise identical enum layouts through the owned and explicit borrow-only derives.
macro_rules! enum_wire_shape {
  ($name:ident < $parameter:tt > , $payload:ty, $decode:path) => {
    #[derive(bincode::Encode, $decode, PartialEq, Debug, Eq)]
    enum $name<$parameter> {
      Unit,
      Named { content: $payload },
      Tuple(u32, u32, u32),
    }

    impl<$parameter> $name<$parameter> {
      #[allow(
        clippy::single_call_fn,
        reason = "keeps all declared wire fixtures adjacent to their enum layout"
      )]
      fn wire_cases(content: $payload, named_bytes: &'static [u8]) -> [(Self, &'static [u8]); 3] {
        [
          (Self::Unit, &[0]),
          (
            Self::Named {
              content,
            },
            named_bytes,
          ),
          (Self::Tuple(5, 10, 1024), &[2, 5, 10, 251, 0, 4]),
        ]
      }
    }
  };
}

enum_wire_shape!(WireEnum<T>, T, bincode::Decode);
enum_wire_shape!(BorrowedWireEnum<'a>, &'a str, bincode::BorrowDecode);

#[derive(Clone, Copy, Debug, PartialEq)]
struct CodecOpaqueMarker;

#[derive(bincode::Encode, bincode::Decode, Debug, PartialEq)]
#[bincode(
  bounds = "T: bincode::Encode",
  encode_bounds = "T: Copy",
  decode_bounds = "T: Copy",
  borrow_decode_bounds = "T: Copy"
)]
struct OverridesSharedBounds<T>(u8, marker::PhantomData<T>);

#[test]
fn per_codec_bounds_take_precedence_over_shared_bounds() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let input = OverridesSharedBounds::<CodecOpaqueMarker>(42, marker::PhantomData);
  let config = standard();
  let mut buffer = [0; 1];
  let encoded = bincode::encode_into_slice(&input, &mut buffer, config);
  let decoded = [
    bincode::decode_from_slice::<OverridesSharedBounds<CodecOpaqueMarker>, _>(&[42], config),
    bincode::borrow_decode_from_slice(&[42], config),
  ];
  ensure_that((input, encoded, buffer, decoded), "trait-specific bounds permit phantom markers that have no codec", |closure_subject| {
    let (ref original_input, ref encoding_result, ref output_bytes, ref checked_decoded) = *closure_subject;
    matches!(encoding_result, Ok(1))
      && *output_bytes == [42]
      && checked_decoded.iter().all(|enum_cases| {
        enum_cases.as_ref().is_ok_and(|trial_subject| {
          let (ref decode_result, ref consumed) = *trial_subject;
          decode_result == original_input && *consumed == 1
        })
      })
  })
  .map(drop)
  .map_err(Box::new)
}

#[derive(bincode::Encode, bincode::Decode, Debug, PartialEq)]
#[bincode(bounds = "T: Copy")]
struct SharedBounds<T>(u16, marker::PhantomData<T>);

#[test]
fn shared_bounds_apply_to_all_derived_codecs() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let fixture = SharedBounds::<CodecOpaqueMarker>(300, marker::PhantomData);
  let wire = [251, 44, 1];
  let config = standard();
  let encoded = verify_encoding(fixture, wire);
  let decoded = [
    bincode::decode_from_slice::<SharedBounds<CodecOpaqueMarker>, _>(&wire, config),
    bincode::borrow_decode_from_slice(&wire, config),
  ];
  let short_wire = [251, 44];
  let truncated = [
    bincode::decode_from_slice::<SharedBounds<CodecOpaqueMarker>, _>(&short_wire, config),
    bincode::borrow_decode_from_slice(&short_wire, config),
  ];
  ensure_that((encoded, decoded, truncated), "shared bounds permit the marker in all codecs and preserve decode errors", |observed| {
    observed.0.is_ok()
      && observed
        .1
        .iter()
        .all(|outcome| matches!(outcome, Ok((SharedBounds(300, _), 3))))
      && observed.2.iter().all(|outcome| {
        matches!(
          outcome,
          Err(DecodeError::UnexpectedEnd {
            additional: 1
          })
        )
      })
  })
  .map(drop)
  .map_err(Box::new)
}

type WireCase<T> = (T, &'static [u8], [u8; 32], Result<usize, EncodeError>, Result<(T, usize), DecodeError>);

/// Encode the fixture and decode its independent reference bytes.
fn observe_wire_case<T: Encode>(
  fixture: T,
  wire: &'static [u8],
  decode: impl FnOnce(&'static [u8]) -> Result<(T, usize), DecodeError>,
) -> WireCase<T> {
  let mut buffer = [0; 32];
  let encoding = bincode::encode_into_slice(&fixture, &mut buffer, standard());
  (fixture, wire, buffer, encoding, decode(wire))
}

/// Both directions must agree on the payload, the complete wire bytes, and the byte count.
fn preserves_wire_case<T: PartialEq>(trial: &WireCase<T>) -> bool {
  let (ref expected, wire, ref actual, ref encoding, ref decoding) = *trial;
  encoding.as_ref().is_ok_and(|&written| actual.get(..written) == Some(wire))
    && decoding.as_ref().is_ok_and(|trial_subject| {
      let (ref decoded, ref consumed) = *trial_subject;
      decoded == expected && *consumed == wire.len()
    })
}

/// Apply the same assertions to the unit, named, and tuple variant shapes.
fn verify_enum_cases<T: Encode + PartialEq + Debug>(
  fixtures: [(T, &'static [u8]); 3],
  decode: impl Fn(&'static [u8]) -> Result<(T, usize), DecodeError>,
) -> Assertion<[WireCase<T>; 3]> {
  let observed = fixtures.map(|(fixture, wire)| observe_wire_case(fixture, wire, &decode));
  ensure_that(observed, "all enum layouts round trip through their exact wire representation", |enum_cases| {
    enum_cases.iter().all(preserves_wire_case)
  })
  .map_err(Box::new)
}

#[test]
fn derived_owned_enum_variants_preserve_their_wire_layout() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  verify_enum_cases(WireEnum::wire_cases(5_u32, &[1, 5]), |wire| bincode::decode_from_slice(wire, standard())).map(drop)
}

#[test]
fn decode_derive_borrows_a_generic_enum_payload_and_rejects_an_unknown_variant() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = b"\x01\x03foo";
  let config = standard();
  let decoded = bincode::borrow_decode_from_slice::<WireEnum<&str>, _>(wire, config);
  let rejected = bincode::borrow_decode_from_slice::<WireEnum<&str>, _>(&[3], config);
  ensure_that((decoded, rejected), "Decode derives an independent BorrowDecode for generic enums", |observed| {
    matches!(observed, (Ok((WireEnum::Named { content }, 5)), Err(DecodeError::UnexpectedVariant {
      allowed: AllowedEnumVariants::Range { min: 0, max: 2 }, found: 3, type_name,
    })) if *type_name == "WireEnum" && wire.get(2..).is_some_and(|bytes| ptr_eq(bytes, content.as_bytes())))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn derived_borrowed_enum_variants_preserve_their_wire_layout() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  verify_enum_cases(BorrowedWireEnum::wire_cases("foo", &[1, 3, b'f', b'o', b'o']), |wire| {
    bincode::borrow_decode_from_slice(wire, standard())
  })
  .map(drop)
}

#[derive(bincode::Decode, bincode::Encode, PartialEq, Eq, Debug)]
enum CStyleEnum {
  Negative     = -1,
  ExplicitTwo  = 2,
  ImplicitThree,
  ExplicitFive = 5,
  ImplicitSix,
}

#[test]
fn test_c_style_enum() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let cases = [
    (CStyleEnum::Negative, b"\0"),
    (CStyleEnum::ExplicitTwo, b"\x01"),
    (CStyleEnum::ImplicitThree, b"\x02"),
    (CStyleEnum::ExplicitFive, b"\x03"),
    (CStyleEnum::ImplicitSix, b"\x04"),
  ];
  let accepted = cases.map(|(variant, wire)| observe_wire_case(variant, wire, |bytes| bincode::decode_from_slice(bytes, standard())));
  let rejected = bincode::decode_from_slice::<CStyleEnum, _>(&[5], standard());
  ensure_that((accepted, rejected), "declaration ordinals define the wire values and the diagnostic's allowed set", |trial_subject| {
    let (ref accepted_trials, ref rejected_trial) = *trial_subject;
    accepted_trials.iter().all(preserves_wire_case)
      && matches!(
        rejected_trial,
        Err(DecodeError::UnexpectedVariant {
          type_name: "CStyleEnum",
          allowed:   AllowedEnumVariants::Allowed([0, 1, 2, 3, 4]),
          found:     5,
        })
      )
  })
  .map(drop)
  .map_err(Box::new)
}

macro_rules! macro_newtype {
  ($name:ident) => {
    #[derive(bincode::Encode, bincode::Decode, PartialEq, Eq, Debug)]
    struct $name(usize);
  };
}
macro_newtype!(MacroNewType);

#[test]
fn test_macro_newtype() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let cases = [0, 100, usize::MAX].map(|number| {
    let mut primitive_bytes = [0; 10];
    let mut newtype_bytes = [0; 10];
    let primitive = bincode::encode_into_slice(number, &mut primitive_bytes, standard());
    let newtype = bincode::encode_into_slice(MacroNewType(number), &mut newtype_bytes, standard());
    let decoded = bincode::decode_from_slice::<MacroNewType, _>(&newtype_bytes, standard());
    (number, primitive_bytes, newtype_bytes, primitive, newtype, decoded)
  });
  ensure_that(cases, "a macro-defined newtype has the same wire format as usize", |wire_trials| {
    wire_trials.iter().all(|trial_subject| {
      let (ref number, ref primitive_bytes, ref newtype_bytes, ref primitive, ref newtype, ref decoded) = *trial_subject;
      matches!((primitive, newtype, decoded), (Ok(primitive_len), Ok(newtype_len), Ok((MacroNewType(restored), consumed)))
        if primitive_bytes == newtype_bytes && primitive_len == newtype_len && newtype_len == consumed && restored == number)
    })
  })
  .map(drop)
  .map_err(Box::new)
}

#[derive(bincode::Encode, bincode::Decode, PartialEq, Debug, Eq)]
enum TestWithGeneric<T> {
  Foo,
  Bar(T),
}

#[test]
fn test_enum_with_generics_roundtrip() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let payload = observe_wire_case(TestWithGeneric::Bar(1234_u32), &[1, 251, 210, 4], |wire| bincode::decode_from_slice(wire, standard()));
  let unit = observe_wire_case(TestWithGeneric::<()>::Foo, &[0], |wire| bincode::decode_from_slice(wire, standard()));
  ensure_that((payload, unit), "generic tuple and unit variants preserve their distinct wire layouts", |trial_subject| {
    let (ref restored_payload, ref unit_trial) = *trial_subject;
    preserves_wire_case(restored_payload) && preserves_wire_case(unit_trial)
  })
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "alloc")]
mod derive_with_polluted_scope {
  // Deliberately shadow the prelude variants with constructors for the two fixtures.
  use EnumFixture::Second as Err;
  use StructFixture as Ok;

  use super::Debug;
  use super::DecodeError;
  use super::Encode;
  use super::EncodeError;
  use super::PredicateFailure;
  use super::ensure_that;
  use super::standard;

  #[derive(Debug, PartialEq, bincode::Encode, bincode::Decode)]
  struct StructFixture(u32);

  #[derive(Debug, PartialEq, bincode::Encode, bincode::Decode)]
  enum EnumFixture {
    First,
    Second(u32),
  }

  type AllocRoundtrip<T> = (T, Result<Vec<u8>, EncodeError>, Option<Result<(T, usize), DecodeError>>);

  fn observe<T: Encode + bincode::Decode<()>>(fixture: T) -> AllocRoundtrip<T> {
    let encoded = bincode::encode_to_vec(&fixture, standard());
    let decoded = encoded.as_ref().ok().map(|bytes| bincode::decode_from_slice(bytes, standard()));
    (fixture, encoded, decoded)
  }

  fn preserves<T: PartialEq>(trial: &AllocRoundtrip<T>) -> bool {
    let (ref fixture, ref encoded, ref decoded) = *trial;
    let Some(wire) = encoded.as_ref().ok() else { return false };
    decoded
      .as_ref()
      .and_then(|outcome| outcome.as_ref().ok())
      .is_some_and(|trial_subject| {
        let (ref restored, ref consumed) = *trial_subject;
        restored == fixture && *consumed == wire.len()
      })
  }

  #[test]
  fn roundtrip_with_polluted_scope() -> Result<(), Box<PredicateFailure<impl Debug>>> {
    let structure = observe(Ok(42));
    let variants = [EnumFixture::First, Err(42)].map(observe);
    ensure_that((structure, variants), "generated codecs work with the prelude's result constructors shadowed", |trial_subject| {
      let (ref struct_trial, ref enum_trials) = *trial_subject;
      preserves(struct_trial) && enum_trials.iter().all(preserves)
    })
    .map(drop)
    .map_err(Box::new)
  }
}

#[cfg(feature = "alloc")]
mod zoxide {
  extern crate alloc;

  use alloc::borrow::Cow;

  use bincode::Decode;
  use bincode::Encode;

  type Rank = f64;
  type Epoch = u64;

  #[derive(Encode, Decode, Debug)]
  struct Dir<'a> {
    path:          Cow<'a, str>,
    rank:          Rank,
    last_accessed: Epoch,
  }

  #[test]
  fn test() -> Result<(), Box<super::PredicateFailure<impl super::Debug>>> {
    let dirs = vec![
      Dir {
        path: Cow::Borrowed("Foo"), rank: 1.23, last_accessed: 5
      },
      Dir {
        path: Cow::Owned(String::from("Bar")), rank: 2.34, last_accessed: 10
      },
    ];
    let config = super::standard();
    let wire = b"\x02\x03Foo\xae\x47\xe1\x7a\x14\xae\xf3\x3f\x05\x03Bar\xb8\x1e\x85\xeb\x51\xb8\x02\x40\x0a";
    let encoded = bincode::encode_to_vec(&dirs, config);
    let decoded = bincode::borrow_decode_from_slice::<Vec<Dir<'_>>, _>(wire, config);
    super::ensure_that((dirs, encoded, decoded), "both directory paths decode from the wire as borrowed text", |trial_subject| {
      let (ref expected, ref encoding_result, ref decode_result) = *trial_subject;
      let Ok((ref restored, consumed)) = *decode_result else { return false };
      encoding_result.as_ref().is_ok_and(|bytes| bytes.as_slice() == wire)
        && consumed == wire.len()
        && matches!(restored.as_slice(), [
          Dir {
            path: Cow::Borrowed("Foo"),
            ..
          },
          Dir {
            path: Cow::Borrowed("Bar"),
            ..
          }
        ])
        && restored.iter().zip(expected).all(|(recovered_dir, expected_dir)| {
          recovered_dir.rank.to_bits() == expected_dir.rank.to_bits() && recovered_dir.last_accessed == expected_dir.last_accessed
        })
    })
    .map(drop)
    .map_err(Box::new)
  }
}
