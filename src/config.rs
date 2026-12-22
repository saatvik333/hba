//! Validated configuration from `$XDG_CONFIG_HOME/hba/config.toml` plus `HBA_*` overrides.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{env, fs};

use anyhow::{Context, Result, bail};
use serde::Deserialize;

/// How much human-like timing and motion input gets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Humanize {
    /// Human-like on websites; instant on local, file, data and extension pages.
    Auto,
    Always,
    Never,
}

/// The Chromium browser `hba` drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BrowserKind {
    Helium,
    Chrome,
    Chromium,
    Brave,
    Edge,
    Vivaldi,
    Opera,
}

/// Configured browser choice (`auto` picks a running or installed Chromium browser).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum ConfiguredBrowser {
    Auto,
    Helium,
    Chrome,
    Chromium,
    Brave,
    Edge,
    Vivaldi,
    Opera,
}

impl ConfiguredBrowser {
    fn concrete(self) -> Option<BrowserKind> {
        match self {
            Self::Auto => None,
            Self::Helium => Some(BrowserKind::Helium),
            Self::Chrome => Some(BrowserKind::Chrome),
            Self::Chromium => Some(BrowserKind::Chromium),
            Self::Brave => Some(BrowserKind::Brave),
            Self::Edge => Some(BrowserKind::Edge),
            Self::Vivaldi => Some(BrowserKind::Vivaldi),
            Self::Opera => Some(BrowserKind::Opera),
        }
    }

    fn from_env(value: &str) -> Result<Self> {
        match value {
            "auto" => Ok(Self::Auto),
            "helium" => Ok(Self::Helium),
            "chrome" => Ok(Self::Chrome),
            "chromium" => Ok(Self::Chromium),
            "brave" => Ok(Self::Brave),
            "edge" => Ok(Self::Edge),
            "vivaldi" => Ok(Self::Vivaldi),
            "opera" => Ok(Self::Opera),
            _ => bail!("HBA_BROWSER must be auto, helium, chrome, chromium, brave, edge, vivaldi or opera"),
        }
    }
}

/// Priority order when `browser = "auto"`.
pub const AUTO_BROWSERS: [BrowserKind; 7] = [
    BrowserKind::Helium,
    BrowserKind::Chrome,
    BrowserKind::Chromium,
    BrowserKind::Brave,
    BrowserKind::Edge,
    BrowserKind::Vivaldi,
    BrowserKind::Opera,
];

impl BrowserKind {
    /// Its name in messages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Helium => "Helium",
            Self::Chrome => "Chrome",
            Self::Chromium => "Chromium",
            Self::Brave => "Brave",
            Self::Edge => "Edge",
            Self::Vivaldi => "Vivaldi",
            Self::Opera => "Opera",
        }
    }

    /// The browser process's `/proc/PID/comm`.
    pub fn process(self) -> &'static str {
        match self {
            Self::Helium => "helium",
            Self::Chrome => "chrome",
            Self::Chromium => "chromium",
            Self::Brave => "brave",
            Self::Edge => "msedge",
            Self::Vivaldi => "vivaldi-bin",
            Self::Opera => "opera",
        }
    }

    /// Default user data directory, under `$XDG_CONFIG_HOME`.
    pub fn data_dir(self) -> &'static str {
        match self {
            Self::Helium => "net.imput.helium",
            Self::Chrome => "google-chrome",
            Self::Chromium => "chromium",
            Self::Brave => "BraveSoftware/Brave-Browser",
            Self::Edge => "microsoft-edge",
            Self::Vivaldi => "vivaldi",
            Self::Opera => "opera",
        }
    }

    pub fn launcher(self) -> &'static str {
        match self {
            Self::Helium => "helium-browser",
            Self::Chrome => "google-chrome-stable",
            Self::Chromium => "chromium",
            Self::Brave => "brave",
            Self::Edge => "microsoft-edge-stable",
            Self::Vivaldi => "vivaldi-stable",
            Self::Opera => "opera",
        }
    }

    /// File of extra command-line flags its launcher reads, under `$XDG_CONFIG_HOME`.
    fn flags_file(self) -> &'static str {
        match self {
            Self::Helium => "helium-browser-flags.conf",
            Self::Chrome => "chrome-flags.conf",
            Self::Chromium => "chromium-flags.conf",
            Self::Brave => "brave-flags.conf",
            Self::Edge => "microsoft-edge-flags.conf",
            Self::Vivaldi => "vivaldi-flags.conf",
            Self::Opera => "opera-flags.conf",
        }
    }

    /// Scheme of its internal pages (`chrome://extensions`).
    pub fn scheme(self) -> &'static str {
        match self {
            Self::Helium | Self::Chrome | Self::Chromium | Self::Vivaldi | Self::Opera => "chrome",
            Self::Brave => "brave",
            Self::Edge => "edge",
        }
    }

    /// The page with the "Allow remote debugging for this browser instance" switch.
    pub fn inspect_page(self) -> String {
        format!("{}://inspect/#remote-debugging", self.scheme())
    }
}

