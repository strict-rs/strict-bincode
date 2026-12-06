//! Consumer-owned registry for `just x <name>` commands.

use template_stask::RegistryResult;

/// Build this repository's intentionally empty extension registry.
///
/// # Errors
///
/// Returns a typed registration error if the controlled `x` router metadata
/// is invalid.
#[allow(
  clippy::single_call_fn,
  reason = "owns local `just x` command registration and gives the guarded runner and registry contract test the same command set"
)]
pub fn commands() -> RegistryResult<()> {
  template_stask::empty_registry("rust-template extensions")
}
