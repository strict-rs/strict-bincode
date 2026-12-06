#![cfg(all(feature = "derive", feature = "std"))]

use core::fmt::Debug;

use bincode::Decode;
use bincode::Encode;
use bincode::config as bincode_config;

#[derive(Debug, PartialEq, Encode, Decode)]
enum TypeOfFile {
  Unknown = -1,
}

#[test]
fn roundtrip_negative_discriminant_enum() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  super::generic_fixture_roundtrip(TypeOfFile::Unknown, &[0]).map(drop)
}

#[test]
fn negative_repr_discriminant_does_not_change_allowed_wire_ordinals() -> Result<(), strict_test_support::PredicateFailure<impl Debug>> {
  use bincode::error::AllowedEnumVariants;
  use bincode::error::DecodeError;
  let invalid = bincode::decode_from_slice::<TypeOfFile, _>(&[1], bincode_config::standard());
  strict_test_support::ensure_that(invalid, "the explicit representation still recognizes only ordinal zero", |observed| {
    matches!(
      observed,
      &Err(DecodeError::UnexpectedVariant {
        found: 1,
        allowed: &AllowedEnumVariants::Allowed(&[0]),
        ..
      })
    )
  })
  .map(drop)
}
