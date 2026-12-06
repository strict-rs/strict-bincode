#![cfg(all(feature = "derive", feature = "alloc"))]

/// HID-IO Packet Buffer Struct
///
/// # Remarks
/// Used to store HID-IO payload chunks. Will be chunked into individual packets on transmission.
#[repr(C)]
#[derive(PartialEq, Eq, Clone, Debug, bincode::Encode, bincode::Decode)]
struct HidIoPacketBuffer<const H: usize> {
  /// Type of packet (Continued is automatically set if needed)
  pub ptype:   u32,
  /// Packet Id
  pub id:      u32,
  /// Packet length for serialization (in bytes)
  pub max_len: u32,
  /// Payload payload, chunking is done automatically by serializer
  pub payload: [u8; H],
  /// Set False if buffer is not complete, True if it is
  pub done:    bool,
}

/// Reduced version of `HidIoCommandId` with non-contiguous discriminants.
/// Tests that bincode handles `#[repr(u32)]` enums with gaps in discriminant values.
#[repr(u32)]
#[derive(PartialEq, Eq, Clone, Copy, Debug, bincode::Encode)]
enum HidIoCommandId {
  SupportedIds  = 0x00,
  GetInfo       = 0x01,
  GetProperties = 0x10,
  OpenUrl       = 0x30,
  HidKeyboard   = 0x40,
  Unused        = 0xFFFF,
}

use core::fmt::Debug;

use bincode::config as bincode_config;

#[test]
fn roundtrip_const_generic_struct() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let packet = HidIoPacketBuffer::<4> {
    ptype: 1, id: 2, max_len: 4, payload: [0xAA, 0xBB, 0xCC, 0xDD], done: true
  };
  super::generic_fixture_roundtrip(packet, &[1, 2, 4, 0xaa, 0xbb, 0xcc, 0xdd, 1]).map(drop)
}

#[test]
fn encode_repr_u32_enum() -> Result<(), super::Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let outcomes = [
    HidIoCommandId::SupportedIds,
    HidIoCommandId::GetInfo,
    HidIoCommandId::GetProperties,
    HidIoCommandId::OpenUrl,
    HidIoCommandId::HidKeyboard,
    HidIoCommandId::Unused,
  ]
  .map(|command| bincode::encode_to_vec(command, config));
  strict_test_support::ensure_that(outcomes, "repr gaps do not change the native enum wire ordinals", |encodings| {
    encodings
      .iter()
      .zip(0_u8..)
      .all(|(encoded, ordinal)| encoded.as_ref().is_ok_and(|bytes| bytes == &[ordinal]))
  })
  .map(drop)
  .map_err(super::Box::new)
}
