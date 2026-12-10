use core::num::NonZeroU32;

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

pub fn print_memory_map(tree: &fdt::Fdt<'_>) -> Result<(), Error> {
    let mut region_found = false;

    for node in tree.all_nodes() {
        let is_memory = node
            .property("device_type")
            .is_some_and(|property| property.value == b"memory\0");

        if !is_memory {
            continue;
        }

        let regions = node.reg().ok_or(Error::MissingOrUnsupportedMemoryReg)?;

        for region in regions {
            let start = region.starting_address as usize as u64;
            let size = region.size.ok_or(Error::MissingMemorySize)? as u64;

            let end = start.checked_add(size).ok_or(Error::MemoryRangeOverflow)?;

            let physical_region = PhysicalRegion {
                start: PhysicalAddress(start),
                size,
            };

            crate::println!(
                "RAM: [{:#x}, {:#x}) - {} MiB",
                physical_region.start.0,
                end,
                physical_region.size / (1_024 * 1_024),
            );

            region_found = true;
        }
    }

    if !region_found {
        return Err(Error::MissingMemory);
    }

    for reservation in tree.memory_reservations() {
        let start = reservation.address() as usize as u64;
        let size = reservation.size() as u64;

        crate::println!("DTB reservation: start={:#x}, size={:#x}", start, size);
    }

    if let Some(reserved) = tree.find_node("/reserved-memory") {
        for node in reserved.children() {
            if let Some(regions) = node.reg() {
                for region in regions {
                    crate::println!(
                        "reserved-memory {}: start={:#x}, size={:?}",
                        node.name,
                        region.starting_address as usize,
                        region.size
                    );
                }
            } else {
                crate::println!("reserved-memory {}: no decoded reg", node.name);
            }
        }
    }

    Ok(())
}
