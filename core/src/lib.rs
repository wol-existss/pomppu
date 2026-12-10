// Notice as of 09/12/2026: (dd/mm/yyyy
// Most of the pomppu-core is copy-pasted from the old lib.rs...
// It has since beeen split up into various useules
// This is to make the addition and useification of useules easier!

// pomppu-core: backkennd useules
pub mod config;
pub mod events;
pub mod debouncer;
pub mod socd;

// Re-export the main types for other crates so they don't need config:pomppasd;falskjdnf
// Slint shouldn't be here either
pub use config::*;
pub use events::*;
pub use debouncer::Debouncer;
pub use socd::SocdCleaner;