// pomppu-core: filter and backend stuff goes here!
// Do not call slint in this file.

use std::collections::{HashMap, HashSet};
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

    // Defaults to ["keyboard"] if unspecified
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

// the SOCD (opposite keys) section
#[derive(Debug, Deserialize, Clone)]
pub struct SocdConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,
    
    #[serde(default = "default_socd_pairs")]
    pub pairs: Vec<[u16; 2]>,
}

fn default_true() -> bool { true }

fn default_socd_pairs() -> Vec<[u16; 2]> {
    // WASD/Arrow keys
    vec![[30, 32], [17, 31], [105, 106], [103, 108]]
}



// master container for whole file
#[derive(Debug, Deserialize, Clone)]
pub struct PomppuConfig {
    pub global: GlobalConfig,

    #[serde(default)]
    pub socd: SocdConfig,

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

        // Build dir if it exists not!
        if !path.exists() {
            std::fs::create_dir_all(&path)?;
            println!("Created pomppu directory at {:?}", path);
        }

        path.push("pomppu.wol");

        // If the file does not exist, write a fresh default cfg
        if !path.exists() {
            let default_content = r#"
[global]
mode = "Standard"
threshold_ms = 15
# https://github.com/torvalds/linux/blob/master/include/uapi/linux/input-event-codes.h
# best we can do for now :sob:
[socd]
enabled = false
pairs = [[30, 32], [17, 31], [105, 106], [102, 108]]
            "#;

            std::fs::write(&path, default_content)?;
            println!("Created fresh config at {:?}", path);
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
            socd: SocdConfig::default(),
            keys: HashMap::new(),
            devices: HashMap::new(),
        }
    }
}

impl Default for SocdConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            pairs: default_socd_pairs(),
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
            _ => DebounceMode::Standard, // Default to standard if undefined or somethings
        }
    }
}

// SOCD Cleaning

pub struct SocdCleaner {
    active_keys: HashSet<u16>,
    socd_map: HashMap<u16, u16>
}

impl SocdCleaner {
    pub fn new(socd_config: &SocdConfig) -> {
        let mut socd_map = HashMap::new();
        if socd_config.enabled {
            for pair in &socd_config.pairs {
                socd_map.insert(pair[0], pair[1]);
                socd_map.insert(pair[[1], pair[0]);
            }
        }
        Self {
            active_keys: HashSet::new(),
            socd_map,
        }
    }

    pub fn process(&mut self, event: &InputEvent) -> Vec<InputEvent> {
        let mut events_to_emit = Vec::new();

        match event.value {
            1 => { // Key Down
                if let Some(&opposite_code) = self.socd_map.get(&event.code) {
                    if self.active_keys.contains(&opposite_code) {
                        events_to_emit.push(InputEvent {
                            code: opposite_code,
                            value: 0,
                            timestamp_us: event.timestamp_us,
                        });
                        self.active_keys.remove(&opposite_code);
                    }
                }
                self.active_keys.insert(event.code);
                events_to_emit.push(event.clone());
            }
            0 => { // Key Up
                self.active_keys.remove(&event.code);
                events_to_emit.push(event.clone());
            }
            _ => {
                events_to_emit.push(event.clone());
            }
        }
        events_to_emit
    }
}

// ye olde braintangles

pub struct Debouncer {
    last_release: HashMap<u16, u128>,
    last_press: HashMap<u16, u128>,
    config: PomppuConfig, // Holds the config, of course
}

impl Debouncer {

    pub fn new(config: PomppuConfig) -> Self {
        let mut socd_map = HashMap::new();

        // build fast map one time (per-exec)
        if config.socd.enabled {
            for pair in &config.socd.pairs {
                socd_map.insert(pair[0], pair[1]);
                socd_map.insert(pair[1], pair[0]);
            }
        }

        Self {
            last_release: HashMap::new(),
            last_press: HashMap::new(),
            config,
            active_keys: HashSet::new(),
            socd_map,
        }
    }

