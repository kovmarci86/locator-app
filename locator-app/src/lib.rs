#![no_std]
#![feature(type_alias_impl_trait)]

extern crate alloc;

pub mod config;
pub mod encryption;
pub mod gestures;

pub mod celestial_new;
pub mod model;
pub mod presenter;
pub mod spibus;
pub mod timezone;
pub mod vibrator;
pub mod view;
pub mod viewport;
pub mod bitmaps {
    include!(concat!(env!("OUT_DIR"), "/generated_bitmaps.rs"));
}
