//! Verify that derive macros resolve an explicitly renamed Bincode crate.
#![cfg(test)]
#![cfg(feature = "derive")]

extern crate bincode as bincode_new;

// Expose a different crate at the default path to catch accidental resolution through it.
extern crate core as bincode;

use bincode::fmt::Debug;
use bincode_new::config as bincode_config;

#[derive(bincode_new::Encode)]
#[bincode(crate = "bincode_new")]
struct DeriveRenameTest {
  first:  u32,
  second: u32,
}

#[test]
fn derives_encode_with_the_selected_crate_path() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let mut buffer = [0; 2];
  let encoded = bincode_new::encode_into_slice(
    DeriveRenameTest {
      first: 1, second: 2
    },
    &mut buffer,
    bincode_config::standard(),
  );
  strict_test_support::ensure_that((encoded, buffer), "the derive dispatches through the configured crate path", |trial_subject| {
    let (ref encoding_result, ref bytes) = *trial_subject;
    encoding_result.as_ref().is_ok_and(|&written| written == 2) && *bytes == [1, 2]
  })
  .map(drop)
  .map_err(Box::new)
}
