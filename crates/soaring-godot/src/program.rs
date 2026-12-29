//! Runs another program beside the game which draws into a picture that both share: the flight computer XCSoar.
//!
//! `tools/xcsoar` builds it with a small change, described there in `embedded.patch`. The environment variable
//! `XCSOAR_EMBEDDED` names a file that both map into their memory. The program puts its pictures there, and takes fingers and
//! keys from its standard input. It hears the glider through a connection within this computer, as if a real one was plugged
//! in. When the game ends, even by a fault, its input ends, and so does the program.
//!
//! All of this happens on a thread of its own, so that the game never waits.

use crate::loader::add_smaller_versions;
use memmap2::{MmapOptions, MmapRaw};
use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering, fence};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// How often to look for a new picture.
const LOOK: Duration = Duration::from_millis(10);
/// How long the program may take to save its settings and end.
const LEAVES: Duration = Duration::from_secs(4);
/// Before the first pixel, bytes, and how the file begins.
const HEAD: usize = 64;
const MARK: &[u8; 8] = b"XCSPIC1\0";
/// Where Linux systems keep the certificates of web sites. The program brings none.
#[cfg(target_os = "linux")]
const CERTIFICATES: [&str; 5] = [
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
];

/// What to run.
pub struct Plan {
    pub program: PathBuf,
    pub options: Vec<OsString>,
    /// Where it keeps its files, and the name of its settings there.
    pub folder: PathBuf,
    pub settings: String,
    /// Of its picture, in pixels.
    pub size: [u32; 2],
    /// Settings that are always so.
    pub always: Vec<(String, String)>,
    /// Settings that the game chooses. What the player changes there stays, until the game wants something else.
    pub wished: Vec<(String, String)>,
}

pub struct Picture {
    pub width: usize,
    pub height: usize,
    /// RGBA, followed by every smaller version.
    pub pixels: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    /// Nothing has been drawn yet.
    Starts,
    Runs,
    Ended(String),
}

enum Order {
    Hear(String),
    Type(String),
}

struct Shown {
    state: State,
    picture: Option<Picture>,
}

/// The running program. It ends with this.
pub struct Program {
    orders: Option<Sender<Order>>,
    shown: Arc<Mutex<Shown>>,
}

/// The last one that was started: the next must wait for it, because both use the same files.
static LAST: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

impl Program {
    pub fn start(plan: Plan) -> Self {
        let (orders, listens) = channel();
        let shown = Arc::new(Mutex::new(Shown { state: State::Starts, picture: None }));
        let tell = shown.clone();
        let mut last = LAST.lock().unwrap();
        let before = last.take();
        *last = Some(thread::spawn(move || {
            if let Some(before) = before {
                let _ = before.join();
            }
            let ended = run(&plan, &listens, &tell).err().unwrap_or_default();
            let mut shown = tell.lock().unwrap();
            (shown.state, shown.picture) = (State::Ended(ended), None);
        }));
        Self { orders: Some(orders), shown }
    }

    pub fn state(&self) -> State {
        self.shown.lock().unwrap().state.clone()
    }

    /// The newest picture, once.
    pub fn picture(&self) -> Option<Picture> {
        self.shown.lock().unwrap().picture.take()
    }

    /// Sends what the instruments say.
    pub fn hear(&self, sentences: String) {
        self.order(Order::Hear(sentences));
    }

    /// Sends one line about fingers or keys, see `embedded.patch`.
    pub fn enter(&self, line: String) {
        self.order(Order::Type(line));
    }

