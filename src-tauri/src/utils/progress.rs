//! The real progress of a job, read from what its programs print:
//!   - apt says it by itself (APT::Status-Fd, turned on in privilege/mod.rs),
//!     in every language: "dlstatus:" while it downloads, "pmstatus:" while
//!     dpkg works;
//!   - flatpak ends its lines with it ("Installing 2/5… ███ 45%  1.2 MB/s");
//!   - soplos_fetch (utils/mod.rs) prints FETCH_MARKER for direct downloads.
//! Anything else gives no percentage, and the bar only shows that the job is
//! still running instead of pretending to know.

use std::time::{Duration, Instant};

pub const FETCH_MARKER: &str = "__SOPLOS_PROGRESS__ ";

// A step that ended leaves its 100 % for this long. After that the job is busy
// with something that gives no percentage (compiling, unpacking).
const FINISHED_FOR: Duration = Duration::from_secs(2);
// The same without a new percentage: apt ends before 100 and says nothing while
// a package builds its module.
const SILENT_FOR: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, PartialEq)]
enum Source {
    AptDownload,
    AptInstall,
    Flatpak,
    Fetch,
}

/// What to do with a line in the terminal of the window.
#[derive(Debug, PartialEq)]
pub enum Line {
    /// Show it.
    Text,
    /// Only a status for this program: show just the text before it, if any.
    Status(String),
    /// A progress line: show it in place of the previous one.
    Bar { replaces: bool },
}

#[derive(Clone, Default)]
pub struct Progress {
    last: Option<(Source, f32, Instant)>,
    downloaded: bool,
    after_bar: bool,
}

impl Progress {
    /// Reads one line of the output of the job.
    pub fn read(&mut self, line: &str) -> Line {
        if let Some(rest) = line.strip_prefix(FETCH_MARKER) {
            if let Some(percent) = number(rest) {
                self.downloaded = false;
                self.set(Source::Fetch, percent);
            }
            return Line::Status(String::new());
        }
        if let Some((at, source, percent)) = apt_status(line) {
            // The download is the first half and dpkg the second. Without a
            // download (removing, a local file) dpkg is the whole bar.
            let percent = match source {
                Source::AptDownload => {
                    self.downloaded = true;
                    percent / 2.0
                }
                _ if self.downloaded => 50.0 + percent / 2.0,
                _ => percent,
            };
            self.set(source, percent);
            return Line::Status(line[..at].trim_end().to_string());
        }
        // apt repeats here an error that dpkg has already printed.
        if let Some(at) = line.find("pmerror:") {
            return Line::Status(line[..at].trim_end().to_string());
        }
        if let Some(percent) = flatpak_percent(line) {
            self.set(Source::Flatpak, percent);
            let replaces = self.after_bar;
            self.after_bar = true;
            return Line::Bar { replaces };
        }
        self.after_bar = false;
        Line::Text
    }

    /// From 0 to 1, or None when nothing says how far the job is.
    pub fn fraction(&self, now: Instant) -> Option<f32> {
        let (_, percent, at) = self.last?;
        let limit = if percent >= 99.0 { FINISHED_FOR } else { SILENT_FOR };
        if now.duration_since(at) > limit {
            return None;
        }
        Some(percent / 100.0)
    }

    fn set(&mut self, source: Source, percent: f32) {
        let mut percent = percent.clamp(0.0, 100.0);
        if let Some((before, value, _)) = self.last {
            if before == Source::AptInstall && source == Source::AptInstall && percent + 20.0 < value {
                // Another apt command that did not need to download.
                self.downloaded = false;
            } else if before == source && percent < value && percent + 20.0 >= value {
                // The same step: apt finds more to download, the bar stays.
                percent = value;
            }
        }
        self.last = Some((source, percent, Instant::now()));
    }
}

fn number(text: &str) -> Option<f32> {
    text.trim().replace(',', ".").parse::<f32>().ok().filter(|n| n.is_finite())
}

// "dlstatus:3:45.2:Retrieving file 3 of 7" or "pmstatus:mpv:60.5:Unpacking mpv".
// dpkg may have left a line without its end just before it.
fn apt_status(line: &str) -> Option<(usize, Source, f32)> {
    for (name, source) in [("dlstatus:", Source::AptDownload), ("pmstatus:", Source::AptInstall)] {
        if let Some(at) = line.find(name) {
            let mut fields = line[at + name.len()..].splitn(3, ':');
            let _what = fields.next()?;
            if let Some(percent) = fields.next().and_then(number) {
                return Some((at, source, percent));
            }
        }
    }
    None
}

