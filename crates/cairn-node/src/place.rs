//! The place backups go to: this computer, a folder, S3, SFTP or WebDAV.

use cairn_core::refusal::{Reason, Refusal};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;

/// Where backups are sent, with what reaches it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Place {
    /// Only the board's folder on this computer.
    Here,
    /// A folder: an external disk, a NAS mounted, iCloud Drive.
    Folder(PathBuf),
    /// A storage compatible with S3, path style.
    S3 {
        endpoint: String,
        bucket: String,
        prefix: String,
        region: String,
        key: String,
        secret: String,
    },
    /// A WebDAV folder.
    Dav {
        url: String,
        user: String,
        password: String,
    },
    /// An SFTP folder, through the system's `sftp`.
    Sftp {
        host: String,
        path: String,
        program: String,
        scratch: PathBuf,
    },
}

fn out(to: &str, e: impl std::fmt::Display) -> Refusal {
    Refusal::new(Reason::PlaceUnreachable, format!("{to}: {e}"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn sha(bytes: &[u8]) -> Vec<u8> {
    Sha256::digest(bytes).to_vec()
}

fn hmac(key: &[u8], said: &[u8]) -> Vec<u8> {
    let mut k = [0u8; 64];
    match key.len() > 64 {
        true => k[..32].copy_from_slice(&sha(key)),
        false => k[..key.len()].copy_from_slice(key),
    }
    let pad = |p: u8| k.iter().map(|b| b ^ p).collect::<Vec<u8>>();
    let inner = sha(&[pad(0x36), said.to_vec()].concat());
    sha(&[pad(0x5c), inner].concat())
}

fn encoded(s: &str, slash: bool) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            b'/' if slash => "/".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// The signed headers and the signature of an S3 request, AWS Signature Version 4.
#[allow(clippy::too_many_arguments)]
fn signed(
    secret: &str,
    region: &str,
    at: &str,
    method: &str,
    path: &str,
    query: &str,
    headers: &[(&str, &str)],
    payload: &str,
) -> (String, String) {
    let names: Vec<&str> = headers.iter().map(|(n, _)| *n).collect();
    let lines: String = headers.iter().map(|(n, v)| format!("{n}:{v}\n")).collect();
    let names = names.join(";");
    let request = format!("{method}\n{path}\n{query}\n{lines}\n{names}\n{payload}");
    let day = &at[..8];
    let scope = format!("{day}/{region}/s3/aws4_request");
    let to_sign = format!(
        "AWS4-HMAC-SHA256\n{at}\n{scope}\n{}",
        hex(&sha(request.as_bytes()))
    );
    let mut key = hmac(format!("AWS4{secret}").as_bytes(), day.as_bytes());
    for part in [region, "s3", "aws4_request"] {
        key = hmac(&key, part.as_bytes());
    }
    (names, hex(&hmac(&key, to_sign.as_bytes())))
}

fn now() -> String {
    jiff::Timestamp::now()
        .strftime("%Y%m%dT%H%M%SZ")
        .to_string()
}

fn agent() -> ureq::Agent {
    let config = ureq::Agent::config_builder()
        .allow_non_standard_methods(true)
        .timeout_global(Some(std::time::Duration::from_secs(60)))
        .build();
    ureq::Agent::new_with_config(config)
}

fn sent(to: &str, req: ureq::http::request::Builder, body: &[u8]) -> Result<Vec<u8>, Refusal> {
    let req = req.body(body.to_vec()).map_err(|e| out(to, e))?;
    let mut answered = agent().run(req).map_err(|e| out(to, e))?;
    answered
        .body_mut()
        .with_config()
        .limit(1024 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| out(to, e))
}

/// Every text after an opening `<tag>`, a namespace prefix allowed.
fn between(xml: &str, tag: &str) -> Vec<String> {
    xml.split('<')
        .filter_map(|seg| {
            let (name, text) = seg.split_once('>')?;
            let name = name.split(' ').next()?;
            (name == tag || name.ends_with(&format!(":{tag}"))).then(|| text.to_string())
        })
        .collect()
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(match i <= c.len() {
                true => ABC[(n >> (18 - 6 * i) & 63) as usize] as char,
                false => '=',
            });
        }
    }
    out
}

/// The batch `sftp` reads for one act on a file of the folder.
fn batch(path: &str, act: &str, name: &str, local: &str) -> String {
    match act {
        "put" => format!("-mkdir \"{path}\"\nput \"{local}\" \"{path}/{name}\"\n"),
        "get" => format!("get \"{path}/{name}\" \"{local}\"\n"),
        "rm" => format!("rm \"{path}/{name}\"\n"),
        _ => format!("ls -1 \"{path}\"\n"),
    }
}

impl Place {
    /// The place `backup.to` names, with the key and the secret that reach it.
    pub(crate) fn of(to: &str, key: &str, secret: &str) -> Result<Place, Refusal> {
        let wrong = || Refusal::new(Reason::ConfigBackup, to.to_string());
        let kind = cairn_core::model::backup::place(to).ok_or_else(wrong)?;
        let (_, rest) = to.split_once("://").unwrap_or(("", to));
        Ok(match kind {
            "here" => Place::Here,
            "folder" => Place::Folder(PathBuf::from(to)),
            "s3" => {
                let mut parts = rest.split('/').filter(|p| !p.is_empty());
                let host = parts.next().ok_or_else(wrong)?;
                let bucket = parts.next().ok_or_else(wrong)?;
                let labels: Vec<&str> = host.split('.').collect();
                let region = match labels[..] {
                    ["s3", r, _, ..] if labels.len() > 3 => r,
                    _ => "us-east-1",
                };
                Place::S3 {
                    endpoint: format!("https://{host}"),
                    bucket: bucket.to_string(),
                    prefix: parts.collect::<Vec<_>>().join("/"),
                    region: region.to_string(),
                    key: key.to_string(),
                    secret: secret.to_string(),
                }
            }
            "sftp" => {
                let (host, path) = rest.split_once('/').ok_or_else(wrong)?;
                Place::Sftp {
                    host: host.to_string(),
                    path: format!("/{}", path.trim_end_matches('/')),
                    program: "sftp".to_string(),
                    scratch: PathBuf::new(),
                }
            }
            _ => Place::Dav {
                url: to.trim_end_matches('/').to_string(),
                user: key.to_string(),
                password: secret.to_string(),
            },
        })
    }

    fn s3(&self, method: &str, name: Option<&str>, body: &[u8]) -> Result<Vec<u8>, Refusal> {
        let Place::S3 {
            endpoint,
            bucket,
            prefix,
            region,
            key,
            secret,
        } = self
        else {
            return Ok(vec![]);
        };
        let host = endpoint
            .split_once("://")
            .map_or(endpoint.as_str(), |(_, h)| h);
        let folder = match prefix.is_empty() {
            true => String::new(),
            false => format!("{prefix}/"),
        };
        let (path, query) = match name {
            Some(n) => (
                encoded(&format!("/{bucket}/{folder}{n}"), true),
                String::new(),
            ),
            None => (
                encoded(&format!("/{bucket}"), true),
                format!("list-type=2&prefix={}", encoded(&folder, false)),
            ),
        };
        let at = now();
        let payload = hex(&sha(body));
        let headers = [
            ("host", host),
            ("x-amz-content-sha256", payload.as_str()),
            ("x-amz-date", at.as_str()),
        ];
        let (names, signature) = signed(
            secret, region, &at, method, &path, &query, &headers, &payload,
        );
        let credential = format!("{key}/{}/{region}/s3/aws4_request", &at[..8]);
        let auth = format!(
            "AWS4-HMAC-SHA256 Credential={credential}, SignedHeaders={names}, Signature={signature}"
        );
        let url = match query.is_empty() {
            true => format!("{endpoint}{path}"),
            false => format!("{endpoint}{path}?{query}"),
        };
        let req = ureq::http::Request::builder()
            .method(method)
            .uri(&url)
            .header("x-amz-content-sha256", &payload)
            .header("x-amz-date", &at)
            .header("authorization", auth);
        sent(&url, req, body)
    }

    fn dav(&self, method: &str, name: &str, body: &[u8]) -> Result<Vec<u8>, Refusal> {
        let Place::Dav {
            url,
            user,
            password,
        } = self
        else {
            return Ok(vec![]);
        };
        let at = match name {
            "" => format!("{url}/"),
            n => format!("{url}/{n}"),
        };
        let req = ureq::http::Request::builder()
            .method(method)
            .uri(&at)
            .header("depth", "1")
            .header(
                "authorization",
                format!("Basic {}", base64(format!("{user}:{password}").as_bytes())),
            );
        sent(&at, req, body)
    }

    fn sftp(&self, act: &str, name: &str, local: &str) -> Result<String, Refusal> {
        let Place::Sftp {
            host,
            path,
            program,
            ..
        } = self
        else {
            return Ok(String::new());
        };
        use std::io::Write;
        let to = format!("sftp://{host}{path}");
        let mut run = std::process::Command::new(program)
            .args([
                "-q",
                "-o",
                "BatchMode=yes",
                "-b",
                "-",
                &format!("sftp://{host}"),
            ])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| out(&to, e))?;
        if let Some(mut i) = run.stdin.take() {
            i.write_all(batch(path, act, name, local).as_bytes())
                .map_err(|e| out(&to, e))?;
        }
        let done = run.wait_with_output().map_err(|e| out(&to, e))?;
        if !done.status.success() {
            return Err(out(&to, String::from_utf8_lossy(&done.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    }

    /// The same place, its files passing through this folder on their way.
    pub(crate) fn within(self, folder: &std::path::Path) -> Place {
        match self {
            Place::Sftp {
                host,
                path,
                program,
                ..
            } => Place::Sftp {
                host,
                path,
                program,
                scratch: folder.to_path_buf(),
            },
            other => other,
        }
    }

    fn scratch(&self, name: &str) -> PathBuf {
        let folder = match self {
            Place::Sftp { scratch, .. } => scratch.clone(),
            _ => PathBuf::new(),
        };
        let _ = fs::create_dir_all(&folder);
        folder.join(format!("{name}.{:x}.new", crate::store::random()))
    }

    /// Writes a file there.
    pub(crate) fn put(&self, name: &str, bytes: &[u8]) -> Result<(), Refusal> {
        match self {
            Place::Here => Ok(()),
            Place::Folder(f) => {
                let to = |e| out(&f.display().to_string(), e);
                fs::create_dir_all(f).map_err(to)?;
                crate::store::write(&f.join(name), bytes)
            }
            Place::S3 { .. } => self.s3("PUT", Some(name), bytes).map(drop),
            Place::Dav { .. } => {
                let _ = self.dav("MKCOL", "", &[]);
                self.dav("PUT", name, bytes).map(drop)
            }
            Place::Sftp { .. } => {
                let tmp = self.scratch(name);
                fs::write(&tmp, bytes).map_err(|e| out(&tmp.display().to_string(), e))?;
                let done = self.sftp("put", name, &tmp.display().to_string());
                let _ = fs::remove_file(&tmp);
                done.map(drop)
            }
        }
    }

    /// Reads a file from there.
    pub(crate) fn get(&self, name: &str) -> Result<Vec<u8>, Refusal> {
        match self {
            Place::Here => Err(out(name, "not there")),
            Place::Folder(f) => {
                fs::read(f.join(name)).map_err(|e| out(&f.join(name).display().to_string(), e))
            }
            Place::S3 { .. } => self.s3("GET", Some(name), &[]),
            Place::Dav { .. } => self.dav("GET", name, &[]),
            Place::Sftp { .. } => {
                let tmp = self.scratch(name);
                self.sftp("get", name, &tmp.display().to_string())?;
                let got = fs::read(&tmp).map_err(|e| out(&tmp.display().to_string(), e));
                let _ = fs::remove_file(&tmp);
                got
            }
        }
    }

    /// The names of the files there.
    pub(crate) fn list(&self) -> Result<Vec<String>, Refusal> {
        let mut names: Vec<String> = match self {
            Place::Here => vec![],
            Place::Folder(f) if !f.exists() => vec![],
            Place::Folder(f) => fs::read_dir(f)
                .map_err(|e| out(&f.display().to_string(), e))?
                .flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect(),
            Place::S3 { .. } => {
                let said = String::from_utf8_lossy(&self.s3("GET", None, &[])?).into_owned();
                between(&said, "Key")
            }
            Place::Dav { .. } => {
                let said = String::from_utf8_lossy(&self.dav("PROPFIND", "", &[])?).into_owned();
                between(&said, "href")
            }
            Place::Sftp { .. } => self.sftp("ls", "", "")?.lines().map(String::from).collect(),
        };
        for n in &mut names {
            *n = n
                .trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_string();
        }
        names.retain(|n| n.ends_with(".cairn"));
        names.sort();
        Ok(names)
    }

    /// Removes a file there.
    pub(crate) fn delete(&self, name: &str) -> Result<(), Refusal> {
        match self {
            Place::Here => Ok(()),
            Place::Folder(f) => fs::remove_file(f.join(name))
                .map_err(|e| out(&f.join(name).display().to_string(), e)),
            Place::S3 { .. } => self.s3("DELETE", Some(name), &[]).map(drop),
            Place::Dav { .. } => self.dav("DELETE", name, &[]).map(drop),
            Place::Sftp { .. } => self.sftp("rm", name, "").map(drop),
        }
    }

    /// Writes a file there, reads it back and removes it.
    pub(crate) fn try_it(&self) -> Result<(), Refusal> {
        let name = "try.cairn";
        self.put(name, b"cairn")?;
        let back = self.get(name)?;
        self.delete(name)?;
        match back == b"cairn" {
            true => Ok(()),
            false => Err(out(name, "read back other bytes")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::sync::{Arc, Mutex};

    #[test]
    fn an_s3_request_is_signed_as_the_aws_example() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        let (names, signature) = signed(
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "us-east-1",
            "20130524T000000Z",
            "GET",
            "/test.txt",
            "",
            &[
                ("host", "examplebucket.s3.amazonaws.com"),
                ("range", "bytes=0-9"),
                ("x-amz-content-sha256", empty),
                ("x-amz-date", "20130524T000000Z"),
            ],
            empty,
        );
        assert_eq!(names, "host;range;x-amz-content-sha256;x-amz-date");
        assert_eq!(
            signature,
            "f0e8bdb87c964420e857bd35b5d6ed310bd44f0170aba48dd91039c6036bdb41"
        );
    }

    #[test]
    fn a_place_is_read_from_its_url() {
        let s3 = Place::of(
            "s3://s3.eu-central-003.backblazeb2.com/backups/cairn",
            "k",
            "s",
        )
        .unwrap();
        assert_eq!(
            s3,
            Place::S3 {
                endpoint: "https://s3.eu-central-003.backblazeb2.com".into(),
                bucket: "backups".into(),
                prefix: "cairn".into(),
                region: "eu-central-003".into(),
                key: "k".into(),
                secret: "s".into(),
            }
        );
        let sftp = Place::of("sftp://ana@nas.local/backups/cairn/", "", "").unwrap();
        assert_eq!(
            sftp,
            Place::Sftp {
                host: "ana@nas.local".into(),
                path: "/backups/cairn".into(),
                program: "sftp".into(),
                scratch: PathBuf::new(),
            }
        );
        assert_eq!(
            batch("/b c", "put", "1.cairn", "/a b/x"),
            "-mkdir \"/b c\"\nput \"/a b/x\" \"/b c/1.cairn\"\n"
        );
        assert_eq!(
            Place::of("ftp://x/y", "", "").unwrap_err().reason,
            Reason::ConfigBackup
        );
        assert_eq!(base64(b"ana:pass"), "YW5hOnBhc3M=");
        assert_eq!(base64(b"ab"), "YWI=");
    }

    /// A server that keeps what it is sent, as S3 and WebDAV answer.
    fn server() -> String {
        let held: Arc<Mutex<BTreeMap<String, Vec<u8>>>> = Arc::default();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let at = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut r = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                r.read_line(&mut first).unwrap();
                let (mut length, mut signed) = (0, false);
                loop {
                    let mut l = String::new();
                    r.read_line(&mut l).unwrap();
                    let l = l.trim().to_lowercase();
                    if l.is_empty() {
                        break;
                    }
                    if let Some(v) = l.strip_prefix("content-length:") {
                        length = v.trim().parse().unwrap();
                    }
                    signed |= l.starts_with("authorization:");
                }
                let mut body = vec![0; length];
                r.read_exact(&mut body).unwrap();
                let parts: Vec<&str> = first.split(' ').collect();
                let (method, target) = (parts[0], parts[1]);
                let (path, query) = target.split_once('?').unwrap_or((target, ""));
                let mut k = held.lock().unwrap();
                let (code, said) = match (method, signed) {
                    (_, false) => (401, vec![]),
                    ("PUT", _) => {
                        k.insert(path.to_string(), body);
                        (201, vec![])
                    }
                    ("MKCOL", _) => (201, vec![]),
                    ("DELETE", _) => (if k.remove(path).is_some() { 204 } else { 404 }, vec![]),
                    ("PROPFIND", _) => {
                        let hrefs: String = k
                            .keys()
                            .filter(|p| p.starts_with(path))
                            .map(|p| format!("<d:response><d:href>{p}</d:href></d:response>"))
                            .collect();
                        (207, format!("<d:multistatus xmlns:d=\"DAV:\"><d:response><d:href>{path}</d:href></d:response>{hrefs}</d:multistatus>").into_bytes())
                    }
                    ("GET", _) if query.starts_with("list-type=2") => {
                        let keys: String = k
                            .keys()
                            .filter(|p| p.starts_with(path))
                            .map(|p| {
                                format!("<Contents><Key>{}</Key></Contents>", &p[path.len() + 1..])
                            })
                            .collect();
                        (
                            200,
                            format!("<ListBucketResult>{keys}</ListBucketResult>").into_bytes(),
                        )
                    }
                    _ => match k.get(path) {
                        Some(b) => (200, b.clone()),
                        None => (404, vec![]),
                    },
                };
                let mut w = stream;
                let head = format!(
                    "HTTP/1.1 {code} X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                    said.len()
                );
                w.write_all(head.as_bytes()).unwrap();
                w.write_all(&said).unwrap();
            }
        });
        at
    }

    fn round_trip(p: &Place) {
        p.put("1.cairn", b"first").unwrap();
        p.put("2.cairn", b"second").unwrap();
        assert_eq!(p.list().unwrap(), ["1.cairn", "2.cairn"]);
        assert_eq!(p.get("2.cairn").unwrap(), b"second");
        p.delete("1.cairn").unwrap();
        assert_eq!(p.list().unwrap(), ["2.cairn"]);
        p.try_it().unwrap();
        assert_eq!(p.list().unwrap(), ["2.cairn"]);
    }

    #[test]
    fn a_folder_an_s3_storage_and_a_webdav_folder_keep_what_is_sent() {
        let kept = tempfile::tempdir().unwrap();
        round_trip(&Place::Folder(kept.path().join("backups")));
        let at = server();
        round_trip(&Place::S3 {
            endpoint: at.clone(),
            bucket: "backups".into(),
            prefix: "cairn".into(),
            region: "us-east-1".into(),
            key: "k".into(),
            secret: "s".into(),
        });
        round_trip(&Place::Dav {
            url: format!("{at}/dav/cairn"),
            user: "ana".into(),
            password: "p".into(),
        });
        let gone = Place::Dav {
            url: "http://127.0.0.1:9/dav".into(),
            user: String::new(),
            password: String::new(),
        };
        assert_eq!(gone.try_it().unwrap_err().reason, Reason::PlaceUnreachable);
    }
}
