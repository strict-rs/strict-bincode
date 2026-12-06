// Credits to Sway in the Rust Programming Language

use core::fmt::Debug;

use rand::RngExt;
use serde::Deserialize;
use serde::Serialize;

#[test]
fn test() -> Result<(), Box<strict_test_support::PredicateFailure<impl Debug>>> {
  let mut rng = rand::rng();
  (0..1000).try_for_each(|_| crate::test_same(random(&mut rng)).map(drop))
}

#[allow(
  clippy::single_call_fn,
  reason = "owns the compatibility fixture's distribution between success and error responses"
)]
fn random(rng: &mut impl RngExt) -> FTXresponse<Trade> {
  if rng.random_bool(0.5) {
    FTXresponse::Result(FTXresponseSuccess {
      result: Trade::random(rng), success: rng.random_bool(0.5)
    })
  } else {
    FTXresponse::Error(FTXresponseFailure {
      success: rng.random_bool(0.5), error: crate::gen_string(rng)
    })
  }
}

#[derive(bincode::Encode, bincode::Decode, Serialize, Deserialize, Debug, PartialEq, Eq)]
enum FTXresponse<T> {
  Result(FTXresponseSuccess<T>),
  Error(FTXresponseFailure),
}

#[derive(bincode::Encode, bincode::Decode, serde::Serialize, serde::Deserialize, Debug, PartialEq, Eq)]
struct FTXresponseSuccess<T> {
  success: bool,
  result:  T,
}

#[derive(bincode::Encode, bincode::Decode, Serialize, Deserialize, Debug, PartialEq, Eq)]
struct FTXresponseFailure {
  success: bool,
  error:   String,
}

#[derive(bincode::Encode, bincode::Decode, Serialize, Deserialize, Debug, PartialEq, Eq)]
enum TradeSide {
  Buy,
  Sell,
}

#[derive(bincode::Encode, bincode::Decode, Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
struct Trade {
  id:          u64,
  liquidation: bool,
  price:       f64,
  side:        TradeSide,
  size:        f64,
  time:        String,
}

impl Trade {
  #[allow(
    clippy::single_call_fn,
    reason = "owns the randomized trade payload separately from the response envelope"
  )]
  fn random(rng: &mut impl RngExt) -> Self {
    Self {
      id:          rng.random(),
      liquidation: rng.random_bool(0.5),
      price:       rng.random(),
      side:        if rng.random_bool(0.5) {
        TradeSide::Buy
      } else {
        TradeSide::Sell
      },
      size:        rng.random(),
      time:        crate::gen_string(rng),
    }
  }
}
