use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// High-level media category inferred from filename conventions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Movie,
    Series,
    Anime,
    Unknown,
}

impl MediaKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Movie => "Movie",
            Self::Series => "Series",
            Self::Anime => "Anime",
            Self::Unknown => "Unknown",
        }
    }

    pub fn from_db_str(value: &str) -> Self {
        match value {
            "Movie" => Self::Movie,
            "Series" => Self::Series,
            "Anime" => Self::Anime,
            _ => Self::Unknown,
        }
    }
}

/// Structured metadata parsed from a media filename.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedMedia {
    pub raw_name: String,
    pub title: String,
    pub year: Option<u16>,
    pub season: Option<u32>,
    pub episode: Option<u32>,
    pub resolution: Option<String>,
    pub hdr_badges: Vec<String>,
    pub audio_badges: Vec<String>,
    pub source: Option<String>,
    pub release_group: Option<String>,
    pub is_anime: bool,
    pub kind: MediaKind,
    pub badges: Vec<String>,
}

struct ParserRegexes {
    leading_group: Regex,
    trailing_group: Regex,
    s_e: Regex,
    x_ep: Regex,
    cn_season: Regex,
    cn_episode: Regex,
    ep_token: Regex,
    dash_ep: Regex,
    bracket_ep: Regex,
    year_token: Regex,
    res_4k: Regex,
    res_1080: Regex,
    res_720: Regex,
    res_576: Regex,
    res_480: Regex,
    hdr_dv: Regex,
    hdr_10_plus: Regex,
    hdr_10: Regex,
    hdr_generic: Regex,
    hdr_hlg: Regex,
    audio_atmos: Regex,
    audio_truehd: Regex,
    audio_dts_hd: Regex,
    audio_dts_x: Regex,
    audio_flac: Regex,
    src_remux: Regex,
    src_bluray: Regex,
    src_webdl: Regex,
    src_webrip: Regex,
    src_hdtv: Regex,
    anime_markers: Regex,
    title_cut_markers: Regex,
    multi_space: Regex,
}

