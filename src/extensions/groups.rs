//! Agent tabs in one tab group per window, titled `hba`, so the user sees where agents work; a
//! tab leaves the group when its session closes it or hands it back, so the group lasts as long
//! as their work. The DevTools protocol cannot group tabs; only the extension API can, so hba
//! ships a small extension (`assets/extension`) and evaluates `groups.js` in its service worker.
//!
//! `Extensions.loadUnpacked` installs into the browser's last-used profile, and only until the
//! browser restarts, so hba loads it when a tab's profile is that one. Other profiles need it
//! loaded once by hand from [`dir`], which the browser then keeps. A profile counts as having
//! the helper only once its service worker runs in the tab's browser context.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::json;
use tokio::time::Instant;

use super::catalog::{self, Loaded};
use super::debugger::{self, Kind};
use crate::browser::{Browser, TargetInfo};
use crate::page::Page;

const MANIFEST: &str = include_str!("../../assets/extension/manifest.json");
const WORKER: &str = include_str!("../../assets/extension/worker.js");
/// Sent with every call rather than shipped in the worker, so a worker the browser started from
/// an older hba's files runs the current code.
const SCRIPT: &str = include_str!("groups.js");

/// The title of the agents' tab group.
const TITLE: &str = "hba";

/// The extension's id: the manifest's `key` fixes it in every profile and directory (the first
/// 32 hex digits of the key's SHA-256, written with `a`–`p`).
const ID: &str = "nocpjggjieaipppbhonnamkffkappnmn";

/// Longest wait for the extension's service worker to start.
const WORKER_WAIT: Duration = Duration::from_secs(2);
/// Longest evaluation timeout for multi-tab group/sweep/ungroup calls.
const EVAL_WAIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(20);

/// Profiles (by directory) found without the helper, for one browser connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Skip {
    /// Browser refused the `Extensions` domain on this connection; do not retry.
    Never,
    /// Retry once either `Preferences` or `Secure Preferences` changes modification time.
    UntilChanged(Option<SystemTime>, Option<SystemTime>),
}

pub type Missing = HashMap<String, Skip>;

fn prefs_mtimes(profile_dir: &Path) -> (Option<SystemTime>, Option<SystemTime>) {
    let mtime = |name| std::fs::metadata(profile_dir.join(name)).and_then(|meta| meta.modified()).ok();
    (mtime("Preferences"), mtime("Secure Preferences"))
}

fn should_skip(known: Option<Skip>, current: (Option<SystemTime>, Option<SystemTime>)) -> bool {
    match known {
        Some(Skip::Never) => true,
        Some(Skip::UntilChanged(p, sp)) => (p, sp) == current,
        None => false,
    }
}

/// Where the extension's files are written, to load over DevTools or by hand.
pub fn dir() -> PathBuf {
    crate::config::xdg("XDG_DATA_HOME", ".local/share").join("hba/extension")
}