/// Resolves `browser = "auto"`: prefers a running browser with a live DevTools endpoint, else
/// any running Chromium browser, else the first installed launcher, else Helium.
fn detect_browser() -> BrowserKind {
    let config_home = xdg("XDG_CONFIG_HOME", ".config");
    let mut first_running = None;
    for kind in AUTO_BROWSERS {
        let dir = config_home.join(kind.data_dir());
        if crate::endpoint::running_kind(&dir, kind.process()) {
            if crate::endpoint::has_active_endpoint(&dir, kind) {
                return kind;
            }
            first_running.get_or_insert(kind);
        }
    }
    if let Some(kind) = first_running {
        return kind;
    }
    AUTO_BROWSERS
        .into_iter()
        .find(|kind| crate::system::which(Path::new(kind.launcher())).is_some())
        .unwrap_or(BrowserKind::Helium)
}

#[derive(Debug, Clone)]
pub struct Config {
    pub browser: BrowserKind,
    /// The browser's user data directory (holds `Local State` and the running browser's `SingletonLock`).
    pub user_data_dir: PathBuf,
    /// Executable that starts the browser or opens a profile window in the running instance.
    pub launcher: PathBuf,
    /// Optional `/proc/PID/comm` override for custom Chromium forks.
    pub process_name: String,
    /// Profile for new tabs when no flag, environment or workspace rule picks one.
    pub default_profile: Option<String>,
    /// Short names for profiles, e.g. `work = "Modo - Work"`.
    pub aliases: BTreeMap<String, String>,
    /// Directory → profile rules; the longest matching directory wins.
    pub workspaces: Vec<(PathBuf, String)>,
    /// Daemon exits after this long without requests (`None` = never).
    pub idle: Option<Duration>,
    pub humanize: Humanize,
    /// DOM quiet wait after actions (`Duration::ZERO` skips it).
    pub settle: Duration,
    /// Agent tabs go into one `hba` tab group per window.
    pub tab_groups: bool,
    /// Domain allowlist/denylist enforced on navigations and document requests.
    pub domain_policy: crate::policy::DomainPolicy,
    /// Top-level command names blocked by policy.
    pub deny_commands: Vec<String>,
    /// Wrap untrusted page-derived output in random-nonce boundary markers.
    pub content_boundaries: bool,
    /// Explicit DevTools WebSocket URL; skips discovery and owner verification.
    pub cdp_url: Option<String>,
    /// `user_data_dir` is the browser's default one.
    default_data_dir: bool,
    source: Option<(PathBuf, SystemTime)>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    browser: Option<ConfiguredBrowser>,
    user_data_dir: Option<String>,
    launcher: Option<String>,
    process: Option<String>,
    default_profile: Option<String>,
    idle_minutes: Option<u64>,
    humanize: Option<Humanize>,
    settle_ms: Option<u64>,
    tab_groups: Option<bool>,
    #[serde(default)]
    allowed_domains: Vec<String>,
    #[serde(default)]
    blocked_domains: Vec<String>,
    #[serde(default)]
    deny_commands: Vec<String>,
    content_boundaries: Option<bool>,
    #[serde(default)]
    aliases: BTreeMap<String, String>,
    #[serde(default)]
    workspaces: BTreeMap<String, String>,
}

/// Daemon idle lifetime when the config sets none (or does not load).
pub const DEFAULT_IDLE: Duration = Duration::from_secs(30 * 60);

/// Default DOM-quiet settle duration after input actions.
pub const DEFAULT_SETTLE: Duration = Duration::from_millis(100);