fn regexes() -> &'static ParserRegexes {
    static RE: OnceLock<ParserRegexes> = OnceLock::new();
    RE.get_or_init(|| ParserRegexes {
        leading_group: Regex::new(r"^\s*(?:\[([^\[\]]{1,48})\]|【([^【】]{1,48})】)\s*").unwrap(),
        trailing_group: Regex::new(r"-([A-Za-z0-9][A-Za-z0-9_.]{1,24})$").unwrap(),
        s_e: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])S(\d{1,2})[\s._\-]*E[Pp]?(\d{1,3})(?:v\d+)?(?:$|[\s._\-\]\)】])").unwrap(),
        x_ep: Regex::new(r"(?i)(?:^|[\s._\-\[\(])(\d{1,2})x(\d{1,3})(?:$|[\s._\-\]\)])").unwrap(),
        cn_season: Regex::new(r"第\s*(\d{1,2})\s*季").unwrap(),
        cn_episode: Regex::new(r"第\s*(\d{1,4})\s*[集话話]").unwrap(),
        ep_token: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:EP|Ep|ep|E)[\s._]?(\d{1,4})(?:v\d+)?(?:$|[\s._\-\]\)】])").unwrap(),
        dash_ep: Regex::new(r"(?i)\s[-–—]\s*(\d{1,4})(?:v\d+)?(?:\s*(?:END|Fin|SP))?(?:$|[\s._\[\(【])").unwrap(),
        bracket_ep: Regex::new(r"(?i)[\[\(【](\d{1,3})(?:v\d+)?(?:\s*(?:END|Fin))?[\]\)】]").unwrap(),
        year_token: Regex::new(r"((?:19|20)\d{2})").unwrap(),
        res_4k: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:2160p|4K|UHD|3840x2160)(?:$|[\s._\-\]\)】])").unwrap(),
        res_1080: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:1080[pi]|1920x1080|Ma10p[_-]?1080p|Hi10p[_-]?1080p)(?:$|[\s._\-\]\)】])").unwrap(),
        res_720: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:720p|1280x720)(?:$|[\s._\-\]\)】])").unwrap(),
        res_576: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])576[pi](?:$|[\s._\-\]\)】])").unwrap(),
        res_480: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])480[pi](?:$|[\s._\-\]\)】])").unwrap(),
        hdr_dv: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:DV|DoVi|Dolby[\s._-]?Vision)(?:$|[\s._\-\]\)】])").unwrap(),
        hdr_10_plus: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:HDR10\+|HDR10Plus)(?:$|[\s._\-\]\)】])").unwrap(),
        hdr_10: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])HDR10(?:$|[\s._\-\]\)】])").unwrap(),
        hdr_generic: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])HDR(?:$|[\s._\-\]\)】])").unwrap(),
        hdr_hlg: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])HLG(?:$|[\s._\-\]\)】])").unwrap(),
        audio_atmos: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])Atmos(?:$|[\s._\-\]\)】])").unwrap(),
        audio_truehd: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])TrueHD(?:$|[\s._\-\]\)】])").unwrap(),
        audio_dts_hd: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])DTS[\s._-]?HD(?:[\s._-]?(?:MA|HR))?(?:$|[\s._\-\]\)】])").unwrap(),
        audio_dts_x: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])DTS[\s._:\-]?X(?:$|[\s._\-\]\)】])").unwrap(),
        audio_flac: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])FLAC(?:2\.0|5\.1|7\.1)?(?:$|[\s._\-\]\)】])").unwrap(),
        src_remux: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:(?:UHD[\s._-]?)?(?:Blu-?Ray|BD)[\s._-]?)?REMUX(?:$|[\s._\-\]\)】])").unwrap(),
        src_bluray: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])(?:(?:UHD[\s._-]?)?Blu-?Ray|BDRip|BDMV)(?:$|[\s._\-\]\)】])").unwrap(),
        src_webdl: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])WEB[\s._-]?DL(?:$|[\s._\-\]\)】])").unwrap(),
        src_webrip: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])WEB[\s._-]?Rip(?:$|[\s._\-\]\)】])").unwrap(),
        src_hdtv: Regex::new(r"(?i)(?:^|[\s._\-\[\(【])HDTV(?:$|[\s._\-\]\)】])").unwrap(),
        anime_markers: Regex::new(
            r"(?i)(?:Ma10p|Hi10p|VCB-Studio|LoliHouse|SubsPlease|Erai-raws|NC-Raws|Lilith-Raws|Sakurato|SweetSub|Baha|ANi|喵萌|澄空|动漫国|幻樱|诸神|桜都|简繁|简日|繁日|内封|外挂|CHS|CHT|BIG5|GB_MP4|OVA|OAD|第\s*\d+\s*[话話])",
        )
        .unwrap(),
        title_cut_markers: Regex::new(
            r"(?i)(?:^|[\s._\-\[\(【])(?:2160p|1080[pi]|720p|576[pi]|480[pi]|4K|UHD|Blu-?Ray|BDRip|BDMV|REMUX|WEB[\s._-]?DL|WEB[\s._-]?Rip|HDTV|x265|x264|H\.?265|H\.?264|HEVC|AVC|AV1|10bit|8bit|Ma10p|Hi10p|DV|DoVi|HDR10\+?|HDR|HLG|TrueHD|Atmos|DTS[\s._-]?HD|FLAC|DDP|AAC|AC3|CHS|CHT|简繁|简日|繁日|内封|Baha)(?:$|[\s._\-\]\)】])",
        )
        .unwrap(),
        multi_space: Regex::new(r"\s{2,}").unwrap(),
    })
}

const KNOWN_EXTENSIONS: &[&str] = &[
    "mkv", "mp4", "avi", "mov", "ts", "m2ts", "webm", "iso", "bdmv", "flv", "wmv", "m4v", "mpg",
    "mpeg", "rmvb", "ass", "srt", "sup", "vtt",
];

fn strip_media_extension(name: &str) -> &str {
    // Strip directory prefix if full path was passed
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);

    if let Some((stem, ext)) = base.rsplit_once('.') {
        let ext_lower = ext.to_ascii_lowercase();
        if KNOWN_EXTENSIONS.contains(&ext_lower.as_str()) && !stem.is_empty() {
            return stem;
        }
    }
    base
}

