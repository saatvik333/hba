//! Optional external add-ons invoked client-side without touching the daemon.

use std::env;
use std::ffi::OsStr;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

use crate::cli::Cli;

/// Name of the optional Gemini add-on executable.
const AI_ADDON_NAME: &str = "hba-ai";

/// Runs the optional `hba-ai` add-on with global `hba` flags forwarded via environment variables.
pub fn run_ai(cli: &Cli, args: &[String]) -> Result<u8> {
    let config = crate::config::Config::load()?;
    if config.deny_commands.iter().any(|denied| denied == "ai") {
        bail!("command \"ai\" is disabled by deny_commands");
    }
    let addon = locate_ai_addon()?;
    run_addon(&addon, cli, args, env::current_exe().ok().as_deref())
}

fn locate_ai_addon() -> Result<PathBuf> {
    let explicit = env::var_os("HBA_AI_BIN").filter(|value| !value.is_empty()).map(PathBuf::from);
    let exe_dir = env::current_exe().ok().and_then(|path| path.parent().map(Path::to_path_buf));
    let xdg_data = env::var_os("XDG_DATA_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .map(|home| home.join(".local/share"))
        });
    let path_var = env::var_os("PATH");
    find_addon(explicit.as_deref(), exe_dir.as_deref(), xdg_data.as_deref(), path_var.as_deref())
}

fn find_addon(
    explicit: Option<&Path>,
    exe_dir: Option<&Path>,
    xdg_data: Option<&Path>,
    path_var: Option<&OsStr>,
) -> Result<PathBuf> {
    if let Some(path) = explicit {
        if is_executable(path) {
            return Ok(path.to_path_buf());
        }
        bail!("HBA_AI_BIN points to {}, which is not an executable file", path.display());
    }
    if let Some(dir) = exe_dir {
        let candidate = dir.join(AI_ADDON_NAME);
        if is_executable(&candidate) {
            return Ok(candidate);
        }
    }
    if let Some(data_dir) = xdg_data {
        let candidate = data_dir.join("hba/addons").join(AI_ADDON_NAME);
        if is_executable(&candidate) {
            return Ok(candidate);
        }
    }
    if let Some(paths) = path_var {
        for dir in env::split_paths(paths) {
            if !dir.is_absolute() {
                continue;
            }
            let candidate = dir.join(AI_ADDON_NAME);
            if is_executable(&candidate) {
                return Ok(candidate);
            }
        }
    }
    bail!(
        "the optional Gemini add-on (hba-ai) is not installed; install addons/hba-ai into ~/.local/share/hba/addons/hba-ai (or PATH) and run `hba ai auth` to connect your Gemini account"
    )
}

fn is_executable(path: &Path) -> bool {
    let Ok(my_uid) = std::fs::metadata("/proc/self").map(|m| m.uid()) else {
        return false;
    };
    let Ok(link_meta) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if link_meta.uid() != my_uid && link_meta.uid() != 0 {
        return false;
    }
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let mode = meta.permissions().mode();
    let trusted_owner = meta.uid() == my_uid || meta.uid() == 0;
    if !meta.is_file() || !trusted_owner || mode & 0o111 == 0 || mode & 0o022 != 0 {
        return false;
    }
    if let Some(parent) = path.parent()
        && let Ok(pm) = std::fs::metadata(parent)
    {
        let pmode = pm.permissions().mode();
        let ptrusted = pm.uid() == my_uid || pm.uid() == 0;
        if !ptrusted || (pmode & 0o022 != 0 && pmode & 0o1000 == 0) {
            return false;
        }
    }
    true
}

