pub const PAGE_SIZE: u64 = 4_096;
const MAX_RESERVATIONS: usize = 32;
const MAX_RAM_REGIONS: usize = 8;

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

#[derive(Debug)]
pub enum Error {
    AddressOverflow,
    TooManyReservations,
    TooManyRamRegions,
}

pub type Result<T> = core::result::Result<T, Error>;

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

#[derive(Debug, Clone, Copy)]
pub struct RamRegion {
    pub start: u64,
    pub end: u64,
}

pub struct RamRegions {
    entries: [Option<RamRegion>; MAX_RAM_REGIONS],
    len: usize,
}

impl RamRegions {
    pub const fn new() -> Self {
        Self {
            entries: [None; MAX_RAM_REGIONS],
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

        if self.len == MAX_RAM_REGIONS {
            return Err(Error::TooManyRamRegions);
        }

        self.entries[self.len] = Some(RamRegion {
            start: page_start,
            end: page_end,
        });

        self.len += 1;

        Ok(())
    }

    pub fn iter(&self) -> impl Iterator<Item = &RamRegion> {
        self.entries[..self.len].iter().flatten()
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn get(&self, region_index: usize) -> Option<&RamRegion> {
        self.entries[..self.len].get(region_index)?.as_ref()
    }
}

unsafe extern "C" {
    static __kernel_start: u8;
    static __kernel_end: u8;
}

/// Reserves the kernel image using the linker-provided bounds.
pub fn reserve_kernel_image(reservations: &mut Reservations) -> Result<()> {
    let start = core::ptr::addr_of!(__kernel_start) as u64;
    let end = core::ptr::addr_of!(__kernel_end) as u64;
    reservations.reserve(start, end - start, ReservationKind::Kernel)
}
