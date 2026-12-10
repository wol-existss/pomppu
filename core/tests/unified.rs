// This file contains the unified testing for every module

use std::collections::HashMap;
use pomppu_core::{
    Debouncer, GlobalConfig, InputEvent, KeyConfig, PomppuConfig, SocdCleaner, SocdConfig,
};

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
    let mut debouncer = Debouncer::new(test_config(15, "Standard"));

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
    // Construct config
    let config = test_config(15, "Standard");

    // Pass a reference to just socd part of conf
    let mut socd = SocdCleaner::new(&config.socd);

    // Press A key (30)
    let a_down = InputEvent { code: 30, value: 1, timestamp_us: 1_000_000 };
    let events = socd.process(&a_down);
    assert_eq!(events.len(), 1);

    // Press D key (32) while holding A
    // should emit [A_up, D_Down]
    let d_down = InputEvent { code: 32, value: 1, timestamp_us: 1_500_000 };
    let events = socd.process(&d_down);

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].code, 30); // First event: synthetic A up
    assert_eq!(events[0].value, 0);
    assert_eq!(events[1].code, 32); // Second event: real D down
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