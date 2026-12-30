## Project Overview

Bincode 4 is a first-party codec. On the `upgrade` branch, publish `bincode_derive` first and `bincode` at the same version on `cargo-upgrade`. Both packages must resolve all published dependencies, including development dependencies, from crates.io and `cargo-upgrade`. The default features enable `std`, `derive`, and `serde`. Use `--no-default-features` to check the core codec without allocation or the standard library.
