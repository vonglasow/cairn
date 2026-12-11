//! The newest release of cairn, fetched, checked against its sums and put in place of the binary.

use cairn_core::refusal::{Reason, Refusal};
use serde_json::Value as J;
use std::fs;
use std::io::Read;
use std::path::Path;

/// Where the releases of cairn are listed, the newest first.
pub const RELEASES: &str = "https://api.github.com/repos/vonglasow/cairn/releases";

/// What reads the bytes at an address.
pub type Fetch<'f> = &'f dyn Fn(&str) -> Result<Vec<u8>, Refusal>;

/// A release: its tag, and the addresses of its archive and its sums.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    tag: String,
    archive: String,
    sums: String,
}

impl Release {
    /// The version its tag names: `v0.16.0` names 0.16.0.
    pub fn version(&self) -> &str {
        self.tag
            .trim_start_matches("cairn-")
            .trim_start_matches('v')
    }
}

/// The binary's file name on this system.
pub fn binary(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// The archive a release holds for this system.
pub fn asset() -> String {
    format!(
        "cairn-{}-{}.tar.gz",
        std::env::consts::OS,
        std::env::consts::ARCH
    )
}

/// The bytes at an address, over HTTPS.
pub fn fetch(url: &str) -> Result<Vec<u8>, Refusal> {
    let out = |e: ureq::Error| Refusal::new(Reason::ReleasesOutOfReach, format!("{url}: {e}"));
    ureq::get(url)
        .header("User-Agent", "cairn")
        .call()
        .map_err(out)?
        .body_mut()
        .with_config()
        .limit(256 * 1024 * 1024)
        .read_to_vec()
        .map_err(out)
}

/// The newest release that holds this archive.
pub fn newest(fetch: Fetch, asset: &str) -> Result<Release, Refusal> {
    let said = fetch(RELEASES)?;
    let releases: J = serde_json::from_slice(&said)
        .map_err(|e| Refusal::new(Reason::ReleasesOutOfReach, format!("{RELEASES}: {e}")))?;
    let url = |r: &J, name: &str| {
        r["assets"].as_array()?.iter().find(|a| a["name"] == name)?["browser_download_url"]
            .as_str()
            .map(String::from)
    };
    releases
        .as_array()
        .into_iter()
        .flatten()
        .find_map(|r| {
            Some(Release {
                tag: r["tag_name"].as_str()?.to_string(),
                archive: url(r, asset)?,
                sums: url(r, "SHA256SUMS")?,
            })
        })
        .ok_or_else(|| Refusal::new(Reason::NoBinaryHere, asset))
}

fn unpacked(archive: &[u8], name: &str) -> Result<Vec<u8>, Refusal> {
    let broken = |e: std::io::Error| Refusal::new(Reason::NoBinaryHere, format!("{name}: {e}"));
    let mut files = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for file in files.entries().map_err(broken)? {
        let mut file = file.map_err(broken)?;
        if file
            .path()
            .map_err(broken)?
            .file_name()
            .is_some_and(|n| n == name)
        {
            let mut held = vec![];
            file.read_to_end(&mut held).map_err(broken)?;
            return Ok(held);
        }
    }
    Err(Refusal::new(Reason::NoBinaryHere, name))
}

fn put(dir: &Path, name: &str, held: &[u8]) -> std::io::Result<()> {
    let to = dir.join(name);
    let new = dir.join(format!(".{name}.new"));
    let old = dir.join(format!(".{name}.old"));
    fs::write(&new, held)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new, fs::Permissions::from_mode(0o755))?;
    }
    if to.exists() {
        fs::rename(&to, &old)?;
    }
    fs::rename(&new, &to)?;
    let _ = fs::remove_file(&old);
    Ok(())
}

