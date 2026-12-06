#![cfg(feature = "std")]

extern crate std;

use core::fmt::Debug;
use std::boxed;
use std::ffi::CString;

use bincode::config as bincode_config;
use bincode::error::DecodeError;

#[test]
fn legacy_c_string_rejects_leading_nul_in_both_decode_modes() -> Result<(), boxed::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let wire = [1, 0, 0, 0, 0, 0, 0, 0, 0];
  let config = bincode_config::legacy().with_limit::<1024>();
  let results = [
    bincode::decode_from_slice::<CString, _>(&wire, config),
    bincode::borrow_decode_from_slice(&wire, config),
  ];
  strict_test_support::ensure_that(results, "a legacy C string reports a NUL at the first payload byte", |read_results| {
    read_results.iter().all(|outcome| {
      matches!(
        outcome,
        Err(DecodeError::CStringNulError {
          position: 0
        })
      )
    })
  })
  .map(drop)
  .map_err(boxed::Box::new)
}
