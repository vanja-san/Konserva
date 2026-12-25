//! Minimal UPnP Internet Gateway Device client over SSDP + SOAP.
//! Used for the "Check UPnP" / "Check Port" buttons and automatic port forwarding.

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, UdpSocket};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Gateway {
    pub host: String,
    pub port: u16,
    pub path: String,
    /// Full service type, e.g. `urn:schemas-upnp-org:service:WANIPConnection:1`.
    pub service: String,
}

const SSDP_ADDR: &str = "239.255.255.250:1900";

fn tag_value(xml: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = xml.find(&open)? + open.len();
    let end = xml[start..].find(&close)? + start;
    Some(xml[start..end].trim().to_string())
}

/// Sends the SSDP M-SEARCH and returns the first gateway description found.
pub fn discover(timeout: Duration) -> Option<Gateway> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.set_read_timeout(Some(Duration::from_millis(300))).ok()?;
    let search = concat!(
        "M-SEARCH * HTTP/1.1\r\n",
        "HOST: 239.255.255.250:1900\r\n",
        "MAN: \"ssdp:discover\"\r\n",
        "MX: 2\r\n",
        "ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n",
        "\r\n"
    );
    socket.send_to(search.as_bytes(), SSDP_ADDR).ok()?;

    let deadline = Instant::now() + timeout;
    let mut seen: Vec<String> = Vec::new();
    let mut buf = [0u8; 4096];
    while Instant::now() < deadline {
        let Ok((n, _from)) = socket.recv_from(&mut buf) else {
            continue;
        };
        let text = String::from_utf8_lossy(&buf[..n]);
        let mut location = None;
        for line in text.lines() {
            let lower = line.to_ascii_lowercase();
            if let Some(rest) = lower.strip_prefix("location:") {
                let original = &line[line.len() - rest.len()..];
                location = Some(original.trim().to_string());
                break;
            }
        }
        let Some(location) = location else {
            continue;
        };
        if seen.iter().any(|s| s.eq_ignore_ascii_case(&location)) {
            continue;
        }
        seen.push(location.clone());
        if let Some(gateway) = describe_gateway(&location) {
            return Some(gateway);
        }
    }
    None
}

fn parse_http_url(url: &str) -> Option<(String, u16, String)> {
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().ok()?),
        None => (authority.to_string(), 80),
    };
    Some((host, port, path.to_string()))
}

fn http_get(host: &str, port: u16, path: &str, timeout: Duration) -> Result<String, String> {
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|e| format!("bad address: {e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(timeout)).ok();
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nUser-Agent: Konserva/1.0 UPnP/1.0\r\n\r\n"
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&response).to_string();
    let Some(split) = text.find("\r\n\r\n") else {
        return Err("malformed HTTP response".to_string());
    };
    Ok(text[split + 4..].to_string())
}

fn describe_gateway(location: &str) -> Option<Gateway> {
    let (host, port, path) = parse_http_url(location)?;
    let xml = http_get(&host, port, &path, Duration::from_secs(3)).ok()?;
    let base = tag_value(&xml, "URLBase")
        .filter(|b| b.starts_with("http://"))
        .unwrap_or_else(|| format!("http://{host}:{port}/"));

    // Walk each <service> block and pick the WAN connection service.
    let mut rest = xml.as_str();
    while let Some(start) = rest.find("<service>") {
        let after = &rest[start..];
        let Some(end) = after.find("</service>") else {
            break;
        };
        let block = &after[..end + "</service>".len()];
        let service_type = tag_value(block, "serviceType").unwrap_or_default();
        let control_url = tag_value(block, "controlURL").unwrap_or_default();
        if (service_type.contains("WANIPConnection") || service_type.contains("WANPPPConnection"))
            && !control_url.is_empty()
        {
            let full = if control_url.starts_with("http://") {
                control_url.clone()
            } else if control_url.starts_with('/') {
                format!("{}{}", base.trim_end_matches('/'), control_url)
            } else {
                let dir = match base.rfind('/') {
                    Some(idx) => base[..=idx].to_string(),
                    None => format!("{base}/"),
                };
                format!("{dir}{control_url}")
            };
            let (ghost, gport, gpath) = parse_http_url(&full)?;
            return Some(Gateway {
                host: ghost,
                port: gport,
                path: gpath,
                service: service_type,
            });
        }
        rest = &after[end + "</service>".len()..];
    }
    None
}

