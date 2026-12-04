use evdev::{Device, EventType};
use evdev::uinput::VirtualDeviceBuilder;
use std::time::UNIX_EPOCH;

use pomppu_core::{Debouncer, DebounceMode, InputEvent, PomppuConfig};

fn main() -> std::io::Result<()> {
    // List devices if no arg provided
    if std::env::args().nth(1).is_none() {
        for (path, device) in evdev::enumerate() {
            println!("{}  {}", path.display(), device.name().unwrap_or("?"));
        }
        return Ok(());
    }

    // Open the specified device
    let path = std::env::args().nth(1).unwrap();
    let mut device = Device::open(&path)?;
    println!("listening on: {} ({})", path, device.name().unwrap_or("?"));

    // Load the configuration!
    // If the file is improper or nonexistent, fall back to defaults
    let config = PomppuConfig::load().unwrap_or_default();
    println!("Config loaded! Global mode: {}, Threshold: {}ms", 
             config.global.mode, config.global.threshold_ms);

    let mut debouncer = Debouncer::new(config);

    // Physical keyboard is processed by pomppu
    device.grab()?;

    // Create a virtual keyboard
    let mut virtual_kb = VirtualDeviceBuilder::new()?
        .name("Pomppu Virtual HID Device")
        .with_keys(device.supported_keys().unwrap())?
        .build()?;

    loop {
        for event in device.fetch_events()? {
            if event.event_type() == EventType::KEY {
                let micros = event.timestamp()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_micros();

                let input_event = InputEvent {
                    code: event.code(),
                    value: event.value(),
                    timestamp_us: micros,
                };

                // ask if event is real or a... pomppu
                let is_real = debouncer.process(&input_event);

                if is_real {
                    virtual_kb.emit(&[event])?;
                }
            } else {
                virtual_kb.emit(&[event])?;
            }
        }
    }
}