//! SOAP as UPnP uses it: one action in, one set of named values out, or a fault. Requests are built only from names this crate writes and
//! escaped values; replies are parsed with a node limit and no DTD, whatever the speaker (or something pretending to be one) sends.
use crate::{http, Error, Result};
use std::net::SocketAddr;

/// The most values one reply may carry.
pub const MAX_VALUES: usize = 256;

/// The values of an action response, in the order the speaker gave them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Reply { pub values: Vec<(String, String)> }
impl Reply {
    pub fn get(&self, name: &str) -> Option<&str> { self.values.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str()) }
}

/// The text of `value` as XML character data.
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"), '<' => out.push_str("&lt;"), '>' => out.push_str("&gt;"), '"' => out.push_str("&quot;"), '\'' => out.push_str("&apos;"),
            // These are not allowed in XML 1.0 at all.
            c if c.is_control() && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}
fn name_ok(s: &str) -> bool { !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') }

/// The envelope for `action` of `service` (for example `urn:schemas-upnp-org:service:AVTransport:1`), and the `SOAPACTION` header value.
pub fn request(service: &str, action: &str, args: &[(&str, &str)]) -> Result<(String, String)> {
    if !name_ok(action) || args.iter().any(|(k, _)| !name_ok(k)) || service.is_empty() || !service.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'.' | b'_')) { return Err(Error::Protocol); }
    let mut body = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?><s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\"><s:Body><u:{action} xmlns:u=\"{service}\">");
    for (k, v) in args { body.push_str(&format!("<{k}>{}</{k}>", escape(v))); }
    body.push_str(&format!("</u:{action}></s:Body></s:Envelope>"));
    Ok((body, format!("\"{service}#{action}\"")))
}

fn parse_xml(body: &[u8]) -> Result<roxmltree::Document<'_>> {
    let text = std::str::from_utf8(body).map_err(|_| Error::Description)?;
    let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 20_000, ..Default::default() };
    roxmltree::Document::parse_with_options(text, options).map_err(|_| Error::Description)
}

/// What a response means: the values of the action's response, or a `Fault` with the UPnP error code when the speaker gave one and else
/// the HTTP status.
pub fn reply(status: u16, body: &[u8]) -> Result<Reply> {
    if status != 200 {
        let code = parse_xml(body).ok().and_then(|d| d.descendants().find(|n| n.has_tag_name("errorCode")).and_then(|n| n.text().and_then(|t| t.trim().parse::<u16>().ok())));
        return Err(Error::Fault(code.unwrap_or(status)));
    }
    let doc = parse_xml(body)?;
    let envelope = doc.root_element();
    if envelope.tag_name().name() != "Envelope" { return Err(Error::Protocol); }
    let body = envelope.children().find(|n| n.is_element() && n.tag_name().name() == "Body").ok_or(Error::Protocol)?;
    let action = body.children().find(|n| n.is_element()).ok_or(Error::Protocol)?;
    if action.tag_name().name() == "Fault" {
        let code = action.descendants().find(|n| n.has_tag_name("errorCode")).and_then(|n| n.text().and_then(|t| t.trim().parse::<u16>().ok()));
        return Err(Error::Fault(code.unwrap_or(500)));
    }
    if !action.tag_name().name().ends_with("Response") { return Err(Error::Protocol); }
    let mut values = Vec::new();
    for child in action.children().filter(|n| n.is_element()) {
        if values.len() >= MAX_VALUES { return Err(Error::TooLarge); }
        values.push((child.tag_name().name().to_string(), child.text().unwrap_or("").to_string()));
    }
    Ok(Reply { values })
}

/// One action on a speaker: the envelope, the call and the parsed reply.
pub fn invoke(addr: SocketAddr, control: &str, service: &str, action: &str, args: &[(&str, &str)], limits: &http::Limits) -> Result<Reply> {
    let (body, header) = request(service, action, args)?;
    let response = http::call(addr, "POST", control, &[("Content-Type", "text/xml; charset=\"utf-8\""), ("SOAPACTION", &header)], body.as_bytes(), limits)?;
    reply(response.status, &response.body)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_is_escaped() {
        let (body, header) = request("urn:schemas-upnp-org:service:AVTransport:1", "SetAVTransportURI", &[("InstanceID", "0"), ("CurrentURI", "http://h/a?x=1&y=<2>")]).unwrap();
        assert!(body.contains("<CurrentURI>http://h/a?x=1&amp;y=&lt;2&gt;</CurrentURI>"));
        assert_eq!(header, "\"urn:schemas-upnp-org:service:AVTransport:1#SetAVTransportURI\"");
        roxmltree::Document::parse(&body).unwrap();
    }
    #[test]
    fn bad_names_are_refused() {
        assert!(request("urn:x:1", "Play><x", &[]).is_err());
        assert!(request("urn:x:1", "Play", &[("a b", "1")]).is_err());
        assert!(request("urn:x\" evil", "Play", &[]).is_err());
    }
    #[test]
    fn replies() {
        let ok = br#"<?xml version="1.0"?><s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><u:GetVolumeResponse xmlns:u="urn:x"><CurrentVolume>23</CurrentVolume></u:GetVolumeResponse></s:Body></s:Envelope>"#;
        assert_eq!(reply(200, ok).unwrap().get("CurrentVolume"), Some("23"));
        let fault = br#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><s:Fault><detail><UPnPError xmlns="urn:schemas-upnp-org:control-1-0"><errorCode>701</errorCode></UPnPError></detail></s:Fault></s:Body></s:Envelope>"#;
        assert_eq!(reply(500, fault), Err(Error::Fault(701)));
        assert_eq!(reply(500, b"not xml"), Err(Error::Fault(500)));
        assert_eq!(reply(404, b""), Err(Error::Fault(404)));
        assert_eq!(reply(200, b"<a/>"), Err(Error::Protocol));
        assert_eq!(reply(200, b"\xff"), Err(Error::Description));
    }
    #[test]
    fn dtd_and_entities_are_refused() {
        let bomb = br#"<?xml version="1.0"?><!DOCTYPE l [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]><s:Envelope xmlns:s="x"><s:Body><u:R>&b;</u:R></s:Body></s:Envelope>"#;
        assert!(reply(200, bomb).is_err());
    }
}
