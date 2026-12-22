//! Finds the browser's DevTools endpoint and proves the listening socket belongs to that browser.
//!
//! The browser process is the one of the configured kind using the configured user data
//! directory. Its port is the `--remote-debugging-port` it was started with. The browser writes
//! the port to `DevToolsActivePort` for an ephemeral port (0), and when remote debugging was
//! turned on in its settings instead (the switch at `chrome://inspect/#remote-debugging`): then
//! it asks its user to allow each connection. It writes no file for a fixed port.

use std::fs;
use std::io::{Read as _, Write as _};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::os::unix::fs::MetadataExt as _;
use std::os::unix::process::CommandExt;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};

use crate::config::{BrowserKind, Config};

#[derive(Debug, Clone)]
pub struct Endpoint {
    pub ws_url: String,
    /// Browser instance id: the last path segment of the WebSocket URL.
    pub browser_id: String,
    /// PID of the browser process that owns the socket (`None` for `HBA_CDP`).
    pub pid: Option<u32>,
    /// The browser asks its user to allow each connection (its remote debugging switch, no flag).
    pub approval: bool,
}

/// Where a browser process's DevTools endpoint comes from.
#[derive(Debug, PartialEq, Eq)]
enum Plan {
    /// `--remote-debugging-port=N`: the URL comes from `/json/version`.
    Fixed(u16),
    /// `DevToolsActivePort`, written for port 0 and by the remote debugging switch, which needs
    /// the user's approval for each connection.
    PortFile { approval: bool },
    /// A flag the browser ignores; it then starts no DevTools server, not even the switch's.
    Ignored,
}

/// The plan for a browser started with `flag` as its `--remote-debugging-port`.
fn plan(flag: Option<u16>, ignores_flag: bool) -> Plan {
    match flag {
        Some(_) if ignores_flag => Plan::Ignored,
        Some(0) => Plan::PortFile { approval: false },
        Some(port) => Plan::Fixed(port),
        None => Plan::PortFile { approval: true },
    }
}

/// How to turn on the remote debugging switch, with which the browser asks before each connection.
fn switch_hint(config: &Config) -> String {
    format!(
        "turn on \"Allow remote debugging for this browser instance\" at {} and click Allow when {} asks",
        config.browser.inspect_page(),
        config.browser.name()
    )
}

/// Where the `--remote-debugging-port` flag goes for the configured browser and data dir: the
/// browser's flags file, except for Chrome, whose flags file reaches its default profile too,
/// where the flag turns remote debugging off. `None` where the flag cannot work.
pub fn flag_hint(config: &Config) -> Option<String> {
    let name = config.browser.name();
    match config.browser {
        _ if config.ignores_port_flag() => None,
        BrowserKind::Helium
        | BrowserKind::Chrome
        | BrowserKind::Chromium
        | BrowserKind::Brave
        | BrowserKind::Edge
        | BrowserKind::Vivaldi
        | BrowserKind::Opera => match config.browser {
            BrowserKind::Chrome => Some(format!(
                "start {name} with --user-data-dir={} --remote-debugging-port=9222",
                config.user_data_dir.display()
            )),
            _ => Some(format!(
                "add --remote-debugging-port=9222 to {} and restart {name}",
                config.flags_file().display()
            )),
        },
    }
}

/// How to turn on remote debugging for the configured browser.
fn how_to_enable(config: &Config) -> String {
    match flag_hint(config) {
        Some(flag) => format!("{flag}, or {}", switch_hint(config)),
        None => switch_hint(config),
    }
}

