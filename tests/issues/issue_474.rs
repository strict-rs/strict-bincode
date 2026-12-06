#![cfg(all(feature = "serde", feature = "std"))]

extern crate std;

use core::fmt::Debug;
use std::collections::HashMap;
use std::prelude::rust_2021::*;

use bincode::config as bincode_config;
use bincode::error::DecodeError;
use bincode::error::EncodeError;
use bincode::serde as bincode_serde;
use chrono::DateTime;
use chrono::Utc;
use serde::de::DeserializeOwned;
use uuid::Uuid;

#[derive(serde_derive::Serialize, serde_derive::Deserialize, PartialEq, Eq, Debug)]
struct MyStruct {
  name: String,
}

#[derive(serde_derive::Serialize, serde_derive::Deserialize, PartialEq, Eq, Debug)]
struct CustomerTest {
  pub id:            Option<Uuid>,
  pub email_address: Option<String>,
  pub is_active:     Option<bool>,
  pub date_stamp:    Option<DateTime<Utc>>,
}

#[test]
fn serde_cache_roundtrips_structures_with_optional_fields() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let simple = MyStruct {
    name: "Test Value".into()
  };
  let cache_id = Uuid::nil();
  let mut cache = MemCache::default();

  let simple_result = cache.roundtrip(cache_id, simple);

  let customer = CustomerTest {
    id:            Some(Uuid::nil()),
    email_address: Some("foo@bar".into()),
    is_active:     None,
    date_stamp:    Some(DateTime::UNIX_EPOCH),
  };

  let replaced = cache.roundtrip(cache_id, customer);
  strict_test_support::ensure_that(
    (simple_result, replaced),
    "the Serde cache preserves both payloads across replacement",
    |trial_subject| {
      let (ref original_result, ref replacement_result) = *trial_subject;
      preserves_payload(original_result) && preserves_payload(replacement_result)
    },
  )
  .map(drop)
  .map_err(Box::new)
}

type CacheRoundtrip<T> = (T, Result<(), EncodeError>, Option<Result<T, DecodeError>>);

fn preserves_payload<T: PartialEq>(trial: &CacheRoundtrip<T>) -> bool {
  matches!(*trial, (ref original, Ok(()), Some(Ok(ref restored))) if restored == original)
}

#[derive(Default)]
struct MemCache {
  cache: HashMap<Uuid, Vec<u8>>,
}

impl MemCache {
  fn roundtrip<T>(&mut self, key: Uuid, payload: T) -> CacheRoundtrip<T>
  where
    T: Send + Sync + serde::Serialize + DeserializeOwned,
  {
    let stored = self.set_data(key, &payload);
    let loaded = stored.is_ok().then(|| self.get_data(key));
    (payload, stored, loaded)
  }

  fn set_data<T>(&mut self, key: Uuid, payload: &T) -> Result<(), EncodeError>
  where
    T: Send + Sync + serde::Serialize,
  {
    let config = bincode_config::standard();

    let encoded = bincode_serde::encode_to_vec(payload, config)?;
    drop(self.cache.insert(key, encoded));
    Ok(())
  }

  fn get_data<T>(&self, key: Uuid) -> Result<T, DecodeError>
  where
    T: Send + Sync + DeserializeOwned,
  {
    let config = bincode_config::standard();
    let wire = self.cache.get(&key).ok_or(DecodeError::Other("cache entry is missing"))?;
    let (decoded, _len): (T, usize) = bincode_serde::decode_from_slice(wire, config)?;
    Ok(decoded)
  }
}
