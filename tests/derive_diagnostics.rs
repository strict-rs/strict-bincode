//! Check derive attribute diagnostics through the compiler.
#![cfg(test)]
#![cfg(feature = "derive")]

use strict_test_support::diagnostics;

#[test]
fn derive_attributes_report_the_offending_token() -> Result<(), diagnostics::TryBuildError> {
  let mut cases = diagnostics::TestCases::new();
  cases.pass("tests/ui/derive_attributes_pass.rs");
  cases.compile_fail("tests/ui/derive_attributes_fail.rs");
  cases.run()
}
