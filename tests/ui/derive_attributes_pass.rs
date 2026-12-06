use bincode as codec;
use strict_test_support::ensure_that;

#[derive(codec::Decode, Debug)]
#[bincode(crate = "codec")]
struct Packet {
  sequence: u16,
}

fn main() -> Result<(), Box<strict_test_support::PredicateFailure<impl core::fmt::Debug>>> {
  let outcome = codec::decode_from_slice::<Packet, _>(&[251, 44, 1], codec::config::standard());
  ensure_that(outcome, "the explicit crate path resolves in generated code", |decoded| {
    matches!(decoded, Ok((Packet { sequence: 300 }, 3)))
  })
  .map(drop)
  .map_err(Box::new)
}