impl Config {
    /// Loads the file named by `HBA_CONFIG`, else the XDG default (absent is fine), then applies overrides.
    pub fn load() -> Result<Self> {
        let explicit = env::var_os("HBA_CONFIG").filter(|v| !v.is_empty()).map(PathBuf::from);
        let path = explicit.clone().unwrap_or_else(|| xdg("XDG_CONFIG_HOME", ".config").join("hba/config.toml"));
        let (file, source) = match fs::metadata(&path) {
            Ok(meta) => {
                let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
                let file: File = toml::from_str(&text).with_context(|| format!("invalid config {}", path.display()))?;
                (file, Some((path, meta.modified()?)))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound && explicit.is_none() => (File::default(), None),
            Err(error) => return Err(error).with_context(|| format!("reading HBA_CONFIG {}", path.display())),
        };
        Self::from_file(file, source)
    }

    /// True when the config file changed since it was loaded.
    pub fn is_stale(&self) -> bool {
        let current = env::var_os("HBA_CONFIG")
            .filter(|v| !v.is_empty())
            .map_or_else(|| xdg("XDG_CONFIG_HOME", ".config").join("hba/config.toml"), PathBuf::from);
        let modified = fs::metadata(&current).and_then(|meta| meta.modified()).ok();
        match (&self.source, modified) {
            (Some((path, at)), Some(now)) => *path != current || *at != now,
            (None, None) => false,
            _ => true,
        }
    }

    fn from_file(file: File, source: Option<(PathBuf, SystemTime)>) -> Result<Self> {
        // Errors about a key of the file name the file too.
        let at = source.as_ref().map_or_else(String::new, |(path, _)| format!(" in {}", path.display()));
        let chosen = match env::var("HBA_BROWSER") {
            Ok(value) => ConfiguredBrowser::from_env(&value)?,
            Err(_) => file.browser.unwrap_or(ConfiguredBrowser::Helium),
        };
        let browser = chosen.concrete().unwrap_or_else(detect_browser);
        let default_dir = xdg("XDG_CONFIG_HOME", ".config").join(browser.data_dir());
        let user_data_dir = setting("HBA_USER_DATA_DIR", file.user_data_dir, "user_data_dir", &at)?
            .map_or_else(|| default_dir.clone(), |dir| expand(&dir));
        let default_data_dir = normalize(&user_data_dir) == normalize(&default_dir);
        let launcher = setting("HBA_LAUNCHER", file.launcher, "launcher", &at)?
            .map_or_else(|| PathBuf::from(browser.launcher()), |path| expand(&path));
        let process_name =
            setting("HBA_PROCESS", file.process, "process", &at)?.unwrap_or_else(|| browser.process().to_owned());
        let humanize = match env::var("HBA_HUMANIZE") {
            Ok(value) => match value.as_str() {
                "auto" => Humanize::Auto,
                "always" => Humanize::Always,
                "never" => Humanize::Never,
                _ => bail!("HBA_HUMANIZE must be auto, always or never"),
            },
            Err(_) => file.humanize.unwrap_or(Humanize::Auto),
        };
        let settle = match env::var("HBA_SETTLE_MS") {
            Ok(value) => {
                let ms: u64 = value.parse().context("HBA_SETTLE_MS must be milliseconds (0..=10000)")?;
                if ms > 10_000 {
                    bail!("HBA_SETTLE_MS must be at most 10000");
                }
                Duration::from_millis(ms)
            }
            Err(_) => match file.settle_ms {
                None => DEFAULT_SETTLE,
                Some(ms) if ms <= 10_000 => Duration::from_millis(ms),
                Some(_) => bail!("settle_ms{at} must be at most 10000"),
            },
        };
        let allowed = env_list("HBA_ALLOWED_DOMAINS").unwrap_or(file.allowed_domains);
        let blocked = env_list("HBA_BLOCKED_DOMAINS").unwrap_or(file.blocked_domains);
        let domain_policy = crate::policy::DomainPolicy::new(allowed, blocked);
        let raw_denied = env_list("HBA_DENY_COMMANDS").unwrap_or(file.deny_commands);
        let deny_commands = crate::policy::validate_denied(&raw_denied, &at)?;
        let content_boundaries = parse_boundaries_env(file.content_boundaries.unwrap_or(false))?;
        let cdp_url = env::var("HBA_CDP").ok().filter(|url| !url.is_empty());
        if let Some(url) = &cdp_url
            && !url.starts_with("ws://")
        {
            bail!("HBA_CDP must be a ws:// DevTools URL");
        }
        for (table, entries) in [("aliases", &file.aliases), ("workspaces", &file.workspaces)] {
            for (name, profile) in entries {
                if name.trim().is_empty() || profile.trim().is_empty() {
                    bail!("{table}.{name:?}{at} needs a non-empty name and profile");
                }
            }
        }
        if file.default_profile.as_deref().is_some_and(|name| name.trim().is_empty()) {
            bail!("default_profile{at} must not be empty");
        }
        let mut workspaces = Vec::with_capacity(file.workspaces.len());
        for (dir, profile) in file.workspaces {
            let path = expand(&dir);
            // A relative key would be resolved against the daemon's working directory, not the caller's.
            if !path.is_absolute() {
                bail!("workspaces.{dir:?}{at} must be an absolute path or start with ~/");
            }
            workspaces.push((normalize(&path), profile));
        }
        workspaces.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.components().count()));
        let idle = match file.idle_minutes {
            None => Some(DEFAULT_IDLE),
            Some(0) => None,
            Some(minutes) => Some(Duration::from_secs(
                minutes.checked_mul(60).with_context(|| format!("idle_minutes{at} is too large"))?,
            )),
        };
        Ok(Self {
            browser,
            user_data_dir,
            launcher,
            process_name,
            default_profile: file.default_profile,
            aliases: file.aliases,
            workspaces,
            idle,
            humanize,
            settle,
            tab_groups: file.tab_groups.unwrap_or(true),
            domain_policy,
            deny_commands,
            content_boundaries,
            cdp_url,
            default_data_dir,
            source,
        })
    }

    /// The workspace rule covering `cwd`, if any. Matching is by whole path components.
    pub fn workspace_profile(&self, cwd: &Path) -> Option<&str> {
        let cwd = normalize(cwd);
        self.workspaces.iter().find(|(dir, _)| cwd.starts_with(dir)).map(|(_, profile)| profile.as_str())
    }

    /// Whether `user_data_dir` is the browser's default one, which its launcher uses unless told
    /// otherwise.
    pub fn uses_default_data_dir(&self) -> bool {
        self.default_data_dir
    }

    /// Whether `other` names the same browser instance: a connection made for one serves the other.
    pub fn same_browser(&self, other: &Config) -> bool {
        self.browser == other.browser
            && self.user_data_dir == other.user_data_dir
            && self.process_name == other.process_name
            && self.cdp_url == other.cdp_url
    }

    /// Configured domain allow/deny policy.
    pub fn domain_policy(&self) -> &crate::policy::DomainPolicy {
        &self.domain_policy
    }

    /// Whether the browser ignores `--remote-debugging-port`: Chrome 136 and later does on its
    /// default user data directory, and then starts no DevTools server at all, not even the one
    /// its remote debugging switch turns on.
    pub fn ignores_port_flag(&self) -> bool {
        self.browser == BrowserKind::Chrome && self.default_data_dir
    }

    /// The file of extra flags the browser's launcher reads.
    pub fn flags_file(&self) -> PathBuf {
        xdg("XDG_CONFIG_HOME", ".config").join(self.browser.flags_file())
    }
}