    fn order(&self, order: Order) {
        if let Some(orders) = &self.orders {
            // It fails once the program has ended, which `state` tells.
            let _ = orders.send(order);
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.orders = None;
    }
}

/// Waits until the last program has saved its settings and ended.
pub fn wait() {
    let last = LAST.lock().unwrap().take();
    if let Some(last) = last {
        let _ = last.join();
    }
}

fn run(plan: &Plan, orders: &Receiver<Order>, shown: &Mutex<Shown>) -> Result<(), String> {
    let told = |what: &'static str| move |error: std::io::Error| format!("{what}: {error}");
    // Any free number will do.
    let line = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(told("no connection"))?;
    line.set_nonblocking(true).map_err(told("no connection"))?;
    let port = line.local_addr().map_err(told("no connection"))?.port();
    fs::create_dir_all(&plan.folder).map_err(told("no folder"))?;
    settle(plan, port).map_err(told("no settings"))?;
    let mut screen = Screen::new(plan.size).map_err(told("no picture"))?;
    let mut child = launch(plan, &screen.file).map_err(told("it does not start"))?;
    let mut keys = child.stdin.take();
    let mut glider: Option<TcpStream> = None;

    let ended = loop {
        match orders.recv_timeout(LOOK) {
            Ok(Order::Type(line)) => enter(&mut keys, &line),
            Ok(Order::Hear(sentences)) => {
                if glider.as_mut().is_some_and(|to| to.write_all(sentences.as_bytes()).is_err()) {
                    // It has closed the line, and will call again.
                    glider = None;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break None,
        }
        match line.accept() {
            Ok((to, _)) => {
                let _ = to.set_nodelay(true);
                let _ = to.set_nonblocking(false);
                let _ = to.set_write_timeout(Some(Duration::from_millis(500)));
                glider = Some(to);
            }
            Err(error) if error.kind() == ErrorKind::WouldBlock => {}
            Err(error) => break Some(format!("no connection: {error}")),
        }
        if let Some(picture) = screen.look() {
            let mut shown = shown.lock().unwrap();
            (shown.state, shown.picture) = (State::Runs, Some(picture));
        }
        if let Ok(Some(how)) = child.try_wait() {
            break Some(format!("it ended with {how}"));
        }
    };
    // Its input ends here, so it saves its settings and ends too.
    drop(keys);
    drop(glider);
    leave(child);
    ended.map_or(Ok(()), Err)
}

fn enter(keys: &mut Option<ChildStdin>, line: &str) {
    let sent = keys.as_mut().map(|to| to.write_all(format!("{line}\n").as_bytes()).and_then(|()| to.flush()));
    if matches!(sent, Some(Err(_))) {
        *keys = None;
    }
}

fn launch(plan: &Plan, picture: &Path) -> std::io::Result<Child> {
    let mut command = Command::new(&plan.program);
    command
        .args(&plan.options)
        .env("XCSOAR_EMBEDDED", picture)
        // Its pages must not change the Wi-Fi of the computer that the game runs on: it finds no way there.
        .env("DBUS_SYSTEM_BUS_ADDRESS", "unix:path=/nowhere")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(target_os = "linux")]
    if std::env::var_os("SSL_CERT_FILE").is_none()
        && let Some(file) = CERTIFICATES.iter().find(|file| Path::new(file).is_file())
    {
        command.env("SSL_CERT_FILE", file);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Without a window for its words.
        command.creation_flags(0x0800_0000);
    }
    command.spawn()
}

fn leave(mut child: Child) {
    let asked = Instant::now();
    while asked.elapsed() < LEAVES {
        match child.try_wait() {
            Ok(None) => thread::sleep(LOOK),
            _ => return,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Writes the settings of the program, and remembers what the game wished.
fn settle(plan: &Plan, port: u16) -> std::io::Result<()> {
    let own = plan.folder.join(&plan.settings);
    let wishes = plan.folder.join("wished-by-picsim.txt");
    let read = |path: &Path| match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    };
    let mut always = plan.always.clone();
    always.push(("PortTCPPort".into(), port.to_string()));
    let settings = merged(&read(&own)?, &read(&wishes)?, &always, &plan.wished);
    // Whole or not at all, even if the computer stops meanwhile.
    let part = own.with_extension("part");
    fs::write(&part, settings)?;
    fs::rename(&part, &own)?;
    fs::write(wishes, written(&plan.wished))
}

fn written(settings: &[(String, String)]) -> String {
    settings.iter().map(|(key, value)| format!("{key}=\"{value}\"\n")).collect()
}

fn known(text: &str) -> impl DoubleEndedIterator<Item = (&str, &str)> {
    text.lines().filter_map(|line| {
        let (key, value) = line.split_once('=')?;
        Some((key, value.trim_end().trim_matches('"')))
    })
}

/// The settings as they were, with those that are `always` so, and with those that are `wished` unless the same was `wished
/// before`: then the player has had the last word.
fn merged(settings: &str, before: &str, always: &[(String, String)], wished: &[(String, String)]) -> String {
    let had = |text: &str, key: &str| known(text).rev().find(|(k, _)| *k == key).map(|(_, v)| v.to_string());
    let new = wished
        .iter()
        .filter(|(key, value)| had(settings, key).is_none() || had(before, key).as_ref() != Some(value));
    let changes: Vec<(String, String)> = always.iter().chain(new).cloned().collect();
    let mut kept: Vec<(String, String)> =
        known(settings).map(|(key, value)| (key.to_string(), value.to_string())).collect();
    kept.retain(|(key, _)| !changes.iter().any(|(changed, _)| changed == key));
    kept.extend(changes);
    written(&kept)
}

/// The file with the pictures.
struct Screen {
    file: PathBuf,
    map: MmapRaw,
    size: [usize; 2],
    /// Number of the last one that was taken.
    seen: u32,
}

impl Screen {
    fn new(size: [u32; 2]) -> std::io::Result<Self> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let name =
            format!("picsim-{}-{}.picture", std::process::id(), NUMBER.fetch_add(1, Ordering::Relaxed));
        // Memory that looks like a folder, or else a file, which the system hardly ever writes to the disk.
        let memory = Path::new("/dev/shm");
        let folder = if cfg!(target_os = "linux") && memory.is_dir() {
            memory.to_path_buf()
        } else {
            std::env::temp_dir()
        };
        let file = folder.join(name);
        let mut options = OpenOptions::new();
        options.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_ATTRIBUTE_TEMPORARY
            options.attributes(0x100);
        }
        let open = options.open(&file)?;
        let size = size.map(|side| side as usize);
        let map = open
            .set_len((HEAD + size[0] * size[1] * 4) as u64)
            .and_then(|()| MmapOptions::new().map_raw(&open));
        match map {
            Ok(map) => Ok(Self { file, map, size, seen: 0 }),
            Err(error) => {
                let _ = fs::remove_file(&file);
                Err(error)
            }
        }
    }

    /// The number at a place of the head. The program may be writing it.
    fn number(&self, at: usize) -> u32 {
        assert!(at.is_multiple_of(4) && at + 4 <= HEAD);
        // SAFETY: it is within the map, which is aligned to a page and lives as long as this.
        unsafe { AtomicU32::from_ptr(self.map.as_mut_ptr().add(at).cast()) }.load(Ordering::Acquire)
    }

    /// The picture, if there is a new one.
    fn look(&mut self) -> Option<Picture> {
        let number = self.number(20);
        // It is odd while the program draws.
        if number == self.seen || !number.is_multiple_of(2) {
            return None;
        }
        let [width, height] = self.size;
        let head = [self.number(0).to_le_bytes(), self.number(4).to_le_bytes()].concat();
        let expected = [width, height, width * 4].map(|n| n as u32);
        if head != MARK || [8, 12, 16].map(|at| self.number(at)) != expected {
            return None;
        }
        let bytes = width * height * 4;
        let mut pixels = Vec::with_capacity(bytes * 4 / 3 + 64);
        // SAFETY: both are that long. The program may write meanwhile: then the number has changed, and this one is not used.
        unsafe {
            std::ptr::copy_nonoverlapping(self.map.as_ptr().add(HEAD), pixels.as_mut_ptr(), bytes);
            pixels.set_len(bytes);
        }
        fence(Ordering::Acquire);
        if self.number(20) != number {
            return None;
        }
        self.seen = number;
        // Blue comes first, and the fourth byte means nothing.
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = [pixel[2], pixel[1], pixel[0], 255];
        }
        add_smaller_versions(&mut pixels, width, height);
        Some(Picture { width, height, pixels })
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};

    fn pairs(all: &[(&str, &str)]) -> Vec<(String, String)> {
        all.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect()
    }

    #[test]
    fn the_player_has_the_last_word_until_the_game_wants_something_else() {
        let always = pairs(&[("DeviceA", "Condor3")]);
        let metric = pairs(&[("AltitudeUnit", "9"), ("Map", "%LOCAL_PATH%\\maps/a.xcm")]);
        let first = merged("", "", &always, &metric);
        assert_eq!(first, "DeviceA=\"Condor3\"\nAltitudeUnit=\"9\"\nMap=\"%LOCAL_PATH%\\maps/a.xcm\"\n");
        // The player chooses feet, and breaks the connection.
        let changed = first.replace("AltitudeUnit=\"9\"", "AltitudeUnit=\"10\"").replace("Condor3", "FLARM");
        let changed = changed + "Theme=\"dark\"\n";
        let again = merged(&changed, &written(&metric), &always, &metric);
        assert!(again.contains("AltitudeUnit=\"10\"\n") && again.contains("Theme=\"dark\"\n"), "{again}");
        assert!(again.contains("DeviceA=\"Condor3\"\n") && !again.contains("FLARM"), "{again}");
        // Another map comes with the game.
        let newer = pairs(&[("AltitudeUnit", "9"), ("Map", "b.xcm")]);
        let last = merged(&again, &written(&metric), &always, &newer);
        assert!(last.contains("AltitudeUnit=\"10\"\n") && last.contains("Map=\"b.xcm\"\n"), "{last}");
        assert_eq!(last.lines().count(), 4);
    }

    /// Stands for XCSoar in the test below, which starts this one again as a program.
    #[test]
    fn stand_in() {
        let Some(file) = std::env::var_os("XCSOAR_EMBEDDED") else { return };
        let folder = std::env::temp_dir().join(std::env::args().next_back().unwrap());
        let settings = fs::read_to_string(folder.join("test.prf")).unwrap();
        let port = known(&settings).find(|(key, _)| *key == "PortTCPPort").unwrap().1.parse::<u16>().unwrap();
        let open = OpenOptions::new().read(true).write(true).open(file).unwrap();
        let map = MmapOptions::new().map_raw(&open).unwrap();
        let mut number = 0;
        let mut draw = |blue: u8| {
            let put = |at: usize, bytes: &[u8]| {
                assert!(at + bytes.len() <= map.len());
                // SAFETY: it is within the map.
                unsafe {
                    std::ptr::copy_nonoverlapping(bytes.as_ptr(), map.as_mut_ptr().add(at), bytes.len())
                }
            };
            put(20, &(number + 1u32).to_le_bytes());
            put(8, &[6u32, 4, 24].map(u32::to_le_bytes).concat());
            put(HEAD, &[blue, 2, 3, 0].repeat(24));
            put(0, MARK);
            number += 2;
            put(20, &number.to_le_bytes());
        };
        draw(1);
        let mut glider = BufReader::new(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap());
        for line in std::io::stdin().lock().lines() {
            match line.unwrap().as_str() {
                "d 3 2" => draw(77),
                "e Listen" => {
                    let mut heard = String::new();
                    glider.read_line(&mut heard).unwrap();
                    draw(heard.trim_end().len() as u8);
                }
                "e Fall" => std::process::exit(3),
                _ => {}
            }
        }
        fs::write(folder.join("saved"), "yes").unwrap();
    }

    fn picture_of(program: &Program) -> Picture {
        let asked = Instant::now();
        loop {
            if let Some(picture) = program.picture() {
                return picture;
            }
            assert!(asked.elapsed() < Duration::from_secs(10), "no picture: {:?}", program.state());
            thread::sleep(LOOK);
        }
    }

    #[test]
    fn it_draws_listens_and_saves_before_the_next_one_starts() {
        let name = format!("picsim-test-{}", std::process::id());
        let folder = std::env::temp_dir().join(&name);
        fs::create_dir_all(&folder).unwrap();
        // The name of the folder looks like one more test to look for.
        let options = ["program::tests::stand_in", "--exact", "--nocapture", &name].map(OsString::from);
        let plan = || Plan {
            program: std::env::current_exe().unwrap(),
            options: options.to_vec(),
            folder: folder.clone(),
            settings: "test.prf".into(),
            size: [6, 4],
            always: vec![],
            wished: vec![],
        };
        let program = Program::start(plan());
        let first = picture_of(&program);
        assert_eq!((first.width, first.height, &first.pixels[..4]), (6, 4, &[3, 2, 1, 255][..]));
        // 6 × 4, 3 × 2 and 1 × 1.
        assert_eq!(first.pixels.len(), (24 + 6 + 1) * 4);
        assert_eq!(program.state(), State::Runs);
        program.enter("d 3 2".into());
        assert_eq!(picture_of(&program).pixels[2], 77);
        // It may still be calling.
        thread::sleep(Duration::from_millis(200));
        program.hear("$HELLO*00\r\n".into());
        program.enter("e Listen".into());
        assert_eq!(picture_of(&program).pixels[2], 9);

        drop(program);
        let next = Program::start(plan());
        picture_of(&next);
        assert!(folder.join("saved").exists(), "the first one had not ended");
        next.enter("e Fall".into());
        let asked = Instant::now();
        while !matches!(next.state(), State::Ended(_)) && asked.elapsed() < Duration::from_secs(10) {
            thread::sleep(LOOK);
        }
        println!("{:?}", next.state());
        assert!(matches!(next.state(), State::Ended(why) if why.contains('3')));

        let missing = Program::start(Plan { program: "/nowhere/xcsoar".into(), ..plan() });
        wait();
        assert!(matches!(missing.state(), State::Ended(why) if why.contains("start")));
        fs::remove_dir_all(&folder).unwrap();
    }
}
