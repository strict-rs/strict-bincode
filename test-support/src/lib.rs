//! The Bincode workspace uses these assertions in unit tests, integration tests, and doctests.
//! Only the codec's derive diagnostics need the compiler harness.

pub use strict_test_support::ComparisonFailure;
pub use strict_test_support::PredicateFailure;
pub use strict_test_support::ensure_eq;
pub use strict_test_support::ensure_that;

/// The compiler harness and its typed failure for the derive attribute fixtures.
#[cfg(feature = "diagnostics")]
pub mod diagnostics {
  pub use trybuild::TestCases;
  pub use trybuild::TryBuildError;
}
