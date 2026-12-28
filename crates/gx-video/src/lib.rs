#![no_std]
#![deny(unsafe_code)]
#![cfg(feature = "guest")]
#[macro_use]
extern crate alloc;
include!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../target/vp8/lib.rs"
));
