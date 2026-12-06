#![cfg(all(feature = "std", feature = "derive"))]

extern crate std;

use core::fmt::Debug;
use std::collections::BTreeMap;

use bincode::config as bincode_config;

#[derive(bincode::Encode)]
struct AllTypes(BTreeMap<u8, Self>);

#[test]
fn test_issue_459() -> Result<(), strict_test_support::PredicateFailure<impl Debug>> {
  let outcome = bincode::encode_to_vec(AllTypes(BTreeMap::new()), bincode_config::standard());
  strict_test_support::ensure_that(outcome, "recursive map derives encode the base case", |observed| {
    observed.as_ref().is_ok_and(|bytes| bytes == &[0])
  })
  .map(drop)
}
