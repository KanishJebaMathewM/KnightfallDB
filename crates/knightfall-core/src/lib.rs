//! Shared metadata for the KnightfallDB workspace.

/// Workspace version. The project uses an unpublished development version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Current development phase displayed by the CLI.
pub const STATUS: &str = "Phase 2B: compressed and authenticated archive profiles";