    fn effective_settings(&self, code: u16) -> (DebounceMode, u128) {
        let global_mode = DebounceMode::from_str(&self.config.global.mode);
        let global_threshold = (self.config.global.threshold_ms as u128) * 1_000;

        // Check if the particular key has an override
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

    // returns a list of events to emit. empty list = chatter!
    // Return list of events to emit--empty list = chatter!
    pub fn process(&mut self, event: &InputEvent) -> Vec<InputEvent> {
        let (mode, threshold_us) = self.effective_settings(event.code);

        match event.value {
            1 => { // Key Down
                // Debounce Check
                let is_chatter = match mode {
                    DebounceMode::Standard => {
                        if let Some(&last_up_time) = self.last_release.get(&event.code) {
                            event.timestamp_us.saturating_sub(last_up_time) < threshold_us
                        } else { false }
                    }
                    DebounceMode::Aggressive => {
                        if let Some(&last_down_time) = self.last_press.get(&event.code) {
                            event.timestamp_us.saturating_sub(last_down_time) < threshold_us
                        } else { false }
                    }
                };

                if is_chatter { return vec![]; } // it's a... pomppu. pass

                let mut events_to_emit = Vec::new();

                // SOCD Check
                if let Some(&opposite_code) = self.socd_map.get(&event.code) {
                    if self.active_keys.contains(&opposite_code) {
                        // Synthesize a release for the old key first
                        events_to_emit.push(InputEvent {
                            code: opposite_code,
                            value: 0,
                            timestamp_us: event.timestamp_us,
                        });
                        self.active_keys.remove(&opposite_code);
                    }
                }

                // Accept new key
                self.last_press.insert(event.code, event.timestamp_us);
                self.active_keys.insert(event.code);
                events_to_emit.push(event.clone());
                
                events_to_emit // it's not a pomppu!
            }
            0 => { // Key Up
                // Remember when so the next pomppu can be caught
                self.last_release.insert(event.code, event.timestamp_us);
                self.active_keys.remove(&event.code);
                vec![event.clone()]
            }
            2 => { // Repeat events
                // Std: repeats are always fine (kernel only sends after valid press)
                // Aggr: block repeats within the lockout window
                let is_chatter = match mode {
                    DebounceMode::Standard => false,
                    DebounceMode::Aggressive => {
                        if let Some(&last_down_time) = self.last_press.get(&event.code) {
                            event.timestamp_us.saturating_sub(last_down_time) < threshold_us
                        } else { false }
                    }
                };
                
                if is_chatter { vec![] } else { vec![event.clone()] }
            }
            _ => vec![event.clone()], // unknown inputs pass
        }
    }
}

// Tests/checks!
#[cfg(test)]
mod tests {
    use super::*;

    // Helper function for easily building testing config
    fn test_config(threshold_ms: u64, mode_str: &str) -> PomppuConfig {
        PomppuConfig {
            global: GlobalConfig {
                mode: mode_str.to_string(),
                threshold_ms,
                device_mode: "system".to_string(),
                system_types: vec!["keyboard".to_string()],
            },
            socd: SocdConfig::default(),
            keys: HashMap::new(),
            devices: HashMap::new(),
        }
    }

    #[test]
    fn it_eats_chatter() {
        pub fn new(config: PomppuConfig) -> Self {
            Self{
                last_release: HashMap::new(),
                last_press: HashMap::new(),
                config,
            }
        }

        // press and release
        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let release = InputEvent { code: 35, value: 0, timestamp_us: 1_100_000 };

        assert_eq!(debouncer.process(&press).len(), 1);
        assert_eq!(debouncer.process(&release).len(), 1);

        // A fake bounce 5 ms later, which should be eaten
        let bounce = InputEvent { code: 35, value: 1, timestamp_us: 1_105_000 };
        assert!(debouncer.process(&bounce).is_empty());

        // Real second press 200 ms later, should go through
        let real_press = InputEvent { code: 35, value: 1, timestamp_us: 1_300_000 };
        assert_eq!(debouncer.process(&real_press).len(), 1);
    }