fn is_non_group_bracket_tag(tag: &str) -> bool {
    let lower = tag.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return true;
    }
    if lower.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    matches!(
        lower.as_str(),
        "4k" | "uhd"
            | "2160p"
            | "1080p"
            | "720p"
            | "hdr"
            | "hdr10"
            | "hdr10+"
            | "dv"
            | "remux"
            | "bluray"
            | "web-dl"
            | "hevc"
            | "x265"
            | "x264"
            | "flac"
            | "atmos"
    )
}

/// Parse a media filename or path into structured metadata (`ParsedMedia`).
pub fn parse_media_filename(input: &str) -> ParsedMedia {
    let re = regexes();
    let raw_name = input
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(input)
        .to_string();
    let stem = strip_media_extension(&raw_name);

    let mut release_group: Option<String> = None;
    let mut has_leading_fansub_group = false;

    // 1. Extract leading fansub / release group: [SubGroup] or 【字幕组】
    let mut working = stem.to_string();
    if let Some(caps) = re.leading_group.captures(&working) {
        let tag = caps
            .get(1)
            .or_else(|| caps.get(2))
            .map(|m| m.as_str().trim().to_string())
            .unwrap_or_default();
        if !is_non_group_bracket_tag(&tag) {
            release_group = Some(tag);
            has_leading_fansub_group = true;
            let end = caps.get(0).unwrap().end();
            working = working[end..].to_string();
        }
    }

    // Fallback trailing scene group (e.g. ...Atmos-FGT) if not already found
    if release_group.is_none() {
        if let Some(caps) = re.trailing_group.captures(&working) {
            let candidate = caps.get(1).unwrap().as_str();
            let lower = candidate.to_ascii_lowercase();
            // Avoid mistaking codec/source suffixes like WEB-DL or DTS-HD as release group
            if !matches!(
                lower.as_str(),
                "dl" | "hd"
                    | "ma"
                    | "hr"
                    | "rip"
                    | "ray"
                    | "bit"
                    | "10"
                    | "264"
                    | "265"
                    | "aac"
                    | "ac3"
            ) && !candidate.chars().all(|c| c.is_ascii_digit())
            {
                release_group = Some(candidate.to_string());
            }
        }
    }

    // 2. Extract Season & Episode
    let mut season: Option<u32> = None;
    let mut episode: Option<u32> = None;
    let mut ep_match_start: Option<usize> = None;

    if let Some(caps) = re.s_e.captures(&working) {
        season = caps.get(1).and_then(|m| m.as_str().parse().ok());
        episode = caps.get(2).and_then(|m| m.as_str().parse().ok());
        ep_match_start = Some(caps.get(0).unwrap().start());
    } else if let Some(caps) = re.x_ep.captures(&working) {
        season = caps.get(1).and_then(|m| m.as_str().parse().ok());
        episode = caps.get(2).and_then(|m| m.as_str().parse().ok());
        ep_match_start = Some(caps.get(0).unwrap().start());
    }

    if season.is_none() {
        if let Some(caps) = re.cn_season.captures(&working) {
            season = caps.get(1).and_then(|m| m.as_str().parse().ok());
            ep_match_start = Some(
                ep_match_start
                    .map(|prev| prev.min(caps.get(0).unwrap().start()))
                    .unwrap_or_else(|| caps.get(0).unwrap().start()),
            );
        }
    }

    if episode.is_none() {
        if let Some(caps) = re.cn_episode.captures(&working) {
            episode = caps.get(1).and_then(|m| m.as_str().parse().ok());
            ep_match_start = Some(
                ep_match_start
                    .map(|prev| prev.min(caps.get(0).unwrap().start()))
                    .unwrap_or_else(|| caps.get(0).unwrap().start()),
            );
        } else if let Some(caps) = re.ep_token.captures(&working) {
            episode = caps.get(1).and_then(|m| m.as_str().parse().ok());
            ep_match_start = Some(
                ep_match_start
                    .map(|prev| prev.min(caps.get(0).unwrap().start()))
                    .unwrap_or_else(|| caps.get(0).unwrap().start()),
            );
        } else if let Some(caps) = re.dash_ep.captures(&working) {
            if let Some(val) = caps.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) {
                if val < 1900 && val != 1080 && val != 720 && val != 2160 && val != 480 {
                    episode = Some(val);
                    ep_match_start = Some(caps.get(0).unwrap().start());
                }
            }
        } else if let Some(caps) = re.bracket_ep.captures(&working) {
            if let Some(val) = caps.get(1).and_then(|m| m.as_str().parse::<u32>().ok()) {
                if val < 1000 && val != 720 && val != 480 && val != 264 && val != 265 {
                    episode = Some(val);
                    ep_match_start = Some(caps.get(0).unwrap().start());
                }
            }
        }
    }

    // 3. Extract Year (skip leading year if it IS the movie title like "1917.2019.2160p"
    //    or embedded title year like "Blade.Runner.2049.2017.2160p")
    let mut year: Option<u16> = None;
    let mut year_cut_pos: Option<usize> = None;
    let year_matches: Vec<(usize, u16)> = re
        .year_token
        .find_iter(&working)
        .filter_map(|m| {
            let start = m.start();
            let end = m.end();
            let prev_ok = working[..start]
                .chars()
                .next_back()
                .map(|c| c.is_whitespace() || matches!(c, '.' | '_' | '-' | '(' | '[' | '【'))
                .unwrap_or(true);
            let next_ok = working[end..]
                .chars()
                .next()
                .map(|c| c.is_whitespace() || matches!(c, '.' | '_' | '-' | ')' | ']' | '】'))
                .unwrap_or(true);
            if !prev_ok || !next_ok {
                return None;
            }
            let parsed_year = m.as_str().parse::<u16>().ok()?;
            if (1900..=2099).contains(&parsed_year) {
                Some((start, parsed_year))
            } else {
                None
            }
        })
        .collect();

    if let Some(&(match_start, parsed_year)) = year_matches.last() {
        // Walk back one opening bracket/paren if directly preceding the year (e.g. "(2024)")
        let cut_pos = match working[..match_start].chars().next_back() {
            Some(c) if matches!(c, '(' | '[' | '【' | '.' | '_' | ' ') => {
                match_start - c.len_utf8()
            }
            _ => match_start,
        };
        let prefix_non_empty = !working[..cut_pos]
            .trim_matches(|c: char| {
                c.is_whitespace() || matches!(c, '.' | '_' | '-' | '(' | '[' | '【')
            })
            .is_empty();
        if prefix_non_empty || year_matches.len() > 1 {
            year = Some(parsed_year);
            year_cut_pos = Some(cut_pos);
        }
    }

    // 4. Resolution
    let resolution = if re.res_4k.is_match(stem) {
        Some("4K".to_string())
    } else if re.res_1080.is_match(stem) {
        Some("1080p".to_string())
    } else if re.res_720.is_match(stem) {
        Some("720p".to_string())
    } else if re.res_576.is_match(stem) {
        Some("576p".to_string())
    } else if re.res_480.is_match(stem) {
        Some("480p".to_string())
    } else {
        None
    };

    // 5. HDR badges
    let mut hdr_badges = Vec::new();
    if re.hdr_dv.is_match(stem) {
        hdr_badges.push("DV".to_string());
    }
    if re.hdr_10_plus.is_match(stem) {
        hdr_badges.push("HDR10+".to_string());
    } else if re.hdr_10.is_match(stem) || re.hdr_generic.is_match(stem) {
        hdr_badges.push("HDR10".to_string());
    }
    if re.hdr_hlg.is_match(stem) {
        hdr_badges.push("HLG".to_string());
    }

    // 6. Audio badges
    let mut audio_badges = Vec::new();
    if re.audio_atmos.is_match(stem) {
        audio_badges.push("Atmos".to_string());
    }
    if re.audio_truehd.is_match(stem) {
        audio_badges.push("TrueHD".to_string());
    }
    if re.audio_dts_hd.is_match(stem) {
        audio_badges.push("DTS-HD".to_string());
    }
    if re.audio_dts_x.is_match(stem) {
        audio_badges.push("DTS:X".to_string());
    }
    if re.audio_flac.is_match(stem) {
        audio_badges.push("FLAC".to_string());
    }

    // 7. Source
    let source = if re.src_remux.is_match(stem) {
        Some("Remux".to_string())
    } else if re.src_bluray.is_match(stem) {
        Some("BluRay".to_string())
    } else if re.src_webdl.is_match(stem) {
        Some("WEB-DL".to_string())
    } else if re.src_webrip.is_match(stem) {
        Some("WEBRip".to_string())
    } else if re.src_hdtv.is_match(stem) {
        Some("HDTV".to_string())
    } else {
        None
    };

    // 8. Anime heuristic
    let is_anime = has_leading_fansub_group || re.anime_markers.is_match(stem);

    // 9. Clean title extraction
    let mut cut_at = working.len();
    if let Some(pos) = ep_match_start {
        if pos > 0 {
            cut_at = cut_at.min(pos);
        }
    }
    if let Some(pos) = year_cut_pos {
        if pos > 0 {
            cut_at = cut_at.min(pos);
        }
    }
    if let Some(m) = re.title_cut_markers.find(&working) {
        if m.start() > 0 {
            cut_at = cut_at.min(m.start());
        }
    }
    if let Some(bracket_pos) = working.find(['[', '【']) {
        if bracket_pos > 0 {
            cut_at = cut_at.min(bracket_pos);
        }
    }

    let raw_title_slice = &working[..cut_at];
    let title = clean_title(raw_title_slice, &working, stem);

    // 10. Media kind
    let kind = if is_anime {
        MediaKind::Anime
    } else if season.is_some() || episode.is_some() {
        MediaKind::Series
    } else if year.is_some() || resolution.is_some() || source.is_some() {
        MediaKind::Movie
    } else {
        MediaKind::Unknown
    };

    // 11. Combined ordered display badges
    let mut badges = Vec::new();
    if let Some(ref res) = resolution {
        badges.push(res.clone());
    }
    for b in &hdr_badges {
        if !badges.contains(b) {
            badges.push(b.clone());
        }
    }
    for b in &audio_badges {
        if !badges.contains(b) {
            badges.push(b.clone());
        }
    }
    if let Some(ref src) = source {
        if !badges.contains(src) {
            badges.push(src.clone());
        }
    }

    ParsedMedia {
        raw_name,
        title,
        year,
        season,
        episode,
        resolution,
        hdr_badges,
        audio_badges,
        source,
        release_group,
        is_anime,
        kind,
        badges,
    }
}

