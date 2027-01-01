//! Shared metadata for the Phase 0 workspace.

/// Workspace version. Phase 0 uses an unpublished development version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Current development phase displayed by the CLI.
pub const STATUS: &str = "Phase 0: engineering foundation";