/// The verified endpoint of the browser using the configured user data directory.
pub fn discover(config: &Config) -> Result<Endpoint> {
    if let Some(url) = &config.cdp_url {
        let rest = url.strip_prefix("ws://").context("HBA_CDP must be a ws:// DevTools URL")?;
        let host = crate::output::host_of(rest);
        let unbracketed = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')).unwrap_or(host);
        let is_loopback = unbracketed.eq_ignore_ascii_case("localhost")
            || unbracketed.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
        if !is_loopback {
            bail!("HBA_CDP host {host:?} must be loopback (localhost, 127.0.0.1, or ::1)");
        }
        return Ok(Endpoint { browser_id: id_of(url).to_owned(), ws_url: url.clone(), pid: None, approval: false });
    }
    let name = config.browser.name();
    let pid = browser_pid(config)
        .with_context(|| format!("{name} is not running with user data dir {}", config.user_data_dir.display()))?;
    let (port, path, approval) = match plan(flag_port(pid), config.ignores_port_flag()) {
        Plan::Fixed(port) => (port, None, false),
        Plan::Ignored => bail!(
            "{name} ignores --remote-debugging-port on its default user data dir and then keeps remote debugging off; \
             remove the flag (also from {}), restart {name}, then {}",
            config.flags_file().display(),
            switch_hint(config)
        ),
        Plan::PortFile { approval } => {
            let file = config.user_data_dir.join("DevToolsActivePort");
            let text = fs::read_to_string(&file).map_err(|_| {
                if approval {
                    anyhow!("{name} runs without remote debugging; {}", how_to_enable(config))
                } else {
                    anyhow!("{name} has not published its DevTools port ({} is missing)", file.display())
                }
            })?;
            let (port, path) = parse_active_port(&text).with_context(|| format!("invalid {}", file.display()))?;
            (port, Some(path.to_owned()), approval)
        }
    };
    let (inodes, host) = listening_inodes(port)?;
    if inodes.is_empty() {
        if approval {
            bail!(
                "nothing listens on {host}:{port} (stale DevToolsActivePort): {name} has remote debugging off; {}",
                how_to_enable(config)
            );
        }
        bail!("nothing listens on {host}:{port}; {name} may have exited (stale DevToolsActivePort)");
    }
    if !owns_sockets(pid, &inodes) {
        bail!("the DevTools port {port} is not owned by {name} (pid {pid}); refusing to connect");
    }
    let url_host = if host.is_ipv6() { format!("[{host}]") } else { host.to_string() };
    let ws_url = match path {
        Some(path) => format!("ws://{url_host}:{port}{path}"),
        None => version_url(host, port)?,
    };
    Ok(Endpoint { browser_id: id_of(&ws_url).to_owned(), ws_url, pid: Some(pid), approval })
}

/// The `--remote-debugging-port` a process was started with; the last one counts, as in Chromium.
pub fn flag_port(pid: u32) -> Option<u16> {
    switches(pid).iter().rev().find_map(|arg| arg.strip_prefix("--remote-debugging-port="))?.parse().ok()
}

