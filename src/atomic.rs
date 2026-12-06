//! Native codecs for atomics supported by the target.

use core::sync::atomic::Ordering;

use crate::de::Decode;
use crate::de::Decoder;
use crate::enc::Encode;
use crate::enc::Encoder;
use crate::error::DecodeError;
use crate::error::EncodeError;
use crate::impl_borrow_decode;

/// Encode the atomic's loaded primitive and decode a fresh atomic from that primitive.
macro_rules! atomic_codecs {
  ($($width:literal => $($atomic:ident),+);+ $(;)?) => {
    $($(
      #[cfg(target_has_atomic = $width)]
      impl Encode for core::sync::atomic::$atomic {
        fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
          self.load(Ordering::SeqCst).encode(encoder)
        }
      }

      #[cfg(target_has_atomic = $width)]
      impl<Context> Decode<Context> for core::sync::atomic::$atomic {
        fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
          Decode::decode(decoder).map(Self::new)
        }
      }

      #[cfg(target_has_atomic = $width)]
      impl_borrow_decode!(core::sync::atomic::$atomic);
    )+)+
  };
}

atomic_codecs! {
  "8" => AtomicBool, AtomicI8, AtomicU8;
  "16" => AtomicI16, AtomicU16;
  "32" => AtomicI32, AtomicU32;
  "64" => AtomicI64, AtomicU64;
  "ptr" => AtomicIsize, AtomicUsize;
}
