//! Verify the native configuration's defaults and option setters.
#![cfg(test)]

use core::fmt::Debug;

use bincode::config as bincode_config;
use bincode::config::AllowTrailing;
use bincode::config::BigEndian;
use bincode::config::Config;
use bincode::config::Endianness;
use bincode::config::Fixint;
use bincode::config::IntEncoding;
use bincode::config::Limit;
use bincode::config::LittleEndian;
use bincode::config::NativeEndian;
use bincode::config::NoLimit;
use bincode::config::RejectTrailing;
use bincode::config::Varint;

fn assert_marker_traits<T: Copy + Clone + Debug>(_: T) {}

#[test]
fn configuration_markers_are_debug_unit_structs() {
  assert_marker_traits(BigEndian);
  assert_marker_traits(LittleEndian);
  assert_marker_traits(NativeEndian);
  assert_marker_traits(Fixint);
  assert_marker_traits(Varint);
  assert_marker_traits(NoLimit);
  assert_marker_traits(Limit::<16>);
  assert_marker_traits(AllowTrailing);
  assert_marker_traits(RejectTrailing);
}

/// Read the full public settings of a concrete type alongside its debug representation.
fn settings(config: impl Config + Debug) -> (String, Settings) {
  (format!("{config:?}"), (config.endianness(), config.int_encoding(), config.limit(), config.reject_trailing()))
}

type Settings = (Endianness, IntEncoding, Option<usize>, bool);

#[test]
fn concrete_configurations_are_debug_without_changing_behavior() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use Endianness::Big;
  use Endianness::Little;
  use IntEncoding::Fixed;
  use IntEncoding::Variable;

  let standard = bincode_config::standard();
  let big_endian = standard.with_big_endian();
  let little_endian = big_endian.with_little_endian();
  let native_endian = little_endian.with_native_endian();
  let fixed = native_endian.with_fixed_int_encoding();
  let variable = fixed.with_variable_int_encoding();
  let limited = variable.with_limit::<16>();
  let unlimited = limited.with_no_limit();
  let rejecting = unlimited.reject_trailing_bytes();
  let allowing = rejecting.allow_trailing_bytes();
  let native = if cfg!(target_endian = "little") { Little } else { Big };

  let cases = [
    (settings(standard), (Little, Variable, None, false)),
    (settings(bincode_config::legacy()), (Little, Fixed, None, false)),
    (settings(big_endian), (Big, Variable, None, false)),
    (settings(little_endian), (Little, Variable, None, false)),
    (settings(native_endian), (native, Variable, None, false)),
    (settings(fixed), (native, Fixed, None, false)),
    (settings(variable), (native, Variable, None, false)),
    (settings(limited), (native, Variable, Some(16), false)),
    (settings(unlimited), (native, Variable, None, false)),
    (settings(rejecting), (native, Variable, None, true)),
    (settings(allowing), (native, Variable, None, false)),
  ];

  strict_test_support::ensure_that(cases, "each builder preserves the other axes and formats as a Configuration", |builder_results| {
    builder_results.iter().all(|trial_subject| {
      let ((ref debug, ref observed), ref expected) = *trial_subject;
      debug.starts_with("Configuration") && observed == expected
    })
  })
  .map(drop)
  .map_err(Box::new)
}
