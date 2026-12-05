// pomppu-core: filter and backend stuff goes here!
// Do not call slint in this file.

use std::collections::HashMap;
use serde::Deserialize; 

//      CONFIG
// Look for global section of file
#[derive(Debug, Deserialize, Clone)]
pub struct GlobalConfig {
    pub mode: String,
    pub threshold_ms: u64,

    // Defaults to system if not specified in file
    #[serde(default = "default_device_mode")]
    pub device_mode: String,

    // Defaults to ["keyboarrd" if unspecirfied
    #[serde(default = "default_system_types")]
    pub system_types: Vec<String>,
}

fn default_device_mode() -> String {
    "system".to_string()
}

fn default_system_types() -> Vec<String> {
    vec!["keyboard".to_string()]
}

// look for [keys] section
#[derive(Debug, Deserialize, Clone)]
pub struct KeyConfig {
    pub mode: Option<String>,
    pub threshold_ms: Option<u64>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DeviceConfig {
    pub mode: Option<String>,
    pub threshold_ms: Option<u64>,
}

// master container for whole file
#[derive(Debug, Deserialize, Clone)]
pub struct PomppuConfig {
    pub global: GlobalConfig,

    #[serde(default)]
    pub keys: HashMap<u16, KeyConfig>,

    #[serde(default)]
    pub devices: HashMap<String, DeviceConfig>,
}

impl PomppuConfig {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        // Get user config dir
        let mut path = dirs::config_dir()
            .ok_or("Pomppu could not find the user config directory!")?;

        // append app folder and the file name
        path.push("pomppu");
        path.push("pomppu.wol"); 

        // Read file
        // Don't crash if it isn't there!
        if !path.exists() {
            println!("Config not found at {:?}, falling back to defaults!", path);
            return Ok(Self::default());
        }

        let content = std::fs::read_to_string(&path)?;
        let config: PomppuConfig = toml::from_str(&content)?;
        Ok(config)
    }
}

impl Default for PomppuConfig {
    fn default() -> Self {
        Self {
            global: GlobalConfig {
                mode: "Standard".to_string(),
                threshold_ms: 15,
                device_mode: "system".to_string(),
                system_types: vec!["keyboard".to_string()],
            },
            keys: HashMap::new(),
            devices: HashMap::new(),
        }
    }
}

//      INPUTS
#[derive(Debug, Clone)]
pub struct InputEvent {
    pub code: u16,
    pub value: i32,
    pub timestamp_us: u128, // temps depuis Epoch or whatever
}

// The debouncing mode!
#[derive(Debug, Clone, Copy)]
pub enum DebounceMode {
    Standard,   // zero latency key suppression
    Aggressive, // Locks key for whole threshold duration for broken switches
}

impl DebounceMode {
    pub fn from_str(s: &str) -> Self {
        match s {
            "Aggressive" => DebounceMode::Aggressive,
            _ => DebounceMode::Standard, // Default to standard if undefined
        }
    }
}

// ye olde braintangles

pub struct Debouncer {
    last_release: HashMap<u16, u128>,
    last_press: HashMap<u16, u128>,
    config: PomppuConfig, // Holds the config, of course
}

impl Debouncer {

    fn effective_settings(&self, code: u16) -> (DebounceMode, u128) {
        let global_mode = DebounceMode::from_str(&self.config.global.mode);
        let global_threshold = (self.config.global.threshold_ms as u128) * 1_000;

        // Check if particular key has an override
        if let Some(key_config) = self.config.keys.get(&code) {
            let mode = key_config.mode
                .as_deref()
                .map(DebounceMode::from_str)
                .unwrap_or(global_mode);

            let threshold = key_config.threshold_ms
                .map(|ms| (ms as u128) * 1_000)
                .unwrap_or(global_threshold);

            return (mode, threshold);
        }

        (global_mode, global_threshold)
    }

    pub fn new(config: PomppuConfig) -> Self {
        Self {
            last_release: HashMap::new(),
            last_press: HashMap::new(),
            config,
        }
    }

    // returns true if event is real, false if it's chatter
    pub fn process(&mut self, event: &InputEvent) -> bool {
        let (mode, threshold_us) = self.effective_settings(event.code);

        match event.value {
            1 => { // Key Down
                match mode {
                    DebounceMode::Standard => {
                        if let Some(&last_up_time) = self.last_release.get(&event.code) {
                            let gap = event.timestamp_us.saturating_sub(last_up_time);
                            if gap < threshold_us {
                                return false; // it's a... pomppu. pass
                            }
                        }
                    }
                    DebounceMode::Aggressive => {
                        if let Some(&last_down_time) = self.last_press.get(&event.code) {
                            let gap = event.timestamp_us.saturating_sub(last_down_time);
                            if gap < threshold_us {
                                return false;
                            }
                        }
                    }
                }
                self.last_press.insert(event.code, event.timestamp_us);
                true // it's not a pomppu!
            }
            0 => { // Key Up
                // Remember when so the next pomppu can be caught
                self.last_release.insert(event.code, event.timestamp_us);
                true
            }
            2 => { // Repeat events
                // Std: repeats are always fine (kernel only sends after valid press)
                // Aggr: block repeats within the lockout window
                match mode {
                    DebounceMode::Standard => true,
                    DebounceMode::Aggressive => {
                        if let Some(&last_down_time) = self.last_press.get(&event.code) {
                            let gap = event.timestamp_us.saturating_sub(last_down_time);
                            if gap < threshold_us {
                                return false;
                            }
                        }
                        true
                    }
                }
            }
            _ => true, // Unknown values pass through safely
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Helper function to easily build a config for our tests
    fn test_config(threshold_ms: u64, mode_str: &str) -> PomppuConfig {
        PomppuConfig {
            global: GlobalConfig {
                mode: mode_str.to_string(),
                threshold_ms,
                device_mode: "system".to_string(),
                system_types: vec!["keyboard".to_string()],
            },
            keys: HashMap::new(),
            devices: HashMap::new(),
        }
    }

    #[test]
    fn it_eats_chatter() {
        let mut debouncer = Debouncer::new(test_config(15, "Standard"));

        // press and release
        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let release = InputEvent { code: 35, value: 0, timestamp_us: 1_100_000 };

        assert!(debouncer.process(&press));
        assert!(debouncer.process(&release));

        // A fake bounce 5 ms later, which should be eaten
        let bounce = InputEvent { code: 35, value: 1, timestamp_us: 1_105_000 };
        assert!(!debouncer.process(&bounce));

        // Real second press 200 ms later, should go through
        let real_press = InputEvent { code: 35, value: 1, timestamp_us: 1_300_000 };
        assert!(debouncer.process(&real_press));
    }

    #[test]
    fn aggressive_blocks_rapid_taps() {
        let mut debouncer = Debouncer::new(test_config(50, "Aggressive"));

        let press1 = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let press2 = InputEvent { code: 35, value: 1, timestamp_us: 1_020_000 };

        assert!(debouncer.process(&press1));
        assert!(!debouncer.process(&press2));
    }
}