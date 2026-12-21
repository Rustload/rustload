//! Reads release names (`Show.Name.S02E03.1080p.WEB-GRP`, `Some.Movie.2019.MULTI.1080p`) so that a
//! category can recognise series and movies, and sort them into folders media servers understand.

use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use chrono::Datelike;
use regex::Regex;

use super::naming;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Series,
    Movies,
}

impl Kind {
    /// The value stored in `categories.kind`.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "series" => Some(Self::Series),
            "movies" => Some(Self::Movies),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub kind: Kind,
    pub title: String,
    pub year: Option<i32>,
    /// `None` for a movie, and for a pack of several seasons.
    pub season: Option<u32>,
}

const VIDEO: [&str; 12] = ["mkv", "mp4", "avi", "m4v", "mov", "wmv", "ts", "m2ts", "mpg", "mpeg", "webm", "ogm"];

fn re(pattern: &str) -> Regex {
    Regex::new(&format!("(?i){pattern}")).expect("valid built-in expression")
}

/// Tags and site names put before the title.
static PREFIX: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*(?:\[[^\]]*\]\s*|(?:www\.)\S+(?:\s+-+)?\s+)"));
static SEVERAL_SEASONS: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:s\d{1,2} ?(?:-|à|a|to) ?s\d{1,2}|(?:seasons?|saisons?) \d{1,2} ?(?:-|à|a|to|&|et) ?\d{1,2}|complete series|s[ée]rie compl[èe]te)\b",
    )
});
static EPISODE: LazyLock<Regex> = LazyLock::new(|| re(r"\bs(\d{1,2}) ?(?:e|ep) ?\d{1,4}"));
static SEASON: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:season|saison|staffel|temporada) ?(\d{1,2})\b"));
/// `S24` and `32x32` also name phones and icons: only trusted next to a sign of video.
static SHORT_SEASON: LazyLock<Regex> = LazyLock::new(|| re(r"\bs(\d{2})\b"));
static CROSS: LazyLock<Regex> = LazyLock::new(|| re(r"\b(\d{1,2})x\d{2,3}\b"));
static DAILY: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:19|20)\d{2} (?:0\d|1[0-2]) (?:[0-2]\d|3[01])\b"));
/// `[Group] Title - 07 [1080p]`
static FANSUB: LazyLock<Regex> = LazyLock::new(|| re(r" - \d{1,4}(?:v\d)?(?: |$)"));
static VIDEO_TAG: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b(?:2160p|1080[pi]|720p|576p|480p|4k|uhd|hdr|blu ?ray|b[dr]rip|web ?dl|web ?rip|web|hdtv|hdlight|4klight|hdrip|dvd ?rip|dvdr|dvdscr|remux|x26[45]|h ?26[45]|hevc|xvid|divx|av1|truefrench|vostfr|vf[fiq2])\b",
    )
});
/// Tags only a picture has: `FLAC` beside them is the sound of a video.
static PICTURE: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b(?:2160p|1080[pi]|720p|576p|480p|x26[45]|h ?26[45]|hevc|xvid|divx|av1)\b"));
static AUDIO: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:flac|mp3|320 ?kbps)\b"));
static NOT_VIDEO: LazyLock<Regex> =
    LazyLock::new(|| re(r"\b(?:epub|pdf|cb[rz]|fitgirl|x64|x86|amd64|arm64|linux|windows|macos)\b"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:19|20)\d{2}\b"));
static BRACKETED_YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"\((?:19|20)\d{2}\)"));
static SEASON_DIR: LazyLock<Regex> =
    LazyLock::new(|| re(r"^(?:season|saison|staffel|temporada|series|s)[ ._-]*0*(\d{1,2})$"));

