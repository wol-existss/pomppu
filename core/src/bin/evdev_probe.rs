use evdev::{Device, EventType};
use evdev::uinput::VirtualDevice;
use std::time::UNIX_EPOCH;

// Import pomppu
use pomppu_core::{Debouncer, InputEvent, PomppuConfig};

fn main() -> std::io::Result<()> {
    // List devices if no arg provided
    if std::env::args().nth(1).is_none() {
        println!("#--scanning for keyboardwn!--#");

        if let Ok(mut enumerator) = udev::Enumerator::new() {
            let _ = enumerator.match_subsystem("input");

            if let Ok(devices) = enumerator.scan_devices() {
                for device in devices {
                    // Check if OS tagged dev as a kb
                    let is_keyboard = device.property_value("ID_INPUT_KEYBOARD")
                        .map(|val| val == "1")
                        .unwrap_or(false);

                    if is_keyboard {
                        if let Some(node) = device.devnode() {
                            let name = evdev::Device::open(node)
                                .map(|d| d.name().unwrap_or("Unknown").to_string())
                                .unwrap_or_else(|_| "Locked".to_string());

                            println!("  - {} ({})", node.display(), name);
                        }
                    }
                }
            }
        }

        return Ok(());
    }

    if std::env::args().any(|arg| arg == "--reset") {
        let mut path = dirs::config_dir()
            .ok_or(std::io::Error::new(std::io::ErrorKind::NotFound, "Could not find configuration directory!"))?;

        path.push("pomppu");

        if path.exists() {
            std::fs::remove_dir_all(&path)?;
            println!("Permanently wiped config folder!");
        }

        println!("Pomppu has reverted to factory defaults at its master's cruel hand.");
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
    let mut virtual_kb = VirtualDevice::builder()?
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

                //
                let input_event = InputEvent {
                    code: event.code(),
                    value: event.value(),
                    timestamp_us: micros,
                };

                // Return a list of events and not a tofu
                let output_events = debouncer.process(&input_event);

                // List empty: chatter
                // 1 evemnt: normal press/keystroke
                // 2 events: SOCD consisting of synthetic release and new press
                if !output_events.is_empty() {
                    // Convert pomppu events back into evdev events
                    let mut evdev_events = Vec::new();
                    for out in output_events {
                        evdev_events.push(evdev::InputEvent::new(EventType::KEY.0, out.code, out.value));
                    }
                    virtual_kb.emit(&evdev_events)?;
                }
                //
            } else {
                virtual_kb.emit(&[event])?;
            }
        }
    }
}