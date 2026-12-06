//! The config module is used to change the behavior of bincode's encoding and decoding logic.
//!
//! *Important* make sure you use the same config for encoding and decoding, or else bincode will
//! not work properly.
//!
//! To use a config, first create a type of [Configuration]. This type will implement trait [Config]
//! for use with bincode.
//!
//! ```
//! let config = bincode::config::standard()
//!   // pick one of:
//!   .with_big_endian()
//!   .with_little_endian()
//!   // pick one of:
//!   .with_variable_int_encoding()
//!   .with_fixed_int_encoding();
//! ```
//!
//! See [Configuration] for more information on the configuration options.

use core::marker::PhantomData;

pub(crate) use self::internal::*;

/// The Configuration struct is used to build bincode configurations. The [Config] trait is
/// implemented by this struct when a valid configuration has been constructed.
///
/// The following methods are mutually exclusive and will overwrite each other. The last call to one
/// of these methods determines the behavior of the configuration:
///
/// - [`with_little_endian`](Self::with_little_endian) and
///   [`with_big_endian`](Self::with_big_endian)
/// - [`with_fixed_int_encoding`](Self::with_fixed_int_encoding) and
///   [`with_variable_int_encoding`](Self::with_variable_int_encoding)
#[derive(Copy, Clone, Debug)]
pub struct Configuration<E = LittleEndian, I = Varint, L = NoLimit, T = AllowTrailing> {
  /// Type-level byte order.
  _e: PhantomData<E>,
  /// Type-level integer representation.
  _i: PhantomData<I>,
  /// Type-level byte budget.
  _l: PhantomData<L>,
  /// Type-level trailing-input policy.
  _t: PhantomData<T>,
}

// When adding more features to configuration, follow these steps:
// - Create 2 or more structs that can be used as a type (e.g. Limit and NoLimit)
// - Add an `Internal...Config` to the `internal` module
// - Make sure `Config` and `impl<T> Config for T` extend from this new trait
// - Add a generic to `Configuration`
// - Add this generic to `impl<...> Default for Configuration<...>`
// - Add this generic to `const fn generate<...>()`
// - Add this generic to _every_ function in `Configuration`
// - Add your new methods

/// The standard bincode configuration. By default this will be:
/// - Little endian
/// - Variable int encoding
#[must_use]
#[allow(
  clippy::single_call_fn,
  reason = "public constructor for Bincode's standard wire format"
)]
pub const fn standard() -> Configuration {
  generate()
}

/// Creates the "legacy" default config. This is the default config that was present in bincode 1.0
/// - Little endian
/// - Fixed int length encoding
#[must_use]
pub const fn legacy() -> Configuration<LittleEndian, Fixint, NoLimit> {
  generate()
}

impl<E, I, L, T> Default for Configuration<E, I, L, T> {
  fn default() -> Self {
    generate()
  }
}

/// Construct the marker fields for an initial configuration.
const fn generate<E, I, L, T>() -> Configuration<E, I, L, T> {
  Configuration {
    _e: PhantomData, _i: PhantomData, _l: PhantomData, _t: PhantomData
  }
}