// The percentage closes the line, alone or with the speed after it. "2/5" are
// the pieces of the same job, so each one only fills its part of the bar.
fn flatpak_percent(line: &str) -> Option<f32> {
    let (before, after) = line.rsplit_once('%')?;
    let after = after.trim();
    if !(after.is_empty() || after.contains("/s")) || before.starts_with('(') {
        return None;
    }
    let digits = before.len() - before.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let (text, percent) = before.split_at(before.len() - digits);
    let percent = number(percent)?;
    let end = text.find('…').or_else(|| text.find("..."))?;
    let pieces = text[..end].split_whitespace().find_map(|word| {
        let (i, n) = word.split_once('/')?;
        Some((i.parse::<f32>().ok()?, n.parse::<f32>().ok()?))
    });
    match pieces {
        Some((i, n)) if i >= 1.0 && n >= i => Some(((i - 1.0) * 100.0 + percent) / n),
        _ => Some(percent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(lines: &[&str]) -> Option<f32> {
        let mut progress = Progress::default();
        for line in lines {
            progress.read(line);
        }
        progress.fraction(Instant::now()).map(|f| (f * 100.0).round())
    }

    #[test]
    fn apt_downloads_first_and_installs_after() {
        assert_eq!(after(&["dlstatus:1:40.5:Retrieving file 1 of 7"]), Some(20.0));
        assert_eq!(after(&["dlstatus:7:100:x", "pmstatus:mpv:0:x"]), Some(50.0));
        assert_eq!(after(&["dlstatus:7:100:x", "pmstatus:mpv:50.0000:Unpacking mpv (amd64)"]), Some(75.0));
    }

    #[test]
    fn removing_fills_the_whole_bar() {
        assert_eq!(after(&["pmstatus:mpv:50.0:Removing mpv"]), Some(50.0));
        // Also after another apt command that did download.
        let lines = ["dlstatus:1:100:x", "pmstatus:a:92:x", "pmstatus:b:0:x", "pmstatus:b:10:x"];
        assert_eq!(after(&lines), Some(10.0));
    }

    #[test]
    fn a_small_step_back_is_ignored_and_a_new_command_starts_again() {
        assert_eq!(after(&["dlstatus:1:40:x", "dlstatus:2:30:x"]), Some(20.0));
        assert_eq!(after(&["dlstatus:1:100:x", "dlstatus:1:2:x"]), Some(1.0));
        assert_eq!(after(&["pmstatus:a:100:x", "pmstatus:b:10:x"]), Some(10.0));
    }

    #[test]
    fn apt_status_is_not_shown_but_the_text_before_it_is() {
        let mut progress = Progress::default();
        assert_eq!(progress.read("pmstatus:mpv:50.0:x"), Line::Status(String::new()));
        assert_eq!(progress.read("Configurando mpv ...pmstatus:mpv:60.0:x"), Line::Status("Configurando mpv ...".into()));
        assert_eq!(progress.read("Configurando mpv (0.42.0-3) ..."), Line::Text);
        assert_eq!(progress.read("pmerror:/tmp/x.deb:7.6:cannot open"), Line::Status(String::new()));
    }

    #[test]
    fn flatpak_lines() {
        assert_eq!(after(&["Instalando…                         0%  0 bytes/s"]), Some(0.0));
        assert_eq!(after(&["Instalando… ████████████████████ 100%"]), Some(100.0));
        assert_eq!(after(&["Installing 2/4… ██████████           50%  1.2 MB/s  00:12"]), Some(38.0));
        let mut progress = Progress::default();
        assert_eq!(progress.read("Installing… 1%"), Line::Bar { replaces: false });
        assert_eq!(progress.read("Installing… 9%"), Line::Bar { replaces: true });
        assert_eq!(progress.read("Installation complete."), Line::Text);
    }

    #[test]
    fn other_percentages_are_only_text() {
        assert_eq!(after(&["CPU usage: 12%", "(Leyendo la base de datos ... 45%", "100% free software"]), None);
    }

    #[test]
    fn a_finished_step_does_not_stay_full() {
        let mut progress = Progress::default();
        progress.read("__SOPLOS_PROGRESS__ 100");
        assert_eq!(progress.fraction(Instant::now()), Some(1.0));
        assert_eq!(progress.fraction(Instant::now() + Duration::from_secs(3)), None);
        progress.read("pmstatus:mpv:80:Installed mpv");
        assert_eq!(progress.fraction(Instant::now() + Duration::from_secs(5)), Some(0.8));
        assert_eq!(progress.fraction(Instant::now() + Duration::from_secs(11)), None);
    }
}