fn parse_boundaries_env(default: bool) -> Result<bool> {
    match env::var("HBA_CONTENT_BOUNDARIES") {
        Ok(value) => match value.trim().to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(true),
            "0" | "false" | "no" | "off" | "" => Ok(false),
            other => bail!("HBA_CONTENT_BOUNDARIES must be true/false/1/0, not {other:?}"),
        },
        Err(_) => Ok(default),
    }
}

fn env_list(var: &str) -> Option<Vec<String>> {
    let raw = env::var(var).ok()?;
    Some(raw.split(',').map(str::trim).filter(|entry| !entry.is_empty()).map(str::to_owned).collect())
}

/// An `HBA_*` variable, else the file's `key`; errors name whichever was set (`at`: the file).
fn setting(var: &str, file: Option<String>, key: &str, at: &str) -> Result<Option<String>> {
    match env::var(var) {
        Ok(value) if value.trim().is_empty() => bail!("{var} must not be empty"),
        Ok(value) => Ok(Some(value)),
        Err(_) => match file {
            Some(value) if value.trim().is_empty() => bail!("{key}{at} must not be empty"),
            other => Ok(other),
        },
    }
}

pub fn xdg(var: &str, fallback: &str) -> PathBuf {
    match env::var_os(var) {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => home().join(fallback),
    }
}

pub fn home() -> PathBuf {
    env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

/// Expands a leading `~/`.
pub fn expand(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => home().join(rest),
        None if path == "~" => home(),
        None => PathBuf::from(path),
    }
}

