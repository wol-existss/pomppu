// The debouncing module lives here!

use std::collections::HashMap;
use crate::config::PomppuConfig;
use crate::events::{InputEvent, DebounceMode};

pub struct Debouncer {
    last_release: HashMap<u16, u128>,
    last_press: HashMap<u16, u128>,
    config: PomppuConfig,
}

impl Debouncer {
    pub fn new(config: PomppuConfig) -> Self {
        Self {
            last_release: HashMap::new(),
            last_press: HashMap::new(),
            config,
        }
    }

    fn effective_settings(&self, code: u16) -> (DebounceMode, u128) {
        let global_mode = DebounceMode::from_str(&self.config.global.mode);
        let global_threshold = (self.config.global.threshold_ms as u128) * 1_000;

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

    pub fn process(&mut self, event: &InputEvent) -> Vec<InputEvent> {
        let (mode, threshold_us) = self.effective_settings(event.code);

        match event.value {
            1 => { // Key Down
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

                if is_chatter { return vec![]; }
                self.last_press.insert(event.code, event.timestamp_us);
                vec![event.clone()]
            }
            0 => { // Key Up
                self.last_release.insert(event.code, event.timestamp_us);
                vec![event.clone()]
            }
            2 => { // Repeat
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
            _ => vec![event.clone()],
        }
    }
}