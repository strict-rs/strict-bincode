//! The local extension binary must retain its guarded command boundary.

/// Exercise the actual guarded binary rather than the registry alone.
#[cfg(test)]
mod tests {
  use std::io;
  use std::process::Command;
  use std::process::Output;

  use strict_test_support::PredicateFailure;
  use strict_test_support::ensure_that;

  /// Complete process outcomes from the same invocation with and without the launcher signal.
  type GuardObservations = [io::Result<Output>; 2];

  /// Launch the installed-under-test binary and observe its public status and diagnostic.
  #[test]
  fn extension_help_requires_a_launcher_signal() -> Result<(), Box<PredicateFailure<GuardObservations>>> {
    let mut invocation = Command::new(env!("CARGO_BIN_EXE_stask"));
    let without_launcher = invocation
      .args(["x", "--help"])
      .env_remove("CI")
      .env_remove("STASK_VIA_JUST")
      .output();
    let with_launcher = invocation.env("STASK_VIA_JUST", "1").output();
    ensure_that(
      [without_launcher, with_launcher],
      "the extension binary rejects direct entry and exposes the local help through its launcher",
      |observed| {
        matches!(observed, &[Ok(ref direct), Ok(ref via_just)]
        if direct.status.code() == Some(1)
          && String::from_utf8_lossy(&direct.stderr).contains("run `just x` instead")
          && via_just.status.success()
          && String::from_utf8_lossy(&via_just.stdout).contains("Project extension commands"))
      },
    )
    .map(drop)
    .map_err(Box::new)
  }
}