/// The browser WebSocket URL from `/json/version` on a verified port. The daemon runs on one
/// thread, so the whole exchange is bounded.
fn version_url(host: IpAddr, port: u16) -> Result<String> {
    const LIMIT: Duration = Duration::from_secs(1);
    const MAX_RESPONSE: usize = 64 << 10;
    let url_host = if host.is_ipv6() { format!("[{host}]") } else { host.to_string() };
    let fail = || format!("reading the DevTools version endpoint on port {port}");
    let deadline = Instant::now() + LIMIT;
    let left = || match deadline.checked_duration_since(Instant::now()) {
        Some(left) if !left.is_zero() => Ok(left),
        _ => Err(anyhow!("{}: no answer within {}s", fail(), LIMIT.as_secs())),
    };
    let mut stream = TcpStream::connect_timeout(&SocketAddr::from((host, port)), LIMIT).with_context(fail)?;
    stream.set_write_timeout(Some(left()?)).with_context(fail)?;
    stream
        .write_all(
            format!("GET /json/version HTTP/1.1\r\nHost: {url_host}:{port}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .with_context(fail)?;
    // The DevTools server may keep the connection open, so read exactly Content-Length bytes.
    let mut response = Vec::new();
    let mut chunk = [0_u8; 4096];
    let body = loop {
        stream.set_read_timeout(Some(left()?)).with_context(fail)?;
        let read = stream.read(&mut chunk).with_context(fail)?;
        if read == 0 {
            bail!("{}: the connection closed early", fail());
        }
        if response.len() + read > MAX_RESPONSE {
            bail!("{}: response exceeded {} bytes", fail(), MAX_RESPONSE);
        }
        response.extend_from_slice(&chunk[..read]);
        if let Some(body) = body_range(&response).with_context(fail)? {
            break body;
        }
    };
    let version: serde_json::Value = serde_json::from_slice(&response[body]).with_context(fail)?;
    let url = version["webSocketDebuggerUrl"].as_str().with_context(fail)?;
    let path = url
        .strip_prefix(&format!("ws://{url_host}:{port}"))
        .or_else(|| url.strip_prefix(&format!("ws://127.0.0.1:{port}")))
        .with_context(|| format!("unexpected DevTools URL {url}"))?;
    parse_active_port(&format!("{port}\n{path}")).with_context(|| format!("unexpected DevTools URL {url}"))?;
    Ok(format!("ws://{url_host}:{port}{path}"))
}

/// Where the body of an HTTP response is, once all its `Content-Length` bytes arrived.
fn body_range(response: &[u8]) -> Result<Option<std::ops::Range<usize>>> {
    let Some(end) = response.windows(4).position(|window| window == b"\r\n\r\n") else { return Ok(None) };
    let head = std::str::from_utf8(&response[..end]).context("the response head is not text")?;
    let length: usize = head
        .lines()
        .find_map(|line| line.split_once(':').filter(|(name, _)| name.eq_ignore_ascii_case("content-length")))
        .and_then(|(_, value)| value.trim().parse().ok())
        .context("the response has no Content-Length")?;
    let start = end + 4;
    Ok((response.len() - start >= length).then_some(start..start + length))
}

fn id_of(url: &str) -> &str {
    url.rsplit('/').next().unwrap_or(url)
}

fn parse_active_port(text: &str) -> Result<(u16, &str)> {
    let mut lines = text.lines();
    let port: u16 = lines.next().unwrap_or_default().trim().parse().context("bad port line")?;
    let path = lines.next().unwrap_or_default().trim();
    let id = path.strip_prefix("/devtools/browser/").context("bad browser path")?;
    if port == 0 || id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        bail!("bad endpoint");
    }
    Ok((port, path))
}

/// Inodes of the sockets listening on loopback `port` (none when nothing listens) plus the
/// matched loopback address; refuses the port when any listener on it is a wildcard or public one.
fn listening_inodes(port: u16) -> Result<(Vec<u64>, IpAddr)> {
    let wanted = format!("{port:04X}");
    let mut inodes = Vec::new();
    let mut host = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let mut saw_v4 = false;
    let mut exposed = false;
    for table in ["/proc/net/tcp", "/proc/net/tcp6"] {
        let text = match fs::read_to_string(table) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error).with_context(|| format!("reading {table} to verify port {port}")),
        };
        for line in text.lines().skip(1) {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let (Some(local), Some(&"0A"), Some(inode)) = (fields.get(1), fields.get(3), fields.get(9)) else {
                continue;
            };
            let Some((address, local_port)) = local.split_once(':') else { continue };
            if local_port != wanted {
                continue;
            }
            match address {
                "0100007F" | "0000000000000000FFFF00000100007F" => {
                    saw_v4 = true;
                    host = IpAddr::V4(Ipv4Addr::LOCALHOST);
                    inodes.push(inode.parse().context("bad inode")?);
                }
                "00000000000000000000000001000000" => {
                    if !saw_v4 {
                        host = IpAddr::V6(Ipv6Addr::LOCALHOST);
                    }
                    inodes.push(inode.parse().context("bad inode")?);
                }
                _ => exposed = true,
            }
        }
    }
    if exposed {
        bail!("port {port} listens beyond loopback; refusing to drive a browser exposed to the network");
    }
    Ok((inodes, host))
}

/// Whether process `pid` holds every socket in `inodes`.
fn owns_sockets(pid: u32, inodes: &[u64]) -> bool {
    let Ok(fds) = fs::read_dir(format!("/proc/{pid}/fd")) else { return false };
    let held: Vec<_> = fds.flatten().filter_map(|fd| fs::read_link(fd.path()).ok()).collect();
    inodes.iter().all(|inode| {
        let target = format!("socket:[{inode}]");
        held.iter().any(|link| link.as_os_str() == target.as_str())
    })
}