    #[test]
    fn aggressive_blocks_rapid_taps() {
        let mut debouncer = Debouncer::new(test_config(50, "Aggressive"));

        let press1 = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let press2 = InputEvent { code: 35, value: 1, timestamp_us: 1_020_000 };

        assert_eq!(debouncer.process(&press1).len(), 1);
        assert!(debouncer.process(&press2).is_empty());
    }
    
    #[test]
    fn socd_resolves_opposites() {
        let mut debouncer = Debouncer::new(test_config(15, "Standard"));
        
        // Press A key (30)
        let a_down = InputEvent { code: 30, value: 1, timestamp_us: 1_000_000 };
        let events = debouncer.process(&a_down);
        assert_eq!(events.len(), 1);

        // Press D key (32) while holding A
        // should emit [A_up, D_Down]
        let d_down = InputEvent { code: 32, value: 1, timestamp_us: 1_500_000 };
        let events = debouncer.process(&d_down);
        
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].code, 30); // First event is synthetic A up
        assert_eq!(events[0].value, 0);
        assert_eq!(events[1].code, 32); // Second event is real D down
        assert_eq!(events[1].value, 1);
    }

    #[test]
    fn releases_always_pass_through() {
        let mut debouncer = Debouncer::new(test_config(15, "Standard"));

        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let release = InputEvent { code: 35, value: 0, timestamp_us: 1_100_000};

        assert_eq!(debouncer.process(&press).len(), 1);
        assert_eq!(debouncer.process(&release).len(), 1);
    }

    #[test]
    fn aggressive_blocks_repeats_within_threshold() {
        let mut debouncer = Debouncer::new(test_config(50, "Aggressive"));

        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let early_repeat = InputEvent { code: 35, value: 2, timestamp_us: 1_020_000 }; // 20 miliseconndes
        let late_repeat = InputEvent { code: 35, value: 2, timestamp_us: 1_060_000 }; // 60 mililleisecondes

        assert_eq!(debouncer.process(&press).len(), 1);
        assert!(debouncer.process(&early_repeat).is_empty()); // blocked
        assert_eq!(debouncer.process(&late_repeat).len(), 1); // passes
    }

    #[test]
    fn standard_always_passes_repeats() {
        let mut debouncer = Debouncer::new(test_config(50, "standard"));

        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let repeat = InputEvent { code: 35, value: 2, timestamp_us: 1_010_000 }; // 10 ms thhis time

        assert_eq!(debouncer.process(&press).len(), 1);
        assert_eq!(debouncer.process(&repeat).len(), 1); // should pass in standard
    }

    #[test]
    fn per_key_threshold_override() {
        let mut config = test_config(15, "Standard");
        config.keys.insert(35, KeyConfig {
            mode: None,
            threshold_ms: Some(100), // override just trhis key
        });

        let mut debouncer = Debouncer::new(config);

        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let release = InputEvent { code: 35, value: 0, timestamp_us: 1_050_000 };
        let bounce = InputEvent { code: 35, value: 1, timestamp_us: 1_080_000 }; // 30 ms after release

        assert_eq!(debouncer.process(&press).len(), 1);
        assert_eq!(debouncer.process(&release).len(), 1);
        // 30ms < 100ms override threshold, it should be eaten
        assert!(debouncer.process(&bounce).is_empty());
    }

    #[test]
    fn per_key_mode_override() {
        let mut config = test_config(50, "Standard");
        config.keys.insert(35, KeyConfig {
            mode: Some("Aggressive".to_string()),
            threshold_ms: None,
        });

        let mut debouncer = Debouncer::new(config);

        let press1 = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let press2 = InputEvent { code: 35, value: 1, timestamp_us: 1_020_000 }; // rapide

        assert_eq!(debouncer.process(&press1).len(), 1);
        assert!(debouncer.process(&press2).is_empty()); // Aggressive blocks rapid press
    }

    #[test]
    fn unknown_values_pass_through() {
        let mut debouncer = Debouncer::new(test_config(15, "Standard"));

        let weird = InputEvent { code: 35, value: 3, timestamp_us: 1_000_000};
        assert_eq!(debouncer.process(&weird).len(), 1);
    }
}