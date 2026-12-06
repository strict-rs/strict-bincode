#![no_main]

use bincode::Options;
use bincode_fuzz::CompatibilityPayload;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
  let config = bincode::config::legacy().with_limit::<1024>();

  // v1-compatible API (Options::deserialize uses serde internally)
  let compat_result: Result<CompatibilityPayload, _> = config.deserialize(data);
  // Native API (decode_from_slice uses bincode::Decode)
  let native_result: Result<(CompatibilityPayload, _), _> = bincode::decode_from_slice(data, config);

  match (&compat_result, &native_result) {
    // Either hitting the limit is fine
    (Err(bincode::error::DecodeError::LimitExceeded), _) | (_, Err(bincode::error::DecodeError::LimitExceeded)) => {}
    // Both succeed — values must match
    (Ok(compat_val), Ok((native_val, _))) if compat_val != native_val => {
      println!("Bytes:        {:?}", data);
      println!("v1-compatible: {:?}", compat_val);
      println!("native:        {:?}", native_val);
      panic!("v1-compatible and native APIs decoded different values");
    }
    // One succeeds, one fails — mismatch
    (Ok(_), Err(_)) | (Err(_), Ok(_)) => {
      println!("Bytes:        {:?}", data);
      println!("v1-compatible: {:?}", compat_result);
      println!("native:        {:?}", native_result);
      panic!("one API succeeded while the other failed");
    }
    // Both succeed with equal values, or both fail — fine
    _ => {}
  }
});