/// The browser process holding the configured user data dir, from the `SingletonLock` link
/// (`HOST-PID`) that Chromium keeps there while it runs.
fn browser_pid(config: &Config) -> Option<u32> {
    browser_pid_in(&config.user_data_dir, &config.process_name)
}

fn browser_pid_in(user_data_dir: &std::path::Path, process: &str) -> Option<u32> {
    let link = fs::read_link(user_data_dir.join("SingletonLock")).ok()?;
    let (host, pid) = link.to_str()?.rsplit_once('-')?;
    let pid = pid.parse().ok()?;
    let local = fs::read_to_string("/proc/sys/kernel/hostname").ok()?;
    if host != local.trim() || !is_browser(pid, process) {
        return None;
    }
    if let Some(flag_dir) = switches(pid).iter().rev().find_map(|arg| arg.strip_prefix("--user-data-dir=")) {
        let expected = fs::canonicalize(user_data_dir).unwrap_or_else(|_| user_data_dir.to_path_buf());
        let actual = fs::canonicalize(flag_dir).unwrap_or_else(|_| std::path::PathBuf::from(flag_dir));
        if actual != expected {
            return None;
        }
    }
    Some(pid)
}

/// A browser process named `process` owned by the current user, not one of its children.
fn is_browser(pid: u32, process: &str) -> bool {
    let my_uid = fs::metadata("/proc/self").ok().map(|m| m.uid());
    let proc_uid = fs::metadata(format!("/proc/{pid}")).ok().map(|m| m.uid());
    my_uid.is_some()
        && my_uid == proc_uid
        && fs::read_to_string(format!("/proc/{pid}/comm")).is_ok_and(|comm| comm.trim_end() == process)
        && !switches(pid).iter().any(|arg| arg.starts_with("--type="))
}

/// Command-line switches of a process. Splits on NUL when present; falls back to spaces only for
/// Chromium's single NUL-less rewritten process title, and stops switch parsing at `--`.
fn switches(pid: u32) -> Vec<String> {
    let Ok(cmdline) = fs::read(format!("/proc/{pid}/cmdline")) else { return Vec::new() };
    let text = String::from_utf8_lossy(&cmdline);
    let trimmed = text.trim_end_matches('\0');
    let parts: Vec<&str> =
        if trimmed.contains('\0') { trimmed.split('\0').collect() } else { trimmed.split(' ').collect() };
    let mut out = Vec::new();
    for arg in parts {
        if arg == "--" {
            break;
        }
        if arg.starts_with("--") {
            out.push(arg.to_owned());
        }
    }
    out
}

/// True when a browser process holds this user data dir.
pub fn running(config: &Config) -> bool {
    browser_pid(config).is_some()
}

/// True when a browser process named `process` holds `user_data_dir` (used by `browser = "auto"`).
pub fn running_kind(user_data_dir: &std::path::Path, process: &str) -> bool {
    browser_pid_in(user_data_dir, process).is_some()
}

/// Cheap check whether `user_data_dir` appears to have a live remote debugging endpoint.
pub fn has_active_endpoint(user_data_dir: &std::path::Path, kind: BrowserKind) -> bool {
    let Some(pid) = browser_pid_in(user_data_dir, kind.process()) else { return false };
    match plan(flag_port(pid), kind == BrowserKind::Chrome) {
        Plan::Fixed(port) => listening_inodes(port).is_ok_and(|(inodes, _)| owns_sockets(pid, &inodes)),
        Plan::PortFile { .. } => fs::read_to_string(user_data_dir.join("DevToolsActivePort"))
            .ok()
            .and_then(|text| parse_active_port(&text).ok().map(|(port, _)| port))
            .is_some_and(|port| listening_inodes(port).is_ok_and(|(inodes, _)| owns_sockets(pid, &inodes))),
        Plan::Ignored => false,
    }
}

/// Whether the remote debugging switch is on in the data dir's `Local State`, as the browser
/// last saved it.
pub fn switch_on(config: &Config) -> bool {
    let Ok(text) = fs::read(config.user_data_dir.join("Local State")) else { return false };
    serde_json::from_slice::<serde_json::Value>(&text)
        .ok()
        .and_then(|state| state.pointer("/devtools/remote_debugging/user-enabled")?.as_bool())
        .unwrap_or(false)
}