/// Moves the tabs of `pages` (page target ids) into the `hba` group in their windows. `via` is
/// an attached page in the same profile, used to start the extension's stopped service worker.
/// The first time on a connection, tabs in `hba` groups that no session holds (`held`: tab target
/// ids) leave them first: a browser restart ends every session's ownership but may restore the
/// group, and a daemon may have stopped before its sessions ended.
/// Returns what the user should know: the profile lacks the extension, the first time it does.
pub async fn add(
    browser: &Arc<Browser>,
    via: &Page,
    pages: &[String],
    store: &std::sync::Mutex<crate::session::Store>,
) -> Result<Option<String>> {
    if !browser.config().tab_groups {
        return Ok(None);
    }
    let _gate = browser.tab_groups_gate.lock().await;
    let Some(context) = browser.tab_info(&via.tab).await?.and_then(|tab| tab.browser_context_id) else {
        return Ok(None);
    };
    let Some(profile) = browser.profile_of_context(&context) else { return Ok(None) };
    let worker = if let Some(worker) = worker(browser, &context).await? {
        worker
    } else {
        let known = browser.tab_groups.lock().expect("tab groups lock").get(&profile).copied();
        let current = prefs_mtimes(&browser.config().user_data_dir.join(&profile));
        if should_skip(known, current) {
            return Ok(None);
        }
        let worker = match find(browser, via, &context, &profile).await {
            Ok(Some(worker)) => worker,
            Ok(None) => {
                browser
                    .tab_groups
                    .lock()
                    .expect("tab groups lock")
                    .insert(profile.clone(), Skip::UntilChanged(current.0, current.1));
                return if known.is_some() { Ok(None) } else { hint(browser, &profile).map(Some) };
            }
            Err(error) => return Err(error),
        };
        browser.tab_groups.lock().expect("tab groups lock").remove(&profile);
        worker
    };
    if browser.tab_groups_swept.lock().expect("tab groups lock").contains(&profile) {
        return call(browser, &worker, &[("group", pages)]).await.context("grouping the tab").map(|()| None);
    }
    // Snapshot held tabs inside `tab_groups_gate` so a concurrent session's new tab is never swept.
    let held = store.lock().expect("store lock").held(&[]);
    let mut kept = Vec::new();
    for tab in browser.tabs().await? {
        if held.contains(&tab.target_id)
            && tab.browser_context_id.as_deref() == Some(context.as_str())
            && tab.embedder_data.as_ref().and_then(|s| s.group.as_ref()).is_some()
        {
            match page_target(browser, &tab.target_id).await {
                Ok(Some(page)) => kept.push(page),
                Ok(None) => return Ok(None),
                Err(error) => return Err(error).context("resolving held tab target before sweeping groups"),
            }
        }
    }
    call(browser, &worker, &[("sweep", &kept), ("group", pages)]).await.context("grouping the tab")?;
    browser.tab_groups_swept.lock().expect("tab groups lock").insert(profile);
    Ok(None)
}

/// Takes `leaving` (tab target ids sessions give up: closing them or handing them to the user)
/// out of the `hba` group, with the tabs in the same groups no session other than `except` holds.
/// The browser deletes a group whose last tab leaves it. Done before closing, so one call reaches
/// the leaving tabs and the leftovers alike.
pub async fn release(
    browser: &Arc<Browser>,
    leaving: &[String],
    store: &std::sync::Mutex<crate::session::Store>,
    except: &[String],
) -> Result<()> {
    if !browser.config().tab_groups || leaving.is_empty() {
        return Ok(());
    }
    let _gate = browser.tab_groups_gate.lock().await;
    // Snapshot `held` inside the gate right before listing browser tabs.
    let held = store.lock().expect("store lock").held(except);
    let tabs = browser.tabs().await?;
    let group_of = |tab: &TargetInfo| tab.embedder_data.as_ref().and_then(|strip| strip.group.clone());
    let groups: HashSet<String> =
        tabs.iter().filter(|tab| leaving.contains(&tab.target_id)).filter_map(group_of).collect();
    if groups.is_empty() {
        return Ok(());
    }
    let mut by_context: HashMap<&str, Vec<&str>> = HashMap::new();
    for tab in &tabs {
        let is_held = held.contains(&tab.target_id) && !leaving.contains(&tab.target_id);
        if !is_held
            && group_of(tab).is_some_and(|group| groups.contains(&group))
            && let Some(context) = tab.browser_context_id.as_deref()
        {
            by_context.entry(context).or_default().push(&tab.target_id);
        }
    }
    for (context, tabs) in by_context {
        // A group is in one window, so one of the tabs leaving it is in the same profile.
        let Some(via) = tabs.iter().find(|tab| leaving.iter().any(|leaving| leaving == *tab)) else { continue };
        let Some(worker) = running_worker(browser, context, via).await? else { continue };
        let mut pages = Vec::with_capacity(tabs.len());
        for tab in tabs {
            if let Ok(Some(page)) = page_target(browser, tab).await {
                pages.push(page);
            }
        }
        call(browser, &worker, &[("ungroup", &pages)]).await.context("ungrouping the tabs")?;
    }
    Ok(())
}

