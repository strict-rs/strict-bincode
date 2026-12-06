// Added by [ppamorim](https://github.com/ppamorim)
// Taken from https://github.com/datafuselabs/openraft/blob/209ae677ade5b624fea9f6630e9ff191963f5d74/openraft/src/membership/membership.rs#L21
// License: Openraft is licensed under the terms of the MIT License or the Apache License 2.0, at
// your choosing.

use core::fmt::Debug;
use std::collections::BTreeSet;

use rand::RngExt;

type NodeId = u64;

#[derive(bincode::Encode, bincode::Decode, serde::Serialize, serde::Deserialize, Debug, PartialEq, Eq)]
struct Membership {
  /// learners set
  learners: BTreeSet<NodeId>,

  /// Multi configs.
  configs: Vec<BTreeSet<NodeId>>,

  /// Cache of all node ids.
  all_members: BTreeSet<NodeId>,
}

#[test]
fn test() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let mut rng = rand::rng();
  (0..1000).try_for_each(|_| {
    crate::test_same(Membership {
      learners:    random_btreeset(&mut rng),
      configs:     vec_random_btreeset(&mut rng),
      all_members: random_btreeset(&mut rng),
    })
    .map(drop)
  })
}

#[allow(
  clippy::single_call_fn,
  reason = "owns the population of randomized membership configuration sets"
)]
fn vec_random_btreeset(rng: &mut impl RngExt) -> Vec<BTreeSet<NodeId>> {
  let mut vec = Vec::with_capacity(10);
  for _ in 0..rng.random_range(0..10) {
    vec.push(random_btreeset(rng));
  }
  vec
}

fn random_btreeset(rng: &mut impl RngExt) -> BTreeSet<NodeId> {
  let mut set = BTreeSet::new();
  for _ in 0..rng.random_range(0..100) {
    let node = rng.random();
    let _inserted = set.insert(node);
  }
  set
}
