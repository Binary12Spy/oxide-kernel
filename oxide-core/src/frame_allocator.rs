use crate::memory::{RamRegions, Reservations};

pub struct BumpAllocator<'a> {
    ram: &'a RamRegions,
    reservations: &'a Reservations,
    region_index: usize,
    next: u64,
}

impl<'a> BumpAllocator<'a> {
    pub const fn new(ram: &'a RamRegions, reservations: &'a Reservations) -> Self {
        Self {
            ram,
            reservations,
            region_index: 0,
            next: 0,
        }
    }

    pub fn alloc(&mut self) -> Option<u64> {
        loop {
            let region = self.ram.get(self.region_index)?;

            if self.next < region.start {
                self.next = region.start;
            }

            let frame_end = self.next.checked_add(crate::memory::PAGE_SIZE)?;

            if frame_end > region.end {
                self.region_index += 1;
                continue;
            }

            // Relies on regions being sorted as they are in physical memory
            if self.reservations.overlaps(self.next, frame_end) {
                self.next += crate::memory::PAGE_SIZE;
                continue;
            }

            let frame = self.next;
            self.next += crate::memory::PAGE_SIZE;
            return Some(frame);
        }
    }
}
