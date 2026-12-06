#![cfg(all(feature = "derive", feature = "alloc"))]

use core::fmt::Debug;

use super::Box;

#[derive(Debug, PartialEq, bincode::Encode, bincode::Decode)]
struct Eg<D, E> {
  data: (D, E),
}

#[test]
fn roundtrip_multi_generic() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  super::generic_fixture_roundtrip(
    Eg {
      data: (42_u32, 7_u8)
    },
    &[42, 7],
  )
  .map(drop)
}