/// What `name` (a file, package or release name) says about its content, `None` when it is neither
/// a series nor a movie for sure.
pub fn parse(name: &str) -> Option<Release> {
    let extension = naming::extension(name);
    let is_video = extension.as_deref().is_some_and(|e| VIDEO.contains(&e.to_ascii_lowercase().as_str()));
    let stem = match &extension {
        Some(e) if is_video || matches!(e.as_str(), "rar" | "zip" | "7z" | "nfo" | "srt") => {
            &name[..name.len() - e.len() - 1]
        }
        _ => name,
    };
    let bare = PREFIX.replace(stem, "");
    let grouped = bare.len() != stem.len();
    let text = bare.replace(['.', '_', '+'], " ").split_whitespace().collect::<Vec<_>>().join(" ");

    let series = |at: usize, season: Option<u32>| {
        let (title, year) = split_year(&text[..at]);
        (!title.is_empty()).then_some(Release { kind: Kind::Series, title, year, season })
    };
    if let Some(found) = SEVERAL_SEASONS.find(&text) {
        return series(found.start(), None);
    }
    let tag = VIDEO_TAG.find(&text);
    let other = !is_video && (NOT_VIDEO.is_match(&text) || (AUDIO.is_match(&text) && !PICTURE.is_match(&text)));
    let video = !other && (is_video || tag.is_some());
    for (pattern, trusted) in [(&EPISODE, true), (&SEASON, !other), (&SHORT_SEASON, video), (&CROSS, video)] {
        if trusted && let Some(found) = pattern.captures(&text) {
            return series(found.get(0)?.start(), found[1].parse().ok());
        }
    }
    if !video {
        return None;
    }
    if let Some(found) = DAILY.find(&text) {
        return series(found.start(), None);
    }
    if grouped && let Some(found) = FANSUB.find(&text) {
        return series(found.start(), Some(1));
    }

    let end = tag.map_or(text.len(), |t| t.start());
    let newest = chrono::Utc::now().year() + 1;
    let year = YEAR
        .find_iter(&text[..end])
        .filter(|y| y.start() > 0 && y.as_str().parse::<i32>().is_ok_and(|y| y <= newest))
        .last();
    // A home video is not a movie: without a quality tag, only `Title (2019).mp4` counts.
    if tag.is_none() && !BRACKETED_YEAR.is_match(&text) {
        return None;
    }
    let title = clean_title(&text[..year.map_or(end, |y| y.start())]);
    (!title.is_empty()).then(|| Release {
        kind: Kind::Movies,
        title,
        year: year.and_then(|y| y.as_str().parse().ok()),
        season: None,
    })
}

/// The release of a package: its own name first, then its files. Files of several seasons make a
/// pack without a season.
pub fn of_package(name: &str, files: &[&str]) -> Option<Release> {
    let from_files: Vec<Release> = files.iter().filter_map(|f| parse(f)).collect();
    let mut release = parse(name).or_else(|| from_files.first().cloned())?;
    let mut seasons: Vec<u32> = from_files.iter().filter_map(|r| r.season).collect();
    seasons.sort_unstable();
    seasons.dedup();
    if seasons.len() > 1 {
        release.season = None;
    }
    Some(release)
}

/// `Severance 2022` or `Severance (2022)` → `Severance`, 2022. A title made of a year stays.
fn split_year(text: &str) -> (String, Option<i32>) {
    let title = clean_title(text);
    if let Some(year) = YEAR.find_iter(&title).last()
        && year.end() + usize::from(title.ends_with(')')) == title.len()
    {
        let rest = clean_title(&title[..year.start()]);
        if !rest.is_empty() {
            return (rest, year.as_str().parse().ok());
        }
    }
    (title, None)
}

fn clean_title(text: &str) -> String {
    let open_only = |c: char| matches!(c, '(' | '[' | '{' | '-' | '–' | ',' | ':' | ' ');
    let title = text.trim().trim_end_matches(open_only).trim_start_matches(['-', ' ']);
    if title.chars().any(char::is_uppercase) {
        return title.to_owned();
    }
    // `the.last.of.us` looks better, and matches the folder other releases make.
    let mut out = String::with_capacity(title.len());
    for (i, word) in title.split(' ').enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            out.extend(first.to_uppercase());
            out.push_str(chars.as_str());
        }
    }
    out
}

/// Placeholders of a layout.
const FIELDS: [&str; 4] = ["{title}", "{year}", "{season}", "{name}"];