/// Generate a type-state transition that replaces exactly one configuration marker.
macro_rules! configuration_axes {
  ($($(#[$doc:meta])* $method:ident<$replacement:ident> => [$($axis:ident),+], $changed:ident; $($retained:ident => $binding:ident),+;)+) => {
    $(
      $(#[$doc])*
      const fn $method<$replacement>(self) -> Configuration<$($axis),+> {
        let Self { $($retained: $binding),+, .. } = self;
        Configuration { $changed: PhantomData, $($retained: $binding),+ }
      }
    )+
  };
}

impl<E, I, L, T> Configuration<E, I, L, T> {
  configuration_axes! {
    /// Replace the byte order while retaining the other settings.
    with_endianness<New> => [New, I, L, T], _e; _i => representation, _l => limit, _t => trailing;
    /// Replace the integer representation while retaining the other settings.
    with_integer_encoding<New> => [E, New, L, T], _i; _e => endianness, _l => limit, _t => trailing;
    /// Replace the byte budget while retaining the other settings.
    with_byte_limit<New> => [E, I, New, T], _l; _e => endianness, _i => representation, _t => trailing;
    /// Replace the trailing-input policy while retaining the other settings.
    with_trailing_policy<New> => [E, I, L, New], _t; _e => endianness, _i => representation, _l => limit;
  }

  /// Makes bincode encode all integer types in big endian.
  #[must_use]
  pub const fn with_big_endian(self) -> Configuration<BigEndian, I, L, T> {
    self.with_endianness()
  }

  /// Makes bincode encode all integer types in little endian.
  #[must_use]
  pub const fn with_little_endian(self) -> Configuration<LittleEndian, I, L, T> {
    self.with_endianness()
  }

  /// Makes bincode encode all integer types in the native endian of the target platform.
  #[must_use]
  pub const fn with_native_endian(self) -> Configuration<NativeEndian, I, L, T> {
    self.with_endianness()
  }

  /// Makes bincode encode all integer types with a variable integer encoding.
  ///
  /// Encoding an unsigned integer v (of any type excepting u8) works as follows:
  ///
  /// 1. If `u < 251`, encode it as a single byte with that value.
  /// 2. If `251 <= u < 2**16`, encode it as a literal byte 251, followed by a u16 with value `u`.
  /// 3. If `2**16 <= u < 2**32`, encode it as a literal byte 252, followed by a u32 with value `u`.
  /// 4. If `2**32 <= u < 2**64`, encode it as a literal byte 253, followed by a u64 with value `u`.
  /// 5. If `2**64 <= u < 2**128`, encode it as a literal byte 254, followed by a u128 with value
  ///    `u`.
  ///
  /// Then, for signed integers, we first convert to unsigned using the zigzag algorithm,
  /// and then encode them as we do for unsigned integers generally. The reason we use this
  /// algorithm is that it encodes those values which are close to zero in less bytes; the
  /// obvious algorithm, where we encode the cast values, gives a very large encoding for all
  /// negative values.
  ///
  /// The zigzag algorithm is defined as follows:
  ///
  /// ```rust
  /// # type Signed = i32;
  /// # type Unsigned = u32;
  /// fn zigzag(v: Signed) -> Unsigned {
  ///   match v {
  ///     0 => 0,
  ///     // To avoid the edge case of Signed::min_value()
  ///     // !n is equal to `-n - 1`, so this is:
  ///     // !n * 2 + 1 = 2(-n - 1) + 1 = -2n - 2 + 1 = -2n - 1
  ///     v if v < 0 => !(v as Unsigned) * 2 - 1,
  ///     v if v > 0 => (v as Unsigned) * 2,
  /// #       _ => unreachable!()
  ///   }
  /// }
  /// ```
  ///
  /// And works such that:
  ///
  /// ```rust
  /// # let zigzag = |n: i64| -> u64 {
  /// #     match n {
  /// #         0 => 0,
  /// #         v if v < 0 => !(v as u64) * 2 + 1,
  /// #         v if v > 0 => (v as u64) * 2,
  /// #         _ => unreachable!(),
  /// #     }
  /// # };
  /// assert_eq!(zigzag(0), 0);
  /// assert_eq!(zigzag(-1), 1);
  /// assert_eq!(zigzag(1), 2);
  /// assert_eq!(zigzag(-2), 3);
  /// assert_eq!(zigzag(2), 4);
  /// // etc
  /// assert_eq!(zigzag(i64::min_value()), u64::max_value());
  /// ```
  ///
  /// Note that u256 and the like are unsupported by this format; if and when they are added to the
  /// language, they may be supported via the extension point given by the 255 byte.
  #[must_use]
  pub const fn with_variable_int_encoding(self) -> Configuration<E, Varint, L, T> {
    self.with_integer_encoding()
  }

  /// Fixed-size integer encoding.
  ///
  /// * Fixed size integers are encoded directly
  /// * Enum discriminants are encoded as u32
  /// * Lengths and usize are encoded as u64
  #[must_use]
  pub const fn with_fixed_int_encoding(self) -> Configuration<E, Fixint, L, T> {
    self.with_integer_encoding()
  }

  /// Sets the byte limit to `limit`.
  #[must_use]
  pub const fn with_limit<const N: usize>(self) -> Configuration<E, I, Limit<N>, T> {
    self.with_byte_limit()
  }

  /// Clear the byte limit.
  #[must_use]
  pub const fn with_no_limit(self) -> Configuration<E, I, NoLimit, T> {
    self.with_byte_limit()
  }

  /// Reject trailing bytes when deserializing from a slice.
  ///
  /// When this is set, slice-based deserialization via the [`Options`] trait
  /// will return an error if not all bytes in the slice were consumed.
  ///
  /// [`Options`]: crate::Options
  #[must_use]
  pub const fn reject_trailing_bytes(self) -> Configuration<E, I, L, RejectTrailing> {
    self.with_trailing_policy()
  }

  /// Allow trailing bytes when deserializing from a slice.
  ///
  /// When this is set, slice-based deserialization via the [`Options`] trait
  /// will silently ignore any bytes remaining after deserialization.
  ///
  /// [`Options`]: crate::Options
  #[must_use]
  pub const fn allow_trailing_bytes(self) -> Configuration<E, I, L, AllowTrailing> {
    self.with_trailing_policy()
  }
}

/// Indicates a type is valid for controlling the bincode configuration
pub trait Config: InternalEndianConfig + InternalIntEncodingConfig + InternalLimitConfig + InternalTrailingConfig + Copy + Clone {
  /// This configuration's Endianness
  fn endianness(&self) -> Endianness;

  /// This configuration's Integer Encoding
  fn int_encoding(&self) -> IntEncoding;

  /// This configuration's byte limit, or `None` if no limit is configured
  fn limit(&self) -> Option<usize>;

  /// Whether this configuration rejects trailing bytes in slice deserialization
  fn reject_trailing(&self) -> bool;
}

impl<C> Config for C
where
  C: InternalEndianConfig + InternalIntEncodingConfig + InternalLimitConfig + InternalTrailingConfig + Copy + Clone,
{
  fn endianness(&self) -> Endianness {
    <C as InternalEndianConfig>::ENDIAN
  }

  fn int_encoding(&self) -> IntEncoding {
    <C as InternalIntEncodingConfig>::INT_ENCODING
  }

  fn limit(&self) -> Option<usize> {
    <C as InternalLimitConfig>::LIMIT
  }

  fn reject_trailing(&self) -> bool {
    <C as InternalTrailingConfig>::TRAILING_REJECT
  }
}

/// Encodes all integer types in big endian.
#[derive(Copy, Clone, Debug)]
pub struct BigEndian;

impl InternalEndianConfig for BigEndian {
  const ENDIAN: Endianness = Endianness::Big;
}

/// Encodes all integer types in little endian.
#[derive(Copy, Clone, Debug)]
pub struct LittleEndian;

impl InternalEndianConfig for LittleEndian {
  const ENDIAN: Endianness = Endianness::Little;
}

/// Encodes all integer types in the native endian of the target platform.
#[derive(Copy, Clone, Debug)]
pub struct NativeEndian;

impl InternalEndianConfig for NativeEndian {
  const ENDIAN: Endianness = if cfg!(target_endian = "big") {
    Endianness::Big
  } else {
    Endianness::Little
  };
}

/// Use fixed-size integer encoding.
#[derive(Copy, Clone, Debug)]
pub struct Fixint;

impl InternalIntEncodingConfig for Fixint {
  const INT_ENCODING: IntEncoding = IntEncoding::Fixed;
}

/// Use variable integer encoding.
#[derive(Copy, Clone, Debug)]
pub struct Varint;

impl InternalIntEncodingConfig for Varint {
  const INT_ENCODING: IntEncoding = IntEncoding::Variable;
}

/// Sets an unlimited byte limit.
#[derive(Copy, Clone, Debug)]
pub struct NoLimit;
impl InternalLimitConfig for NoLimit {
  const LIMIT: Option<usize> = None;
}

/// Sets the byte limit to N.
#[derive(Copy, Clone, Debug)]
pub struct Limit<const N: usize>;
impl<const N: usize> InternalLimitConfig for Limit<N> {
  const LIMIT: Option<usize> = Some(N);
}

/// Allows trailing bytes after deserialization from a slice.
#[derive(Copy, Clone, Debug)]
pub struct AllowTrailing;
impl InternalTrailingConfig for AllowTrailing {
  const TRAILING_REJECT: bool = false;
}

/// Rejects trailing bytes after deserialization from a slice.
#[derive(Copy, Clone, Debug)]
pub struct RejectTrailing;
impl InternalTrailingConfig for RejectTrailing {
  const TRAILING_REJECT: bool = true;
}

/// Endianness of a `Configuration`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Endianness {
  /// Little Endian encoding, see `LittleEndian`.
  Little,
  /// Big Endian encoding, see `BigEndian`.
  Big,
}

/// Integer Encoding of a `Configuration`.
#[derive(Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum IntEncoding {
  /// Fixed Integer Encoding, see `Fixint`.
  Fixed,
  /// Variable Integer Encoding, see `Varint`.
  Variable,
}

/// Internal traits that resolve configuration markers into code-generation constants.
mod internal {
  use super::Configuration;
  use super::Endianness;
  use super::IntEncoding;

  /// Resolve the byte order marker.
  pub trait InternalEndianConfig {
    /// Byte order of multibyte data.
    const ENDIAN: Endianness;
  }

  impl<E: InternalEndianConfig, I, L, T> InternalEndianConfig for Configuration<E, I, L, T> {
    const ENDIAN: Endianness = E::ENDIAN;
  }

  /// Resolve the integer representation marker.
  pub trait InternalIntEncodingConfig {
    /// Representation of integer payloads.
    const INT_ENCODING: IntEncoding;
  }

  impl<E, I: InternalIntEncodingConfig, L, T> InternalIntEncodingConfig for Configuration<E, I, L, T> {
    const INT_ENCODING: IntEncoding = I::INT_ENCODING;
  }

  /// Resolve the byte budget marker.
  pub trait InternalLimitConfig {
    /// Allowed byte budget, or no limit.
    const LIMIT: Option<usize>;
  }

  impl<E, I, L: InternalLimitConfig, T> InternalLimitConfig for Configuration<E, I, L, T> {
    const LIMIT: Option<usize> = L::LIMIT;
  }

  /// Resolve the trailing-input policy marker.
  pub trait InternalTrailingConfig {
    /// Whether the compatibility API requires the slice to be fully consumed.
    const TRAILING_REJECT: bool;
  }

  impl<E, I, L, T: InternalTrailingConfig> InternalTrailingConfig for Configuration<E, I, L, T> {
    const TRAILING_REJECT: bool = T::TRAILING_REJECT;
  }
}
