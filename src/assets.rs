//! Untracked submission files kept on the contest repository's GitHub release instead of the local
//! archive (`cleanup.remote_assets`). `ach clean` uploads them before it removes the folder and
//! removes it only when the release holds every file with the same size and SHA-256.
//! Contract: `docs/CONTRACT.md` (harness clean).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::process;
use crate::readiness::sha256_file;

/// The one release of a contest repository that holds its untracked submission files.
pub const TAG: &str = "ach-submission";
/// Lists every asset with the folder-relative path it came from.
pub const MANIFEST: &str = "MANIFEST.json";
/// GitHub refuses a release asset of 2 GiB or more; such a file stays in the local archive.
pub const MAX_ASSET_BYTES: u64 = 2 * 1024 * 1024 * 1024 - 1;
/// Budget for one upload run (large videos over a home uplink).
const UPLOAD: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asset {
    /// Folder-relative path of the file.
    pub path: String,
    /// Asset name on the release: ASCII only, because GitHub rewrites other characters.
    pub asset: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Release {
    /// `owner/name` on github.com.
    pub repo: String,
    pub tag: String,
    pub url: String,
    pub files: Vec<Asset>,
}

/// `owner/name` of a github.com remote URL (https, scp-like or ssh form); `None` for other hosts.
pub fn github_slug(remote_url: &str) -> Option<String> {
    let url = remote_url.trim();
    let rest = ["https://github.com/", "git@github.com:", "ssh://git@github.com/"]
        .iter()
        .find_map(|prefix| url.strip_prefix(prefix))?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let (owner, name) = rest.split_once('/')?;
    let plain = |part: &str| {
        !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    (plain(owner) && plain(name)).then(|| format!("{owner}/{name}"))
}

/// `<nn>-<first 12 hex of the SHA-256>.<ext>`: unique per file and unchanged by GitHub.
fn asset_name(index: usize, path: &str, sha256: &str) -> String {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
        .map(str::to_ascii_lowercase)
        .unwrap_or_else(|| "bin".into());
    format!("{:02}-{}.{ext}", index + 1, &sha256[..12.min(sha256.len())])
}

/// Size, hash and asset name of each of `files` (folder-relative) as they are in `folder` now.
pub fn describe(folder: &Path, files: &[String]) -> Result<Vec<Asset>> {
    files
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let file = folder.join(path);
            let bytes = fs::metadata(&file).map_err(|err| Error(format!("{}: {err}", file.display())))?.len();
            let sha256 = sha256_file(&file)?;
            Ok(Asset { asset: asset_name(index, path, &sha256), path: path.clone(), bytes, sha256 })
        })
        .collect()
}

fn gh(args: &[&str], timeout: Duration) -> Result<Vec<u8>> {
    let out = process::output("gh", args, None, timeout)?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(Error(format!("gh {}: {detail}", args.iter().take(3).copied().collect::<Vec<_>>().join(" "))))
    }
}