/// Checks a layout such as `{title}/Season {season}`.
pub fn check_layout(layout: &str) -> Result<(), &'static str> {
    if layout.chars().count() > 200 {
        return Err("the folder layout is too long");
    }
    if layout.starts_with(['/', '\\']) || layout.split(['/', '\\']).any(|part| matches!(part.trim(), "." | "..")) {
        return Err("the folder layout must stay inside the folder");
    }
    let rest = FIELDS.iter().fold(layout.to_owned(), |text, field| text.replace(field, ""));
    if rest.contains(['{', '}']) {
        return Err("the folder layout can use {title}, {year}, {season} and {name}");
    }
    Ok(())
}

/// One folder of a rendered layout.
struct Segment {
    name: String,
    season: Option<u32>,
}

fn render(layout: &str, release: &Release, name: &str) -> Vec<Segment> {
    layout
        .split(['/', '\\'])
        .filter_map(|part| {
            let season = part.contains("{season}").then_some(release.season);
            if season == Some(None) {
                return None;
            }
            let text = part
                .replace("{title}", &release.title)
                .replace("{name}", name)
                .replace("{year}", &release.year.map(|y| y.to_string()).unwrap_or_default())
                .replace("{season}", &release.season.map(|s| format!("{s:02}")).unwrap_or_default())
                .replace("()", "")
                .replace("[]", "");
            let text = text.trim().trim_end_matches(['-', ' ']);
            (!text.is_empty()).then(|| Segment { name: naming::sanitize(text), season: season.flatten() })
        })
        .collect()
}

/// Folder of a release below `base`. Folders already there are reused whatever their spelling
/// (`Saison 2`, `The Bear (2022)`), so that a library does not get the same show twice.
/// Reads the disk: call it from a blocking task.
pub fn folder(base: &Path, layout: &str, release: &Release, name: &str) -> PathBuf {
    let mut dir = base.to_path_buf();
    for segment in render(layout, release, name) {
        let reused = existing(&dir, &segment);
        dir.push(reused.unwrap_or(segment.name));
    }
    dir
}

fn existing(parent: &Path, wanted: &Segment) -> Option<String> {
    if parent.join(&wanted.name).is_dir() {
        return None;
    }
    let (title, year) = split_year(&wanted.name);
    let key = title_key(&title);
    std::fs::read_dir(parent).ok()?.flatten().filter(|e| e.path().is_dir()).find_map(|entry| {
        let name = entry.file_name().into_string().ok()?;
        let same = match wanted.season {
            Some(season) => SEASON_DIR.captures(&name).and_then(|c| c[1].parse().ok()) == Some(season),
            None => {
                let (other, other_year) = split_year(&name);
                let same_year = year.is_none() || other_year.is_none() || year == other_year;
                !key.is_empty() && title_key(&other) == key && same_year
            }
        };
        same.then_some(name)
    })
}

