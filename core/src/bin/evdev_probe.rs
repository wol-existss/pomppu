use evdev::{Device, EventSummary};
use std::time::UNIX_EPOCH;

fn main() -> std::io::Result<()> {
    if std::env::args().nth(1).is_none() {
        for (path, device) in evdev::enumerate() {
            println!("{}  {}", path.display(), device.name().unwrap_or("?"));
        }
        return Ok(());
    }

    let path = std::env::args().nth(1).unwrap();
    let mut device = Device::open(&path)?;
    println!("listening on: {} ({})", path, device.name().unwrap_or("?"));

    loop {
        for event in device.fetch_events()? {
            if let EventSummary::Key(_, key, value) = event.destructure() {
                let micros = event.timestamp()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_micros();
                let action = match value {
                    0 => "up",
                    1 => "down",
                    2 => "repeat",
                    _ => "?",
                };
                println!("{micros}  {key:?}  {action}");
            }
        }
    }
}
