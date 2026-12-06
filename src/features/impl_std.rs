//! Standard library data types and I/O entry points.

use core::time::Duration;
use std::boxed::Box;
use std::collections::HashMap;
use std::collections::HashSet;
use std::ffi::CStr;
use std::ffi::CString;
use std::hash::BuildHasher;
use std::hash::Hash;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::net::IpAddr;
use std::net::Ipv4Addr;
use std::net::Ipv6Addr;
use std::net::SocketAddr;
use std::net::SocketAddrV4;
use std::net::SocketAddrV6;
use std::path::Path;
use std::path::PathBuf;
use std::string::String;
use std::time::SystemTime;
use std::vec::Vec;

use super::impl_alloc::decode_map;
use crate::config::Config;
use crate::de::BorrowDecode;
use crate::de::BorrowDecoder;
use crate::de::Decode;
use crate::de::Decoder;
use crate::de::DecoderImpl;
use crate::de::decode_binary_variant;
use crate::de::decode_collection;
use crate::de::read::IoReader;
use crate::de::read::Reader;
use crate::enc::Encode;
use crate::enc::Encoder;
use crate::enc::EncoderImpl;
use crate::enc::write::IoWriter;
use crate::enc::write::Writer as _;
use crate::error::DecodeError;
use crate::error::EncodeError;
use crate::impl_borrow_decode;

/// Decode type `D` from the given reader with the given `Config`. The reader can be any type that
/// implements `std::io::Read`, e.g. `std::fs::File`.
///
/// See the [config] module for more information about config options.
///
/// # Errors
/// Returns the first I/O, byte limit, or decoding error.
///
/// [config]: config/index.html
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn decode_from_std_read<D: Decode<()>, C: Config, R: Read>(src: &mut R, config: C) -> Result<D, DecodeError> {
  decode_from_std_read_with_context(src, config, ())
}

/// Decode type `D` from the given reader with the given `Config` and `Context`. The reader can be
/// any type that implements `std::io::Read`, e.g. `std::fs::File`.
///
/// See the [config] module for more information about config options.
///
/// # Errors
/// Returns the first I/O, byte limit, or contextual decoding error.
///
/// [config]: config/index.html
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
#[allow(
  clippy::single_call_fn,
  reason = "public entry point that passes caller state to standard I/O decoding"
)]
pub fn decode_from_std_read_with_context<Context, D: Decode<Context>, C: Config, R: Read>(
  src: &mut R,
  config: C,
  context: Context,
) -> Result<D, DecodeError> {
  let reader = IoReader::new(src);
  let mut decoder = DecoderImpl::<_, C, Context>::new(reader, config, context);
  D::decode(&mut decoder)
}

impl<R> Reader for BufReader<R>
where
  R: Read,
{
  fn read(&mut self, bytes: &mut [u8]) -> Result<(), DecodeError> {
    self.read_exact(bytes).map_err(|inner| DecodeError::Io {
      inner,
      additional: bytes.len(),
    })
  }

  #[inline]
  fn peek_read(&mut self, n: usize) -> Option<&[u8]> {
    self.buffer().get(..n)
  }

  #[inline]
  fn consume(&mut self, n: usize) {
    BufRead::consume(self, n);
  }
}

/// Encode the given value into any type that implements `std::io::Write`, e.g. `std::fs::File`,
/// with the given `Config`. See the [config] module for more information.
/// Returns the amount of bytes written.
///
/// # Errors
/// Returns the first encoding or I/O error.
///
/// [config]: config/index.html
#[cfg_attr(docsrs, doc(cfg(feature = "std")))]
pub fn encode_into_std_write<E: Encode, C: Config, W: Write>(payload: E, dst: &mut W, config: C) -> Result<usize, EncodeError> {
  let writer = IoWriter::new(dst);
  let mut encoder = EncoderImpl::<_, C>::new(writer, config);
  payload.encode(&mut encoder)?;
  Ok(encoder.into_writer().bytes_written())
}

impl Encode for &CStr {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.to_bytes().encode(encoder)
  }
}

impl Encode for CString {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_bytes().encode(encoder)
  }
}

impl<Context> Decode<Context> for CString {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let vec = Vec::decode(decoder)?;
    Self::new(vec).map_err(|inner| DecodeError::CStringNulError {
      position: inner.nul_position()
    })
  }
}
impl_borrow_decode!(CString);

impl Encode for SystemTime {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    let duration = self
      .duration_since(Self::UNIX_EPOCH)
      .map_err(|inner| EncodeError::InvalidSystemTime {
        inner,
        time: Box::new(*self),
      })?;
    duration.encode(encoder)
  }
}

impl<Context> Decode<Context> for SystemTime {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let duration = Duration::decode(decoder)?;
    Self::UNIX_EPOCH.checked_add(duration).ok_or(DecodeError::InvalidSystemTime {
      duration,
    })
  }
}
impl_borrow_decode!(SystemTime);

impl Encode for &'_ Path {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.to_str().ok_or(EncodeError::InvalidPathCharacters)?.encode(encoder)
  }
}

