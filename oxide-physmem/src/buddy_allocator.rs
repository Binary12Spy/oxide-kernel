use core::sync::atomic::AtomicUsize;

use crate::PAGE_SIZE;

const DEFAULT_MAX_ORDER: usize = 16;
static MAX_ORDER: usize = DEFAULT_MAX_ORDER;
static WORDS: usize = 0;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(thiserror::Error, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Error {}

pub struct BuddyAllocator {
    base: u64,
    frames: usize,
    bits: [u64; WORDS],
}

impl BuddyAllocator {
    pub const fn new() -> Self {
        Self{
            base: 0,
            frames: 0,
            bits:
        }
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    // 1. Conservation: free pages plus allocated pages is always the total.
    // 2. Alignment: an order-n block starts at a multiple of 2ⁿ pages from base.
    // 3. No overlap: two live allocations never share a page.
    // 4. Full merge: after everything is freed, you get the same free blocks you had right after init.
    // 5. No unmerged buddies: two free buddies are never both sitting at the same order.
}
