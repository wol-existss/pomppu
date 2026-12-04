use evdev::{Device, EventSummary};
use std::time::UNIX_EPOCH;
use pomppu_core::{Debouncer, DebounceMode, InputEvent};

fn main() -> std::io::Result<()> {
    // List devices if no arg provided
    if std::env::args().nth(1).is_none() {
        for (path, device) in evdev::enumerate() {
            println!("{}  {}", path.display(), device.name().unwrap_or("?"));
        }
        return Ok(());
    };

    // Open the specified device
    let path = std::env::args().nth(1).unwrap();
    let mut device = Device::open(&path)?;
    println!("listening on: {} ({})", path, device.name().unwrap_or("?"));


    // Parse --aggressive flag from remaininng args
    // .skip thingamabob skips binary name 0 and device pathh 1

    let args: Vec<String> = std::env::args().skip(2).collect();
    let mode = if args.contains(&"--aggressive".to_string()) {
        DebounceMode::Aggressive
    } else {
        DebounceMode::Standard
    };

    // Create debounce mgr with X ms threshold
    let mut debouncer = Debouncer::new(1000, mode);
    println!("mode: {:?} | threshold: 50ms", mode);

    loop {
        for event in device.fetch_events()? {
            if let EventSummary::Key(_, key, value) = event.destructure() {
                let micros = event.timestamp()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_micros();

                let input_event = InputEvent {
                    code: key.0,            // key.0 extracts thhe raw u16 code
                    value: value as i32,    // cast from evdev's type to i32
                    timestamp_us: micros,   // already u128 us
                };

                // ask if event is real or a... pomppu
                let is_real = debouncer.process(&input_event);

                let action = match value {
                    0 => "up",
                    1 => "down",
                    2 => "repeat",
                    _ => "?",
                };
                let status = if is_real {
                    "pass"
                } else {
                    "pomppu, rejected"
                };

                print!("{status} {micros} {key:?} {action}");
            }
        }
    }
}