impl<'de, Context> BorrowDecode<'de, Context> for &'de Path {
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let str = <&'de str>::borrow_decode(decoder)?;
    Ok(Path::new(str))
  }
}

impl Encode for PathBuf {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    self.as_path().encode(encoder)
  }
}

impl<Context> Decode<Context> for PathBuf {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let string = String::decode(decoder)?;
    Ok(string.into())
  }
}
impl_borrow_decode!(PathBuf);

/// Write the zero or one tag followed by the selected address payload.
fn encode_address_variant<E: Encoder>(encoder: &mut E, tag: u32, address: &impl Encode) -> Result<(), EncodeError> {
  tag.encode(encoder)?;
  address.encode(encoder)
}

/// Supply the two address families' native tags without changing either payload codec.
macro_rules! encode_address_families {
  ($($address:ty),+ $(,)?) => {
    $(
      impl Encode for $address {
        fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
          match self {
            &Self::V4(ref address) => encode_address_variant(encoder, 0, address),
            &Self::V6(ref address) => encode_address_variant(encoder, 1, address),
          }
        }
      }
    )+
  };
}

encode_address_families!(IpAddr, SocketAddr);

impl<Context> Decode<Context> for IpAddr {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_binary_variant(decoder, |source| Ipv4Addr::decode(source).map(Self::V4), |source| Ipv6Addr::decode(source).map(Self::V6))
  }
}
impl_borrow_decode!(IpAddr);

/// Read raw address octets. These use the address codec's existing reader accounting.
fn decode_address<const N: usize, A: From<[u8; N]>, D: Decoder>(decoder: &mut D) -> Result<A, DecodeError> {
  let mut octets = [0; N];
  decoder.reader().read(&mut octets)?;
  Ok(A::from(octets))
}

impl Encode for Ipv4Addr {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    encoder.writer().write(&self.octets())
  }
}

impl<Context> Decode<Context> for Ipv4Addr {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_address::<4, Self, D>(decoder)
  }
}
impl_borrow_decode!(Ipv4Addr);

impl Encode for Ipv6Addr {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    encoder.writer().write(&self.octets())
  }
}

impl<Context> Decode<Context> for Ipv6Addr {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_address::<16, Self, D>(decoder)
  }
}
impl_borrow_decode!(Ipv6Addr);

impl<Context> Decode<Context> for SocketAddr {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_binary_variant(decoder, |source| SocketAddrV4::decode(source).map(Self::V4), |source| SocketAddrV6::decode(source).map(Self::V6))
  }
}
impl_borrow_decode!(SocketAddr);

impl Encode for SocketAddrV4 {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    (self.ip(), self.port()).encode(encoder)
  }
}

impl<Context> Decode<Context> for SocketAddrV4 {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let (ip, port) = <(Ipv4Addr, u16)>::decode(decoder)?;
    Ok(Self::new(ip, port))
  }
}
impl_borrow_decode!(SocketAddrV4);

impl Encode for SocketAddrV6 {
  fn encode<E: Encoder>(&self, encoder: &mut E) -> Result<(), EncodeError> {
    (self.ip(), self.port()).encode(encoder)
  }
}

impl<Context> Decode<Context> for SocketAddrV6 {
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    let (ip, port) = <(Ipv6Addr, u16)>::decode(decoder)?;
    Ok(Self::new(ip, port, 0, 0))
  }
}
impl_borrow_decode!(SocketAddrV6);

encode_iterable_collection!(impl<K, V, S> for HashMap<K, V, S> where K: Encode, V: Encode);

impl<Context, K, V, S> Decode<Context> for HashMap<K, V, S>
where
  K: Decode<Context> + Eq + Hash,
  V: Decode<Context>,
  S: BuildHasher + Default,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_map(decoder, |len| Self::with_capacity_and_hasher(len, S::default()), <(K, V)>::decode, Self::insert)
  }
}
impl<'de, K, V, S, Context> BorrowDecode<'de, Context> for HashMap<K, V, S>
where
  K: BorrowDecode<'de, Context> + Eq + Hash,
  V: BorrowDecode<'de, Context>,
  S: BuildHasher + Default,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_map(decoder, |len| Self::with_capacity_and_hasher(len, S::default()), <(K, V)>::borrow_decode, Self::insert)
  }
}

impl<Context, T, S> Decode<Context> for HashSet<T, S>
where
  T: Decode<Context> + Eq + Hash,
  S: BuildHasher + Default,
{
  fn decode<D: Decoder<Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_collection(decoder, |len| Self::with_capacity_and_hasher(len, S::default()), T::decode, Self::insert)
  }
}

impl<'de, T, S, Context> BorrowDecode<'de, Context> for HashSet<T, S>
where
  T: BorrowDecode<'de, Context> + Eq + Hash,
  S: BuildHasher + Default,
{
  fn borrow_decode<D: BorrowDecoder<'de, Context = Context>>(decoder: &mut D) -> Result<Self, DecodeError> {
    decode_collection(decoder, |len| Self::with_capacity_and_hasher(len, S::default()), T::borrow_decode, Self::insert)
  }
}

encode_iterable_collection!(impl<T, S> for HashSet<T, S> where T: Encode);
