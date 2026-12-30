#![cfg(feature = "alloc")]

extern crate alloc;

use alloc::borrow::Cow;
use alloc::collections::BTreeMap;
use alloc::collections::BTreeSet;
use alloc::collections::BinaryHeap;
use alloc::collections::VecDeque;
use alloc::rc::Rc;
#[cfg(target_has_atomic = "ptr")]
use alloc::sync::Arc;
use core::fmt::Debug;
use core::ptr::eq as ptr_eq;
#[cfg(feature = "std")]
use std::collections;

use bincode::config as bincode_config;
use bincode::error as bincode_error;
use strict_test_support::PredicateFailure;
use strict_test_support::ensure_that;

use super::utils::CoordinatePair;

/// Decode the same length-delimited fixture through both native entry points.
fn collection_on_both_paths<T>(wire: &'static [u8], expected: T) -> Result<(), Box<PredicateFailure<impl Debug>>>
where
  T: bincode::Decode<()> + bincode::BorrowDecode<'static, ()> + Debug + PartialEq,
{
  let config = bincode_config::standard();
  let decoded = [
    bincode::decode_from_slice::<T, _>(wire, config),
    bincode::borrow_decode_from_slice(wire, config),
  ];
  ensure_that((decoded, expected), "both native decoders consume the complete collection", |closure_subject| {
    let (ref decode_result, ref expected_result) = *closure_subject;
    decode_result.iter().all(|actual| {
      actual.as_ref().is_ok_and(|trial_subject| {
        let (ref payload, ref consumed) = *trial_subject;
        payload == expected_result && *consumed == wire.len()
      })
    })
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn btree_map_retains_the_last_entry_for_a_repeated_key() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  collection_on_both_paths(&[2, 7, 8, 7, 9], BTreeMap::from([(7_u8, 9_u8)]))
}

#[test]
fn btree_set_consumes_repeated_elements() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  collection_on_both_paths(&[3, 7, 8, 7], BTreeSet::from([7_u8, 8]))
}

#[test]
fn boxed_slice_keeps_element_order() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  collection_on_both_paths(&[2, 5, 7], Box::<[u16]>::from([5, 7]))
}

#[test]
fn rc_slice_keeps_element_order() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  collection_on_both_paths(&[2, 7, 5], Rc::<[u16]>::from([7, 5]))
}

#[cfg(target_has_atomic = "ptr")]
#[test]
fn arc_slice_keeps_element_order() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  collection_on_both_paths(&[3, 1, 2, 3], Arc::<[u16]>::from([1, 2, 3]))
}

#[test]
fn borrowed_vec_of_strings_uses_the_input_storage() -> Result<(), PredicateFailure<impl Debug>> {
  let wire = b"\x02\x01a\x02bc";
  let actual = bincode::borrow_decode_from_slice::<Vec<&str>, _>(wire, bincode_config::standard());
  ensure_that(actual, "borrowing a vector of strings retains the two original ranges", |observed| {
    matches!(observed, Ok((strings, 6)) if matches!(strings.as_slice(), [first, second] if
      wire.get(2..3).is_some_and(|bytes| ptr_eq(bytes, first.as_bytes()))
        && wire.get(4..6).is_some_and(|bytes| ptr_eq(bytes, second.as_bytes()))))
  })
  .map(drop)
}