/// Canonical form when the path exists, lexically cleaned otherwise.
fn normalize(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    let mut clean = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            other => clean.push(other),
        }
    }
    clean
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(text: &str) -> Result<Config> {
        Config::from_file(toml::from_str(text)?, None)
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let error = toml::from_str::<File>("profile = 'x'").unwrap_err().to_string();
        assert!(error.contains("unknown field"), "{error}");
    }

    #[test]
    fn longest_workspace_wins_on_component_boundaries() {
        let config =
            config("[workspaces]\n'/srv/work' = 'Work'\n'/srv/work/client' = 'Client'\n'/srv/home' = 'Personal'")
                .unwrap();
        assert_eq!(config.workspace_profile(Path::new("/srv/work/client/app")), Some("Client"));
        assert_eq!(config.workspace_profile(Path::new("/srv/work/x")), Some("Work"));
        assert_eq!(config.workspace_profile(Path::new("/srv/work-other")), None);
        assert_eq!(config.workspace_profile(Path::new("/srv/home")), Some("Personal"));
    }

    #[test]
    fn empty_values_are_rejected() {
        assert!(config("default_profile = ' '").is_err());
        assert!(config("[aliases]\nwork = ''").is_err());
    }

    #[test]
    fn idle_zero_means_never() {
        assert_eq!(config("idle_minutes = 0").unwrap().idle, None);
        assert_eq!(config("").unwrap().idle, Some(DEFAULT_IDLE));
        assert_eq!(config("idle_minutes = 2").unwrap().idle, Some(Duration::from_secs(120)));
    }

    #[test]
    fn idle_minutes_must_fit_in_seconds() {
        // Unchecked, this wraps to a daemon that exits after about 44 s.
        let error = config("idle_minutes = 307445734561825861").unwrap_err().to_string();
        assert_eq!(error, "idle_minutes is too large");
    }

    #[test]
    fn relative_workspaces_are_rejected() {
        let error = config("[workspaces]\n'code/work' = 'Work'").unwrap_err().to_string();
        assert_eq!(error, "workspaces.\"code/work\" must be an absolute path or start with ~/");
        assert!(config("[workspaces]\n'~/code/work' = 'Work'").is_ok());
    }

    #[test]
    fn errors_name_the_key_and_the_file() {
        let file = toml::from_str("[aliases]\nwork = ''").unwrap();
        let source = Some((PathBuf::from("/srv/hba.toml"), SystemTime::UNIX_EPOCH));
        let error = Config::from_file(file, source).unwrap_err().to_string();
        assert_eq!(error, "aliases.\"work\" in /srv/hba.toml needs a non-empty name and profile");
    }

    #[test]
    fn each_browser_has_its_own_defaults() {
        let helium = config("").unwrap();
        assert_eq!(helium.browser, BrowserKind::Helium);
        assert_eq!(helium.user_data_dir, xdg("XDG_CONFIG_HOME", ".config").join("net.imput.helium"));
        assert!(!helium.ignores_port_flag());
        let chrome = config("browser = 'chrome'").unwrap();
        assert_eq!(chrome.user_data_dir, xdg("XDG_CONFIG_HOME", ".config").join("google-chrome"));
        assert_eq!(chrome.launcher, Path::new("google-chrome-stable"));
        assert!(chrome.ignores_port_flag(), "Chrome ignores the flag on its default data dir");
        let throwaway =
            config("browser = 'chrome'\nuser_data_dir = '/srv/chrome-test'\nlauncher = '/srv/chrome'").unwrap();
        assert!(!throwaway.ignores_port_flag());
        assert_eq!(throwaway.launcher, Path::new("/srv/chrome"));
        let brave = config("browser = 'brave'").unwrap();
        assert_eq!(brave.user_data_dir, xdg("XDG_CONFIG_HOME", ".config").join("BraveSoftware/Brave-Browser"));
        assert!(!brave.ignores_port_flag());
        let edge = config("browser = 'edge'").unwrap();
        assert_eq!(edge.browser.process(), "msedge");
        let chromium = config("browser = 'chromium'").unwrap();
        assert_eq!(chromium.user_data_dir, xdg("XDG_CONFIG_HOME", ".config").join("chromium"));
        let custom = config("browser = 'chromium'\nprocess = 'ungoogled'").unwrap();
        assert_eq!(custom.process_name, "ungoogled");
        assert!(config("browser = 'auto'").is_ok());
        assert_eq!(config("settle_ms = 0").unwrap().settle, Duration::ZERO);
        assert!(config("settle_ms = 20000").is_err());
        let error = config("browser = 'firefox'").unwrap_err().to_string();
        assert!(
            error.contains(
                "expected one of `auto`, `helium`, `chrome`, `chromium`, `brave`, `edge`, `vivaldi`, `opera`"
            ),
            "{error}"
        );
    }

    #[test]
    fn only_the_browser_and_its_data_dir_make_another_instance() {
        let base = config("user_data_dir = '/srv/a'").unwrap();
        let tuned = config("user_data_dir = '/srv/a'\nhumanize = 'never'\nlauncher = '/srv/other'").unwrap();
        assert!(base.same_browser(&tuned), "input timing and the launcher are read at use");
        assert!(!base.same_browser(&config("user_data_dir = '/srv/b'").unwrap()));
        assert!(!base.same_browser(&config("browser = 'brave'\nuser_data_dir = '/srv/a'").unwrap()));
    }
}
