//! Input models for the compatibility and native roundtrip fuzz targets.

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::collections::HashMap;
use std::collections::HashSet;
use std::collections::VecDeque;
use std::ffi::CString;
use std::net::IpAddr;
use std::net::Ipv4Addr;
use std::net::Ipv6Addr;
use std::net::SocketAddr;
use std::net::SocketAddrV4;
use std::net::SocketAddrV6;
use std::num::NonZeroI32;
use std::num::NonZeroI128;
use std::num::NonZeroU32;
use std::num::NonZeroU128;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use std::time::SystemTime;

/// Keep the standard-library type catalog in one place while preserving each corpus's variant
/// order.
macro_rules! input_model {
    ($(#[$derive:meta])* $model:ident {
        $($before:ident($leading:ty),)*
        ;
        $($after:ident($trailing:ty),)*
    }) => {
        $(#[$derive])*
        pub enum $model {
            $($before($leading),)*
            CString(CString),
            SystemTime(SystemTime),
            Duration(Duration),
            PathBuf(PathBuf),
            IpAddr(IpAddr),
            Ipv4Addr(Ipv4Addr),
            Ipv6Addr(Ipv6Addr),
            SocketAddr(SocketAddr),
            SocketAddrV4(SocketAddrV4),
            SocketAddrV6(SocketAddrV6),
            NonZeroU32(NonZeroU32),
            NonZeroI32(NonZeroI32),
            NonZeroU128(NonZeroU128),
            NonZeroI128(NonZeroI128),
            $($after($trailing),)*
        }
    };
}

input_model! {
    #[derive(
        bincode::Decode,
        bincode::Encode,
        PartialEq,
        Debug,
        serde::Serialize,
        serde::Deserialize,
        Eq,
        PartialOrd,
        Ord,
    )]
    CompatibilityPayload {
        BTreeMap(BTreeMap<u8, CompatibilityPayload>),
        BTreeSet(BTreeSet<CompatibilityPayload>),
        VecDeque(VecDeque<CompatibilityPayload>),
        Vec(Vec<u8>),
        String(String),
        Box(Box<u8>),
        BoxSlice(Box<[u8]>),
        ;
        I128(i128),
        I8(i8),
        U128(u128),
        U8(u8),
    }
}

input_model! {
    #[derive(bincode::Decode, bincode::Encode, PartialEq, Debug)]
    RoundtripPayload {
        BTreeMap(BTreeMap<u8, u8>),
        HashMap(HashMap<u8, u8>),
        HashSet(HashSet<u8>),
        BTreeSet(BTreeSet<u8>),
        VecDeque(VecDeque<RoundtripPayload>),
        Vec(Vec<RoundtripPayload>),
        String(String),
        Box(Box<RoundtripPayload>),
        BoxSlice(Box<[RoundtripPayload]>),
        Rc(Rc<RoundtripPayload>),
        Arc(Arc<RoundtripPayload>),
        ;
    }
}