#[test]
fn wrapped_byte_deque_encodes_its_logical_order_and_decodes_in_both_modes() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let mut deque = VecDeque::from([1_u8, 2, 3, 4]);
  let first = deque.pop_front();
  deque.push_back(5);
  let config = bincode_config::standard();
  let wire = [4, 2, 3, 4, 5];
  let encoded = bincode::encode_to_vec(&deque, config);
  let from_wire = [
    bincode::decode_from_slice::<VecDeque<u8>, _>(&wire, config),
    bincode::borrow_decode_from_slice(&wire, config),
  ];
  ensure_that((deque, first, encoded, from_wire), "the packed deque codec keeps storage wraparound off the wire", |closure_subject| {
    let (ref original_deque, ref first_removed, ref encoding_result, ref decoded_routes) = *closure_subject;
    *first_removed == Some(1)
      && encoding_result.as_ref().is_ok_and(|actual| actual == &wire)
      && decoded_routes.iter().all(|actual| {
        actual.as_ref().is_ok_and(|trial_subject| {
          let (ref decoded, ref consumed) = *trial_subject;
          decoded == original_deque && *consumed == wire.len()
        })
      })
  })
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn borrowed_heap_restores_priority_order() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let outcome = bincode::borrow_decode_from_slice::<BinaryHeap<u8>, _>(&[3, 3, 7, 5], bincode_config::standard());
  let drained = outcome.map(|(heap, consumed)| (heap.into_sorted_vec(), consumed));
  ensure_that(
    drained,
    "heap ordering is restored from all decoded elements",
    |observed| matches!(observed, Ok((sorted, 4)) if sorted == &[3, 5, 7]),
  )
  .map(drop)
  .map_err(Box::new)
}

#[test]
fn owned_strings_preserve_utf8_failure_offsets() -> Result<(), PredicateFailure<impl Debug>> {
  let outcome = bincode::decode_from_slice::<String, _>(&[2, b'a', 0xff], bincode_config::standard());
  ensure_that(outcome, "owned strings report the first invalid UTF-8 byte", |observed| {
    matches!(observed, Err(bincode_error::DecodeError::Utf8 { inner }) if inner.valid_up_to() == 1 && inner.error_len() == Some(1))
  }).map(drop)
}

#[test]
fn coordinate_pair_and_legacy_vectors_decode_through_native_apis() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard();
  let coordinates = CoordinatePair {
    horizontal: 5, vertical: 10
  };
  let encoded = bincode::encode_to_vec(&coordinates, config);
  let decoded = bincode::decode_from_slice::<CoordinatePair, _>(&[5, 10], config);
  let legacy = bincode_config::legacy();
  let wire = [4, 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, 4];
  let bytes = bincode::decode_from_slice::<Vec<u8>, _>(&wire, legacy);
  let owned_cows = bincode::decode_from_slice::<Vec<Cow<'static, u8>>, _>(&wire, legacy);
  ensure_that((encoded, decoded, bytes, owned_cows), "native codecs preserve coordinate order and the legacy vector layout", |observed| {
    let (ref encoding, ref point, ref packed, ref cows) = *observed;
    encoding.as_ref().is_ok_and(|wire_bytes| wire_bytes == &[5, 10])
      && point.as_ref().is_ok_and(|trial_subject| {
        let (ref restored, ref consumed) = *trial_subject;
        restored.horizontal == 5 && restored.vertical == 10 && *consumed == 2
      })
      && packed.as_ref().is_ok_and(|trial_subject| {
        let (ref restored, ref consumed) = *trial_subject;
        restored == &[1, 2, 3, 4] && *consumed == wire.len()
      })
      && cows.as_ref().is_ok_and(|trial_subject| {
        let (ref restored, ref consumed) = *trial_subject;
        matches!(restored.as_slice(), [Cow::Owned(1), Cow::Owned(2), Cow::Owned(3), Cow::Owned(4)]) && *consumed == wire.len()
      })
  })
  .map(drop)
  .map_err(Box::new)
}

roundtrip_cases! {
  roundtrip_vector => vec![1_u32, 2, 3, 4, 5];
  roundtrip_string => String::from("Hello world");
  roundtrip_boxed_integer => Box::new(5_u32);
  roundtrip_boxed_slice => Box::<[u32]>::from(vec![1, 2, 3, 4, 5]);
  roundtrip_owned_cow => Cow::<u32>::Owned(5);
  roundtrip_borrowed_cow => Cow::<u32>::Borrowed(&5);
  #[cfg(not(feature = "serde"))]
  roundtrip_rc_integer => Rc::new(5_u32);
  #[cfg(not(feature = "serde"))]
  roundtrip_rc_slice => Rc::<[u32]>::from(vec![1, 2, 3, 4, 5]);
  #[cfg(all(not(feature = "serde"), target_has_atomic = "ptr"))]
  roundtrip_arc_integer => Arc::new(5_u32);
  #[cfg(all(not(feature = "serde"), target_has_atomic = "ptr"))]
  roundtrip_arc_slice => Arc::<[u32]>::from(vec![1, 2, 3, 4, 5]);
  roundtrip_heap => BinaryHeap::from([1_u32, 2, 3, 4, 5]), |expected, restored| expected.iter().collect::<Vec<_>>() == restored.iter().collect::<Vec<_>>();
  roundtrip_tree_map => BTreeMap::from([(5_u32, -5_i32)]);
  roundtrip_tree_set => BTreeSet::from([5_u32]);
  roundtrip_deque => VecDeque::from([5_u32, 15]);
}

