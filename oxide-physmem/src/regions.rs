use crate::PAGE_SIZE;

const MAX_REGIONS: usize = 8;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(thiserror::Error, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Error {
    #[error("physical address overflow")]
    AddressOverflow,
    #[error("too many physical memory regions, max {MAX_REGIONS}")]
    TooManyRegions,
}

#[derive(Debug, Clone, Copy)]
pub struct Region {
    pub start: u64,
    pub end: u64,
}

pub struct Regions {
    entries: [Option<Region>; MAX_REGIONS],
    len: usize,
}

impl Regions {
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX_REGIONS],
            len: 0,
        }
    }

    pub fn push(&mut self, start: u64, size: u64) -> Result<()> {
        if size == 0 {
            return Ok(());
        }

        let end = start.checked_add(size).ok_or(Error::AddressOverflow)?;

        // Shrink inward to be conservative
        let page_start = start
            .checked_add(PAGE_SIZE - 1)
            .ok_or(Error::AddressOverflow)?
            & !(PAGE_SIZE - 1);
        let page_end = end & !(PAGE_SIZE - 1);

        if page_start >= page_end {
            return Ok(());
        }

        if self.len == MAX_REGIONS {
            return Err(Error::TooManyRegions);
        }

        self.entries[self.len] = Some(Region {
            start: page_start,
            end: page_end,
        });

        self.len += 1;

        Ok(())
    }

    pub fn get(&self, region_index: usize) -> Option<&Region> {
        self.entries[..self.len].get(region_index)?.as_ref()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Region> {
        self.entries[..self.len].iter().flatten()
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl Default for Regions {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    extern crate std;
    use std::vec::Vec;

    fn ranges(regions: &Regions) -> Vec<(u64, u64)> {
        regions.iter().map(|r| (r.start, r.end)).collect()
    }

    #[test]
    fn new_is_empty() {
        let regions = Regions::new();
        assert!(regions.is_empty());
        assert_eq!(regions.len(), 0);
        assert!(regions.get(0).is_none());
    }

    #[test]
    fn aligned_region_is_unchanged() {
        let mut regions = Regions::new();
        regions.push(0x8000_0000, 0x800_0000).unwrap();
        assert_eq!(ranges(&regions), [(0x8000_0000, 0x8800_0000)]);
    }

    #[test]
    fn push_shrinks_inward() {
        let mut regions = Regions::new();
        regions.push(0x1800, 0x2000).unwrap(); // [0x1800, 0x3800)
        assert_eq!(ranges(&regions), [(0x2000, 0x3000)]);
    }

    #[test]
    fn unaligned_start_only_rounds_up() {
        let mut regions = Regions::new();
        regions.push(0x1001, 0x2FFF).unwrap(); // [0x1001, 0x4000)
        assert_eq!(ranges(&regions), [(0x2000, 0x4000)]);
    }

    #[test]
    fn unaligned_end_only_rounds_down() {
        let mut regions = Regions::new();
        regions.push(0x1000, 0x2FFF).unwrap(); // [0x1000, 0x3fff)
        assert_eq!(ranges(&regions), [(0x1000, 0x3000)]);
    }

    #[test]
    fn region_smaller_than_a_page_is_dropped() {
        let mut regions = Regions::new();
        regions.push(0x1800, 0x400).unwrap(); // collapses after rounding
        assert!(regions.is_empty());
    }

    #[test]
    fn region_straddling_a_boundary_without_a_whole_page_is_dropped() {
        let mut regions = Regions::new();
        regions.push(0x1800, 0x1000).unwrap(); // [0x1800, 0x2800)
        assert!(regions.is_empty());
    }

    #[test]
    fn zero_size_is_ignored() {
        let mut regions = Regions::new();
        regions.push(0x1000, 0).unwrap();
        assert!(regions.is_empty());
    }

    #[test]
    fn end_overflow_is_an_error() {
        let mut regions = Regions::new();
        assert_eq!(
            regions.push(u64::MAX - 0xFFF, 0x2000),
            Err(Error::AddressOverflow)
        );
        assert!(regions.is_empty());
    }

    #[test]
    fn start_rounding_overflow_is_an_error() {
        let mut regions = Regions::new();
        // end = u64::MAX, but rounding the start up would overflow.
        assert_eq!(regions.push(u64::MAX - 1, 1), Err(Error::AddressOverflow));
    }

    #[test]
    fn table_full_returns_error() {
        let mut regions = Regions::new();
        for i in 0..MAX_REGIONS as u64 {
            regions.push(i * 0x10_000, 0x1000).unwrap();
        }
        assert_eq!(regions.len(), MAX_REGIONS);
        assert_eq!(regions.push(0x100_0000, 0x1000), Err(Error::TooManyRegions));
        assert_eq!(regions.len(), MAX_REGIONS);
    }

    #[test]
    fn dropped_region_does_not_consume_a_slot() {
        let mut regions = Regions::new();
        for _ in 0..MAX_REGIONS * 2 {
            regions.push(0x1800, 0x400).unwrap(); // always collapses
        }
        assert!(regions.is_empty());
    }

    #[test]
    fn get_and_iter_preserve_insertion_order() {
        let mut regions = Regions::new();
        regions.push(0x4000, 0x1000).unwrap();
        regions.push(0x1000, 0x1000).unwrap();

        assert_eq!(ranges(&regions), [(0x4000, 0x5000), (0x1000, 0x2000)]);
        assert_eq!(regions.get(0).unwrap().start, 0x4000);
        assert_eq!(regions.get(1).unwrap().start, 0x1000);
        assert!(regions.get(2).is_none());
    }

    #[test]
    fn stored_regions_are_page_aligned_and_non_empty() {
        let mut regions = Regions::new();
        regions.push(0x1234, 0x9999).unwrap();
        regions.push(0xABCD_E001, 0x12_3456).unwrap();

        for region in regions.iter() {
            assert_eq!(region.start % PAGE_SIZE, 0);
            assert_eq!(region.end % PAGE_SIZE, 0);
            assert!(region.start < region.end);
        }
    }
}
