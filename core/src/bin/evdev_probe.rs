use evdev::{Device, EventType};
use evdev::uinput::VirtualDevice;
use std::time::UNIX_EPOCH;

use pomppu_core::{Debouncer, InputEvent, PomppuConfig, SocdCleaner};

fn main() -> std::io::Result<()> {
    // Firstly, CLI flags that perform quick tasks
    if std::env::args().nth(1).is_none() {
        println!("#--lookinng for keyboards!--#");
        if let Ok(mut enumerator) = udev::Enumerator::new() {
            let _ = enumerator.match_subsystem("input");
            if let Ok(devices) = enumerator.scan_devices() {
                for device in devices {
                    let is_keyboard = device.property_value("ID_INPUT_KEYBOARD")
                        .map(|val| val == "1")
                        .unwrap_or(false);

                    if is_keyboard {
                        if let Some(node) = device.devnode() {
                            let name = evdev::Device::open(node)
                                .map(|d| d.name().unwrap_or("Unnknown").to_string())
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
            println!("Permanently wiped config folder.");
        }
        println!("Pomppu hass reverted to factory defaults at its masters cruel hand...");
        return Ok(());
    }

    if std::env::args().any(|arg| arg == "--keycodes") {
        let path = std::env::args().nth(2).unwrap();
        let mut device = Device::open(&path)?;
        println!("Sniffing keycodes from: {} ({})", path, device.name().unwrap_or("?"));
        println!("Press keys to display keycodes. Use Ctrl+C to exit!");

        loop {
            for event in device.fetch_events()? {
                if event.event_type() == EventType::KEY && event.value() == 1 {
                    println!("pressed: code {}", event.code());
                }
            }
        }
    }

    // Load the configuration
    let config = PomppuConfig::load().unwrap_or_default();
    println!("Config loaded! Global mode: {}, Device Mode: {}",
             config.global.mode, config.global.device_mode);

    // Look for target device based on the config
    let mut target_device_path = None;
    let mut target_device = None;

    for (path, device) in evdev::enumerate() {
        let should_grab = match config.global.device_mode.as_str() {
            "system" => {
                // A real keyboard needs letter keys, check!
                device.supported_keys()
                    .map(|keys| keys.iter().any(|keycode| (16..=58).contains(&keycode.code())))
                    .unwrap_or(false)
            }
            "selected" => {
                // Check if device's name matches a key in [devices] ssegment of the config
                device.name().map_or(false, |name| config.devices.contains_key(name))
            }
            _ => false,
        };

        if should_grab {
            println!("Found target device: {} ({})", path.display(), device.name().unwrap_or("?"));
            target_device_path = Some(path.clone());
            target_device = Some(device);
            break; // Safety--only grab the first match to avoid locking all HID
        }
    }

    // Fail gracefully if nnothing is found
    let (path, mut device) = match (target_device_path, target_device) {
        (Some(p), Some(d)) => (p, d),
        _ => {
            eprintln!("No matchingg devices found for '{}' mode", config.global.device_mode);
            std::process::exit(1);
        }
    };

    // Grab the device and create the virrtual keyboard
    println!("Grabbing {}...", path.display());
    device.grab()?;

    let mut virtual_kb = VirtualDevice::builder()?
        .name(&format!("Pomppu Virtual {}", device.name().unwrap_or("Device")))
        .with_keys(device.supported_keys().unwrap())?
        .build()?;

    let mut debouncer = Debouncer::new(config.clone());

    let mut socd_cleaner = if config.socd.enabled {
        Some(SocdCleaner::new(&config.socd))
    } else {
        None
    };

    // AT LAST the main event loop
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

                // The followingg only operate if the thread exists //
                // Otherwise, if it's not in the config, it won't run//

                // Start with the raw phhyhsiucal event
                let mut current_events = vec![input_event];

                // debouncer
                let mut debounced_events = Vec::new();
                for evt in current_events {
                    debounced_events.extend(debouncer.process(&evt));
                }
                current_events = debounced_events;

                // SOCD cleaner
                if let Some(socd) = &mut socd_cleaner {
                    let mut cleaned = Vec::new();
                    for evt in current_events {
                       cleaned.extend(socd.process(&evt));
                    }
                    current_events = cleaned;
                }

                // Whatever ssurvived gets emitted!
                let final_events = current_events;

                if !final_events.is_empty() {
                    let mut evdev_events = Vec::new();
                    for out in final_events {
                        evdev_events.push(evdev::InputEvent::new(EventType::KEY.0, out.code, out.value));
                    }
                    virtual_kb.emit(&evdev_events)?;
                }

            } else {
                virtual_kb.emit(&[event])?;
            }
        }
    }
}