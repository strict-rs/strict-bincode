//! Verify Serde wrapper behavior, borrowed inputs, and wire compatibility.
#![cfg(test)]
#![cfg(all(feature = "serde", feature = "alloc", feature = "derive"))]

extern crate alloc;

use core::fmt::Debug;
use core::fmt::Formatter;
use core::fmt::Result as FmtResult;
use core::ptr::eq as ptr_eq;

use bincode::config as bincode_config;
use bincode::error as bincode_error;
use bincode::serde as bincode_serde;
use serde::de as serde_de;
use serde::ser as serde_ser;
use serde_derive::Deserialize;
use serde_derive::Serialize;

#[derive(Serialize, Deserialize, bincode::Encode, bincode::Decode, Debug)]
struct SerdeRoundtrip {
  #[serde(rename = "a")]
  first:   u32,
  #[serde(skip)]
  skipped: u32,
  #[serde(rename = "c")]
  tuple:   TupleS,
}

#[derive(Serialize, Deserialize, bincode::Encode, bincode::Decode, PartialEq, Debug)]
struct TupleS(f32, f32, f32);

#[test]
fn serde_skip_applies_to_json_and_bincode() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let json_wire = r#"{"a":5,"c":[2.0,3.0,4.0]}"#;
  let binary_wire = [15, 0, 0, 0, 64, 0, 0, 64, 64, 0, 0, 128, 64];
  let json = serde_json::to_string(&SerdeRoundtrip {
    first: 5, skipped: 5, tuple: TupleS(2.0, 3.0, 4.0)
  });
  let from_json = serde_json::from_str::<SerdeRoundtrip>(json_wire);
  let config = bincode_config::standard();
  let bytes = bincode_serde::encode_to_vec(
    SerdeRoundtrip {
      first: 15, skipped: 15, tuple: TupleS(2.0, 3.0, 4.0)
    },
    config,
  );
  let from_binary = bincode_serde::decode_from_slice::<SerdeRoundtrip, _>(&binary_wire, config);
  strict_test_support::ensure_that(
    (json, from_json, bytes, from_binary),
    "both Serde formats omit and default the skipped field",
    |observed| {
      matches!(observed, (Ok(encoded_json), Ok(SerdeRoundtrip { first: 5, skipped: 0, .. }), Ok(captured_bytes), Ok((SerdeRoundtrip { first: 15, skipped: 0, tuple }, 13)))
      if encoded_json == json_wire && captured_bytes == &binary_wire && *tuple == TupleS(2.0, 3.0, 4.0))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
struct SerdeText<T> {
  first:   u32,
  #[serde(skip)]
  skipped: u32,
  text:    T,
}

/// The skipped field and the string's length prefix are common to both ownership modes.
static SERDE_TEXT: [u8; 13] = *b"\x05\x0bHello world";

#[derive(Debug, Deserialize)]
#[serde(field_identifier)]
enum SerdeFields {
  Named,
}

struct SerdeRefusal;

impl serde::Serialize for SerdeRefusal {
  fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
    Err(serde_ser::Error::custom("caller refused serialization"))
  }
}

#[test]
fn serde_wrappers_preserve_the_visitor_and_user_errors() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use bincode::error::DecodeError;
  use bincode::error::EncodeError;
  use bincode::serde::BorrowCompat;
  use bincode::serde::Compat;
  let config = bincode_config::standard();
  let refused = bincode::encode_to_vec(BorrowCompat(SerdeRefusal), config);
  let identifier = bincode_serde::decode_from_slice::<SerdeFields, _>(&[0], config);
  let owned = bincode::borrow_decode_from_slice::<Compat<String>, _>(b"\x01x", config);
  strict_test_support::ensure_that(
    (refused, identifier, owned),
    "Serde errors retain the selected operation across native wrapper entry points",
    |observed| {
      matches!(observed, (
      Err(EncodeError::OtherString(message)),
      Err(DecodeError::Serde(bincode_serde::DecodeError::IdentifierNotSupported)),
      Ok((Compat(text), 2)),
    ) if message == "caller refused serialization" && text == "x")
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct SerdeUnit;

#[derive(Serialize, Deserialize, Debug, PartialEq)]
struct SerdeNewtype(u16);

#[test]
fn serde_unit_and_newtype_structs_preserve_positional_layout() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let payload = ((), SerdeUnit, SerdeNewtype(42), 7_u8);
  let config = bincode_config::standard();
  let encoded = bincode_serde::encode_to_vec(&payload, config);
  let decoded = bincode_serde::decode_from_slice::<((), SerdeUnit, SerdeNewtype, u8), _>(&[42, 7], config);
  strict_test_support::ensure_that(
    (payload, encoded, decoded),
    "unit fields emit nothing and a newtype emits only its payload",
    |closure_subject| {
      let (ref original, ref encoding_result, ref decode_result) = *closure_subject;
      encoding_result.as_ref().is_ok_and(|bytes| bytes == &[42, 7])
        && decode_result.as_ref().is_ok_and(|trial_subject| {
          let (ref restored, ref consumed) = *trial_subject;
          restored == original && *consumed == 2
        })
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Give Serde an explicit byte buffer rather than a sequence of individually serialized integers.
struct SerdeBytes<'a>(&'a [u8]);

impl serde::Serialize for SerdeBytes<'_> {
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_bytes(self.0)
  }
}

/// Select explicit byte-buffer entry points for Serde seeds backed by an owned reader.
enum OwnedByteSeed {
  Bytes,
  ByteBuffer,
}

impl<'de> serde_de::DeserializeSeed<'de> for OwnedByteSeed {
  type Value = Vec<u8>;

  fn deserialize<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
    struct Octets;
    impl serde_de::Visitor<'_> for Octets {
      type Value = Vec<u8>;

      fn expecting(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str("a byte buffer")
      }

      fn visit_byte_buf<E: serde_de::Error>(self, bytes: Vec<u8>) -> Result<Self::Value, E> {
        Ok(bytes)
      }
    }
    match self {
      Self::Bytes => deserializer.deserialize_bytes(Octets),
      Self::ByteBuffer => deserializer.deserialize_byte_buf(Octets),
    }
  }
}

