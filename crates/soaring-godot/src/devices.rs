use crate::glider::GliderFlight;
use godot::prelude::*;
use soaring_core::computer::Feed;
use soaring_core::igc::Date;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};

/// So many devices are heard out at once, more than a cockpit has.
const MOST: usize = 8;
/// So often a device is read in one picture, 512 bytes each: a flood must not hold up the game.
const READS: usize = 16;

/// Real flight computers, phones and tablets, that hear over the network what `ComputerLink` tells the one in the cockpit.
/// They connect to the game, as they do to other simulators, and it only speaks: what they say is thrown away.
#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct DeviceLink {
    line: Option<Line>,
    feed: Option<Feed>,
}

#[godot_api]
impl DeviceLink {
    /// Lets devices connect to this port, from anywhere in the network, or with `near` only from this computer. Returns whether
    /// that was possible.
    #[func]
    fn open(&mut self, port: i64, near: bool) -> bool {
        self.close();
        let from = if near { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
        self.line = u16::try_from(port).ok().and_then(|port| Line::open(from, port).ok());
        self.line.is_some()
    }

    #[func]
    fn close(&mut self) {
        self.line = None;
    }

    #[func]
    fn is_open(&self) -> bool {
        self.line.is_some()
    }

    /// How many are connected.
    #[func]
    fn devices(&self) -> i64 {
        self.line.as_ref().map_or(0, |line| line.devices.len() as i64)
    }

    /// See `ComputerLink`.
    #[func]
    fn plug_in(&mut self, date: PackedInt64Array, hour: f64, sea_level: f64) {
        let date: Date = [0, 1, 2].map(|i| date.get(i).unwrap_or(1));
        self.feed = Some(Feed::new(date, hour, sea_level));
    }

    /// Passes on what the instruments say now. Call it in every frame.
    #[func]
    fn hear(&mut self, flight: Gd<GliderFlight>) {
        let flight = flight.bind();
        if let (Some(line), Some(feed), Some(flight)) = (&mut self.line, &mut self.feed, &flight.flight) {
            line.say(&feed.listen(flight));
        }
    }

    /// See `ComputerLink`.
    #[func]
    fn repeat(&mut self) {
        if let Some(feed) = &mut self.feed {
            feed.repeat();
        }
    }
}

/// Nothing here ever waits: not for a device, and not for the network.
struct Line {
    door: TcpListener,
    devices: Vec<TcpStream>,
}

impl Line {
    fn open(from: Ipv4Addr, port: u16) -> io::Result<Self> {
        let door = TcpListener::bind((from, port))?;
        door.set_nonblocking(true)?;
        Ok(Self { door, devices: Vec::new() })
    }

    fn say(&mut self, words: &str) {
        // One that has left, or that no longer takes anything, comes back by itself when it is ready again.
        self.devices.retain_mut(|device| listens(device) && device.write_all(words.as_bytes()).is_ok());
        for _ in 0..MOST {
            let Ok((device, _)) = self.door.accept() else { break };
            if self.devices.len() < MOST && device.set_nonblocking(true).is_ok() {
                // Small news often, not much at once.
                let _ = device.set_nodelay(true);
                self.devices.push(device);
            }
        }
    }
}

/// Whether it is still there. Throws away what it says.
fn listens(device: &mut TcpStream) -> bool {
    let mut said = [0; 512];
    for _ in 0..READS {
        match device.read(&mut said) {
            Ok(0) => return false,
            Ok(_) => {}
            Err(why) => return matches!(why.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted),
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn line() -> (Line, u16) {
        let line = Line::open(Ipv4Addr::LOCALHOST, 0).unwrap();
        let port = line.door.local_addr().unwrap().port();
        (line, port)
    }

    fn device(port: u16) -> TcpStream {
        let device = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        device.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        device
    }

    /// Says nothing until this is so.
    fn until(line: &mut Line, so: impl Fn(&Line) -> bool) {
        let from = Instant::now();
        while !so(line) {
            assert!(from.elapsed() < Duration::from_secs(5), "{} devices", line.devices.len());
            line.say("");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn all_devices_hear_the_same() {
        let (mut line, port) = line();
        let mut two = [device(port), device(port)];
        until(&mut line, |line| line.devices.len() == 2);
        two[0].write_all(b"$PXCSOAR,hello\r\n").unwrap();
        line.say("$GPRMC,1\r\n");
        for device in &mut two {
            let mut heard = [0; 10];
            device.read_exact(&mut heard).unwrap();
            assert_eq!(&heard, b"$GPRMC,1\r\n");
        }
    }

    #[test]
    fn a_device_may_leave_and_come_back() {
        let (mut line, port) = line();
        let first = device(port);
        until(&mut line, |line| line.devices.len() == 1);
        drop(first);
        until(&mut line, |line| line.devices.is_empty());
        let _again = device(port);
        until(&mut line, |line| line.devices.len() == 1);
    }

    #[test]
    fn a_device_that_takes_nothing_holds_nobody_up() {
        let (mut line, port) = line();
        let _deaf = device(port);
        until(&mut line, |line| line.devices.len() == 1);
        let words = "x".repeat(1 << 16);
        let mut longest = Duration::ZERO;
        for _ in 0..2000 {
            let from = Instant::now();
            line.say(&words);
            longest = longest.max(from.elapsed());
            if line.devices.is_empty() {
                break;
            }
        }
        println!("at most {longest:?}");
        assert!(line.devices.is_empty() && longest < Duration::from_millis(100));
    }

    #[test]
    fn only_so_many_at_once() {
        let (mut line, port) = line();
        let _many: Vec<_> = (0..MOST + 3).map(|_| device(port)).collect();
        until(&mut line, |line| line.devices.len() == MOST);
        for _ in 0..5 {
            line.say("");
        }
        assert_eq!(line.devices.len(), MOST);
    }
}
