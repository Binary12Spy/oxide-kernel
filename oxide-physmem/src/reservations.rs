use crate::PAGE_SIZE;

const MAX_RESERVATIONS: usize = 32;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(thiserror::Error, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Error {
    #[error("physical address overflow")]
    AddressOverflow,
    #[error("too many physical memory reservations, max {MAX_RESERVATIONS}")]
    TooManyReservations,
}

#[derive(Debug, Clone, Copy)]
pub enum ReservationKind {
    Kernel,
    DeviceTree,
    /// `/memreserve/` entries and `/reserved-memory` nodes.
    Firmware,
}

#[derive(Debug, Clone, Copy)]
pub struct Reservation {
    pub start: u64,
    pub end: u64,
    pub kind: ReservationKind,
}

pub struct Reservations {
    entries: [Option<Reservation>; MAX_RESERVATIONS],
    len: usize,
}

impl Reservations {
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX_RESERVATIONS],
            len: 0,
        }
    }

    pub fn reserve(&mut self, start: u64, size: u64, kind: ReservationKind) -> Result<()> {
        if size == 0 {
            return Ok(());
        }

        let end = start.checked_add(size).ok_or(Error::AddressOverflow)?;

        // Expand outward to cover all touched pages
        let page_start = start & !(PAGE_SIZE - 1);
        let page_end = end
            .checked_add(PAGE_SIZE - 1)
            .ok_or(Error::AddressOverflow)?
            & !(PAGE_SIZE - 1);

        if self.len == MAX_RESERVATIONS {
            return Err(Error::TooManyReservations);
        }

        self.entries[self.len] = Some(Reservation {
            start: page_start,
            end: page_end,
            kind,
        });

        self.len += 1;

        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &Reservation> {
        self.entries[..self.len].iter().flatten()
    }

    pub fn overlaps(&self, start: u64, end: u64) -> bool {
        assert!(start < end);

        self.iter()
            .any(|reserved| start < reserved.end && reserved.start < end)
    }
}

impl Default for Reservations {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    extern crate std;
    use std::vec::Vec;

    fn ranges(reservations: &Reservations) -> Vec<(u64, u64)> {
        reservations.iter().map(|r| (r.start, r.end)).collect()
    }

    #[test]
    fn new_is_empty() {
        assert_eq!(Reservations::new().iter().count(), 0);
    }

    #[test]
    fn aligned_range_is_unchanged() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x8020_0000, 0x2_3000, ReservationKind::Kernel)
            .unwrap();
        assert_eq!(ranges(&reservations), [(0x8020_0000, 0x8022_3000)]);
    }

    #[test]
    fn reserve_expands_outward() {
        let mut reservations = Reservations::new();
        // 0x10 bytes straddling a page boundary: [0x1ff8, 0x2008)
        reservations
            .reserve(0x1ff8, 0x10, ReservationKind::Kernel)
            .unwrap();
        assert_eq!(ranges(&reservations), [(0x1000, 0x3000)]);
    }

    #[test]
    fn end_rounds_up() {
        // Regression: the end was once computed with a precedence error that
        // masked it instead of rounding it up.
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x1000, 1, ReservationKind::Firmware)
            .unwrap();
        assert_eq!(ranges(&reservations), [(0x1000, 0x2000)]);
    }

    #[test]
    fn single_byte_reserves_its_whole_page() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x5fff, 1, ReservationKind::DeviceTree)
            .unwrap();
        assert_eq!(ranges(&reservations), [(0x5000, 0x6000)]);
    }

    #[test]
    fn zero_size_is_ignored() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x1000, 0, ReservationKind::Kernel)
            .unwrap();
        assert_eq!(reservations.iter().count(), 0);
    }

    #[test]
    fn end_overflow_is_an_error() {
        let mut reservations = Reservations::new();
        assert_eq!(
            reservations.reserve(u64::MAX, 2, ReservationKind::Kernel),
            Err(Error::AddressOverflow)
        );
    }

    #[test]
    fn end_rounding_overflow_is_an_error() {
        let mut reservations = Reservations::new();
        // end = u64::MAX, and rounding it up would wrap.
        assert_eq!(
            reservations.reserve(u64::MAX - 1, 1, ReservationKind::Kernel),
            Err(Error::AddressOverflow)
        );
    }

    #[test]
    fn table_full_returns_error() {
        let mut reservations = Reservations::new();
        for i in 0..MAX_RESERVATIONS as u64 {
            reservations
                .reserve(i * 0x10_000, 0x1000, ReservationKind::Firmware)
                .unwrap();
        }
        assert_eq!(
            reservations.reserve(0x1000_0000, 0x1000, ReservationKind::Firmware),
            Err(Error::TooManyReservations)
        );
        assert_eq!(reservations.iter().count(), MAX_RESERVATIONS);
    }

    #[test]
    fn kind_is_recorded() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x1000, 0x1000, ReservationKind::Kernel)
            .unwrap();
        reservations
            .reserve(0x3000, 0x1000, ReservationKind::DeviceTree)
            .unwrap();

        let kinds: Vec<_> = reservations.iter().map(|r| r.kind).collect();
        assert!(matches!(
            kinds[..],
            [ReservationKind::Kernel, ReservationKind::DeviceTree]
        ));
    }

    #[test]
    fn overlaps_detects_partial_and_contained_ranges() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x2000, 0x2000, ReservationKind::Kernel)
            .unwrap(); // [0x2000, 0x4000)

        assert!(reservations.overlaps(0x1000, 0x2001)); // clips the start
        assert!(reservations.overlaps(0x3fff, 0x5000)); // clips the end
        assert!(reservations.overlaps(0x2800, 0x3000)); // inside
        assert!(reservations.overlaps(0x1000, 0x5000)); // contains it
    }

    #[test]
    fn overlaps_treats_ranges_as_half_open() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x2000, 0x2000, ReservationKind::Kernel)
            .unwrap(); // [0x2000, 0x4000)

        assert!(!reservations.overlaps(0x1000, 0x2000)); // ends where it starts
        assert!(!reservations.overlaps(0x4000, 0x5000)); // starts where it ends
    }

    #[test]
    fn overlaps_checks_every_entry() {
        let mut reservations = Reservations::new();
        reservations
            .reserve(0x1000, 0x1000, ReservationKind::Firmware)
            .unwrap();
        reservations
            .reserve(0x9000, 0x1000, ReservationKind::Kernel)
            .unwrap();

        assert!(reservations.overlaps(0x9000, 0x9800));
        assert!(!reservations.overlaps(0x4000, 0x5000));
    }

    #[test]
    fn nothing_overlaps_an_empty_table() {
        assert!(!Reservations::new().overlaps(0, u64::MAX));
    }

    #[test]
    #[should_panic]
    fn overlaps_rejects_an_empty_query_range() {
        Reservations::new().overlaps(0x1000, 0x1000);
    }

    #[test]
    fn stored_ranges_are_page_aligned_and_cover_the_request() {
        let mut reservations = Reservations::new();
        let (start, size) = (0x1234_5678_u64, 0x9abc_u64);
        reservations
            .reserve(start, size, ReservationKind::Firmware)
            .unwrap();

        let r = reservations.iter().next().unwrap();
        assert_eq!(r.start % PAGE_SIZE, 0);
        assert_eq!(r.end % PAGE_SIZE, 0);
        assert!(r.start <= start);
        assert!(r.end >= start + size);
    }
}
