/// Generate one native observation per distinct fixture type.
macro_rules! compatibility_cases {
  ($($name:ident => $fixture:expr);+ $(;)?) => {
    $(
      #[test]
      fn $name() -> Result<(), Box<strict_test_support::PredicateFailure<impl core::fmt::Debug>>> {
        super::test_same($fixture).map(drop)
      }
    )+
  };
}

compatibility_cases! {
  single_element_tuple => (1,);
  tuple_struct_fields => TupleS(2.0, 3.0, 4.0);
  present_option => Option::<u32>::Some(5);
  absent_option => Option::<u32>::None;
  successful_result => Result::<u32, u8>::Ok(5);
  failed_result => Result::<u32, u8>::Err(5);
  ipv4_address => net::Ipv4Addr::LOCALHOST;
  ipv6_address => net::Ipv6Addr::LOCALHOST;
}

use core::fmt::Debug;
use std::net;

#[test]
fn empty_array_has_no_payload() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  super::test_same([0_u8; 0]).map(drop)
}

/// Serde encodes arrays up to length 32 as tuples. Cover each supported arity in wire order.
macro_rules! array_cases {
  ($($test:ident => $len:literal);+ $(;)?) => {
    $(
      #[test]
      fn $test() -> Result<(), Box<strict_test_support::PredicateFailure<impl core::fmt::Debug>>> {
        let fixture: [u8; $len] = core::array::from_fn(|index| u8::try_from(index.saturating_add(1)).unwrap_or_default());
        super::test_same(fixture).map(drop)
      }
    )+
  };
}

array_cases! {
  array_1 => 1;
  array_2 => 2;
  array_3 => 3;
  array_4 => 4;
  array_5 => 5;
  array_6 => 6;
  array_7 => 7;
  array_8 => 8;
  array_9 => 9;
  array_10 => 10;
  array_11 => 11;
  array_12 => 12;
  array_13 => 13;
  array_14 => 14;
  array_15 => 15;
  array_16 => 16;
  array_17 => 17;
  array_18 => 18;
  array_19 => 19;
  array_20 => 20;
  array_21 => 21;
  array_22 => 22;
  array_23 => 23;
  array_24 => 24;
  array_25 => 25;
  array_26 => 26;
  array_27 => 27;
  array_28 => 28;
  array_29 => 29;
  array_30 => 30;
  array_31 => 31;
  array_32 => 32;
}

#[derive(bincode::Encode, bincode::Decode, serde::Serialize, serde::Deserialize, Debug, PartialEq)]
struct TupleS(f32, f32, f32);
