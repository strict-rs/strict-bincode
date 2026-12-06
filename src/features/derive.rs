//! Derive macros exposed by the native codec API.

#[cfg_attr(docsrs, doc(cfg(feature = "derive")))]
pub use bincode_derive::BorrowDecode;
#[cfg_attr(docsrs, doc(cfg(feature = "derive")))]
pub use bincode_derive::Decode;
#[cfg_attr(docsrs, doc(cfg(feature = "derive")))]
pub use bincode_derive::Encode;
