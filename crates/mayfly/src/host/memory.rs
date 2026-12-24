use sysinfo::{MemoryRefreshKind, RefreshKind, System};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub available: u64,
    pub total: u64,
}

pub fn read() -> Result<Memory, String> {
    let kinds = RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram());
    System::new_with_specifics(kinds)
        .map(|system| Memory {
            available: system.available_memory(),
            total: system.total_memory(),
        })
        .map_err(|error| format!("available memory could not be read: {error}"))
}
