//! When a backup is made by itself, and which automatic backups are removed.

use crate::input::day;

/// A period in ms: `30d`, `1w`, or a duration such as `6h`; `off` is none.
pub fn period(said: &str) -> Option<u64> {
    let days = |n: &str, by: u64| n.parse::<u64>().ok().map(|n| n * by * 86_400_000);
    match said {
        "off" => Some(0),
        _ if said.ends_with('d') => days(&said[..said.len() - 1], 1),
        _ if said.ends_with('w') => days(&said[..said.len() - 1], 7),
        _ => day::seconds(said).ok().map(|s| s * 1000),
    }
}

/// The kind of place backups go to: `here`, `folder`, `s3`, `sftp` or `webdav`; none for a place cairn cannot reach.
pub fn place(to: &str) -> Option<&'static str> {
    let deep =
        |rest: &str, parts: usize| rest.split('/').filter(|p| !p.is_empty()).count() >= parts;
    let drive = to.as_bytes().get(1..3) == Some(b":\\".as_slice());
    match to {
        "" => Some("here"),
        _ if to.starts_with('/') || drive => Some("folder"),
        _ => match to.split_once("://") {
            Some(("s3", rest)) if deep(rest, 2) => Some("s3"),
            Some(("sftp", rest)) if deep(rest, 2) => Some("sftp"),
            Some(("https", rest)) if deep(rest, 1) => Some("webdav"),
            _ => None,
        },
    }
}

/// Whether a backup is due: `every` has passed since the last one, never when it is `off`.
pub fn due(every: &str, last_ms: Option<u64>, now_ms: u64) -> bool {
    match (period(every), last_ms) {
        (None | Some(0), _) => false,
        (Some(_), None) => true,
        (Some(e), Some(l)) => now_ms.saturating_sub(l) >= e,
    }
}

/// The automatic backups, as (number, made in ms), to remove: past the newest `kept`, and older than `age`.
pub fn removed(made: &[(u64, u64)], now_ms: u64, kept: &str, age: &str) -> Vec<u64> {
    let kept = kept.parse::<usize>().unwrap_or(usize::MAX);
    let age = period(age).unwrap_or(u64::MAX);
    let mut by_age: Vec<&(u64, u64)> = made.iter().collect();
    by_age.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    let mut out: Vec<u64> = by_age
        .into_iter()
        .skip(kept)
        .filter(|(_, at)| now_ms.saturating_sub(*at) > age)
        .map(|(n, _)| *n)
        .collect();
    out.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_place_is_this_computer_a_folder_or_a_url_of_a_known_kind() {
        let cases = [
            ("", Some("here")),
            ("/Volumes/Backup/cairn", Some("folder")),
            ("D:\\backups", Some("folder")),
            (
                "s3://s3.eu-central-003.backblazeb2.com/backups/cairn",
                Some("s3"),
            ),
            ("sftp://ana@nas.local/backups", Some("sftp")),
            (
                "https://cloud.example.org/remote.php/dav/files/ana/cairn",
                Some("webdav"),
            ),
            ("s3://s3.example.org", None),
            ("sftp://nas.local", None),
            ("ftp://nas.local/backups", None),
            ("backups", None),
        ];
        for (to, want) in cases {
            assert_eq!(place(to), want, "{to}");
        }
    }

    use super::*;

    const DAY: u64 = 86_400_000;

    #[test]
    fn a_backup_is_due_once_its_period_has_passed() {
        let cases = [
            ("1d", None, 0, true),
            ("1d", Some(0), DAY - 1, false),
            ("1d", Some(0), DAY, true),
            ("6h", Some(0), DAY / 4, true),
            ("off", None, DAY, false),
            ("off", Some(0), 30 * DAY, false),
            ("1w", Some(0), 7 * DAY, true),
        ];
        for (every, last, now, want) in cases {
            assert_eq!(due(every, last, now), want, "{every} {last:?} {now}");
        }
    }

    #[test]
    fn an_automatic_backup_goes_when_past_the_newest_kept_and_older_than_the_age() {
        let now = 100 * DAY;
        let made: Vec<(u64, u64)> = (1..=20).map(|n| (n, now - (21 - n) * 2 * DAY)).collect();
        assert_eq!(removed(&made, now, "14", "30d"), vec![1, 2, 3, 4, 5]);
        assert_eq!(removed(&made, now, "3", "30d"), (1..=5).collect::<Vec<_>>());
        assert_eq!(
            removed(&made, now, "14", "10d"),
            (1..=6).collect::<Vec<_>>()
        );
        assert_eq!(removed(&made, now, "30", "1d"), Vec::<u64>::new());
    }
}
