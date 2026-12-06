//! Native tuple codecs write and read fields in declaration order.

use crate::de::BorrowDecode;
use crate::de::BorrowDecoder;
use crate::de::Decode;
use crate::de::Decoder;
use crate::enc::Encode;
use crate::enc::Encoder;
use crate::error::DecodeError;
use crate::error::EncodeError;

/// Implement all codec directions for one tuple arity.
macro_rules! tuple_codecs {
  ($($field:ident : $index:tt),+) => {
    impl<$($field: Encode),+> Encode for ($($field,)+) {
      fn encode<Enc: Encoder>(&self, encoder: &mut Enc) -> Result<(), EncodeError> {
        $(self.$index.encode(encoder)?;)+
        Ok(())
      }
    }

    impl<Context, $($field: Decode<Context>),+> Decode<Context> for ($($field,)+) {
      fn decode<Dec: Decoder<Context = Context>>(decoder: &mut Dec) -> Result<Self, DecodeError> {
        Ok(($($field::decode(decoder)?,)+))
      }
    }

    impl<'de, Context, $($field: BorrowDecode<'de, Context>),+> BorrowDecode<'de, Context> for ($($field,)+) {
      fn borrow_decode<Dec: BorrowDecoder<'de, Context = Context>>(decoder: &mut Dec) -> Result<Self, DecodeError> {
        Ok(($($field::borrow_decode(decoder)?,)+))
      }
    }
  };
}

/// Implement each nonempty prefix of the supported field list.
macro_rules! tuple_prefixes {
  (($($prefix:tt)*); $next:ident : $index:tt $(, $suffix:ident : $suffix_index:tt)*) => {
    tuple_codecs!($($prefix)* $next: $index);
    tuple_prefixes!(($($prefix)* $next: $index,); $($suffix: $suffix_index),*);
  };
  (($($prefix:tt)*);) => {};
}

tuple_prefixes!((); A:0, B:1, C:2, D:3, E:4, F:5, G:6, H:7, I:8, J:9, K:10, L:11, M:12, N:13, O:14, P:15);
