#[derive(Debug, Clone)]
pub struct InputEvent {
    pub code: u16,
    pub value: i32,
    pub timestamp_us: u128 // us since epoch
}

// debouncingg mode!
#[derive(Debug, Clone, Copy)]
pub enum DebounceMode {
    Standard,   // zero latennncy key SUPRESSION
    Aggressive, // Locks key for wwhole threshold duration
}

impl DebounceMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "Aggressive" => DebounceMode::Aggressive,
            _ => DebounceMode::Standard, // default to standard if undefined
        }
    }
}

