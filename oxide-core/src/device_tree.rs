use core::num::NonZeroU32;

use crate::memory::ReservationKind;

#[derive(Debug, Clone, Copy)]
pub struct TimebaseFrequency(NonZeroU32);

impl TimebaseFrequency {
    pub fn hz(self) -> u64 {
        u64::from(self.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalAddress(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalRegion {
    pub start: PhysicalAddress,
    pub size: u64,
}

#[derive(Debug)]
pub enum Error {
    MissingCpus,
    MissingTimebaseFrequency,
    InvalidTimebaseFrequencyLength,
    ZeroTimebaseFrequency,
    MissingMemory,
    MissingOrUnsupportedMemoryReg,
    MissingMemorySize,
    MemoryRangeOverflow,
    Memory(crate::memory::Error),
}

#[derive(Debug, Clone, Copy)]
pub struct PlatformInfo {
    pub timebase_frequency: TimebaseFrequency,
}

impl PlatformInfo {
    pub fn from_fdt(tree: &fdt::Fdt<'_>) -> Result<Self, Error> {
        let cpus = tree.find_node("/cpus").ok_or(Error::MissingCpus)?;

        let cpu_property = cpus
            .property("timebase-frequency")
            .ok_or(Error::MissingTimebaseFrequency)?;

        // This property's binding specifies one big-endian u32.
        let bytes: [u8; 4] = cpu_property
            .value
            .try_into()
            .map_err(|_| Error::InvalidTimebaseFrequencyLength)?;

        let raw_cpu_hz = u32::from_be_bytes(bytes);

        let cpu_hz = NonZeroU32::new(raw_cpu_hz).ok_or(Error::ZeroTimebaseFrequency)?;

        Ok(Self {
            timebase_frequency: TimebaseFrequency(cpu_hz),
        })
    }
}

/// Records firmware-declared reservations (`/memreserve/` and `/reserved-memory`).
pub fn collect_firmware_reservations(
    tree: &fdt::Fdt<'_>,
    reservations: &mut crate::memory::Reservations,
) -> Result<(), Error> {
    for entry in tree.memory_reservations() {
        reservations
            .reserve(
                entry.address() as usize as u64,
                entry.size() as u64,
                ReservationKind::Firmware,
            )
            .map_err(Error::Memory)?;
    }

    if let Some(reserved) = tree.find_node("/reserved-memory") {
        for node in reserved.children() {
            let Some(regions) = node.reg() else { continue };
            for region in regions {
                // Dynamic (size-only) nodes have no fixed address; skip regions without a size.
                let Some(size) = region.size else { continue };
                reservations
                    .reserve(
                        region.starting_address as usize as u64,
                        size as u64,
                        ReservationKind::Firmware,
                    )
                    .map_err(Error::Memory)?;
            }
        }
    }

    Ok(())
}

/// Records memory regions from all devices of type "memory"
pub fn collect_ram_regions(
    tree: &fdt::Fdt<'_>,
    ram_regions: &mut crate::memory::RamRegions,
) -> Result<(), Error> {
    let memory_nodes = tree.all_nodes().filter(|node| {
        node.property("device_type").and_then(|prop| prop.as_str()) == Some("memory")
    });

    for node in memory_nodes {
        if let Some(memory_regions) = node.reg() {
            for region in memory_regions {
                let start = region.starting_address as u64;
                let size = region.size.ok_or(Error::MissingMemorySize)? as u64;

                ram_regions.push(start, size).map_err(Error::Memory)?;
            }
        } else {
            return Err(Error::MissingOrUnsupportedMemoryReg);
        }
    }

    if ram_regions.iter().next().is_none() {
        return Err(Error::MissingMemory);
    }

    Ok(())
}