/// A fresh directory holding each asset under its release name (links to the files) and the manifest.
fn stage(folder: &Path, files: &[Asset]) -> Result<PathBuf> {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("ach-assets-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir)?;
    for file in files {
        std::os::unix::fs::symlink(folder.join(&file.path).canonicalize()?, dir.join(&file.asset))?;
    }
    let manifest = serde_json::to_string_pretty(&json!({"tag": TAG, "files": files}))
        .map_err(|err| Error(format!("{MANIFEST}: {err}")))?;
    fs::write(dir.join(MANIFEST), manifest)?;
    Ok(dir)
}

/// Why the release at `repo` does not hold `files` exactly (name, size and SHA-256 digest as
/// GitHub reports them); `None` when it holds them all.
fn missing(repo: &str, files: &[Asset]) -> Result<Option<String>> {
    let raw = gh(&["api", &format!("repos/{repo}/releases/tags/{TAG}")], process::NETWORK)?;
    let release: Value =
        serde_json::from_slice(&raw).map_err(|err| Error(format!("릴리스 응답을 읽지 못했다: {err}")))?;
    let remote = release["assets"].as_array().cloned().unwrap_or_default();
    for file in files {
        let Some(found) = remote.iter().find(|a| a["name"] == file.asset.as_str()) else {
            return Ok(Some(format!("{}({})가 릴리스에 없다", file.path, file.asset)));
        };
        if found["size"].as_u64() != Some(file.bytes) {
            return Ok(Some(format!("{}의 원격 크기가 다르다", file.path)));
        }
        match found["digest"].as_str() {
            Some(digest) if digest == format!("sha256:{}", file.sha256) => {}
            Some(_) => return Ok(Some(format!("{}의 원격 SHA-256이 다르다", file.path))),
            None => return Ok(Some(format!("{}의 원격 SHA-256을 GitHub가 알려 주지 않는다", file.path))),
        }
    }
    Ok(None)
}

/// Upload `files` of `folder` to the [`TAG`] release of `repo` (created on `commit` when absent,
/// same-named assets replaced) and return the release once GitHub reports every file with the same
/// size and SHA-256. Network; never call it under the registry lock.
pub fn upload(folder: &Path, repo: &str, commit: &str, title: &str, files: &[Asset]) -> Result<Release> {
    if crate::runners::which("gh").is_none() {
        return Err(Error("gh가 PATH에 없다(cleanup.remote_assets는 GitHub CLI로 올린다)".into()));
    }
    let view = process::output("gh", &["release", "view", TAG, "-R", repo, "--json", "url"], None, process::NETWORK)?;
    if !view.status.success() {
        let notes = format!("Untracked submission files of {title}, kept by ach clean. See {MANIFEST}.");
        gh(
            &["release", "create", TAG, "-R", repo, "--target", commit, "--title", title, "--notes", &notes],
            process::NETWORK,
        )?;
    }
    let dir = stage(folder, files)?;
    let mut args: Vec<String> = ["release", "upload", TAG, "-R", repo, "--clobber"].map(String::from).to_vec();
    args.extend(files.iter().map(|f| dir.join(&f.asset).display().to_string()));
    args.push(dir.join(MANIFEST).display().to_string());
    let uploaded = gh(&args.iter().map(String::as_str).collect::<Vec<_>>(), UPLOAD);
    let _ = fs::remove_dir_all(&dir);
    uploaded?;
    if let Some(reason) = missing(repo, files)? {
        return Err(Error(format!("올린 파일을 원격에서 확인하지 못했다: {reason}")));
    }
    let url = format!("https://github.com/{repo}/releases/tag/{TAG}");
    Ok(Release { repo: repo.to_string(), tag: TAG.to_string(), url, files: files.to_vec() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_remotes_give_a_slug_and_other_hosts_do_not() {
        for url in [
            "https://github.com/acme/demo.git",
            "https://github.com/acme/demo",
            "git@github.com:acme/demo.git",
            "ssh://git@github.com/acme/demo.git\n",
        ] {
            assert_eq!(github_slug(url).as_deref(), Some("acme/demo"), "{url}");
        }
        for url in [
            "https://gitlab.com/acme/demo.git",
            "/tmp/remote.git",
            "https://github.com/acme",
            "https://github.com/a/b/c",
        ] {
            assert_eq!(github_slug(url), None, "{url}");
        }
    }

    #[test]
    fn asset_names_are_ascii_and_keep_a_plain_extension() {
        let sha = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        assert_eq!(asset_name(0, "submission/최종 영상_홍길동.MP4", sha), "01-0123456789ab.mp4");
        assert_eq!(asset_name(10, "submission/서명본", sha), "11-0123456789ab.bin");
        assert_eq!(asset_name(1, "a/b.tar.한글", sha), "02-0123456789ab.bin");
    }
}
