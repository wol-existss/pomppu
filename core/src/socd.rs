use std::collections::{HashMap, HashSet};
use crate::config::SocdConfig;
use crate::events::InputEvent;

pub struct SocdCleaner {
    active_keys: HashSet<u16>,
    socd_map: HashMap<u16, u16>,
}

impl SocdCleaner {
    pub fn new(socd_config: &SocdConfig) -> Self {
        let mut socd_map = HashMap::new();
        if socd_config.enabled {
            for pair in &socd_config.pairs {
                socd_map.insert(pair[0], pair[1]);
                socd_map.insert(pair[1], pair[0]);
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