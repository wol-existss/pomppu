// Import generated code from slint
// slint::include_modules!();

use evdev::{Device, EventSummary}; // for any key interception or insertion
use std::time::UNIX_EPOCH; // basis for temporal eventso

fn main() -> std::io::Result<()> {

    if std::env::args().nth(1).is_none() {
        for (path, device) in evdev:enumerate() {
            println!("{} {}", path.display(), device.name().unwrap_or("?"))
        }
        return Ok(());
    }

    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "/dev/input/event4".to_string());

    let mut device = Device::open(&path)?; // Decide which device to listen to
    println!("Currently listening on:: {} ({})", path, device.name().unwrap_or("?"));

    // Continue reading indefinetly
    loop {
        // get keyboard events--sleep when outa use
        for event in device.fetch_events()? {
            // ignore non keystroke inputs
            if let EventSummary::Key(_,  key, value) = event.destructure() {
                let micros = event.timestamp()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_micros();

                // input table thingamabobobobobob. holding downn aa key produces a stream of twos, the key going downn produces a 1, etc. etc.
                let action = match value {
                    0 => "up",
                    1 => "down",
                    2 => "repeat",
                    _ => "?",
                };
                println!("{micros}  {key:?}  {action}");// print which keyy,y when it wwas pressed
            }
        }
    }

}

