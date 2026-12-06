#![cfg(all(feature = "derive", feature = "std"))]

use core::fmt::Debug;

use bincode::Decode;
use bincode::Encode;

use super::Box;

#[derive(Debug, PartialEq, Encode, Decode)]
struct Foo<Bar = ()> {
  x: Bar,
}

#[test]
fn roundtrip_default_type_param() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  super::generic_fixture_roundtrip(
    Foo {
      x: ()
    },
    &[],
  )
  .map(drop)
}
