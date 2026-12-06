#![cfg(all(feature = "serde", feature = "derive", feature = "std"))]

extern crate std;

type NodeId = u64;

use core::fmt::Debug;
use core::iter;
use std::collections::BTreeSet;

use bincode::config as bincode_config;
use bincode::serde as bincode_serde;

#[derive(bincode::Encode, bincode::Decode, serde_derive::Serialize, serde_derive::Deserialize, Debug, PartialEq, Eq)]
struct Membership {
  /// learners set
  learners: BTreeSet<NodeId>,
}

#[test]
fn test() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let input = Membership {
    learners: BTreeSet::from([1])
  };
  let config = bincode_config::legacy();
  let encoded = bincode::encode_to_vec(&input, config);
  let wire = [1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0];
  let serde_decoded = bincode_serde::decode_from_slice::<Membership, _>(&wire, config);
  let native_decoded = [
    bincode::decode_from_slice::<Membership, _>(&wire, config),
    bincode::borrow_decode_from_slice(&wire, config),
  ];
  strict_test_support::ensure_that(
    (input, encoded, serde_decoded, native_decoded),
    "legacy learner records agree across all native and Serde paths",
    |closure_subject| {
      let (ref original_input, ref encoding_result, ref serde, ref native) = *closure_subject;
      encoding_result.as_ref().is_ok_and(|bytes| bytes == &wire)
        && iter::once(serde).chain(native).all(|observed| {
          observed.as_ref().is_ok_and(|trial_subject| {
            let (ref decoded, ref consumed) = *trial_subject;
            decoded == original_input && *consumed == wire.len()
          })
        })
    },
  )
  .map(drop)
  .map_err(super::Box::new)
}
