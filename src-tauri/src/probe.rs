use std::net::{IpAddr, ToSocketAddrs};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub ms: Option<f64>,
    pub resolved_ip: Option<String>,
    pub message: Option<String>,
}

fn resolve(host: &str) -> Result<String, String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Ok(ip.to_string());
    }
    let addrs = (host, 0)
        .to_socket_addrs()
        .map_err(|_| "Could not resolve hostname".to_string())?;
    let mut ipv6: Option<IpAddr> = None;
    for addr in addrs {
        match addr.ip() {
            IpAddr::V4(_) => return Ok(addr.ip().to_string()),
            IpAddr::V6(ip) => {
                if ipv6.is_none() {
                    ipv6 = Some(IpAddr::V6(ip));
                }
            }
        }
    }
    ipv6
        .map(|ip| ip.to_string())
        .ok_or_else(|| "Could not resolve hostname".to_string())
}

pub fn ping_host(host: &str, timeout_ms: u64) -> ProbeResult {
    let host = host.trim();
    let resolved = match resolve(host) {
        Ok(ip) => ip,
        Err(message) => {
            return ProbeResult {
                ms: None,
                resolved_ip: None,
                message: Some(message),
            };
        }
    };

    match run_ping(&resolved, timeout_ms) {
        Ok((ms, message)) => ProbeResult {
            ms,
            resolved_ip: Some(resolved),
            message,
        },
        Err(message) => ProbeResult {
            ms: None,
            resolved_ip: Some(resolved),
            message: Some(message),
        },
    }
}

fn ping_args(target: &str, timeout_ms: u64) -> Vec<String> {
    #[cfg(windows)]
    {
        vec![
            "-n".into(),
            "1".into(),
            "-w".into(),
            timeout_ms.to_string(),
            target.into(),
        ]
    }
    #[cfg(target_os = "macos")]
    {
        let secs = ((timeout_ms + 999) / 1000).max(1);
        vec![
            "-c".into(),
            "1".into(),
            "-W".into(),
            (secs * 1000).to_string(),
            target.into(),
        ]
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let secs = ((timeout_ms + 999) / 1000).max(1);
        vec![
            "-c".into(),
            "1".into(),
            "-W".into(),
            secs.to_string(),
            "-w".into(),
            (secs + 1).to_string(),
            target.into(),
        ]
    }
}

fn run_ping(target: &str, timeout_ms: u64) -> Result<(Option<f64>, Option<String>), String> {
    let mut command = Command::new("ping");
    command
        .args(ping_args(target, timeout_ms))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }

    let mut child = command
        .spawn()
        .map_err(|err| format!("Could not run ping: {err}"))?;

    let deadline = Duration::from_millis(timeout_ms + 2_500);
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if started.elapsed() > deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Ok((None, Some("Timed out".into())));
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(err) => {
                let _ = child.kill();
                return Err(format!("Ping failed: {err}"));
            }
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|err| format!("Could not read ping output: {err}"))?;
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&output.stderr));

    if let Some(ms) = parse_latency(&text) {
        return Ok((Some(ms), None));
    }

    let message = if text.to_lowercase().contains("could not find host")
        || text.to_lowercase().contains("name or service not known")
        || text.to_lowercase().contains("unknown host")
    {
        "Could not resolve hostname"
    } else if text.to_lowercase().contains("timed out")
        || text.to_lowercase().contains("100% packet loss")
    {
        "Timed out"
    } else if text.to_lowercase().contains("unreachable") {
        "Destination unreachable"
    } else if output.status.success() {
        "No reply"
    } else {
        "No response"
    };
    Ok((None, Some(message.to_string())))
}

fn parse_latency(text: &str) -> Option<f64> {
    let pattern = regex::Regex::new(r"(?i)([<>=]?)\s*(\d+(?:[.,]\d+)?)\s*ms").ok()?;
    let captures = pattern.captures(text)?;
    let comparator = captures.get(1).map(|value| value.as_str()).unwrap_or("");
    let raw = captures.get(2)?.as_str().replace(',', ".");
    let mut value = raw.parse::<f64>().ok()?;
    if comparator == "<" && value <= 1.0 {
        value = 0.5;
    }
    Some(value.max(0.1))
}

pub fn default_gateway() -> String {
    #[cfg(windows)]
    {
        if let Some(gateway) = windows_gateway() {
            return gateway;
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(gateway) = unix_gateway() {
            return gateway;
        }
    }
    "192.168.1.1".to_string()
}

#[cfg(windows)]
fn windows_gateway() -> Option<String> {
    use std::os::windows::process::CommandExt;

    let script = "(Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Sort-Object RouteMetric | Select-Object -First 1).NextHop";
    let output = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x0800_0000)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(ip) = text
            .lines()
            .map(str::trim)
            .find_map(|line| line.parse::<IpAddr>().ok())
        {
            if !ip.is_unspecified() && !ip.is_loopback() {
                return Some(ip.to_string());
            }
        }
    }

    let output = Command::new("route")
        .args(["print", "0.0.0.0"])
        .creation_flags(0x0800_0000)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && parts[0] == "0.0.0.0" && parts[1] == "0.0.0.0" {
            if let Ok(ip) = parts[2].parse::<IpAddr>() {
                if !ip.is_unspecified() {
                    return Some(ip.to_string());
                }
            }
        }
    }
    None
}

#[cfg(all(unix, not(target_os = "macos")))]
fn unix_gateway() -> Option<String> {
    let output = Command::new("ip")
        .args(["route", "show", "default"])
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    let parts: Vec<&str> = text.split_whitespace().collect();
    let index = parts.iter().position(|part| *part == "via")?;
    parts.get(index + 1)?.parse::<IpAddr>().ok().map(|ip| ip.to_string())
}
