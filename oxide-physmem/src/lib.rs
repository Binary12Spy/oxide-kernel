#![cfg_attr(not(test), no_std)]

pub mod buddy_allocator;
pub mod prelude;
pub mod regions;
pub mod reservations;

pub const PAGE_SIZE: u64 = 4_096;
