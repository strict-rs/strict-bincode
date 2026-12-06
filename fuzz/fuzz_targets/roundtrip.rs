#![no_main]

use bincode_fuzz::RoundtripPayload;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
  let config = bincode::config::standard().with_limit::<1024>();
  let result: Result<(RoundtripPayload, _), _> = bincode::decode_from_slice(data, config);

  if let Ok((before, _)) = result {
    let encoded = bincode::encode_to_vec(&before, config).expect("round trip");
    let (after, _) = bincode::decode_from_slice(&encoded, config).unwrap();
    assert_eq!(before, after);
  }
});