/// Use both a multiplication boundary and a representable over-budget length.
const LIMIT_WIRES: &[&[u8]] = &[
  #[cfg(target_pointer_width = "64")]
  &[253, 255, 255, 255, 255, 255, 255, 255, 255],
  #[cfg(target_pointer_width = "32")]
  &[252, 255, 255, 255, 255],
  &[252, 160, 134, 1, 0],
];

/// Retain the actual decoder outcome for each oversized collection length.
#[allow(
  clippy::single_call_fn,
  reason = "checks the shared wire limit behavior for every collection implementation"
)]
fn check_container_limits<T: bincode::Decode<()> + Debug>() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let config = bincode_config::standard().with_limit::<100_000>();
  let outcomes = LIMIT_WIRES
    .iter()
    .map(|wire| (*wire, bincode::decode_from_slice::<T, _>(wire, config)))
    .collect::<Vec<_>>();
  ensure_that(outcomes, "oversized collection lengths fail before allocating", |trials| {
    trials.iter().all(|trial_subject| {
      let (_, ref result) = *trial_subject;
      result.as_ref().is_err_and(|error| {
        matches!(*error, bincode_error::DecodeError::LimitExceeded)
          || (cfg!(target_pointer_width = "32") && matches!(*error, bincode_error::DecodeError::OutsideUsizeRange(_)))
      })
    })
  })
  .map(drop)
  .map_err(Box::new)
}

/// Register the collection-specific decoders exercised by the limit contract.
macro_rules! container_limit_tests {
  ($($(#[$availability:meta])* $test:ident => $collection:ty;)+) => {
    $(
      $(#[$availability])*
      #[test]
      fn $test() -> Result<(), Box<PredicateFailure<impl Debug>>> {
        check_container_limits::<$collection>()
      }
    )+
  };
}

container_limit_tests! {
  heap_rejects_oversized_lengths => BinaryHeap<i32>;
  tree_map_rejects_oversized_lengths => BTreeMap<i32, i32>;
  tree_set_rejects_oversized_lengths => BTreeSet<i32>;
  deque_rejects_oversized_lengths => VecDeque<i32>;
  vec_rejects_oversized_lengths => Vec<i32>;
  string_rejects_oversized_lengths => String;
  #[cfg(feature = "std")]
  hash_map_rejects_oversized_lengths => collections::HashMap<i32, i32>;
  #[cfg(feature = "std")]
  hash_set_rejects_oversized_lengths => collections::HashSet<i32>;
}

#[cfg(target_has_atomic = "ptr")]
#[test]
fn arc_string_roundtrips_through_the_borrow_decode_entrypoint() -> Result<(), Box<PredicateFailure<impl Debug>>> {
  let input: Arc<str> = Arc::from("Example String");
  let mut output = [0; 100];
  let config = bincode_config::standard();
  let written = bincode::encode_into_slice(Arc::clone(&input), &mut output, config);
  let decoded = written
    .as_ref()
    .ok()
    .and_then(|count| output.get(..*count))
    .map(|wire| bincode::borrow_decode_from_slice::<Arc<str>, _>(wire, config));
  ensure_that((input, written, decoded), "borrow decoding an Arc preserves its string and consumed length", |trial_subject| {
    let (ref original, ref length, ref outcome) = *trial_subject;
    let Ok(written_count) = *length else { return false };
    let Some(Ok((ref restored, consumed))) = *outcome else { return false };
    original == restored && written_count == consumed
  })
  .map(drop)
  .map_err(Box::new)
}
