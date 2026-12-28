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
const MAX_RESPONSE_BYTES: u64 = 256 * 1024;

fn is_lan_ipv4(ip: Ipv4Addr) -> bool {
    let [first, second, ..] = ip.octets();
    // CGNAT 100.64.0.0/10 is also used on some ISP-managed local networks.
    ip.is_private() || ip.is_link_local() || (first == 100 && (64..=127).contains(&second))
}

fn read_limited(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut response = Vec::new();
    let mut limited = (&mut *stream).take(MAX_RESPONSE_BYTES + 1);
    limited
        .read_to_end(&mut response)
        .map_err(|e| e.to_string())?;
    if response.len() as u64 > MAX_RESPONSE_BYTES {
        return Err("response exceeds size limit".to_string());
    }
    Ok(response)
}

fn local_name(raw: &str) -> &str {
    raw.rsplit_once(':').map_or(raw, |(_, name)| name)
}

fn find_open_tag(xml: &str, tag: &str, from: usize) -> Option<(usize, usize, bool)> {
    let mut idx = from;
    while let Some(rel) = xml[idx..].find('<') {
        let start = idx + rel;
        let rest = &xml[start + 1..];
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        if !(name.starts_with('/') || name.starts_with('!') || name.starts_with('?'))
            && local_name(name).eq_ignore_ascii_case(tag)
        {
            let gt = xml[start..].find('>')?;
            let end = start + gt + 1;
            let self_closing = xml[..end].trim_end().ends_with("/>");
            return Some((start, end, self_closing));
        }
        idx = start + 1;
    }
    None
}

fn find_close_tag(xml: &str, tag: &str, from: usize) -> Option<(usize, usize)> {
    let mut idx = from;
    while let Some(rel) = xml[idx..].find("</") {
        let start = idx + rel;
        let rest = &xml[start + 2..];
        let name_end = rest
            .find(|c: char| c.is_whitespace() || c == '>')
            .unwrap_or(rest.len());
        let name = &rest[..name_end];
        if local_name(name).eq_ignore_ascii_case(tag) {
            let gt = rest.find('>')?;
            return Some((start, start + 2 + gt + 1));
        }
        idx = start + 2;
    }
    None
}

fn tag_value(xml: &str, tag: &str) -> Option<String> {
    let (_, open_end, self_closing) = find_open_tag(xml, tag, 0)?;
    if self_closing {
        return Some(String::new());
    }
    let (close_start, _) = find_close_tag(xml, tag, open_end)?;
    Some(xml[open_end..close_start].trim().to_string())
}

const SEARCH_TARGETS: [&str; 2] = [
    "urn:schemas-upnp-org:device:InternetGatewayDevice:1",
    "urn:schemas-upnp-org:device:InternetGatewayDevice:2",
];

fn search_request(st: &str) -> String {
    format!(
        "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 2\r\nST: {st}\r\n\r\n"
    )
}

fn extract_location(text: &str) -> Option<&str> {
    for line in text.lines() {
        let line = line.trim();
        if line
            .get(..9)
            .is_some_and(|p| p.eq_ignore_ascii_case("location:"))
        {
            let value = line.get(9..).unwrap_or("").trim();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

fn usable_ssdp_local_ip(ip: Ipv4Addr) -> bool {
    !ip.is_loopback()
        && !ip.is_unspecified()
        && !ip.is_link_local()
        && !ip.is_multicast()
        && !ip.is_broadcast()
}

#[cfg(windows)]
fn local_ipv4_addresses() -> Vec<Ipv4Addr> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        GetIpAddrTable, MIB_IPADDR_DELETED, MIB_IPADDR_DISCONNECTED, MIB_IPADDRROW_XP,
        MIB_IPADDRTABLE,
    };
    let mut out = Vec::new();
    unsafe {
        let mut size = 0u32;
        GetIpAddrTable(std::ptr::null_mut(), &mut size, 0);
        if size == 0 {
            return out;
        }
        let mut buffer: Vec<u32> = vec![0; (size as usize).div_ceil(4)];
        let status = GetIpAddrTable(buffer.as_mut_ptr().cast::<MIB_IPADDRTABLE>(), &mut size, 0);
        if status != 0 {
            return out;
        }
        let table = &*buffer.as_ptr().cast::<MIB_IPADDRTABLE>();
        let count = table.dwNumEntries as usize;
        let rows_ptr = std::ptr::addr_of!(table.table).cast::<MIB_IPADDRROW_XP>();
        for row in std::slice::from_raw_parts(rows_ptr, count) {
            if u32::from(row.wType) & (MIB_IPADDR_DISCONNECTED | MIB_IPADDR_DELETED) != 0 {
                continue;
            }
            let ip = Ipv4Addr::from(row.dwAddr.to_ne_bytes());
            if usable_ssdp_local_ip(ip) && !out.contains(&ip) {
                out.push(ip);
            }
        }
    }
    out
}

#[cfg(not(windows))]
fn local_ipv4_addresses() -> Vec<Ipv4Addr> {
    Vec::new()
}

fn default_route_ipv4() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    if socket.connect(SSDP_ADDR).is_err() && socket.connect("8.8.8.8:80").is_err() {
        return None;
    }
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if usable_ssdp_local_ip(ip) => Some(ip),
        _ => None,
    }
}

