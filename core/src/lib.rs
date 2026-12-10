// Notice as of 09/12/2026:
// Most of the pomppu-core is copy-pasted from the old lib.rs...
// It has since beeen split up into various modules
// This is to make the addition and modification of modules easier!

// pomppu-core: backkennd modules
pub mod config;
pub mod events;
pub mod debouncer;
pub mod socd;
mod unified;

// Re-export the main types for other crates so they don't need config:pomppasd;falskjdnf
// Slint shouldn't be here either
pub use config::PomppuConfig;
pub use events::{InputEvent, DebounceMode};
pub use debouncer::Debouncer;
pub use socd::SocdCleaner;