fn run_addon(addon: &Path, cli: &Cli, args: &[String], hba_bin: Option<&Path>) -> Result<u8> {
    let mut cmd = Command::new(addon);
    cmd.args(args).stdin(Stdio::inherit()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
    if let Some(bin) = hba_bin {
        cmd.env("HBA_BIN", bin);
    }
    if let Some(session) = &cli.session {
        cmd.env("HBA_SESSION", session);
    }
    if let Some(profile) = &cli.profile {
        cmd.env("HBA_PROFILE", profile);
    }
    if let Some(tab) = &cli.tab {
        cmd.env("HBA_TAB", tab);
    }
    if cli.json {
        cmd.env("HBA_JSON", "1");
    }
    if let Some(timeout) = cli.timeout {
        cmd.env("HBA_TIMEOUT", timeout.to_string());
    }
    if cli.no_settle {
        cmd.env("HBA_NO_SETTLE", "1");
    }
    if cli.boundaries {
        cmd.env("HBA_BOUNDARIES", "1");
    }
    let status = cmd.status().with_context(|| format!("running add-on {}", addon.display()))?;
    if let Some(code) = status.code() {
        return Ok(u8::try_from(code).unwrap_or(1));
    }
    if let Some(sig) = status.signal() {
        return Ok(u8::try_from(128 + sig).unwrap_or(128));
    }
    Ok(1)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    use clap::Parser;

    use super::*;

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
        let dir = env::temp_dir().join(format!("hba-addon-{label}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_exec(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, body).unwrap();
        let mut perms = fs::metadata(path).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).unwrap();
    }

    #[test]
    fn find_addon_respects_precedence_and_executability() {
        let root = temp_dir("find");
        let sibling_dir = root.join("bin");
        let xdg_dir = root.join("data");
        let path_dir = root.join("path");

        let path_bin = path_dir.join(AI_ADDON_NAME);
        write_exec(&path_bin, "#!/bin/sh\n");
        let path_os = path_dir.as_os_str();
        assert_eq!(find_addon(None, Some(&sibling_dir), Some(&xdg_dir), Some(path_os)).unwrap(), path_bin);

        let xdg_bin = xdg_dir.join("hba/addons").join(AI_ADDON_NAME);
        write_exec(&xdg_bin, "#!/bin/sh\n");
        assert_eq!(find_addon(None, Some(&sibling_dir), Some(&xdg_dir), Some(path_os)).unwrap(), xdg_bin);

        let sibling_bin = sibling_dir.join(AI_ADDON_NAME);
        write_exec(&sibling_bin, "#!/bin/sh\n");
        assert_eq!(find_addon(None, Some(&sibling_dir), Some(&xdg_dir), Some(path_os)).unwrap(), sibling_bin);

        let explicit = root.join("custom-ai");
        assert!(find_addon(Some(&explicit), Some(&sibling_dir), Some(&xdg_dir), Some(path_os)).is_err());
        write_exec(&explicit, "#!/bin/sh\n");
        assert_eq!(find_addon(Some(&explicit), Some(&sibling_dir), Some(&xdg_dir), Some(path_os)).unwrap(), explicit);

        let non_exec = root.join("non-exec");
        fs::write(&non_exec, "#!/bin/sh\n").unwrap();
        assert!(!is_executable(&non_exec));
        assert!(find_addon(Some(&non_exec), None, None, None).is_err());
        assert!(find_addon(None, None, None, None).is_err());

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn run_addon_forwards_env_args_and_exit_code() {
        let root = temp_dir("run");
        let script = root.join(AI_ADDON_NAME);
        let out_file = root.join("out.txt");
        write_exec(
            &script,
            &format!(
                "#!/bin/sh\nprintf '%s|%s|%s|%s|%s\\n' \"$HBA_BIN\" \"$HBA_SESSION\" \"$HBA_TAB\" \"$HBA_JSON\" \"$*\" > {}\nexit 7\n",
                out_file.display()
            ),
        );
        let cli = Cli::try_parse_from(["hba", "-s", "proj", "-T", "t9", "--json", "ai", "snap", "find login"]).unwrap();
        let crate::cli::Command::Ai(ai) = &cli.command else { panic!("expected Command::Ai") };
        let fake_bin = Path::new("/opt/bin/hba");
        let code = run_addon(&script, &cli, &ai.args, Some(fake_bin)).unwrap();
        assert_eq!(code, 7);
        let recorded = fs::read_to_string(&out_file).unwrap();
        assert_eq!(recorded.trim(), "/opt/bin/hba|proj|t9|1|snap find login");
        fs::remove_dir_all(&root).ok();
    }
}
