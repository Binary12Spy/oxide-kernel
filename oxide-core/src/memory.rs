use core::fmt::Result;

const PAGE_SIZE: u64 = 4_096;
const MAX_RESERVATIONS: usize = 32;

#[derive(Debug, Clone, Copy)]
pub enum ReservationKind {
    Kernel,
    DeviceTree,
    Firmware,
}

#[derive(Debug, Clone, Copy)]
pub struct Reservation {
    pub start: u64,
    pub end: u64,
    pub kind: ReservationKind,
}

#[derive(Debug)]
pub enum Error {
    AddressOverflow,
    TooManyReservations,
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

    pub fn reserve(&mut self, start: u64, size: u64, kind: ReservationKind) -> Result<(), Error> {
        if size == 0 {
            return Ok(());
        }

        let end = start.checked_add(size).ok_or(Error::AddressOverflow)?;

        // Expand outward to cover all touched pages
        let page_start = start & !(PAGE_SIZE - 1);
        let page_end = end
            .checked_add(PAGE_SIZE - 1)
            .ok_or(Error::AddressOverflow)?;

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