/// Runs functions of [`SCRIPT`] in order in the helper's service worker, each on page targets.
async fn call(browser: &Arc<Browser>, worker: &TargetInfo, calls: &[(&str, &[String])]) -> Result<()> {
    let title = serde_json::to_string(TITLE)?;
    let mut body = String::new();
    for (function, pages) in calls {
        write!(body, "await hba.{function}({}, {title}); ", serde_json::to_string(pages)?)?;
    }
    let code = format!("(async (hba) => {{ {body}}})({SCRIPT})");
    let lease = debugger::single_use(browser, worker, Kind::Worker).await?;
    let called = crate::page::evaluate_on(
        &browser.cdp,
        &lease.session,
        None,
        &code,
        false,
        EVAL_WAIT.max(Duration::from_secs(calls.iter().map(|(_, p)| p.len() as u64).sum::<u64>())),
    )
    .await;
    lease.end().await;
    called.map(drop)
}

/// The helper's service worker in `context`, started through tab `via` when it stopped; `None`
/// when the profile lacks the helper, which then grouped nothing there.
async fn running_worker(browser: &Browser, context: &str, via: &str) -> Result<Option<TargetInfo>> {
    if let Some(worker) = worker(browser, context).await? {
        return Ok(Some(worker));
    }
    let Some(profile) = browser.profile_of_context(context) else { return Ok(None) };
    let mut installed = has_extension(browser, &profile).await?;
    // `Preferences` trails `Extensions.loadUnpacked`, so check live loaded extensions for the default profile.
    if !installed && browser.profiles().is_ok_and(|profiles| profiles.default_dir() == profile) {
        installed = is_loaded(browser).await;
    }
    if !installed {
        return Ok(None);
    }
    let page = browser.attach(via).await?;
    wake(browser, &page, context).await
}

async fn is_loaded(browser: &Browser) -> bool {
    #[derive(Deserialize)]
    struct List {
        extensions: Vec<Loaded>,
    }
    browser
        .cdp
        .call::<List>("Extensions.getExtensions", json!({}), None)
        .await
        .is_ok_and(|list| list.extensions.iter().any(|ext| ext.id == ID && ext.enabled))
}

/// The page target of tab `tab`, as the extension knows tabs by it.
async fn page_target(browser: &Browser, tab: &str) -> Result<Option<String>> {
    if let Some(page) = browser.attached(tab).filter(|page| page.is_live())
        && let Some(target) = page.page_target()
    {
        return Ok(Some(target));
    }
    Page::page_target_of(&browser.cdp, tab).await
}

/// The helper's service worker in `context`, started when `profile` records the helper, or
/// loaded first when `profile` is the browser's last-used one. `None` when it does not start
/// there: not installed, or installed into the profile the browser used last since `Local State`
/// was written.
async fn find(browser: &Browser, via: &Page, context: &str, profile: &str) -> Result<Option<TargetInfo>> {
    let mut installed = has_extension(browser, profile).await?;
    if !installed {
        if browser.profiles()?.default_dir() != profile {
            return Ok(None);
        }
        if let Err(error) = load(browser).await {
            let msg = format!("{error:#}").to_ascii_lowercase();
            if msg.contains("is turned off") {
                let current = prefs_mtimes(&browser.config().user_data_dir.join(profile));
                browser
                    .tab_groups
                    .lock()
                    .expect("tab groups lock")
                    .insert(profile.to_owned(), Skip::UntilChanged(current.0, current.1));
                return Ok(None);
            }
            // Only cache `Never` when the browser refuses the Extensions domain itself.
            if msg.contains("wasn't found") || msg.contains("not allowed") || msg.contains("unsupported") {
                browser.tab_groups.lock().expect("tab groups lock").insert(profile.to_owned(), Skip::Never);
            }
            return Err(error);
        }
        installed = true;
    }
    match wake(browser, via, context).await {
        Ok(None) if installed => {
            anyhow::bail!(
                "hba's tab-group extension is installed in {profile:?}, but its service worker did not wake in time"
            )
        }
        other => other,
    }
}

/// How to install the helper in `profile` by hand.
fn hint(browser: &Browser, profile: &str) -> Result<String> {
    write_files(&dir())?;
    let config = browser.config();
    let profiles = browser.profiles()?;
    let name = profiles.by_dir(profile).map_or(profile, |found| found.name.as_str());
    Ok(format!(
        "{} installs hba's extension over DevTools only in the profile used last; to group tabs \
         in {name:?} too, load {} there once at {}://extensions (developer mode, Load unpacked), or set \
         tab_groups = false",
        config.browser.name(),
        super::tilde(&dir()),
        config.browser.scheme()
    ))
}

