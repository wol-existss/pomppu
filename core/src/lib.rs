// pomppu-core: filter and backend stuff goes here!
// Do not call slint in this file.

use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct InputEvent {
    pub code: u16,
    pub value: i32,
    pub timestamp_us: u128, // temps depuis Epoch or whatever
}

// The debouncing mode!
#[derive(Debug, Clone, Copy)]
pub enum DebounceMode {
    Standard, // zero latency key supression
    Aggressive, // Locks key for whole threshold duration for broken switches
}

// ye olde braintangles

pub struct Debouncer {
    last_release: HashMap<u16, u128>,
    last_press: HashMap<u16, u128>,
    // Length of a bounce in microseconds
    bounce_threshold_us: u128,
    mode: DebounceMode,
}

impl Debouncer {
    pub fn new(bounce_ms: u64, mode: DebounceMode) -> Self {
        Self {
            last_release: HashMap::new(),
            last_press: HashMap::new(),
            bounce_threshold_us: (bounce_ms * 1_000) as u128, 
            mode,
        }
    }

    // returns true if event is real, false if it's chatter
    pub fn process(&mut self, event: &InputEvent) -> bool {
        match event.value {
            1 => { // when the key is down
                match self.mode {
                    DebounceMode::Standard => {
                        if let Some(&last_up_time) = self.last_release.get(&event.code) {
                            let gap = event.timestamp_us.saturating_sub(last_up_time);
                            if gap < self.bounce_threshold_us {
                                return false; // it's a... pomppu. pass
                            }
                        }
                    }
                    DebounceMode::Aggressive => {
                        if let Some(&last_down_time) = self.last_press.get(&event.code) {
                            let gap = event.timestamp_us.saturating_sub(last_down_time);
                            if gap < self.bounce_threshold_us {
                                return false;
                            }
                        }
                    }
                }
                self.last_press.insert(event.code, event.timestamp_us);
                true // it's not a pomppu!
            }
            0 => { // key up
                // Remember when so the next pomppu can be caught
                self.last_release.insert(event.code, event.timestamp_us);
                true
            }
            _ => true, // repeats and others pass
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_eats_chatter() {
        let mut debouncer = Debouncer::new(15, DebounceMode::Standard); // 15 ms threshold for now

        // press and relelalslelase
        let press = InputEvent { code: 35, value: 1, timestamp_us: 1_000_000 };
        let release = InputEvent { code: 35, value: 0, timestamp_us: 1_100_000 };

        assert!(debouncer.process(&press));
        assert!(debouncer.process(&release));

        // A fake bounce 5 ms later, which should be eaten (?)
        let bounce = InputEvent { code: 35, value: 1, timestamp_us: 1_105_000 };
        assert!(!debouncer.process(&bounce));

        let real_press = InputEvent { code: 35, value: 1, timestamp_us: 1_300_000};
        assert!(debouncer.process(&real_press));
    }

    #[test]
    fn aggressive_blocks_rapid_taps() {
        let mut debouncer = Debouncer::new(50, DebounceMode::Aggressive);

        let press1 = InputEvent { code: 35, value: 1, timestamp_us: 1000 };
        let press2 = InputEvent { code: 35, value: 1, timestamp_us: 1020 };

        assert!(debouncer.process(&press1));
        assert!(!debouncer.process(&press2));
    }
}
