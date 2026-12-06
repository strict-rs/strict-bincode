#![cfg(feature = "std")]

use core::fmt::Debug;
use core::ptr::eq as ptr_eq;
use std::collections;
use std::ffi::CString;
use std::hash;
use std::io;
use std::io::Cursor;
use std::io::Seek as _;
use std::io::SeekFrom;
use std::net::IpAddr;
use std::net::Ipv4Addr;
use std::net::Ipv6Addr;
use std::net::SocketAddr;
use std::net::SocketAddrV4;
use std::net::SocketAddrV6;
use std::path::Path;
use std::path::PathBuf;
use std::time::Duration;
use std::time::SystemTime;

use bincode::config as bincode_config;
use bincode::error as bincode_error;
use bincode::error::DecodeError;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

use super::utils::CoordinatePair;

#[test]
fn post_epoch_system_time_has_the_wire_representation_of_its_duration() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use std::time::UNIX_EPOCH;
  let config = bincode_config::standard();
  let reference = UNIX_EPOCH.checked_add(Duration::new(1, 100));
  let mut bytes = [0; 2];
  let encoded = reference.map(|timestamp| bincode::encode_into_slice(timestamp, &mut bytes, config));
  let decoded = bincode::decode_from_slice::<SystemTime, _>(&[1, 100], config);
  ensure_that(
    (reference, encoded, bytes, decoded),
    "post-epoch timestamps preserve seconds and subsecond precision",
    |observed| matches!(observed, (Some(expected_time), Some(Ok(2)), [1, 100], Ok((decoded_payload, 2))) if expected_time == decoded_payload),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn borrowed_hash_set_keeps_the_first_borrow_when_a_wire_entry_repeats() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = b"\x02\x01k\x01k";
  let decoded = bincode::borrow_decode_from_slice::<collections::HashSet<&str>, _>(wire, bincode_config::standard());
  ensure_that(decoded, "deduplicating a set still consumes both entries and keeps the first payload", |observed| {
    matches!(observed, Ok((set, 5)) if set.len() == 1 && set.get("k").is_some_and(|entry| {
      wire.get(2..3).is_some_and(|source| ptr_eq(source, entry.as_bytes()))
    }))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn std_writer_failure_reports_the_previous_completed_field() -> Result<(), PredicateFailure<impl Debug>> {
  let mut bytes = [0_u8];
  let outcome = bincode::encode_into_std_write((5_u8, 7_u8), &mut bytes.as_mut_slice(), bincode_config::standard());
  ensure_that((outcome, bytes), "the writer reports WriteZero at the start of the failed field", |observed| {
    matches!(observed, (Err(bincode_error::EncodeError::Io { inner, index: 1 }), [5])
      if inner.kind() == io::ErrorKind::WriteZero)
  })
  .map(drop)
}

#[test]
fn c_string_reports_the_original_nul_position() -> Result<(), PredicateFailure<impl Debug>> {
  let outcome = bincode::decode_from_slice::<CString, _>(&[3, b'a', 0, b'b'], bincode_config::standard());
  ensure_that(outcome, "the C string decoder retains the position of an interior NUL", |observed| {
    matches!(
      observed,
      Err(DecodeError::CStringNulError {
        position: 1
      })
    )
  })
  .map(drop)
}

#[test]
fn borrowed_hash_map_replaces_a_duplicate_key_and_consumes_every_entry() -> Result<(), PredicateFailure<impl Debug>> {
  let wire = b"\x02\x01k\x01a\x01k\x01b";
  let actual = bincode::borrow_decode_from_slice::<collections::HashMap<&str, &str>, _>(wire, bincode_config::standard());
  ensure_that(actual, "the hash map owns the table and borrows the last payload", |observed| {
    matches!(observed, Ok((map, 9)) if map.len() == 1 && map.get("k").is_some_and(|entry| {
      wire.get(8..).is_some_and(|source| ptr_eq(source, entry.as_bytes()))
    }))
  })
  .map(drop)
}

#[test]
fn buffered_native_reader_leaves_the_suffix_after_a_varint() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use std::io::BufRead as _;
  use std::io::BufReader;
  use std::io::Read as _;
  let wire = [251, 0x34, 0x12, 0xa5, 0xa6];
  let mut reader = BufReader::new(wire.as_slice());
  let filled = reader.fill_buf().map(<[u8]>::len);
  let decoded = bincode::decode_from_reader::<u32, _, _>(&mut reader, bincode_config::standard());
  let mut suffix = [0; 2];
  let trailing = reader.read_exact(&mut suffix);
  ensure_that((filled, decoded, trailing, suffix), "the buffered reader consumes precisely the tagged integer", |observed| {
    matches!(observed, (Ok(5), Ok(0x1234), Ok(()), [0xa5, 0xa6]))
  })
  .map(drop)
  .map_err(Box::new)
}

#[cfg(unix)]
#[test]
fn native_path_codec_rejects_non_utf8_without_writing_a_prefix() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  use std::ffi::OsStr;
  use std::os::unix::ffi::OsStrExt as _;
  let path = Path::new(OsStr::from_bytes(&[0xff]));
  let mut destination = [0xa5; 2];
  let encoded = bincode::encode_into_slice(path, &mut destination, bincode_config::standard());
  ensure_that((encoded, destination), "path validation happens before writing any wire bytes", |observed| {
    matches!(observed, (Err(bincode_error::EncodeError::InvalidPathCharacters), [0xa5, 0xa5]))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn cursor_decodes_a_coordinate_pair() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let mut cursor = Cursor::new(&[5_u8, 10][..]);
  let outcome = bincode::decode_from_std_read::<CoordinatePair, _, _>(&mut cursor, bincode_config::standard());
  ensure_that(outcome, "the standard reader decodes coordinate fields in wire order", |decoded| {
    decoded.as_ref().is_ok_and(|pair| pair.horizontal == 5 && pair.vertical == 10)
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
#[cfg_attr(miri, ignore)] // Miri does not support this tempfile operation.
fn file_roundtrip_preserves_coordinates_and_length() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let outcome = tempfile::tempfile().map(|mut file| {
    let written = bincode::encode_into_std_write(
      CoordinatePair {
        horizontal: 30, vertical: 50
      },
      &mut file,
      config,
    );
    let rewind = file.seek(SeekFrom::Start(0));
    let restored = rewind
      .as_ref()
      .ok()
      .map(|_| bincode::decode_from_std_read::<CoordinatePair, _, _>(&mut file, config));
    (written, rewind, restored)
  });
  ensure_that(outcome, "the file writer reports the encoded length and the file reader restores both coordinates", |observed| {
    observed.as_ref().is_ok_and(|trial_subject| {
      let (ref written, ref rewind, ref restored) = *trial_subject;
      written.as_ref().is_ok_and(|count| *count == 2)
        && rewind.as_ref().is_ok_and(|offset| *offset == 0)
        && restored
          .as_ref()
          .is_some_and(|decoded| decoded.as_ref().is_ok_and(|pair| pair.horizontal == 30 && pair.vertical == 50))
    })
  })
  .map(drop)
  .map_err(Box::new)
}

/// Explicit map and set payloads used with both available hash builders.
const WORD_PAIRS: [(&str, &str); 3] = [("Hello", "world"), ("How", "are"), ("you", "doing?")];
const WORD_SET: [&str; 2] = ["Hello", "World"];

type CustomBuildHasher = hash::BuildHasherDefault<ExampleCustomHasher>;

roundtrip_cases! {
  roundtrip_c_string => c"Hello world".to_owned();
  roundtrip_path_buffer => PathBuf::from("C:/Program Files/Foo");
  roundtrip_ipv4_address => Ipv4Addr::LOCALHOST;
  roundtrip_ipv6_address => Ipv6Addr::LOCALHOST;
  roundtrip_ip_variant_ipv4 => IpAddr::V4(Ipv4Addr::LOCALHOST);
  roundtrip_ip_variant_ipv6 => IpAddr::V6(Ipv6Addr::LOCALHOST);
  roundtrip_ipv4_socket => SocketAddrV4::new(Ipv4Addr::LOCALHOST, 12_345);
  roundtrip_ipv6_socket => SocketAddrV6::new(Ipv6Addr::LOCALHOST, 12_345, 0, 0);
  roundtrip_socket_variant_v4 => SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 12_345));
  roundtrip_socket_variant_v6 => SocketAddr::V6(SocketAddrV6::new(Ipv6Addr::LOCALHOST, 12_345, 0, 0));
  roundtrip_hash_map => WORD_PAIRS.into_iter().map(|(key, entry)| (key.to_owned(), entry.to_owned())).collect::<collections::HashMap<_, _>>();
  roundtrip_hash_set => WORD_SET.into_iter().map(str::to_owned).collect::<collections::HashSet<_>>();
  roundtrip_custom_hasher_map => WORD_PAIRS.into_iter().map(|(key, entry)| (key.to_owned(), entry.to_owned())).collect::<collections::HashMap<_, _, CustomBuildHasher>>();
  roundtrip_custom_hasher_set => WORD_SET.into_iter().map(str::to_owned).collect::<collections::HashSet<_, CustomBuildHasher>>();
}

#[test]
fn c_string_ref_encodes_to_the_owned_c_string_layout() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let cstr = c"Hello world";
  let mut buffer = [0_u8; 12];
  let config = bincode_config::standard();
  let written = bincode::encode_into_slice(cstr, &mut buffer, config);
  let decoded = bincode::decode_from_slice::<CString, _>(&buffer, config);
  ensure_that((written, decoded), "the borrowed C string writes its length and decodes as an owned C string", |closure_subject| {
    let (ref count, ref outcome) = *closure_subject;
    count.as_ref().is_ok_and(|written_count| *written_count == 12)
      && outcome.as_ref().is_ok_and(|trial_subject| {
        let (ref restored, ref consumed) = *trial_subject;
        restored.as_c_str() == cstr && *consumed == 12
      })
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn path_ref_roundtrips_with_the_borrowing_decoder() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let path = Path::new("C:/Program Files/Foo");
  let wire = b"\x14C:/Program Files/Foo";
  let mut buffer = [0_u8; 21];
  let config = bincode_config::standard();
  let written = bincode::encode_into_slice(path, &mut buffer, config);
  let decoded = bincode::borrow_decode_from_slice::<&Path, _>(wire, config);
  ensure_that((written, decoded, buffer), "the borrowed path writes its length and decodes to the same borrowed path", |closure_subject| {
    let (ref count, ref outcome, ref output) = *closure_subject;
    count.as_ref().is_ok_and(|written_count| *written_count == 21)
      && outcome.as_ref().is_ok_and(|trial_subject| {
        let (restored, consumed) = *trial_subject;
        restored == path && consumed == 21
      })
      && output == wire
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn system_time_out_of_range_preserves_the_original_duration() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let wire = [0xfd, 0x90, 0x0c, 0xfd, 0xfd, 0x90, 0x0c, 0xfd, 0x90, 0x90];
  let outcome = bincode::decode_from_slice::<SystemTime, _>(&wire, bincode_config::standard());
  ensure_that(outcome, "an out-of-range timestamp retains the full wire duration", |decoded| {
    decoded.as_ref().is_err_and(
      |error| matches!(*error, DecodeError::InvalidSystemTime { duration } if duration == Duration::new(10_447_520_527_445_462_160, 144)),
    )
  })
  .map(drop)
  .map_err(Box::new)
}

/// Example custom hasher used by the map and set fixtures.
#[derive(Copy, Clone, Default)]
struct ExampleCustomHasher {
  hash: u64,
}

impl hash::Hasher for ExampleCustomHasher {
  fn write(&mut self, bytes: &[u8]) {
    for (index, &byte) in bytes.iter().enumerate() {
      self.hash ^= u64::from(byte) << (index & 7).saturating_mul(8);
    }
  }

  fn finish(&self) -> u64 {
    self.hash
  }
}

#[test]
fn borrowed_strings_decode_from_vectors_and_prefixless_arrays() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let vector_wire = b"\x03\x03abc\x03def\x03ghi";
  let array_wire = b"\x03abc\x03def\x03ghi";
  let vector = bincode::borrow_decode_from_slice::<Vec<&str>, _>(vector_wire, config);
  let array = bincode::borrow_decode_from_slice::<[&str; 3], _>(array_wire, config);
  ensure_that((vector, array), "both collection forms preserve the string sequence and their respective wire lengths", |closure_subject| {
    let (ref owned_vector, ref fixed_array) = *closure_subject;
    owned_vector.as_ref().is_ok_and(|trial_subject| {
      let (ref strings, ref consumed) = *trial_subject;
      strings == &["abc", "def", "ghi"] && *consumed == vector_wire.len()
    }) && fixed_array.as_ref().is_ok_and(|trial_subject| {
      let (ref strings, ref consumed) = *trial_subject;
      strings == &["abc", "def", "ghi"] && *consumed == array_wire.len()
    })
  })
  .map(drop)
  .map_err(Box::new)
}
