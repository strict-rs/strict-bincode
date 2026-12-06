#![cfg(all(feature = "derive", feature = "alloc"))]

use core::fmt::Debug;

use bincode::Decode;
use bincode::Encode;

#[derive(Debug, PartialEq, Encode, Decode, Clone)]
struct Marker;
#[derive(Debug, PartialEq, Encode, Decode, Clone)]
struct Nested<T>
where
  T: Clone + Encode + Decode<()>,
{
  pub payload: T,
}

#[derive(Debug, PartialEq, Encode, Decode)]
struct MyStruct<T>
where
  T: Clone + Encode + Decode<()>,
{
  pub marker: Marker,
  pub nested: Nested<T>,
}

#[test]
fn roundtrip_nested_generics() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  super::generic_fixture_roundtrip(
    MyStruct {
      marker: Marker,
      nested: Nested {
        payload: 42_u32
      },
    },
    &[42],
  )
  .map(drop)
}
