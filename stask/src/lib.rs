//! Consumer-owned repository extension composition.
//!
//! Standard repository workflows execute through the installed `template`
//! binary. This crate compiles only the guarded local `x` registry.

use std::process::ExitCode;

pub mod extensions;

/// Run the guarded repository-specific extension surface.
pub fn run() -> ExitCode {
  template_stask::run_with_extensions(extensions::commands())
}

#[cfg(test)]
mod tests {
  use strict_test_support::PredicateFailure;
  use strict_test_support::ensure_that;
  use template_core::cli::command::CommandSurface;
  use template_stask::RegistryResult;

  use super::extensions;

  /// The local registry must build and expose exactly one extension router.
  #[test]
  fn extension_registry_exposes_only_the_local_x_router() -> Result<(), PredicateFailure<RegistryResult<()>>> {
    ensure_that(extensions::commands(), "the local registry must build and expose only the x extension surface", |registration| {
      registration.as_ref().is_ok_and(|command_set| {
        matches!(
          command_set.descriptors().as_slice(),
          [descriptor] if descriptor.name() == "x" && descriptor.surface() == CommandSurface::StaskExtension
        )
      })
    })
    .map(drop)
  }
}
