use std::collections::HashMap;
use serde::Deserialize;

#[derive(Debug, Deserialize, Clone)]
pub struct GlobalConfig {
    pub mode: String,
    pub threshold_ms: u64,

    #[serde(default = "default_device_mode")]
    pub device_mode: String,

    #[serde(default = "default_system_types")]
    pub system_types: Vec<String>,
}

fn default_device_mode() -> String { "system".to_string() }
fn default_system_types() -> Vec<String> { vec!["keyboard".to_string()] }

#[derive(Debug, Deserialize, Clone)]
pub struct KeyConfig {
    pub mode: Option<String>,
    pub threshold_ms: Option<u64>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct DeviceConfig {
    pub mode: Option<String>,
    pub threshold_ms: Option<u64>
}

#[derive(Debug, Deserialize, Clone)]
pub struct SocdConfig {
    #[serde(default = "default_true")]
    pub enabled: bool,

    #[serde(default = "default_socd_pairs")]
    pub pairs: Vec<[u16; 2]>,
}

fn default_true() -> bool { true }

fn default_socd_pairs() -> Vec<[u16; 2]> {
    // WASD and arrow keys for now
    vec![[30, 32], [17, 31], [105, 106], [103, 108]]
}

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

// Contains default configuration btw
impl PomppuConfig {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let mut path = dirs::config_dir()
            .ok_or("Pomppu could not find the user config directory")?;
        path.push("pomppu");

        if !path.exists() {
            std::fs::create_dir_all(&path)?;
            println!("Created pomppu directory: {:?}", path)
        }

        path.push("pomppu.wol");

        if !path.exists() {
            let default_content = r#"
[global]
mode = "Standard"
threshold_ms = 15
# These are the keycodes on linux:
# https://github.com/torvalds/linux/blob/master/include/uapi/linux/input-event-codes.h
[socd]
enabled = false
pairs = [[30, 32], [17, 31], [105, 106], [102, 108]]
            "#;
            std::fs::write(&path, default_content)?;
            println!("Created config at {:?}", path);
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

