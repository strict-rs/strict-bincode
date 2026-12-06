#![cfg(all(feature = "std", feature = "derive"))]

extern crate std;

use core::fmt::Debug;
use std::collections::BTreeMap;

use bincode::config as bincode_config;
use bincode::error::DecodeError;

#[derive(bincode::Decode, bincode::Encode, Debug, PartialEq, Eq)]
struct AllTypes(BTreeMap<u8, Self>);

#[test]
fn test_issue_467() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard().with_limit::<1024>();
  let empty = bincode::decode_from_slice::<AllTypes, _>(&[0], config);
  let nested = AllTypes(BTreeMap::from([(7, AllTypes(BTreeMap::new()))]));
  let wire = [1, 7, 0];
  let encoded = bincode::encode_to_vec(&nested, config);
  let decoded = [
    bincode::decode_from_slice::<AllTypes, _>(&wire, config),
    bincode::borrow_decode_from_slice(&wire, config),
  ];
  let truncated = [
    bincode::borrow_decode_from_slice::<AllTypes, _>(&[], config),
    bincode::decode_from_slice(&[1, 7], config),
    bincode::borrow_decode_from_slice(&[1, 7], config),
  ];
  strict_test_support::ensure_that(
    (nested, empty, encoded, decoded, truncated),
    "recursive map codecs handle the base case, nested entries and short input",
    |trial_subject| {
      let (ref nested_result, ref empty_result, ref encoding_result, ref decode_result, ref short_result) = *trial_subject;
      matches!(empty_result, Ok((AllTypes(entries), 1)) if entries.is_empty())
        && encoding_result.as_ref().is_ok_and(|bytes| bytes.as_slice() == wire)
        && decode_result
          .iter()
          .all(|outcome| matches!(outcome, Ok((restored, 3)) if restored == nested_result))
        && short_result.iter().all(|outcome| {
          matches!(
            outcome,
            Err(DecodeError::UnexpectedEnd {
              additional: 1
            })
          )
        })
    },
  )
  .map(drop)
  .map_err(super::Box::new)
}