/// Letters and digits only, so `Marvel's Agents of S.H.I.E.L.D.` matches `Marvels Agents of SHIELD`.
fn title_key(title: &str) -> String {
    title.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(title: &str, season: Option<u32>) -> Option<Release> {
        Some(Release { kind: Kind::Series, title: title.into(), year: None, season })
    }

    fn movie(title: &str, year: Option<i32>) -> Option<Release> {
        Some(Release { kind: Kind::Movies, title: title.into(), year, season: None })
    }

    #[test]
    fn reads_series() {
        for (name, title, season) in [
            ("Severance.S02E03.1080p.WEB.H264-GRP.mkv", "Severance", Some(2)),
            ("the.last.of.us.s01e01e02.multi.2160p.mkv", "The Last Of Us", Some(1)),
            ("The Bear S03 1080p DSNP WEB-DL", "The Bear", Some(3)),
            ("Kaamelott - Saison 4 - DVDRip", "Kaamelott", Some(4)),
            ("Friends 4x12.avi", "Friends", Some(4)),
            ("1923.S01E04.mkv", "1923", Some(1)),
            ("www.site.example - Dark.S01E02.part1.rar", "Dark", Some(1)),
            ("[Group] Frieren - 07 [1080p][HEVC].mkv", "Frieren", Some(1)),
            ("The.Wire.S01-S05.COMPLETE.1080p.BluRay", "The Wire", None),
            ("Breaking Bad Saisons 1 à 5 VOSTFR", "Breaking Bad", None),
            ("Last.Week.Tonight.2024.03.17.1080p.WEB.mkv", "Last Week Tonight", None),
        ] {
            assert_eq!(parse(name), series(title, season), "{name}");
        }
        let with_year = parse("Shogun.2024.S01E01.mkv").unwrap();
        assert_eq!((with_year.title.as_str(), with_year.year, with_year.season), ("Shogun", Some(2024), Some(1)));
    }

    #[test]
    fn reads_movies() {
        for (name, title, year) in [
            ("Dune.Part.Two.2024.MULTi.1080p.BluRay.x264-GRP.mkv", "Dune Part Two", Some(2024)),
            ("Blade.Runner.2049.2017.2160p.UHD.mkv", "Blade Runner 2049", Some(2017)),
            ("2012.2009.1080p.BluRay.mkv", "2012", Some(2009)),
            ("1917.1080p.BluRay.mkv", "1917", None),
            ("Le Fabuleux Destin d'Amélie Poulain (2001).mkv", "Le Fabuleux Destin d'Amélie Poulain", Some(2001)),
            ("[Site] Heat (1995) [1080p]", "Heat", Some(1995)),
            ("Akira.1988.1080p.BluRay.FLAC.x264-GRP.mkv", "Akira", Some(1988)),
            ("Akira.1988.1080p.BluRay.FLAC.x264-GRP", "Akira", Some(1988)),
        ] {
            assert_eq!(parse(name), movie(title, year), "{name}");
        }
    }

    #[test]
    fn leaves_the_rest_alone() {
        for name in [
            "ubuntu-24.04.3-desktop-amd64.iso",
            "Nine Inch Nails - Ghosts I-IV (2008) [FLAC]",
            "holidays 2019.mp4",
            "S01E02.mkv",
            "setup.exe",
            "icons.32x32.zip",
            "Samsung.Galaxy.S24.wallpapers.zip",
            "Artist - Album S01 FLAC",
            "Artist - Album 2019 WEB FLAC",
            "Blender Open Movie Collection",
            "",
        ] {
            assert_eq!(parse(name), None, "{name}");
        }
    }

    #[test]
    fn reads_packages() {
        assert_eq!(of_package("x7fj2", &["Dark.S01E01.mkv", "Dark.S01E02.mkv"]), series("Dark", Some(1)));
        assert_eq!(of_package("Dark", &["Dark.S01E01.mkv", "Dark.S02E01.mkv"]), series("Dark", None));
        assert_eq!(of_package("archive", &["a.zip"]), None);
    }

    #[test]
    fn checks_layouts() {
        assert!(check_layout("{title} ({year})/Saison {season}").is_ok());
        for bad in ["/abs", "../up", "{title}/../../x", "{episode}", "{title"] {
            assert!(check_layout(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn makes_folders() {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path();
        let layout = "{title}/Season {season}";
        let at = |layout: &str, name: &str| {
            let path = folder(base, layout, &parse(name).unwrap(), name);
            path.strip_prefix(base).unwrap().to_string_lossy().replace('\\', "/")
        };
        assert_eq!(at(layout, "Dark.S01E02.mkv"), "Dark/Season 01");
        assert_eq!(at(layout, "Dark.S01-S03.1080p"), "Dark");
        assert_eq!(at("{title} ({year})", "Heat.1995.1080p.mkv"), "Heat (1995)");
        assert_eq!(at("{title} ({year})", "Heat.1080p.mkv"), "Heat");

        std::fs::create_dir_all(base.join("The Bear (2022)/Saison 3")).unwrap();
        std::fs::create_dir_all(base.join("Heat (1995)")).unwrap();
        assert_eq!(at(layout, "the.bear.s03e01.mkv"), "The Bear (2022)/Saison 3");
        assert_eq!(at(layout, "The.Bear.S04E01.mkv"), "The Bear (2022)/Season 04");
        assert_eq!(at("{title} ({year})", "HEAT.1080p.mkv"), "Heat (1995)");
        assert_eq!(at("{title} ({year})", "Heat.2013.1080p.mkv"), "Heat (2013)");
    }
}
