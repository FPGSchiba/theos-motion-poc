//! The machine a run is made on.

use motion_formats::results::Machine;
use sysinfo::{CpuRefreshKind, RefreshKind, System};

use crate::ProvenanceError;

/// The brand used when the processor does not tell its name.
const UNKNOWN_CPU: &str = "unknown";

/// Describes this machine: operating system, architecture, processor and cores.
///
/// The processor is the brand of the first one, trimmed, or `unknown`. The cores are the physical
/// ones, or the parallelism the operating system offers when the physical count is not known.
///
/// # Errors
/// [`ProvenanceError::Cores`] when no core count can be found at all.
pub fn machine() -> Result<Machine, ProvenanceError> {
    Ok(Machine {
        os: std::env::consts::OS.to_owned(),
        arch: std::env::consts::ARCH.to_owned(),
        cpu: cpu_brand(),
        cores: cores()?,
    })
}

fn cpu_brand() -> String {
    let refresh = RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing());
    let brand = match System::new_with_specifics(refresh) {
        Ok(system) => system
            .cpus()
            .first()
            .map(|cpu| cpu.brand().trim().to_owned())
            .unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, "cannot read the processor");
            String::new()
        }
    };
    if brand.is_empty() {
        UNKNOWN_CPU.to_owned()
    } else {
        brand
    }
}

fn cores() -> Result<u32, ProvenanceError> {
    let count = match System::physical_core_count() {
        Ok(count) if count > 0 => count,
        _ => std::thread::available_parallelism()
            .map_err(ProvenanceError::Cores)?
            .get(),
    };
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}
