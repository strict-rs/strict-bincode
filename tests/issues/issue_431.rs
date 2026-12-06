#![cfg(all(feature = "std", feature = "derive"))]

extern crate std;

use core::fmt::Debug;
use std::borrow::Cow;
use std::string::String;

use bincode::Decode;
use bincode::Encode;
use bincode::config as bincode_config;

#[derive(Decode, Encode, PartialEq, Debug)]
#[bincode(
  decode_context = "()",
  borrow_decode_bounds = "&'__de InnerCow<'a, A>: ::bincode::de::BorrowDecode<'__de, ()> + '__de, '__de: 'a"
)]
struct OuterCow<'a, A: Clone + Encode + Decode<()>> {
  nested: Cow<'a, InnerCow<'a, A>>,
}

#[derive(Clone, Decode, Encode, PartialEq, Debug)]
#[bincode(
  decode_context = "()",
  borrow_decode_bounds = "&'__de A: ::bincode::de::BorrowDecode<'__de, ()> + '__de, '__de: 'a"
)]
struct InnerCow<'a, A: Clone + Encode + Decode<()>> {
  payload: Cow<'a, A>,
}

#[test]
fn nested_cow_with_explicit_derive_bounds_decodes_owned_storage()
-> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let expected = InnerCow {
    payload: Cow::Owned(String::from("Hello world"))
  };
  let input = OuterCow {
    nested: Cow::Borrowed(&expected)
  };
  let config = bincode_config::standard();
  let encoded = bincode::encode_to_vec(&input, config);
  let decoded = encoded
    .as_ref()
    .ok()
    .map(|wire| bincode::decode_from_slice::<OuterCow<'static, String>, _>(wire, config));
  strict_test_support::ensure_that(
    (expected, encoded, decoded),
    "the explicit bounds preserve the nested Cow round trip",
    |trial_subject| {
      let (ref expected_result, ref encoding_result, ref decode_result) = *trial_subject;
      matches!((encoding_result, decode_result), (Ok(bytes), Some(Ok((OuterCow { nested: Cow::Owned(restored) }, 12))))
      if bytes == b"\x0bHello world" && restored == expected_result && matches!(restored.payload, Cow::Owned(_)))
    },
  )
  .map(drop)
  .map_err(super::Box::new)
}
