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
    /// What the speaker holds and was told: volumes, the group state, the loaded track.
    pub state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
}

impl Sim {
    pub fn start(uuid: &str, room: &str) -> Sim {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
        let (http, ssdp) = (listener.local_addr().unwrap(), udp.local_addr().unwrap());
        let description = FIXTURE.replace("RINCON_000E58A1B2C301400", uuid).replace("Living Room", room);
        let sim = Sim { http, ssdp, log: Arc::default(), mode: Arc::new(Mutex::new(Mode::Normal)), description: Arc::new(Mutex::new(description)), claim: Arc::default(), state: Arc::new(Mutex::new(State::new())), stop: Arc::default() };
        let (stop, mode, desc, log, state) = (sim.stop.clone(), sim.mode.clone(), sim.description.clone(), sim.log.clone(), sim.state.clone());
        thread::spawn(move || {
            // A held connection is kept until the speaker stops, so a silent speaker stays silent.
            let mut held = Vec::new();
            for stream in listener.incoming() {
                if stop.load(Ordering::Acquire) { break; }
                let Ok(stream) = stream else { continue };
                let (mode, desc, log, stop, state) = (mode.lock().unwrap().clone(), desc.clone(), log.clone(), stop.clone(), state.clone());
                if mode == Mode::Silent { held.push(stream); continue; }
                thread::spawn(move || { let _ = serve(stream, &mode, &desc, &log, &stop, &state); });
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

fn serve(mut stream: TcpStream, mode: &Mode, description: &Mutex<String>, log: &Mutex<Log>, stop: &AtomicBool, state: &Mutex<State>) -> std::io::Result<()> {
    let (method, path, body) = read_request(&mut stream)?;
    log.lock().unwrap().requests.push((method.clone(), path.clone(), body.clone()));
    let page = description.lock().unwrap().clone();
    match mode {
        Mode::Normal if path == "/xml/device_description.xml" => respond(&mut stream, 200, &page),
        Mode::Normal if method == "POST" => { let (status, reply) = answer(&mut state.lock().unwrap(), &path, &body); respond(&mut stream, status, &reply) }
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

/// The speaker's own state, as far as the tests look at it.
pub struct State {
    pub volume: u8,
    pub muted: bool,
    pub group_volume: u8,
    pub group_muted: bool,
    pub topology: String,
    pub uri: String,
    pub playing: bool,
    pub position: u32,
    pub queue: Vec<String>,
    /// When set, every SOAP call is answered with this status and body, as a broken speaker would.
    pub force: Option<(u16, String)>,
    /// When set, every SOAP call is refused with this UPnP error code.
    pub fault: Option<u16>,
}
impl State {
    fn new() -> Self {
        State { volume: 20, muted: false, group_volume: 25, group_muted: false, topology: include_str!("../fixtures/zone_group_state.xml").into(), uri: String::new(), playing: false, position: 0, queue: Vec::new(), force: None, fault: None }
    }
}
fn arg(body: &str, name: &str) -> Option<String> {
    let open = format!("<{name}>");
    let start = body.find(&open)? + open.len();
    let end = body[start..].find(&format!("</{name}>"))? + start;
    Some(body[start..end].replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&"))
}
fn envelope(action: &str, service: &str, values: &[(&str, String)]) -> String {
    let inner: String = values.iter().map(|(k, v)| format!("<{k}>{}</{k}>", v.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;"))).collect();
    format!("<?xml version=\"1.0\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action}Response xmlns:u=\"{service}\">{inner}</u:{action}Response></s:Body></s:Envelope>")
}
fn fault(code: u16) -> (u16, String) {
    (500, format!("<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\"><s:Body><s:Fault><faultcode>s:Client</faultcode><faultstring>UPnPError</faultstring><detail><UPnPError xmlns=\"urn:schemas-upnp-org:control-1-0\"><errorCode>{code}</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>"))
}
/// The reply of a speaker to one SOAP call. Only the actions of this crate are known; any other is UPnP error 401 (invalid action).
fn answer(state: &mut State, path: &str, body: &str) -> (u16, String) {
    if let Some(forced) = &state.force { return forced.clone(); }
    if let Some(code) = state.fault { return fault(code); }
    let Some(action) = body.split("<u:").nth(1).and_then(|s| s.split([' ', '>']).next()) else { return fault(401) };
    let service = body.split("xmlns:u=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
    let level = |name: &str| arg(body, name).and_then(|v| v.parse::<u8>().ok()).filter(|v| *v <= 100);
    let ok = |values: &[(&str, String)]| (200, envelope(action, service, values));
    match (path, action) {
        ("/ZoneGroupTopology/Control", "GetZoneGroupState") => ok(&[("ZoneGroupState", state.topology.clone()), ("ZoneGroupAttributes", String::new())]),
        ("/MediaRenderer/RenderingControl/Control", "GetVolume") => ok(&[("CurrentVolume", state.volume.to_string())]),
        ("/MediaRenderer/RenderingControl/Control", "SetVolume") => match level("DesiredVolume") { Some(v) => { state.volume = v; ok(&[]) } None => fault(402) },
        ("/MediaRenderer/RenderingControl/Control", "GetMute") => ok(&[("CurrentMute", (state.muted as u8).to_string())]),
        ("/MediaRenderer/RenderingControl/Control", "SetMute") => { state.muted = arg(body, "DesiredMute").as_deref() == Some("1"); ok(&[]) }
        ("/MediaRenderer/GroupRenderingControl/Control", "GetGroupVolume") => ok(&[("CurrentVolume", state.group_volume.to_string())]),
        ("/MediaRenderer/GroupRenderingControl/Control", "SetGroupVolume") => match level("DesiredVolume") { Some(v) => { state.group_volume = v; ok(&[]) } None => fault(402) },
        ("/MediaRenderer/GroupRenderingControl/Control", "SetRelativeGroupVolume") => {
            let by: i16 = arg(body, "Adjustment").and_then(|v| v.parse().ok()).unwrap_or(0);
            state.group_volume = (i16::from(state.group_volume) + by).clamp(0, 100) as u8;
            ok(&[("NewVolume", state.group_volume.to_string())])
        }
        ("/MediaRenderer/GroupRenderingControl/Control", "GetGroupMute") => ok(&[("CurrentMute", (state.group_muted as u8).to_string())]),
        ("/MediaRenderer/GroupRenderingControl/Control", "SetGroupMute") => { state.group_muted = arg(body, "DesiredMute").as_deref() == Some("1"); ok(&[]) }
        ("/MediaRenderer/AVTransport/Control", "SetAVTransportURI") => { state.uri = arg(body, "CurrentURI").unwrap_or_default(); ok(&[]) }
        ("/MediaRenderer/AVTransport/Control", "BecomeCoordinatorOfStandaloneGroup") => { state.uri.clear(); ok(&[("DelegatedGroupCoordinatorID", String::new()), ("NewGroupID", String::new())]) }
        _ => fault(401),
    }
}
impl Sim {
    /// The speaker as the crate reads it from the simulated description.
    pub fn speaker(&self) -> chilpa_sonos::description::Speaker {
        let a = chilpa_sonos::ssdp::Announcement { uuid: "RINCON_000E58A1B2C301400".into(), address: self.http, path: "/xml/device_description.xml".into(), household: None };
        chilpa_sonos::description::fetch(&a).unwrap()
    }
}
