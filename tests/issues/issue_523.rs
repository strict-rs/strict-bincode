#![cfg(all(feature = "derive", feature = "std"))]

extern crate std;

use core::fmt::Debug;
use core::ptr::eq as ptr_eq;
use std::borrow::Cow;

use bincode::Decode;
use bincode::Encode;
use bincode::config as bincode_config;

#[derive(Clone, Debug, PartialEq, Encode, Decode)]
struct Foo<'a>(Cow<'a, str>);

#[test]
fn roundtrip_cow_str() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let input = Foo(Cow::Borrowed("hello"));
  let config = bincode_config::standard();
  let wire = b"\x05hello";
  let encoded = bincode::encode_to_vec(&input, config);
  let owned = bincode::decode_from_slice::<Foo<'_>, _>(wire, config);
  let borrowed = bincode::borrow_decode_from_slice::<Foo<'_>, _>(wire, config);
  strict_test_support::ensure_that((encoded, owned, borrowed), "derived Cow selects the appropriate storage for each decoder", |observed| {
    matches!(observed, (Ok(encoded_bytes), Ok((Foo(Cow::Owned(owned_text)), 6)), Ok((Foo(Cow::Borrowed(borrowed_text)), 6)))
      if encoded_bytes == wire && owned_text == "hello"
        && wire.get(1..).is_some_and(|bytes| ptr_eq(bytes, borrowed_text.as_bytes())))
  })
  .map(drop)
  .map_err(super::Box::new)
}
