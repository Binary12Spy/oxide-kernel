use core::cmp::{max, min};

use crate::memory::{PAGE_SIZE, RamRegions, Reservations};

const MAX_FRAMES: usize = 1_048_576;

pub struct BitmapAllocator {
    bits: [u64; MAX_FRAMES / 64],
    base: u64,
    // how many bits are meaningful
    frames: usize,
    hint: usize,
}

impl BitmapAllocator {
    pub const fn new() -> Self {
        Self {
            bits: [u64::MAX; MAX_FRAMES / 64],
            base: 0,
            frames: 0,
            hint: 0,
        }
    }

    /// Builds the free map from RAM minus reservations.
    ///
    /// Safe to call again: it first resets every frame to "used", so it
    /// discards any earlier allocations.
    pub fn init(&mut self, ram: &RamRegions, reservations: &Reservations) {
        self.bits.fill(u64::MAX);
        self.hint = 0;

        // Work out the covered range
        let mut lowest_address: u64 = u64::MAX;
        let mut highest_address: u64 = u64::MIN;

        for range in ram.iter() {
            if range.start < lowest_address {
                lowest_address = range.start;
            }
            if range.end > highest_address {
                highest_address = range.end;
            }
        }

        assert!(lowest_address < highest_address);

        self.base = lowest_address;
        self.frames = ((highest_address - lowest_address) / PAGE_SIZE) as usize;

        assert!(self.frames <= MAX_FRAMES);

        // Free the RAM
        for region in ram.iter() {
            let mut frame = region.start;
            while frame < region.end {
                self.clear(self.frame_to_index(frame));
                frame += PAGE_SIZE;
            }
        }

        // Re-reserve
        for reservation in reservations.iter() {
            let start = max(reservation.start, self.base);
            let end = min(reservation.end, self.index_to_frame(self.frames));

            if start < end {
                let mut frame = start;
                while frame < end {
                    self.set(self.frame_to_index(frame));
                    frame += PAGE_SIZE;
                }
            }
        }
    }

    fn set(&mut self, index: usize) {
        debug_assert!(index < self.frames);

        self.bits[index / 64] |= 1u64 << (index % 64);
    }

    fn clear(&mut self, index: usize) {
        debug_assert!(index < self.frames);

        self.bits[index / 64] &= !(1u64 << (index % 64));
    }

    fn is_set(&self, index: usize) -> bool {
        debug_assert!(index < self.frames);

        self.bits[index / 64] & (1u64 << (index % 64)) != 0
    }

    fn frame_to_index(&self, frame: u64) -> usize {
        ((frame - self.base) / PAGE_SIZE) as usize
    }

    fn index_to_frame(&self, index: usize) -> u64 {
        self.base + index as u64 * PAGE_SIZE
    }

    pub fn alloc(&mut self) -> Option<u64> {
        let words = self.frames.div_ceil(64);
        let start = self.hint / 64;

        for offset in 0..words {
            let word = (start + offset) % words;

            if self.bits[word] == u64::MAX {
                continue;
            }

            let bit = (!self.bits[word]).trailing_zeros() as usize;
            let index = word * 64 + bit;

            debug_assert!(index < self.frames);

            self.set(index);
            self.hint = index;

            return Some(self.index_to_frame(index));
        }

        None
    }

    pub fn free(&mut self, frame: u64) {
        assert_eq!(frame % PAGE_SIZE, 0, "frame not page aligned {:#x}", frame);
        assert!(frame >= self.base, "frame below base address {:#x}", frame);
        let index = self.frame_to_index(frame);
        assert!(index < self.frames, "frame above max frames {:#x}", frame);

        assert!(self.is_set(index), "double free of frame {:#x}", frame);

        self.clear(index);

        self.hint = min(self.hint, index);
    }

    pub fn free_count(&self) -> usize {
        self.bits
            .iter()
            .map(|word| word.count_zeros() as usize)
            .sum()
    }

    /// Boot-time self-test. Exhausts the allocator, then rebuilds it with `init`
    /// so the caller gets back a fully populated allocator.
    pub fn self_test(&mut self, ram: &RamRegions, memory_reservations: &Reservations) {
        let mut first: Option<u64> = None;
        let mut previous: Option<u64> = None;
        let mut last_three: [u64; 3] = [0; 3];
        let mut count = 0;
        let expected = self.free_count();
        loop {
            match self.alloc() {
                None => break,
                Some(frame) => {
                    first.get_or_insert(frame);
                    assert!(previous.is_none_or(|previous| frame > previous));
                    assert!(frame % crate::memory::PAGE_SIZE == 0);
                    assert!(!memory_reservations.overlaps(frame, frame + crate::memory::PAGE_SIZE));
                    previous = Some(frame);
                    count += 1;
                    last_three[2] = last_three[1];
                    last_three[1] = last_three[0];
                    last_three[0] = frame;
                }
            }
        }
        assert_eq!(self.free_count(), 0);
        assert_eq!(count, expected);
        assert!(self.alloc().is_none());
        crate::println!(
            "memory-exhaustion:first_{:#x}|last_{:#x}|count_{}|expected_{}|last-three_{:#x?}",
            first.unwrap(),
            previous.unwrap(),
            count,
            expected,
            last_three
        );

        self.free(last_three[2]);
        self.free(last_three[1]);
        self.free(last_three[0]);

        assert_eq!(self.free_count(), 3);
        crate::println!("free-count:{}", self.free_count());

        assert_eq!(self.alloc().unwrap(), last_three[2]);
        assert_eq!(self.alloc().unwrap(), last_three[1]);
        assert_eq!(self.alloc().unwrap(), last_three[0]);

        assert_eq!(self.free_count(), 0);

        // Restore: the test consumed every frame.
        self.init(ram, memory_reservations);
        assert_eq!(self.free_count(), expected);
        crate::println!("self-test:bitmap-allocator:ok");
    }
}
