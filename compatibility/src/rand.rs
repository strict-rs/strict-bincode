// Simplified case, taken from:
// https://github.com/rust-random/rand/blob/19404d68764ed08513131f82157e2ccad69dcf83/rand_pcg/src/pcg64.rs#L37-L40
// Original license: MIT OR Apache-2.0

use core::fmt::Debug;

use rand::RngExt as _;

#[derive(Debug, bincode::Encode, bincode::Decode, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
struct Lcg64Xsh32 {
  state:     u64,
  increment: u64,
}

#[test]
fn test() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let mut rng = rand::rng();
  (0..1000).try_for_each(|_| {
    crate::test_same(Lcg64Xsh32 {
      state: rng.random(), increment: rng.random()
    })
    .map(drop)
  })
}