/// Fetches a release's archive, checks it against its sums, and puts cairn in
/// the folder; nothing is replaced when a check fails.
pub fn install(fetch: Fetch, r: &Release, asset: &str, dir: &Path) -> Result<(), Refusal> {
    let not_writable =
        |e: std::io::Error| Refusal::new(Reason::NotWritable, format!("{}: {e}", dir.display()));
    let tried = dir.join(".cairn.try");
    fs::write(&tried, "").map_err(not_writable)?;
    let _ = fs::remove_file(&tried);
    let archive = fetch(&r.archive)?;
    let sums = String::from_utf8_lossy(&fetch(&r.sums)?).into_owned();
    let sum = crate::store::sum(&archive);
    let listed = sums.lines().any(|l| {
        let mut w = l.split_whitespace();
        w.next() == Some(sum.as_str()) && w.next().map(|n| n.trim_start_matches('*')) == Some(asset)
    });
    if !listed {
        return Err(Refusal::new(
            Reason::NotItsSum,
            format!("{} {asset}", r.tag),
        ));
    }
    let name = binary("cairn");
    let held = unpacked(&archive, &name)?;
    put(dir, &name, &held).map_err(not_writable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn archive(cairn: &str) -> Vec<u8> {
        let gz = flate2::write::GzEncoder::new(vec![], flate2::Compression::fast());
        let mut tar = tar::Builder::new(gz);
        let mut h = tar::Header::new_gnu();
        h.set_size(cairn.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(
            &mut h,
            format!("cairn/{}", binary("cairn")),
            cairn.as_bytes(),
        )
        .unwrap();
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn sums(name: &str, of: &[u8]) -> Vec<u8> {
        let sum = crate::store::sum(of);
        format!("{sum}  {name}\n").into_bytes()
    }

    #[test]
    fn the_newest_release_with_this_system_s_archive_replaces_the_binary() {
        let name = asset();
        let good = archive("cairn 2");
        let releases = serde_json::json!([
            {"tag_name": "v0.14.0", "assets": [{"name": "cairn-v0.14.0-x.tar.gz", "browser_download_url": "u:v1"}]},
            {"tag_name": "v0.16.0", "assets": [
                {"name": name, "browser_download_url": "u:archive"},
                {"name": "SHA256SUMS", "browser_download_url": "u:sums"}
            ]}
        ]);
        let mut web: HashMap<&str, Vec<u8>> = HashMap::from([
            (RELEASES, releases.to_string().into_bytes()),
            ("u:archive", good.clone()),
            ("u:sums", sums(&name, &good)),
        ]);
        let dir_kept = tempfile::tempdir().unwrap();
        let dir = dir_kept
            .path()
            .join(format!("cairn-upgrade-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join(binary("cairn")), "cairn 1").unwrap();
        let fetch = |w: &HashMap<&str, Vec<u8>>, u: &str| {
            w.get(u)
                .cloned()
                .ok_or_else(|| Refusal::new(Reason::ReleasesOutOfReach, u))
        };

        let r = newest(&|u| fetch(&web, u), &name).unwrap();
        assert_eq!(r.version(), "0.16.0");
        install(&|u| fetch(&web, u), &r, &name, &dir).unwrap();
        assert_eq!(
            fs::read_to_string(dir.join(binary("cairn"))).unwrap(),
            "cairn 2"
        );
        assert!(!dir.join(binary("cairn-node")).exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("cairn"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o111, 0o111);
        }

        web.insert("u:archive", archive("cairn 3"));
        let e = install(&|u| fetch(&web, u), &r, &name, &dir).unwrap_err();
        assert_eq!(e.reason, Reason::NotItsSum);
        assert_eq!(
            fs::read_to_string(dir.join(binary("cairn"))).unwrap(),
            "cairn 2"
        );
        assert_eq!(
            newest(&|u| fetch(&web, u), "cairn-plan9-mips.tar.gz")
                .unwrap_err()
                .reason,
            Reason::NoBinaryHere
        );
        assert_eq!(
            install(&|u| fetch(&web, u), &r, &name, &dir.join("none"))
                .unwrap_err()
                .reason,
            Reason::NotWritable
        );
        web.clear();
        assert_eq!(
            newest(&|u| fetch(&web, u), &name).unwrap_err().reason,
            Reason::ReleasesOutOfReach
        );
    }
}