#[test]
fn serde_reader_delivers_owned_bytes_for_both_seed_entry_points() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use bincode::de::read::Reader as _;
  use bincode::de::read::SliceReader;
  let wire = [2, 0x80, 0xff, 0xa5];
  let observations = [OwnedByteSeed::Bytes, OwnedByteSeed::ByteBuffer].map(|seed| {
    let mut reader = SliceReader::new(&wire);
    let decoded = bincode_serde::seed_decode_from_reader(seed, &mut reader, bincode_config::standard());
    let mut suffix = [0; 1];
    let read = reader.read(&mut suffix);
    (decoded, read, suffix)
  });
  strict_test_support::ensure_that(observations, "owned readers transfer the exact byte buffer and keep the following field", |observed| {
    observed
      .iter()
      .all(|trial| matches!(trial, (Ok(bytes), Ok(()), [0xa5]) if bytes == &[0x80, 0xff]))
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn serde_byte_buffers_borrow_the_original_payload_and_reject_truncation()
-> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let wire = b"\x03\x80\xff\x00";
  let encoded = bincode_serde::encode_to_vec(SerdeBytes(&[0x80, 0xff, 0]), config);
  let decoded = bincode_serde::borrow_decode_from_slice::<&[u8], _>(wire, config);
  let truncated = bincode_serde::borrow_decode_from_slice::<&[u8], _>(&[3, 0x80], config);
  strict_test_support::ensure_that(
    (encoded, decoded, truncated),
    "Serde's byte visitor sees the exact original non-text bytes",
    |observed| {
      matches!(observed, (Ok(encoded_bytes), Ok((payload, 4)), Err(bincode_error::DecodeError::UnexpectedEnd { additional: 2 }))
      if encoded_bytes == wire && wire.get(1..).is_some_and(|bytes| ptr_eq(bytes, *payload)))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
enum CompoundVariant {
  Unit,
  Counter(u32),
  Coordinates(i16, i16),
  Named { text: String },
}

#[test]
fn serde_compound_variants_keep_their_wire_tags_and_payloads() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let fixtures = [
    (CompoundVariant::Unit, &[0_u8][..]),
    (CompoundVariant::Counter(7), &[1, 7]),
    (CompoundVariant::Coordinates(-2, 3), &[2, 3, 6]),
    (
      CompoundVariant::Named {
        text: "x".into()
      },
      &[3, 1, b'x'],
    ),
  ];
  let observations = fixtures.map(|(input, wire)| {
    let encoded = bincode_serde::encode_to_vec(&input, config);
    let from_slice = bincode_serde::decode_from_slice::<CompoundVariant, _>(wire, config);
    let reader = bincode::de::read::SliceReader::new(wire);
    let from_reader = bincode_serde::decode_from_reader::<CompoundVariant, _, _>(reader, config);
    (input, wire, encoded, from_slice, from_reader)
  });
  strict_test_support::ensure_that(observations, "each variant uses the same tags and fields on both Serde decoders", |trials| {
    trials.iter().all(|closure_subject| {
      let (ref input, ref wire, ref encoded, ref from_slice, ref from_reader) = *closure_subject;
      encoded.as_ref().is_ok_and(|actual| actual == wire)
        && from_slice.as_ref().is_ok_and(|trial_subject| {
          let (ref decoded, ref consumed) = *trial_subject;
          decoded == input && *consumed == wire.len()
        })
        && from_reader.as_ref().is_ok_and(|decoded| decoded == input)
    })
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn serde_enum_rejects_an_unknown_tag_and_truncated_tuple() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use bincode::error::DecodeError;

  let config = bincode_config::standard();
  let unknown = bincode_serde::decode_from_slice::<CompoundVariant, _>(&[4], config);
  let truncated = bincode_serde::decode_from_reader::<CompoundVariant, _, _>(bincode::de::read::SliceReader::new(&[2, 3]), config);
  strict_test_support::ensure_that(
    (unknown, truncated),
    "unknown tags preserve Serde diagnostics and short tuples preserve reader errors",
    |observed| {
      matches!(observed, (Err(DecodeError::OtherString(message)), Err(DecodeError::UnexpectedEnd { additional: 1 }))
      if message.contains("variant"))
    },
  )
  .map(drop)
  .map_err(Box::new)
}

/// Select an indeterminate sequence or map from a caller-supplied Serde implementation.
enum UncountedCollection {
  Sequence,
  Map,
}

impl serde::Serialize for UncountedCollection {
  fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
    match *self {
      Self::Sequence => serde_ser::SerializeSeq::end(serializer.serialize_seq(None)?),
      Self::Map => serde_ser::SerializeMap::end(serializer.serialize_map(None)?),
    }
  }
}

#[test]
fn serde_dynamic_containers_require_known_lengths() -> Result<(), strict_test_support::PredicateFailure<impl Debug>> {
  use bincode::error::EncodeError;
  use bincode::serde::EncodeError::SequenceMustHaveLength;

  let config = bincode_config::standard();
  let outcomes = [UncountedCollection::Sequence, UncountedCollection::Map].map(|fixture| bincode_serde::encode_to_vec(fixture, config));
  strict_test_support::ensure_that(outcomes, "both unsupported collection modes return the typed length error", |encodings| {
    encodings
      .iter()
      .all(|trial| matches!(trial, Err(EncodeError::Serde(SequenceMustHaveLength))))
  })
  .map(drop)
}

#[test]
fn serde_map_count_keeps_the_following_field_out_of_the_map() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  use alloc::collections::BTreeMap;

  let config = bincode_config::standard();
  let fixture = (BTreeMap::from([(1_u8, 2_u8), (3, 4)]), 42_u8);
  let wire = [2, 1, 2, 3, 4, 42];
  let from_slice = bincode_serde::decode_from_slice::<(BTreeMap<u8, u8>, u8), _>(&wire, config);
  let from_reader = bincode_serde::decode_from_reader::<(BTreeMap<u8, u8>, u8), _, _>(bincode::de::read::SliceReader::new(&wire), config);
  let encoded = bincode_serde::encode_to_vec(&fixture, config);
  strict_test_support::ensure_that(
    (fixture, encoded, from_slice, from_reader),
    "the counted map preserves the next field",
    |closure_subject| {
      let (ref original_fixture, ref encoding_result, ref slice_observation, ref reader_observation) = *closure_subject;
      encoding_result.as_ref().is_ok_and(|actual| actual == &wire)
        && slice_observation.as_ref().is_ok_and(|trial_subject| {
          let (ref decoded, ref consumed) = *trial_subject;
          decoded == original_fixture && *consumed == wire.len()
        })
        && reader_observation.as_ref().is_ok_and(|decoded| decoded == original_fixture)
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn serde_any_and_ignored_values_report_distinct_unsupported_operations() -> Result<(), strict_test_support::PredicateFailure<impl Debug>> {
  use bincode::error::DecodeError;
  use bincode::serde::DecodeError::AnyNotSupported;
  use bincode::serde::DecodeError::IgnoredAnyNotSupported;

  let config = bincode_config::standard();
  let any = bincode_serde::decode_from_slice::<serde_json::Value, _>(&[1], config);
  let ignored = bincode_serde::borrow_decode_from_slice::<serde_de::IgnoredAny, _>(&[1], config);
  strict_test_support::ensure_that((any, ignored), "untyped and ignored values expose their distinct Serde errors", |observed| {
    matches!(observed, (Err(DecodeError::Serde(AnyNotSupported)), Err(DecodeError::Serde(IgnoredAnyNotSupported))))
  })
  .map(drop)
}

#[test]
fn serde_text_uses_one_wire_format_for_owned_and_borrowed_inputs() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let wire = SERDE_TEXT.as_slice();
  let borrowed = SerdeText {
    first: 5, skipped: 5, text: "Hello world"
  };
  let owned = SerdeText {
    first: 5, skipped: 5, text: String::from("Hello world")
  };
  let mut slice = [0; 20];
  let slice_result = bincode_serde::encode_into_slice(&borrowed, &mut slice, config);
  let vec_result = [
    bincode_serde::encode_to_vec(&owned, config),
    bincode_serde::encode_to_vec(&borrowed, config),
  ];
  let decoded_owned = bincode_serde::decode_from_slice::<SerdeText<String>, _>(wire, config);
  let decoded_borrowed = bincode_serde::borrow_decode_from_slice::<SerdeText<&str>, _>(wire, config);
  strict_test_support::ensure_that(
    (slice, slice_result, vec_result, decoded_owned, decoded_borrowed),
    "both Serde ownership modes match the wire layout, skip b, and consume the encoded text",
    |closure_subject| {
      let (ref destination, ref slice_observation, ref vec_observation, ref owned_observation, ref borrowed_observation) = *closure_subject;
      slice_observation
        .as_ref()
        .is_ok_and(|&written| destination.get(..written) == Some(wire))
        && vec_observation
          .iter()
          .all(|result| result.as_ref().is_ok_and(|bytes| bytes == wire))
        && owned_observation.as_ref().is_ok_and(|trial_subject| {
          let (ref payload, ref consumed) = *trial_subject;
          payload.first == 5 && payload.skipped == 0 && payload.text == "Hello world" && *consumed == wire.len()
        })
        && borrowed_observation.as_ref().is_ok_and(|trial_subject| {
          let (ref payload, ref consumed) = *trial_subject;
          payload.first == 5
            && payload.skipped == 0
            && payload.text == "Hello world"
            && *consumed == wire.len()
            && wire.get(2..).is_some_and(|source| ptr_eq(source, payload.text.as_bytes()))
        })
    },
  )
  .map(drop)
  .map_err(Box::new)
}

#[cfg(feature = "derive")]
mod derive {
  use bincode::Decode;
  use bincode::Encode;
  use bincode::serde::BorrowCompat;
  use bincode::serde::Compat;
  use serde_derive::Deserialize;
  use serde_derive::Serialize;

  use super::Debug;
  use super::SerdeText;
  use super::bincode_config;
  use super::bincode_error;
  use super::ptr_eq;

  #[derive(Serialize, Deserialize, PartialEq, Eq, Debug)]
  struct SerdeType {
    pub first: u32,
  }

  #[derive(Decode, Encode, PartialEq, Eq, Debug)]
  struct StructWithSerde {
    #[bincode(with_serde)]
    pub serde: SerdeType,
  }

  #[derive(Decode, Encode, PartialEq, Eq, Debug)]
  enum EnumWithSerde {
    Unit(#[bincode(with_serde)] SerdeType),
    Struct {
      #[bincode(with_serde)]
      serde: SerdeType,
    },
  }

  #[derive(bincode::BorrowDecode, Debug)]
  struct BorrowedSerdeField<'a> {
    #[bincode(with_serde)]
    text: SerdeText<&'a str>,
    tail: u8,
  }

  #[test]
  fn derived_serde_field_borrows_before_decoding_the_native_tail() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
    let config = bincode_config::standard();
    let wire = b"\x05\x03foo\xa5";
    let short_wire = b"\x05\x03fo";
    let decoded = bincode::borrow_decode_from_slice::<BorrowedSerdeField<'_>, _>(wire, config);
    let truncated = bincode::borrow_decode_from_slice::<BorrowedSerdeField<'_>, _>(short_wire, config);
    strict_test_support::ensure_that(
      (wire, decoded, truncated),
      "the annotated field borrows the Serde payload, preserves the following native field, and rejects short text",
      |observed| {
        matches!(observed, (input, Ok((BorrowedSerdeField { text, tail: 0xa5 }, 6)), Err(bincode_error::DecodeError::UnexpectedEnd { additional: 1 }))
          if text.first == 5 && text.skipped == 0 && input.get(2..5).is_some_and(|bytes| ptr_eq(bytes, text.text.as_bytes())))
      },
    )
    .map(drop)
    .map_err(Box::new)
  }

  /// Retain both codec results and the original wire fixture for a derived payload.
  fn derived_serde_roundtrip<T: Encode + Decode<()> + PartialEq + Debug, const N: usize>(
    payload: T,
    wire: [u8; N],
  ) -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
    let config = bincode_config::standard();
    let mut output = [0; N];
    let written = bincode::encode_into_slice(&payload, &mut output, config);
    let decoded = bincode::decode_from_slice::<T, _>(&wire, config);
    strict_test_support::ensure_that(
      (payload, wire, output, written, decoded),
      "the derive uses Serde for the annotated field",
      |observed| {
        matches!(observed, (original_payload, reference_bytes, written_bytes, Ok(bytes_written), Ok((decoded_payload, consumed)))
        if written_bytes == reference_bytes && *bytes_written == N && *consumed == N && original_payload == decoded_payload)
      },
    )
    .map(drop)
    .map_err(Box::new)
  }

  #[test]
  fn derive_serializes_an_annotated_struct_field() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
    derived_serde_roundtrip(
      StructWithSerde {
        serde: SerdeType {
          first: 5
        },
      },
      [5],
    )
  }

  #[test]
  fn derive_serializes_an_annotated_tuple_variant_field() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
    derived_serde_roundtrip(
      EnumWithSerde::Unit(SerdeType {
        first: 5
      }),
      [0, 5],
    )
  }

  #[test]
  fn derive_serializes_an_annotated_named_variant_field() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
    derived_serde_roundtrip(
      EnumWithSerde::Struct {
        serde: SerdeType {
          first: 5
        },
      },
      [1, 5],
    )
  }

  type WrapperFormatFailure = strict_test_support::ComparisonFailure<[String; 7], [&'static str; 7]>;

  #[test]
  fn serde_wrappers_use_their_debug_name_and_delegate_display() -> Result<(), Box<WrapperFormatFailure>> {
    let vector = vec![0, 1, 2, 3];
    let observations = [
      format!("{:?}", Compat(&vector)),
      format!("{:?}", Compat(1337_i32)),
      format!("{}", Compat(1337_i32)),
      format!("{}", Compat(1.5_f32)),
      format!("{:?}", BorrowCompat(&vector)),
      format!("{:?}", BorrowCompat("Hello World!")),
      format!("{}", BorrowCompat("Hello World!")),
    ];
    strict_test_support::ensure_eq(
      observations,
      [
        "Compat([0, 1, 2, 3])",
        "Compat(1337)",
        "1337",
        "1.5",
        "BorrowCompat([0, 1, 2, 3])",
        "BorrowCompat(\"Hello World!\")",
        "Hello World!",
      ],
      "wrapper formatting preserves the wrapper's debug name and the payload's display",
    )
    .map(drop)
    .map_err(Box::new)
  }
}