fn ssdp_local_ips() -> Vec<Ipv4Addr> {
    let mut ips = local_ipv4_addresses();
    if ips.is_empty()
        && let Some(ip) = default_route_ipv4()
    {
        ips.push(ip);
    }
    ips
}

/// Finds the first UPnP gateway over SSDP. Sockets bind to concrete local IPv4
/// addresses because binding 0.0.0.0 can route multicast to the wrong adapter
/// on Windows.
pub fn discover(timeout: Duration) -> Option<Gateway> {
    let local_ips = ssdp_local_ips();
    if local_ips.is_empty() {
        return None;
    }
    let mut sockets = Vec::new();
    for ip in local_ips {
        let Ok(socket) = UdpSocket::bind(SocketAddr::from((ip, 0))) else {
            continue;
        };
        if socket.set_nonblocking(true).is_err() {
            continue;
        }
        sockets.push(socket);
    }
    if sockets.is_empty() {
        return None;
    }

    let deadline = Instant::now() + timeout;
    let mut next_send = Instant::now();
    let mut seen: Vec<String> = Vec::new();
    let mut buf = [0u8; 4096];
    while Instant::now() < deadline {
        if Instant::now() >= next_send {
            for socket in &sockets {
                for st in SEARCH_TARGETS {
                    let _ = socket.send_to(search_request(st).as_bytes(), SSDP_ADDR);
                }
            }
            next_send = Instant::now() + Duration::from_millis(700);
        }
        for socket in &sockets {
            while let Ok((n, from)) = socket.recv_from(&mut buf) {
                if !matches!(from.ip(), IpAddr::V4(v4) if is_lan_ipv4(v4)) {
                    continue;
                }
                let text = String::from_utf8_lossy(&buf[..n]);
                let Some(location) = extract_location(&text) else {
                    continue;
                };
                if seen.len() >= 32 {
                    return None;
                }
                if seen.iter().any(|s| s.eq_ignore_ascii_case(location)) {
                    continue;
                }
                seen.push(location.to_string());
                if let Some(gateway) = describe_gateway(location) {
                    return Some(gateway);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    None
}

fn resolve_lan_ipv4(host: &str, port: u16) -> Option<Ipv4Addr> {
    if let Ok(ip) = host.parse::<Ipv4Addr>() {
        return is_lan_ipv4(ip).then_some(ip);
    }
    use std::net::ToSocketAddrs;
    (host, port)
        .to_socket_addrs()
        .ok()?
        .find_map(|addr| match addr.ip() {
            IpAddr::V4(ip) if is_lan_ipv4(ip) => Some(ip),
            _ => None,
        })
}

fn parse_http_url(url: &str) -> Option<(String, u16, String)> {
    if url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    let rest = url.strip_prefix("http://")?;
    let (authority, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    let (host, port) = match authority.rsplit_once(':') {
        Some((h, p)) => (h, p.parse::<u16>().ok().filter(|p| *p > 0)?),
        None => (authority, 80),
    };
    if host.is_empty() {
        return None;
    }
    // Resolve hostnames here so the gateway is always contacted by literal IP.
    let ip = resolve_lan_ipv4(host, port)?;
    Some((ip.to_string(), port, path.to_string()))
}

fn is_valid_service(service: &str) -> bool {
    (service.starts_with("urn:schemas-upnp-org:service:WANIPConnection:")
        || service.starts_with("urn:schemas-upnp-org:service:WANPPPConnection:"))
        && service
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'_'))
}

fn http_get(host: &str, port: u16, path: &str, timeout: Duration) -> Result<String, String> {
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .map_err(|e| format!("bad address: {e}"))?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(timeout)).ok();
    stream.set_write_timeout(Some(timeout)).ok();
    let request = format!(
        "GET {path} HTTP/1.1\r\nHost: {host}:{port}\r\nConnection: close\r\nUser-Agent: {}\r\n\r\n",
        crate::api::USER_AGENT
    );
    stream
        .write_all(request.as_bytes())
        .map_err(|e| e.to_string())?;
    let response = read_limited(&mut stream)?;
    let text = String::from_utf8_lossy(&response).to_string();
    let Some(split) = text.find("\r\n\r\n") else {
        return Err("malformed HTTP response".to_string());
    };
    Ok(text[split + 4..].to_string())
}

fn resolve_control_url(base: &str, control_url: &str) -> String {
    if control_url.starts_with("http://") {
        return control_url.to_string();
    }
    let rest = base.strip_prefix("http://").unwrap_or(base);
    let (authority, base_path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, "/"),
    };
    if let Some(path) = control_url.strip_prefix('/') {
        return format!("http://{authority}/{path}");
    }
    let dir = match base_path.rfind('/') {
        Some(idx) => &base_path[..=idx],
        None => "/",
    };
    format!("http://{authority}{dir}{control_url}")
}

fn parse_gateway_xml(xml: &str, host: &str, port: u16) -> Option<Gateway> {
    let base = tag_value(xml, "URLBase")
        .filter(|b| b.starts_with("http://"))
        .unwrap_or_else(|| format!("http://{host}:{port}/"));

    let mut best: Option<(u8, Gateway)> = None;
    let mut offset = 0;
    while let Some((open_start, open_end, self_closing)) = find_open_tag(xml, "service", offset) {
        if self_closing {
            offset = open_end;
            continue;
        }
        let Some((close_start, close_end)) = find_close_tag(xml, "service", open_end) else {
            break;
        };
        let block = &xml[open_start..close_end];
        let service_type = tag_value(block, "serviceType").unwrap_or_default();
        let control_url = tag_value(block, "controlURL").unwrap_or_default();
        if is_valid_service(&service_type) && !control_url.is_empty() {
            let full = resolve_control_url(&base, &control_url);
            if let Some((ghost, gport, gpath)) = parse_http_url(&full) {
                let rank = u8::from(
                    service_type.starts_with("urn:schemas-upnp-org:service:WANIPConnection:"),
                );
                let gateway = Gateway {
                    host: ghost,
                    port: gport,
                    path: gpath,
                    service: service_type,
                };
                if best.as_ref().is_none_or(|(best_rank, _)| rank > *best_rank) {
                    best = Some((rank, gateway));
                }
            }
        }
        offset = close_start.max(close_end);
    }
    best.map(|(_, gateway)| gateway)
}

fn describe_gateway(location: &str) -> Option<Gateway> {
    let (host, port, path) = parse_http_url(location)?;
    let xml = http_get(&host, port, &path, Duration::from_secs(3)).ok()?;
    parse_gateway_xml(&xml, &host, port)
}

fn http_status_ok(response: &str) -> bool {
    response
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        == Some("200")
}

fn soap_call(gateway: &Gateway, action: &str, args: &[(&str, String)]) -> Result<String, String> {
    let host_ip = gateway
        .host
        .parse::<Ipv4Addr>()
        .map_err(|e| format!("bad gateway host: {e}"))?;
    if !is_lan_ipv4(host_ip) {
        return Err("gateway host is not on the local network".to_string());
    }
    if gateway.port == 0 || !is_valid_service(&gateway.service) {
        return Err("invalid gateway service".to_string());
    }
    if !gateway.path.starts_with('/')
        || gateway
            .path
            .chars()
            .any(|c| c.is_control() || c.is_whitespace())
    {
        return Err("invalid gateway path".to_string());
    }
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
    let response = read_limited(&mut stream)?;
    let text = String::from_utf8_lossy(&response).to_string();
    let status_ok = http_status_ok(&text);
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
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

pub fn external_ip(gateway: &Gateway) -> Result<String, String> {
    let body = soap_call(gateway, "GetExternalIPAddress", &[])?;
    tag_value(&body, "NewExternalIPAddress")
        .filter(|ip| ip.parse::<IpAddr>().is_ok())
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
        .filter(|ip| matches!(ip, IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_unspecified()))
        .map(|ip| ip.to_string())
        .ok_or_else(|| "cannot determine local IPv4 address".to_string())?;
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
            tag_value(
                "<a><NewExternalIPAddress>1.2.3.4</NewExternalIPAddress></a>",
                "NewExternalIPAddress"
            )
            .as_deref(),
            Some("1.2.3.4")
        );
        assert_eq!(tag_value("<a></a>", "Missing"), None);
    }

    #[test]
    fn escapes_xml_values() {
        assert_eq!(escape_xml("a&b<c>\"d\""), "a&amp;b&lt;c&gt;&quot;d&quot;");
    }

    #[test]
    fn ssdp_request_and_location_parsing() {
        let request = search_request("urn:schemas-upnp-org:device:InternetGatewayDevice:1");
        assert!(request.contains("HOST: 239.255.255.250:1900\r\n"));
        assert!(request.contains("MAN: \"ssdp:discover\"\r\n"));
        assert!(request.contains("ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1\r\n"));
        let response =
            "HTTP/1.1 200 OK\r\nLOCATION: http://192.168.1.1:1900/rootDesc.xml\r\nSERVER: test\r\n";
        assert_eq!(
            extract_location(response),
            Some("http://192.168.1.1:1900/rootDesc.xml")
        );
        assert_eq!(extract_location("HTTP/1.1 200 OK\r\n\r\n"), None);
        assert!(usable_ssdp_local_ip("192.168.1.33".parse().unwrap()));
        assert!(!usable_ssdp_local_ip("127.0.0.1".parse().unwrap()));
    }

    #[test]
    fn rejects_non_lan_and_injected_urls() {
        assert!(parse_http_url("http://8.8.8.8/desc.xml").is_none());
        assert!(parse_http_url("http://127.0.0.1/desc.xml").is_none());
        assert!(parse_http_url("http://localhost/desc.xml").is_none());
        assert!(parse_http_url("http://192.168.1.1/desc.xml\r\nX: y").is_none());
        assert_eq!(
            parse_http_url("http://100.64.0.1:5000/desc.xml"),
            Some(("100.64.0.1".to_string(), 5000, "/desc.xml".to_string()))
        );
        assert!(is_valid_service(
            "urn:schemas-upnp-org:service:WANIPConnection:1"
        ));
        assert!(!is_valid_service(
            "urn:schemas-upnp-org:service:WANIPConnection:1\r\nX: y"
        ));
    }

    #[test]
    fn parses_gateway_xml_with_namespaces_and_relative_control_urls() {
        let xml = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
  <serviceList>
    <service>
      <serviceType>urn:schemas-upnp-org:service:WANPPPConnection:1</serviceType>
      <controlURL>/ppp</controlURL>
    </service>
    <service xmlns:u="urn:example">
      <u:serviceType>urn:schemas-upnp-org:service:WANIPConnection:1</u:serviceType>
      <u:controlURL>ctl/IP</u:controlURL>
    </service>
  </serviceList>
</root>"#;
        let gateway = parse_gateway_xml(xml, "192.168.1.1", 1900).unwrap();
        assert_eq!(gateway.host, "192.168.1.1");
        assert_eq!(gateway.port, 1900);
        assert_eq!(gateway.path, "/ctl/IP");
        assert_eq!(
            gateway.service,
            "urn:schemas-upnp-org:service:WANIPConnection:1"
        );

        assert_eq!(
            tag_value(
                "<u:URLBase xmlns:u=\"x\">http://192.168.1.1:5000/</u:URLBase>",
                "URLBase"
            )
            .as_deref(),
            Some("http://192.168.1.1:5000/")
        );
        assert_eq!(tag_value("<URLBase/>", "URLBase").as_deref(), Some(""));
        assert_eq!(
            resolve_control_url("http://192.168.1.1:5000/desc.xml", "/ctl/IP"),
            "http://192.168.1.1:5000/ctl/IP"
        );
        assert_eq!(
            resolve_control_url("http://192.168.1.1:5000", "ctl/IP"),
            "http://192.168.1.1:5000/ctl/IP"
        );
        assert!(http_status_ok("HTTP/1.1 200 OK\r\n\r\n"));
        assert!(!http_status_ok(
            "HTTP/1.1 500 Internal Server Error\r\n\r\n"
        ));
        assert!(!http_status_ok("HTTP/1.1 2000 OK\r\n\r\n"));
    }
}
