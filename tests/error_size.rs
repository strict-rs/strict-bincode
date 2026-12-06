//! Verify the size of public error types on 64-bit targets.
#![cfg(test)]
#![cfg(target_pointer_width = "64")]

use bincode::error as bincode_error;

#[test]
fn decode_error_size() -> Result<(), strict_test_support::ComparisonFailure<usize, usize>> {
  strict_test_support::ensure_eq(size_of::<bincode_error::DecodeError>(), 32, "64-bit decoder error layout").map(drop)
}

#[test]
fn encode_error_size() -> Result<(), strict_test_support::ComparisonFailure<usize, usize>> {
  let expected = if cfg!(feature = "std") { 32 } else { 24 };
  strict_test_support::ensure_eq(size_of::<bincode_error::EncodeError>(), expected, "64-bit encoder error layout").map(drop)
}