/// Starts the launcher detached, e.g. to open a profile window or start the browser. The
/// process is reaped when it exits, so a browser hba started can be seen to quit.
pub fn launch(config: &Config, args: &[String]) -> Result<()> {
    let mut command = std::process::Command::new(&config.launcher);
    // The browser's singleton is its data directory: without the flag, the launcher starts or
    // reaches the instance on the default one.
    if !config.uses_default_data_dir() {
        let mut flag = std::ffi::OsString::from("--user-data-dir=");
        flag.push(&config.user_data_dir);
        command.arg(flag);
    }
    let mut child = command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()
        .with_context(|| format!("starting {}", config.launcher.display()))?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// [`discover`] off the runtime thread: it reads `/proc` and may wait a second for `/json/version`.
pub async fn discover_off_thread(config: &Arc<Config>) -> Result<Endpoint> {
    let config = Arc::clone(config);
    tokio::task::spawn_blocking(move || discover(&config)).await.context("finding the DevTools endpoint")?
}

/// Starts the browser when it is not running and waits until `deadline` for a verified endpoint.
pub async fn ensure_running(
    config: &Arc<Config>,
    profile_dir: Option<&str>,
    deadline: tokio::time::Instant,
) -> Result<Endpoint> {
    let found = discover_off_thread(config).await;
    // A running browser whose endpoint fails verification is never second-guessed.
    if found.is_ok() || config.cdp_url.is_some() || running(config) {
        return found;
    }
    let mut args = Vec::new();
    if let Some(dir) = profile_dir {
        args.push(format!("--profile-directory={dir}"));
    }
    launch(config, &args)?;
    let started = tokio::time::Instant::now();
    // Verification rejects anything left over from an earlier run (a stale port file or port).
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        match discover_off_thread(config).await {
            Ok(endpoint) => return Ok(endpoint),
            Err(error) if tokio::time::Instant::now() >= deadline => {
                let name = config.browser.name();
                return Err(error.context(format!(
                    "{name} started but its DevTools endpoint did not appear within {:.1}s; run the command again, \
                     with a longer --timeout if {name} starts slowly",
                    started.elapsed().as_secs_f32()
                )));
            }
            Err(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn active_port_file_is_validated() {
        assert_eq!(parse_active_port("9222\n/devtools/browser/ab-12\n").unwrap(), (9222, "/devtools/browser/ab-12"));
        assert!(parse_active_port("0\n/devtools/browser/x").is_err());
        assert!(parse_active_port("9222\n/json/version").is_err());
        assert!(parse_active_port("9222\n/devtools/browser/a\"b").is_err());
    }

    #[test]
    fn the_flag_decides_where_the_endpoint_comes_from() {
        assert_eq!(plan(Some(9222), false), Plan::Fixed(9222));
        assert_eq!(plan(Some(0), false), Plan::PortFile { approval: false });
        // No flag: only the remote debugging switch can have started a server, which asks first.
        assert_eq!(plan(None, false), Plan::PortFile { approval: true });
        assert_eq!(plan(None, true), Plan::PortFile { approval: true });
        // Chrome on its default data dir ignores the flag and starts no server at all.
        assert_eq!(plan(Some(9222), true), Plan::Ignored);
        assert_eq!(plan(Some(0), true), Plan::Ignored);
    }

    #[test]
    fn a_response_body_is_complete_after_content_length_bytes() {
        let response = "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\naé".as_bytes();
        // A character split between reads: one byte of it is missing.
        assert_eq!(body_range(&response[..response.len() - 1]).expect("valid head"), None);
        let body = body_range(response).expect("valid head").expect("complete");
        assert_eq!(&response[body], "aé".as_bytes());
        assert_eq!(body_range(b"HTTP/1.1 200 OK\r\n").expect("no head yet"), None);
        assert!(body_range(b"HTTP/1.1 200 OK\r\n\r\n{}").is_err(), "no Content-Length");
    }
}