fn soap_call(gateway: &Gateway, action: &str, args: &[(&str, String)]) -> Result<String, String> {
    let mut arg_xml = String::new();
    for (name, value) in args {
        arg_xml.push_str(&format!("<{name}>{}</{name}>", escape_xml(value)));
    }
    let body = format!(
        "<?xml version=\"1.0\"?>\r\n\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" s:encodingStyle=\"http://schemas.xmlsoap.org/soap/encoding/\">\
<s:Body><u:{action} xmlns:u=\"{service}\">{args}</u:{action}></s:Body></s:Envelope>",
        action = action,
        service = gateway.service,
        args = arg_xml,
    );
    let addr: SocketAddr = format!("{}:{}", gateway.host, gateway.port)
        .parse()
        .map_err(|e| format!("bad gateway address: {e}"))?;
    let timeout = Duration::from_secs(5);
    let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(timeout)).ok();
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}:{port}\r\nContent-Type: text/xml; charset=\"utf-8\"\r\nSOAPACTION: \"{service}#{action}\"\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n{body}",
        path = gateway.path,
        host = gateway.host,
        port = gateway.port,
        service = gateway.service,
        action = action,
        len = body.len(),
        body = body,
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&response).to_string();
    let status_ok = text
        .lines()
        .next()
        .map(|l| l.contains(" 200 "))
        .unwrap_or(false);
    let body_start = text.find("\r\n\r\n").map(|i| i + 4).unwrap_or(0);
    let response_body = text[body_start..].to_string();
    if !status_ok {
        // UPnP errors carry a human-readable code; pass a short excerpt on.
        let code = tag_value(&response_body, "errorCode").unwrap_or_default();
        return Err(if code.is_empty() {
            "router rejected the request".to_string()
        } else {
            format!("router error {code}")
        });
    }
    Ok(response_body)
}

fn escape_xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn external_ip(gateway: &Gateway) -> Result<String, String> {
    let body = soap_call(gateway, "GetExternalIPAddress", &[])?;
    tag_value(&body, "NewExternalIPAddress")
        .filter(|ip| !ip.is_empty())
        .ok_or_else(|| "router did not return an external IP".to_string())
}

/// Local IPv4 address used to reach the gateway.
pub fn local_ip(gateway: &Gateway) -> Option<IpAddr> {
    let target: SocketAddr = format!("{}:{}", gateway.host, gateway.port).parse().ok()?;
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect(target).ok()?;
    socket.local_addr().ok().map(|a| a.ip())
}

pub fn add_mapping(gateway: &Gateway, port: u16, description: &str) -> Result<(), String> {
    let client = local_ip(gateway)
        .filter(|ip| matches!(ip, IpAddr::V4(_)))
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| Ipv4Addr::LOCALHOST.to_string());
    let port_text = port.to_string();
    let args = vec![
        ("NewRemoteHost", String::new()),
        ("NewExternalPort", port_text.clone()),
        ("NewProtocol", "TCP".to_string()),
        ("NewInternalPort", port_text),
        ("NewInternalClient", client),
        ("NewEnabled", "1".to_string()),
        ("NewPortMappingDescription", description.to_string()),
        ("NewLeaseDuration", "0".to_string()),
    ];
    soap_call(gateway, "AddPortMapping", &args).map(|_| ())
}

pub fn delete_mapping(gateway: &Gateway, port: u16) -> Result<(), String> {
    let args = vec![
        ("NewRemoteHost", String::new()),
        ("NewExternalPort", port.to_string()),
        ("NewProtocol", "TCP".to_string()),
    ];
    soap_call(gateway, "DeletePortMapping", &args).map(|_| ())
}

/// Quick TCP probe with a short timeout.
pub fn tcp_reachable(addr: &str, timeout: Duration) -> bool {
    let Ok(sock) = addr.parse::<SocketAddr>() else {
        return false;
    };
    TcpStream::connect_timeout(&sock, timeout).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_urls_and_tags() {
        assert_eq!(
            parse_http_url("http://192.168.1.1:5000/rootDesc.xml"),
            Some(("192.168.1.1".to_string(), 5000, "/rootDesc.xml".to_string()))
        );
        assert_eq!(
            parse_http_url("http://10.0.0.1/desc.xml"),
            Some(("10.0.0.1".to_string(), 80, "/desc.xml".to_string()))
        );
        assert!(parse_http_url("ftp://x/").is_none());
        assert_eq!(
            tag_value("<a><NewExternalIPAddress>1.2.3.4</NewExternalIPAddress></a>", "NewExternalIPAddress")
                .as_deref(),
            Some("1.2.3.4")
        );
        assert_eq!(tag_value("<a></a>", "Missing"), None);
    }

    #[test]
    fn escapes_xml_values() {
        assert_eq!(escape_xml("a&b<c>\"d\""), "a&amp;b&lt;c&gt;&quot;d&quot;");
    }

}