/// Loads the extension into the last-used profile unless it has it already.
async fn load(browser: &Browser) -> Result<()> {
    #[derive(Deserialize)]
    struct List {
        extensions: Vec<Loaded>,
    }
    let list: List = browser.cdp.call("Extensions.getExtensions", json!({}), None).await?;
    if let Some(loaded) = list.extensions.iter().find(|loaded| loaded.id == ID) {
        // Turned off by the user, who then does not want it.
        anyhow::ensure!(loaded.enabled, "hba's extension {ID} is turned off");
        return Ok(());
    }
    let dir = dir();
    write_files(&dir)?;
    let path = dir.to_str().context("the data directory path is not valid UTF-8")?;
    browser.cdp.send("Extensions.loadUnpacked", json!({"path": path}), None).await
}

/// Whether a profile's preferences record the extension, enabled: loaded by hand, or over
/// DevTools since the browser started.
async fn has_extension(browser: &Browser, profile: &str) -> Result<bool> {
    // Preferences files run to megabytes; reading and parsing them stays off the runtime thread.
    let profile_dir = browser.config().user_data_dir.join(profile);
    let list = tokio::task::spawn_blocking(move || catalog::installed(&profile_dir)).await??;
    Ok(list.iter().any(|ext| ext.id == ID && ext.enabled))
}

/// Writes the extension's files atomically where they differ, as after an upgrade of hba.
fn write_files(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    for (name, text) in [("manifest.json", MANIFEST), ("worker.js", WORKER)] {
        let path = dir.join(name);
        if std::fs::read(&path).ok().as_deref() != Some(text.as_bytes()) {
            crate::output::write_atomic(&path, text.as_bytes())?;
        }
    }
    Ok(())
}

/// The extension's running service worker in `context`.
async fn worker(browser: &Browser, context: &str) -> Result<Option<TargetInfo>> {
    let origin = catalog::origin(ID);
    Ok(browser.targets().await?.into_iter().find(|target| {
        Kind::of(target) == Some(Kind::Worker)
            && target.url.starts_with(&origin)
            && target.browser_context_id.as_deref() == Some(context)
    }))
}

/// Starts the stopped service worker through `via`'s session and waits for it in `context`.
async fn wake(browser: &Browser, via: &Page, context: &str) -> Result<Option<TargetInfo>> {
    let session = via.session()?;
    let cdp = &browser.cdp;
    let disable = crate::undo::Undo::new({
        let (cdp, session) = (cdp.clone(), Arc::clone(&session));
        async move {
            cdp.send("ServiceWorker.disable", json!({}), Some(&session)).await.ok();
        }
    });
    cdp.send("ServiceWorker.enable", json!({}), Some(&session)).await?;
    let started = cdp.send("ServiceWorker.startWorker", json!({"scopeURL": catalog::origin(ID)}), Some(&session)).await;
    disable.finish().await;
    started.context("starting hba's extension")?;
    let deadline = Instant::now() + WORKER_WAIT;
    loop {
        if let Some(worker) = worker(browser, context).await? {
            return Ok(Some(worker));
        }
        if Instant::now() >= deadline {
            return Ok(None);
        }
        tokio::time::sleep(POLL).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skip_policy_handles_missing_preferences_and_changes() {
        let t1 = Some(SystemTime::UNIX_EPOCH);
        let t2 = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(10));
        assert!(!should_skip(None, (None, None)));
        // Missing Preferences at first check must retry once created (unlike Skip::Never).
        assert!(should_skip(Some(Skip::UntilChanged(None, None)), (None, None)));
        assert!(!should_skip(Some(Skip::UntilChanged(None, None)), (t1, None)));
        assert!(!should_skip(Some(Skip::UntilChanged(t1, None)), (t1, t2)));
        assert!(should_skip(Some(Skip::Never), (t1, t2)));
    }
}