fn clean_title(slice: &str, working_fallback: &str, stem_fallback: &str) -> String {
    let re = regexes();
    let normalized = slice.replace(['.', '_'], " ");
    let collapsed = re.multi_space.replace_all(&normalized, " ");
    let trimmed = collapsed
        .trim()
        .trim_end_matches(['-', '–', '—', '(', '[', '【', ' ', '/'])
        .trim_start_matches(['-', '–', '—', ' '])
        .trim()
        .to_string();

    if !trimmed.is_empty() {
        return trimmed;
    }

    let fallback = working_fallback.replace(['.', '_'], " ");
    let fallback = re
        .multi_space
        .replace_all(&fallback, " ")
        .trim()
        .to_string();
    if !fallback.is_empty() {
        fallback
    } else {
        stem_fallback.trim().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_4k_dv_hdr10plus_remux_movie() {
        let p = parse_media_filename(
            "Dune.Part.Two.2024.2160p.UHD.BluRay.REMUX.DV.HDR10+.TrueHD.7.1.Atmos-FGT.mkv",
        );
        assert_eq!(p.title, "Dune Part Two");
        assert_eq!(p.year, Some(2024));
        assert_eq!(p.season, None);
        assert_eq!(p.episode, None);
        assert_eq!(p.resolution.as_deref(), Some("4K"));
        assert_eq!(p.hdr_badges, vec!["DV", "HDR10+"]);
        assert_eq!(p.audio_badges, vec!["Atmos", "TrueHD"]);
        assert_eq!(p.source.as_deref(), Some("Remux"));
        assert_eq!(p.release_group.as_deref(), Some("FGT"));
        assert!(!p.is_anime);
        assert_eq!(p.kind, MediaKind::Movie);
        assert!(p.badges.contains(&"4K".to_string()));
        assert!(p.badges.contains(&"DV".to_string()));
        assert!(p.badges.contains(&"HDR10+".to_string()));
        assert!(p.badges.contains(&"Atmos".to_string()));
        assert!(p.badges.contains(&"Remux".to_string()));
    }

    #[test]
    fn parses_chinese_anime_fansub_bracket_naming() {
        let p = parse_media_filename("【喵萌奶茶屋】葬送的芙莉莲 - 04 [1080p][简繁日内封].mkv");
        assert_eq!(p.title, "葬送的芙莉莲");
        assert_eq!(p.release_group.as_deref(), Some("喵萌奶茶屋"));
        assert_eq!(p.episode, Some(4));
        assert_eq!(p.resolution.as_deref(), Some("1080p"));
        assert!(p.is_anime);
        assert_eq!(p.kind, MediaKind::Anime);
    }

    #[test]
    fn parses_english_anime_subgroup_flac() {
        let p =
            parse_media_filename("[VCB-Studio] Sousou no Frieren [05][Ma10p_1080p][x265_flac].mkv");
        assert_eq!(p.title, "Sousou no Frieren");
        assert_eq!(p.release_group.as_deref(), Some("VCB-Studio"));
        assert_eq!(p.episode, Some(5));
        assert_eq!(p.resolution.as_deref(), Some("1080p"));
        assert_eq!(p.audio_badges, vec!["FLAC"]);
        assert!(p.is_anime);
        assert_eq!(p.kind, MediaKind::Anime);
    }

    #[test]
    fn parses_subgroup_dash_episode_and_dts_hd() {
        let p = parse_media_filename("[SubGroup] Chainsaw Man - 05 [1080p][DTS-HD].mkv");
        assert_eq!(p.title, "Chainsaw Man");
        assert_eq!(p.release_group.as_deref(), Some("SubGroup"));
        assert_eq!(p.episode, Some(5));
        assert_eq!(p.resolution.as_deref(), Some("1080p"));
        assert_eq!(p.audio_badges, vec!["DTS-HD"]);
        assert!(p.is_anime);
        assert_eq!(p.kind, MediaKind::Anime);
    }

    #[test]
    fn parses_bilingual_tv_series_s01e02() {
        let p = parse_media_filename(
            "三体.Three-Body.2023.S01E02.2160p.WEB-DL.HDR10.DDP5.1.Atmos.H265.mkv",
        );
        assert_eq!(p.title, "三体 Three-Body");
        assert_eq!(p.year, Some(2023));
        assert_eq!(p.season, Some(1));
        assert_eq!(p.episode, Some(2));
        assert_eq!(p.resolution.as_deref(), Some("4K"));
        assert_eq!(p.hdr_badges, vec!["HDR10"]);
        assert_eq!(p.audio_badges, vec!["Atmos"]);
        assert_eq!(p.source.as_deref(), Some("WEB-DL"));
        assert!(!p.is_anime);
        assert_eq!(p.kind, MediaKind::Series);
    }

    #[test]
    fn parses_chinese_episode_and_ep_formats() {
        let p1 = parse_media_filename("繁花 第01季 第04集 1080p WEB-DL.mp4");
        assert_eq!(p1.title, "繁花");
        assert_eq!(p1.season, Some(1));
        assert_eq!(p1.episode, Some(4));
        assert_eq!(p1.resolution.as_deref(), Some("1080p"));
        assert_eq!(p1.source.as_deref(), Some("WEB-DL"));
        assert_eq!(p1.kind, MediaKind::Series);

        let p2 = parse_media_filename("Shogun.2024.EP03.2160p.HLG.BluRay.mkv");
        assert_eq!(p2.title, "Shogun");
        assert_eq!(p2.year, Some(2024));
        assert_eq!(p2.episode, Some(3));
        assert_eq!(p2.resolution.as_deref(), Some("4K"));
        assert_eq!(p2.hdr_badges, vec!["HLG"]);
        assert_eq!(p2.source.as_deref(), Some("BluRay"));
        assert_eq!(p2.kind, MediaKind::Series);
    }

    #[test]
    fn preserves_year_as_title_when_leading() {
        let p = parse_media_filename("1917.2019.2160p.BluRay.HDR10.TrueHD.mkv");
        assert_eq!(p.title, "1917");
        assert_eq!(p.year, Some(2019));
        assert_eq!(p.resolution.as_deref(), Some("4K"));
    }
}
