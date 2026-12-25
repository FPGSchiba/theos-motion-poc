//! Reading the text with `baozi-format-bvh`, and what its errors say in lines.

use baozi_core::Scene;
use baozi_format_bvh::BvhImporter;
use baozi_import::{FormatRegistry, ImportErrorKind, ImportMode, Importer};

use super::{ImportError, lines};

/// The scene of a BVH file, read in strict mode.
pub(super) fn scene(bytes: &[u8]) -> Result<Scene, ImportError> {
    let mut registry = FormatRegistry::new();
    registry
        .register(BvhImporter)
        .map_err(|error| ImportError::Reader(error.to_string()))?;
    Importer::new(registry)
        .with_mode(ImportMode::Strict)
        .read_bytes("clip.bvh", bytes)
        .map(|report| report.scene)
        .map_err(|error| refusal(&error, bytes))
}

/// The parser's error with the line of the problem: its own line, or the line of its byte range.
fn refusal(error: &baozi_import::ImportError, bytes: &[u8]) -> ImportError {
    let ImportErrorKind::InvalidData {
        message,
        location: Some(location),
    } = error.kind()
    else {
        return ImportError::Reader(error.to_string());
    };
    let line = match (location.line, &location.byte_span) {
        (Some(line), _) => line,
        (None, Some(span)) => lines::of_offset(bytes, span.start),
        (None, None) => return ImportError::Reader(error.to_string()),
    };
    ImportError::Malformed {
        line,
        message: message.clone(),
    }
}
