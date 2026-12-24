//! A simulated Sonos speaker for the tests: an HTTP server on the loopback address that serves the device description and answers SOAP
//! calls, and a UDP socket on the loopback address that answers the SSDP search. Nothing here leaves the machine; the tests never send to
//! the multicast group. The `Mode` makes the speaker misbehave the ways a broken or hostile one can.
#![allow(dead_code)]
use std::{io::{Read, Write}, net::{SocketAddr, TcpListener, TcpStream, UdpSocket}, sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex}, thread, time::Duration};

pub const FIXTURE: &str = include_str!("../fixtures/device_description.xml");

#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    /// Answers as a speaker does.
    Normal,
    /// Takes the connection and never answers.
    Silent,
    /// Says it will send a terabyte.
    HugeLength,
    /// Sends without end and without a length.
    Endless,
    /// One byte at a time, slowly.
    Drip,
    /// Not HTTP.
    Garbage,
    /// The right answer, in chunks.
    Chunked,
}

/// What the speaker is told and what it was asked, for the tests to look at.
#[derive(Default)]
pub struct Log { pub requests: Vec<(String, String, String)> }

pub struct Sim {
    pub http: SocketAddr,
    pub ssdp: SocketAddr,
    pub log: Arc<Mutex<Log>>,
    mode: Arc<Mutex<Mode>>,
    /// The description the speaker serves.
    pub description: Arc<Mutex<String>>,
    /// Where the SSDP reply says the speaker is, when it lies.
    pub claim: Arc<Mutex<Option<String>>>,
    stop: Arc<AtomicBool>,
}

impl Sim {
    pub fn start(uuid: &str, room: &str) -> Sim {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let (http, ssdp) = (listener.local_addr().unwrap(), udp.local_addr().unwrap());
        let description = FIXTURE.replace("RINCON_000E58A1B2C301400", uuid).replace("Living Room", room);
        let sim = Sim { http, ssdp, log: Arc::default(), mode: Arc::new(Mutex::new(Mode::Normal)), description: Arc::new(Mutex::new(description)), claim: Arc::default(), stop: Arc::default() };
        let (stop, mode, desc, log) = (sim.stop.clone(), sim.mode.clone(), sim.description.clone(), sim.log.clone());
        thread::spawn(move || {
            // A held connection is kept until the speaker stops, so a silent speaker stays silent.
            let mut held = Vec::new();
            for stream in listener.incoming() {
                if stop.load(Ordering::Acquire) { break; }
                let Ok(stream) = stream else { continue };
                let (mode, desc, log, stop) = (mode.lock().unwrap().clone(), desc.clone(), log.clone(), stop.clone());
                if mode == Mode::Silent { held.push(stream); continue; }
                thread::spawn(move || { let _ = serve(stream, &mode, &desc, &log, &stop); });
            }
        });
        let (stop, claim, uuid) = (sim.stop.clone(), sim.claim.clone(), uuid.to_string());
        thread::spawn(move || {
            let mut buf = [0u8; 2048];
            while let Ok((n, peer)) = udp.recv_from(&mut buf) {
                if stop.load(Ordering::Acquire) { break; }
                if !String::from_utf8_lossy(&buf[..n]).contains("ST: urn:schemas-upnp-org:device:ZonePlayer:1") { continue; }
                let location = claim.lock().unwrap().clone().unwrap_or_else(|| format!("http://{http}/xml/device_description.xml"));
                let reply = format!("HTTP/1.1 200 OK\r\nCACHE-CONTROL: max-age = 1800\r\nEXT:\r\nLOCATION: {location}\r\nSERVER: Linux UPnP/1.0 Sonos/70.3-88200 (ZPS9)\r\nST: urn:schemas-upnp-org:device:ZonePlayer:1\r\nUSN: uuid:{uuid}::urn:schemas-upnp-org:device:ZonePlayer:1\r\nX-RINCON-HOUSEHOLD: Sonos_test\r\n\r\n");
                let _ = udp.send_to(reply.as_bytes(), peer);
            }
        });
        sim
    }
    pub fn mode(&self, mode: Mode) { *self.mode.lock().unwrap() = mode; }
}
impl Drop for Sim {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.http);
        let _ = UdpSocket::bind("127.0.0.1:0").and_then(|s| s.send_to(b"x", self.ssdp));
    }
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<(String, String, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let end = loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") { break p; }
        let n = stream.read(&mut chunk)?;
        if n == 0 { return Err(std::io::ErrorKind::UnexpectedEof.into()); }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..end]).to_string();
    let length = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
    while buf.len() < end + 4 + length {
        let n = stream.read(&mut chunk)?;
        if n == 0 { break; }
        buf.extend_from_slice(&chunk[..n]);
    }
    let first = head.lines().next().unwrap_or("").to_string();
    let mut parts = first.split(' ');
    let (method, path) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
    Ok((method, path, String::from_utf8_lossy(&buf[end + 4..]).to_string()))
}

fn serve(mut stream: TcpStream, mode: &Mode, description: &Mutex<String>, log: &Mutex<Log>, stop: &AtomicBool) -> std::io::Result<()> {
    let (method, path, body) = read_request(&mut stream)?;
    log.lock().unwrap().requests.push((method.clone(), path.clone(), body));
    let page = description.lock().unwrap().clone();
    match mode {
        Mode::Normal if path == "/xml/device_description.xml" => respond(&mut stream, 200, &page),
        Mode::Normal => respond(&mut stream, 404, ""),
        Mode::HugeLength => stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100000000000\r\n\r\n<root>"),
        Mode::Endless => {
            stream.write_all(b"HTTP/1.1 200 OK\r\n\r\n")?;
            let block = [b'a'; 8192];
            while !stop.load(Ordering::Acquire) { stream.write_all(&block)?; }
            Ok(())
        }
        Mode::Drip => {
            for b in format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{page}", page.len()).bytes() {
                stream.write_all(&[b])?;
                thread::sleep(Duration::from_millis(40));
                if stop.load(Ordering::Acquire) { break; }
            }
            Ok(())
        }
        Mode::Garbage => stream.write_all(b"\x00\x01\x02 this is not http\r\n\r\n"),
        Mode::Chunked => {
            stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")?;
            for part in page.as_bytes().chunks(100) {
                stream.write_all(format!("{:x}\r\n", part.len()).as_bytes())?;
                stream.write_all(part)?;
                stream.write_all(b"\r\n")?;
            }
            stream.write_all(b"0\r\n\r\n")
        }
        Mode::Silent => Ok(()),
    }
}
pub fn respond(stream: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    stream.write_all(format!("HTTP/1.1 {status} X\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes())
}
