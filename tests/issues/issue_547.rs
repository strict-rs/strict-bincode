#![cfg(all(feature = "serde", feature = "std"))]

extern crate std;

use core::fmt::Debug;
use std::boxed::Box;

use bincode::config as bincode_config;
use bincode::serde as bincode_serde;
use glam::vec3;
use serde::Deserialize;
use serde::Serialize;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct Instance {
  position: glam::Vec3,
}

#[test]
fn serde_glam_vector_roundtrips_in_both_decode_modes() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let instance = Instance {
    position: vec3(2.0, 2.0, 2.0)
  };

  let config = bincode_config::standard();
  let encoded = bincode_serde::encode_to_vec(&instance, config);
  let decoded = encoded.as_ref().ok().map(|wire| {
    [
      bincode_serde::decode_from_slice::<Instance, _>(wire, config),
      bincode_serde::borrow_decode_from_slice(wire, config),
    ]
  });
  strict_test_support::ensure_that(
    (instance, encoded, decoded),
    "both Serde paths preserve the vector and consume its wire bytes",
    |observed| {
      let (ref original, Ok(ref wire), Some(ref read_results)) = *observed else { return false };
      read_results.iter().all(|outcome| {
        outcome.as_ref().is_ok_and(|trial_subject| {
          let (ref restored, ref consumed) = *trial_subject;
          restored == original && *consumed == wire.len()
        })
      })
    },
  )
  .map(drop)
  .map_err(Box::new)
}
