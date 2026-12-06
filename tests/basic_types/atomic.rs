#[cfg(target_has_atomic = "8")]
use core::sync::atomic::AtomicBool;
#[cfg(target_has_atomic = "8")]
use core::sync::atomic::AtomicI8;
#[cfg(target_has_atomic = "16")]
use core::sync::atomic::AtomicI16;
#[cfg(target_has_atomic = "32")]
use core::sync::atomic::AtomicI32;
#[cfg(target_has_atomic = "64")]
use core::sync::atomic::AtomicI64;
#[cfg(target_has_atomic = "ptr")]
use core::sync::atomic::AtomicIsize;
#[cfg(target_has_atomic = "8")]
use core::sync::atomic::AtomicU8;
#[cfg(target_has_atomic = "16")]
use core::sync::atomic::AtomicU16;
#[cfg(target_has_atomic = "32")]
use core::sync::atomic::AtomicU32;
#[cfg(target_has_atomic = "64")]
use core::sync::atomic::AtomicU64;
#[cfg(target_has_atomic = "ptr")]
use core::sync::atomic::AtomicUsize;
use core::sync::atomic::Ordering;

roundtrip_cases! {
  #[cfg(target_has_atomic = "8")]
  roundtrip_atomic_bool_true => AtomicBool::new(true), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "8")]
  roundtrip_atomic_bool_false => AtomicBool::new(false), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "8")]
  roundtrip_atomic_u8 => AtomicU8::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "16")]
  roundtrip_atomic_u16 => AtomicU16::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "32")]
  roundtrip_atomic_u32 => AtomicU32::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "64")]
  roundtrip_atomic_u64 => AtomicU64::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "ptr")]
  roundtrip_atomic_usize => AtomicUsize::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "8")]
  roundtrip_atomic_i8 => AtomicI8::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "16")]
  roundtrip_atomic_i16 => AtomicI16::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "32")]
  roundtrip_atomic_i32 => AtomicI32::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "64")]
  roundtrip_atomic_i64 => AtomicI64::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
  #[cfg(target_has_atomic = "ptr")]
  roundtrip_atomic_isize => AtomicIsize::new(0), |expected, restored| expected.load(Ordering::SeqCst) == restored.load(Ordering::SeqCst);
}
