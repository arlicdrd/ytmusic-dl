use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const APP_NAME: &str = "ytmusic-dl";
const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

fn main() {
    if let Err(e) = run() {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        print_help();
        return Ok(());
    }

    match args[1].as_str() {
        "download" => cmd_download(&args[2..]),
        "search" => {
            if args.len() < 3 {
                return Err("Usage: ytmusic-dl search <QUERY>".to_string());
            }
            cmd_search(&args[2])
        }
        "config" => cmd_config(&args[2..]),
        "doctor" => cmd_doctor(),
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        _ => {
            print_help();
            Err(format!("Unknown command: {}", args[1]))
        }
    }
}

fn print_help() {
    println!(
        "{} v{} - Download audio from YouTube Music with metadata and lyrics",
        APP_NAME, APP_VERSION
    );
    println!();
    println!("Usage: ytmusic-dl <COMMAND> [ARGS]");
    println!();
    println!("Commands:");
    println!("  download <URL|QUERY>...   Download audio from YouTube Music");
    println!("  search <QUERY>            Resolve and show metadata match");
    println!("  config print              Show effective configuration");
    println!("  doctor                    Check yt-dlp/ffmpeg/network");
    println!("  help                      Show this help");
    println!();
    println!("Download options:");
    println!("  --format <m4a|mp3|opus|flac>    Audio format (default: m4a)");
    println!("  --quality <best|0-10>           Audio quality (default: best)");
    println!("  --output <dir>                  Output directory (default: ~/Music)");
    println!("  --template <tpl>                Path template");
    println!("  --providers <list>              Metadata providers");
    println!("  --lyrics <list>                 Lyrics providers");
    println!("  --no-lyrics                     Disable lyrics");
    println!("  --dry-run                       Resolve match only, no download");
    println!("  --playlist                      Process playlists");
    println!("  --force                         Overwrite existing files");
    println!();
    println!("Env vars:");
    println!("  YTMDL_SPOTIFY_CLIENT_ID / YTMDL_SPOTIFY_CLIENT_SECRET");
    println!("  YTMDL_YTDLP_BIN / YTMDL_FFMPEG_BIN");
    println!("  YTMDL_GENIUS_TOKEN");
}

// ---------------------------------------------------------------------------
// Config
// ---------------------------------------------------------------------------

struct Config {
    ytdlp_bin: String,
    ffmpeg_bin: String,
    ytdlp_extra_args: Vec<String>,
    output_dir: String,
    template: String,
    format: String,
    quality: String,
    metadata_providers: String,
    lyrics_providers: String,
    spotify_client_id: String,
    spotify_client_secret: String,
    genius_token: String,
    confidence_threshold: f32,
}

impl Config {
    fn load() -> Result<Self, String> {
        let config_path = xdg_config_dir()
            .ok_or("cannot find config dir")?
            .join("ytmusic-dl")
            .join("config.toml");

        let mut cfg = Config {
            ytdlp_bin: "yt-dlp".to_string(),
            ffmpeg_bin: "ffmpeg".to_string(),
            ytdlp_extra_args: Vec::new(),
            output_dir: "~/Music".to_string(),
            template: "{album_artist}/{album}/{track:02d} - {title}".to_string(),
            format: "m4a".to_string(),
            quality: "best".to_string(),
            metadata_providers: "musicbrainz,deezer,spotify".to_string(),
            lyrics_providers: "lrclib,netease,genius".to_string(),
            spotify_client_id: String::new(),
            spotify_client_secret: String::new(),
            genius_token: String::new(),
            confidence_threshold: 0.85,
        };

        // Load from file
        if config_path.exists() {
            let contents = fs::read_to_string(&config_path).map_err(|e| e.to_string())?;
            parse_simple_toml(&contents, &mut cfg);
        }

        // Env overrides
        if let Ok(v) = env::var("YTMDL_SPOTIFY_CLIENT_ID") {
            cfg.spotify_client_id = v;
        }
        if let Ok(v) = env::var("YTMDL_SPOTIFY_CLIENT_SECRET") {
            cfg.spotify_client_secret = v;
        }
        if let Ok(v) = env::var("YTMDL_YTDLP_BIN") {
            cfg.ytdlp_bin = v;
        }
        if let Ok(v) = env::var("YTMDL_FFMPEG_BIN") {
            cfg.ffmpeg_bin = v;
        }
        if let Ok(v) = env::var("YTMDL_OUTPUT_DIR") {
            cfg.output_dir = v;
        }
        if let Ok(v) = env::var("YTMDL_YTDLP_EXTRA_ARGS") {
            cfg.ytdlp_extra_args = shell_split(&v);
        }
        if let Ok(v) = env::var("YTMDL_GENIUS_TOKEN") {
            cfg.genius_token = v;
        }

        Ok(cfg)
    }

    fn resolved_output_dir(&self) -> Result<PathBuf, String> {
        let d = shellexpand(&self.output_dir);
        Ok(PathBuf::from(d))
    }
}

fn parse_simple_toml(contents: &str, cfg: &mut Config) {
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((key, val)) = line.split_once('=') {
            let key = key.trim();
            let val = val.trim().trim_matches('"');
            match key {
                "format" => cfg.format = val.to_string(),
                "quality" => cfg.quality = val.to_string(),
                "output_dir" => cfg.output_dir = val.to_string(),
                "template" => cfg.template = val.to_string(),
                "metadata_providers" => cfg.metadata_providers = val.to_string(),
                "lyrics_providers" => cfg.lyrics_providers = val.to_string(),
                "confidence_threshold" => {
                    if let Ok(f) = val.parse::<f32>() {
                        cfg.confidence_threshold = f;
                    }
                }
                "spotify_client_id" => cfg.spotify_client_id = val.to_string(),
                "spotify_client_secret" => cfg.spotify_client_secret = val.to_string(),
                "ytdlp_bin" => cfg.ytdlp_bin = val.to_string(),
                "ffmpeg_bin" => cfg.ffmpeg_bin = val.to_string(),
                "ytdlp_extra_args" => cfg.ytdlp_extra_args = shell_split(val),
                "genius_token" => cfg.genius_token = val.to_string(),
                _ => {}
            }
        }
    }
}

fn shellexpand(s: &str) -> String {
    if let Some(rest) = s.strip_prefix("~/") {
        if let Some(home) = env::var_os("HOME") {
            return format!("{}/{}", home.to_string_lossy(), rest);
        }
    } else if s == "~" {
        if let Some(home) = env::var_os("HOME") {
            return home.to_string_lossy().to_string();
        }
    }
    s.to_string()
}

fn xdg_config_dir() -> Option<PathBuf> {
    if let Ok(xdg) = env::var("XDG_CONFIG_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg));
        }
    }
    env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
}

// ---------------------------------------------------------------------------
// JSON minimal field extraction
// ---------------------------------------------------------------------------

fn json_get_str(s: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{}\"", key);
    let mut pos = 0;
    while let Some(found) = s[pos..].find(&pattern) {
        let key_pos = pos + found;
        let after_key = &s[key_pos + pattern.len()..];
        let after_key = after_key.trim_start();
        if let Some(after_colon) = after_key.strip_prefix(':') {
            let after_colon = after_colon.trim_start();
            if after_colon.starts_with('"') {
                if let Ok((val, _)) = parse_json_string_at(after_colon) {
                    return Some(val);
                }
            }
        }
        pos = key_pos + pattern.len();
    }
    None
}

fn json_get_num(s: &str, key: &str) -> Option<f64> {
    let pattern = format!("\"{}\"", key);
    let mut pos = 0;
    while let Some(found) = s[pos..].find(&pattern) {
        let key_pos = pos + found;
        let after_key = &s[key_pos + pattern.len()..];
        let after_key = after_key.trim_start();
        if let Some(after_colon) = after_key.strip_prefix(':') {
            let after_colon = after_colon.trim_start();
            if let Ok((val, _)) = parse_json_number_at(after_colon) {
                return Some(val);
            }
        }
        pos = key_pos + pattern.len();
    }
    None
}

fn parse_json_string_at(s: &str) -> Result<(String, usize), String> {
    // s starts with the opening quote
    let s = &s[1..];
    let mut result = String::new();
    let mut i = 0;
    let bytes = s.as_bytes();

    while i < bytes.len() {
        let c = bytes[i] as char;
        match c {
            '"' => return Ok((result, i + 1)), // +1 for closing quote
            '\\' => {
                i += 1;
                if i >= bytes.len() {
                    return Err("unexpected end of string".to_string());
                }
                match bytes[i] as char {
                    '"' => result.push('"'),
                    '\\' => result.push('\\'),
                    '/' => result.push('/'),
                    'n' => result.push('\n'),
                    't' => result.push('\t'),
                    'r' => result.push('\r'),
                    'b' => result.push('\u{0008}'),
                    'f' => result.push('\u{000C}'),
                    'u' => {
                        let hex_end = i + 5;
                        if hex_end > bytes.len() {
                            return Err("invalid unicode escape".to_string());
                        }
                        let hex = std::str::from_utf8(&bytes[i + 1..hex_end])
                            .map_err(|_| "invalid unicode hex".to_string())?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| "invalid unicode code point".to_string())?;
                        result.push(char::from_u32(code).unwrap_or('?'));
                        i = hex_end - 1;
                    }
                    c => result.push(c),
                }
            }
            c => result.push(c),
        }
        i += 1;
    }

    Err("unterminated string".to_string())
}

fn parse_json_number_at(s: &str) -> Result<(f64, usize), String> {
    let mut end = 0;
    let bytes = s.as_bytes();
    while end < bytes.len()
        && (bytes[end].is_ascii_digit()
            || bytes[end] == b'-'
            || bytes[end] == b'+'
            || bytes[end] == b'.'
            || bytes[end] == b'e'
            || bytes[end] == b'E')
    {
        end += 1;
    }
    let num_str = &s[..end];
    let num: f64 = num_str
        .parse()
        .map_err(|_| format!("invalid number: {}", num_str))?;
    Ok((num, end))
}

// ---------------------------------------------------------------------------
// Models
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Track {
    title: String,
    artists: Vec<String>,
    album: Option<String>,
    album_artist: Option<String>,
    track_number: Option<u32>,
    track_total: Option<u32>,
    year: Option<i32>,
    genre: Option<String>,
    isrc: Option<String>,
    duration_secs: Option<u32>,
    cover_url: Option<String>,
    youtube_id: Option<String>,
}

#[derive(Clone, Debug)]
struct MatchCandidate {
    track: Track,
    score: f32,
    provider: String,
}

#[derive(Clone, Debug)]
struct ProbeResult {
    video_id: String,
    title: String,
    artist: Option<String>,
    album: Option<String>,
    duration_secs: Option<u32>,
    release_year: Option<i32>,
    thumbnail: Option<String>,
    has_audio: bool,
}

#[derive(Clone, Debug)]
struct Lyrics {
    synced: Option<String>,
    plain: Option<String>,
}

#[derive(Clone, Debug)]
struct CoverArt {
    data: Vec<u8>,
    mime_type: String,
}

// ---------------------------------------------------------------------------
// HTTP via curl
// ---------------------------------------------------------------------------

fn http_get(url: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-sS", "-L", "--max-time", "15", url])
        .output()
        .map_err(|e| format!("failed to run curl: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "curl failed for {}: {}",
            url,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn http_get_with_header(url: &str, header: &str) -> Result<String, String> {
    let output = Command::new("curl")
        .args(["-sS", "-L", "--max-time", "15", "-H", header, url])
        .output()
        .map_err(|e| format!("failed to run curl: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "curl failed for {}: {}",
            url,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

fn http_get_bytes(url: &str) -> Result<Vec<u8>, String> {
    let output = Command::new("curl")
        .args(["-sS", "-L", "--max-time", "15", url])
        .output()
        .map_err(|e| format!("failed to run curl: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "curl failed for {}: {}",
            url,
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    Ok(output.stdout)
}

// ---------------------------------------------------------------------------
// yt-dlp integration
// ---------------------------------------------------------------------------

fn check_yt_dlp(bin: &str, extra_args: &[String]) -> Result<String, String> {
    let mut cmd = Command::new(bin);
    cmd.arg("--version");
    for arg in extra_args {
        cmd.arg(arg);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", bin, e))?;

    if !output.status.success() {
        return Err(format!("{} --version failed", bin));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn probe_yt_dlp(bin: &str, url: &str, extra_args: &[String]) -> Result<ProbeResult, String> {
    let output = Command::new(bin)
        .args([
            "--dump-single-json",
            "--no-playlist",
            "--skip-download",
            url,
        ])
        .args(extra_args)
        .output()
        .map_err(|e| format!("failed to run {}: {}", bin, e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp probe failed: {}", stderr));
    }

    let json_str = String::from_utf8_lossy(&output.stdout);

    // Check if this is a playlist result (from ytsearch/ytmsearch)
    let rtype = json_get_str(&json_str, "_type");
    if rtype.as_deref() == Some("playlist") {
        // Extract first entry's webpage_url or id
        if let Some(first_id) = extract_first_entry_id(&json_str) {
            let entry_url = if first_id.starts_with("http") {
                first_id
            } else {
                format!("https://www.youtube.com/watch?v={}", first_id)
            };
            // Re-probe the individual video
            return probe_yt_dlp_single(bin, &entry_url, extra_args);
        }
        return Err("playlist result with no entries".to_string());
    }

    probe_yt_dlp_single(bin, url, extra_args)
}

/// Probe a single video URL (no playlist handling)
fn probe_yt_dlp_single(bin: &str, url: &str, extra_args: &[String]) -> Result<ProbeResult, String> {
    // Use --print to reliably extract top-level fields (avoids nested format entries)
    let print_fmt = "%(id)s|||%(title)s|||%(artist)s|||%(creator)s|||%(album)s|||%(track)s|||%(duration)s|||%(release_year)s|||%(thumbnail)s|||%(webpage_url)s|||%(acodec)s";

    let mut cmd = Command::new(bin);
    cmd.args(["--print", print_fmt, "--skip-download", url]);
    cmd.args(extra_args);
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", bin, e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp probe failed: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().next().unwrap_or("");
    let fields: Vec<&str> = line.split("|||").collect();

    let video_id = fields
        .first()
        .map(|s| s.to_string())
        .unwrap_or_else(|| url.rsplit('/').next().unwrap_or(url).to_string());
    let title = fields.get(1).map(|s| s.to_string()).unwrap_or_default();
    let artist = opt_field(&fields, 2).or_else(|| opt_field(&fields, 3));
    let album = opt_field(&fields, 4);
    let duration_secs = fields
        .get(6)
        .and_then(|s| s.parse::<f64>().ok())
        .map(|d| d as u32);
    let release_year = fields.get(7).and_then(|s| s.parse::<i32>().ok());
    let thumbnail = opt_field(&fields, 8);
    let acodec = fields
        .get(10)
        .map(|s| s.to_string())
        .unwrap_or_else(|| "unknown".to_string());
    let has_audio = acodec != "none" && acodec != "unknown";

    Ok(ProbeResult {
        video_id,
        title,
        artist,
        album,
        duration_secs,
        release_year,
        thumbnail,
        has_audio,
    })
}

/// Extract the first entry ID from a playlist JSON result
fn extract_first_entry_id(json_str: &str) -> Option<String> {
    // Find the "entries" array and extract the first object's "id" field
    let marker = "\"entries\":";
    let pos = json_str.find(marker)?;
    let after = &json_str[pos + marker.len()..];
    let arr_start = after.find('[')?;
    let arr_content = &after[arr_start..];

    // Find the first { } object
    let mut depth = 0i32;
    let mut obj_start: Option<usize> = None;
    for (i, c) in arr_content.char_indices() {
        match c {
            '{' => {
                if depth == 0 {
                    obj_start = Some(i);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    if let Some(start) = obj_start {
                        let obj_str = &arr_content[start..=i];
                        return json_get_str(obj_str, "id");
                    }
                }
            }
            _ => {}
        }
    }
    None
}

fn download_audio(
    bin: &str,
    url: &str,
    output_template: &str,
    audio_format: &str,
    quality: &str,
    extra_args: &[String],
) -> Result<PathBuf, String> {
    let mut cmd = Command::new(bin);
    cmd.args([
        "-f",
        "ba/bestaudio",
        "--extract-audio",
        "--audio-format",
        audio_format,
        "--audio-quality",
        quality,
        "--no-playlist",
        "--write-thumbnail",
        "--convert-thumbnails",
        "jpg",
        "--print",
        "after_move:filepath",
        "-o",
        output_template,
        url,
    ]);
    cmd.args(extra_args);
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", bin, e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp download failed: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let filepath = stdout.lines().next().map(|l| l.trim().to_string());

    match filepath {
        Some(path) if !path.is_empty() => Ok(PathBuf::from(path)),
        _ => Err("yt-dlp did not return a filepath".to_string()),
    }
}

fn search_url(bin: &str, query: &str, extra_args: &[String]) -> Result<String, String> {
    // Try ytsearch first (ytmsearch is not always supported)
    let search_query = format!("ytsearch1:{}", query);

    let mut cmd = Command::new(bin);
    cmd.args([
        "--flat-playlist",
        "--print",
        "%(url)s",
        "--max-downloads",
        "1",
        "--skip-download",
        &search_query,
    ]);
    cmd.args(extra_args);
    let output = cmd
        .output()
        .map_err(|e| format!("failed to run {}: {}", bin, e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("yt-dlp search failed: {}", stderr));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let url = stdout.lines().next().map(|l| l.trim().to_string());

    match url {
        Some(u) if !u.is_empty() => Ok(u),
        _ => Err(format!("no audio result found for query: {}", query)),
    }
}

// ---------------------------------------------------------------------------
// Metadata matching
// ---------------------------------------------------------------------------

fn normalize(s: &str) -> String {
    let s = s.to_lowercase();
    let s: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c.is_whitespace() {
                c
            } else {
                ' '
            }
        })
        .collect();
    s.split_whitespace().collect::<Vec<&str>>().join(" ")
}

fn string_similarity(a: &str, b: &str) -> f32 {
    let a = normalize(a);
    let b = normalize(b);

    if a == b {
        return 1.0;
    }
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }

    use std::collections::HashSet;
    let a_words: HashSet<&str> = a.split_whitespace().collect();
    let b_words: HashSet<&str> = b.split_whitespace().collect();

    let intersection = a_words.intersection(&b_words).count();
    let union = a_words.union(&b_words).count();

    if union == 0 {
        return 0.0;
    }
    intersection as f32 / union as f32
}

fn duration_score(a: Option<u32>, b: Option<u32>) -> f32 {
    match (a, b) {
        (Some(a), Some(b)) => {
            let diff = a.abs_diff(b) as f32;
            if diff == 0.0 {
                1.0
            } else if diff <= 2.0 {
                0.95
            } else if diff <= 5.0 {
                0.75
            } else if diff <= 10.0 {
                0.5
            } else {
                0.0
            }
        }
        (None, None) => 0.5,
        _ => 0.3,
    }
}

fn score_candidate(probe: &ProbeResult, candidate: &Track) -> f32 {
    let mut score = 0.0;

    let title_sim = string_similarity(&probe.title, &candidate.title);
    score += title_sim * 0.40;

    let probe_artist = probe.artist.as_deref().unwrap_or("");
    let candidate_artist = candidate.artists.first().cloned().unwrap_or_default();
    let artist_sim = string_similarity(probe_artist, &candidate_artist);
    score += artist_sim * 0.30;

    let album_sim = match (&probe.album, &candidate.album) {
        (Some(p), Some(c)) => string_similarity(p, c),
        (None, None) => 0.5,
        _ => 0.2,
    };
    score += album_sim * 0.15;

    score += duration_score(probe.duration_secs, candidate.duration_secs) * 0.15;

    if candidate.isrc.is_some() {
        score += 0.1;
    }

    score.clamp(0.0, 1.0)
}

fn pick_best<'a>(
    probe: &ProbeResult,
    candidates: &'a [MatchCandidate],
    threshold: f32,
) -> Option<&'a MatchCandidate> {
    let mut best: Option<&'a MatchCandidate> = None;
    let mut best_score = threshold;

    for cand in candidates {
        let score = score_candidate(probe, &cand.track);
        if score > best_score {
            best_score = score;
            best = Some(cand);
        }
    }

    best
}

// ---------------------------------------------------------------------------
// Metadata providers (via curl HTTP)
// ---------------------------------------------------------------------------

fn fetch_musicbrainz(probe: &ProbeResult) -> Result<Vec<MatchCandidate>, String> {
    let artist = probe.artist.as_deref().unwrap_or("");
    let title = &probe.title;

    if title.is_empty() {
        return Ok(Vec::new());
    }

    let query = if !artist.is_empty() {
        format!(r#"artist:"{}" AND recording:"{}"#, artist, title)
    } else {
        format!(r#"recording:"{}"#, title)
    };

    let url = format!(
        "https://musicbrainz.org/ws/2/recording/?query={}&fmt=json&limit=10",
        url_encode(&query)
    );

    let resp = http_get(&url)?;

    let mut candidates = Vec::new();

    // Find "recordings" array and extract each object
    let marker = "\"recordings\":";
    if let Some(pos) = resp.find(marker) {
        let after = &resp[pos + marker.len()..];
        let arr_start = after.find('[').unwrap_or(0);
        let arr_content = &after[arr_start..];

        let mut depth = 0i32;
        let mut obj_start: Option<usize> = None;
        for (i, c) in arr_content.char_indices() {
            match c {
                '{' => {
                    if depth == 0 {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(start) = obj_start {
                            let obj_str = &arr_content[start..=i];
                            if let Some(track) = parse_mb_recording(obj_str, probe) {
                                let score = score_candidate(probe, &track);
                                candidates.push(MatchCandidate {
                                    track,
                                    score,
                                    provider: "musicbrainz".to_string(),
                                });
                            }
                            obj_start = None;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(candidates)
}

fn parse_mb_recording(obj_str: &str, probe: &ProbeResult) -> Option<Track> {
    let title = json_get_str(obj_str, "title")?;

    let length_ms = json_get_num(obj_str, "length");
    let duration_secs = length_ms.map(|ms| (ms / 1000.0) as u32);

    Some(Track {
        title,
        artists: vec!["Unknown".to_string()],
        album: None,
        album_artist: None,
        track_number: None,
        track_total: None,
        year: None,
        genre: None,
        isrc: None,
        duration_secs,
        cover_url: probe.thumbnail.clone(),
        youtube_id: Some(probe.video_id.clone()),
    })
}

fn fetch_deezer(probe: &ProbeResult) -> Result<Vec<MatchCandidate>, String> {
    let artist = probe.artist.as_deref().unwrap_or("");
    let title = &probe.title;

    if title.is_empty() {
        return Ok(Vec::new());
    }

    let query = if !artist.is_empty() {
        format!(r#"artist:"{}" track:"{}"#, artist, title)
    } else {
        title.clone()
    };

    let url = format!(
        "https://api.deezer.com/search/track?q={}&limit=10",
        url_encode(&query)
    );

    let resp = http_get(&url)?;

    let mut candidates = Vec::new();

    let marker = "\"data\":";
    if let Some(pos) = resp.find(marker) {
        let after = &resp[pos + marker.len()..];
        let arr_start = after.find('[').unwrap_or(0);
        let arr_content = &after[arr_start..];

        let mut depth = 0i32;
        let mut obj_start: Option<usize> = None;
        for (i, c) in arr_content.char_indices() {
            match c {
                '{' => {
                    if depth == 0 {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(start) = obj_start {
                            let obj_str = &arr_content[start..=i];
                            if let Some(track) = parse_deezer_track(obj_str, probe) {
                                let score = score_candidate(probe, &track);
                                candidates.push(MatchCandidate {
                                    track,
                                    score,
                                    provider: "deezer".to_string(),
                                });
                            }
                            obj_start = None;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(candidates)
}

fn parse_deezer_track(obj_str: &str, probe: &ProbeResult) -> Option<Track> {
    let title = json_get_str(obj_str, "title")?;
    let duration = json_get_num(obj_str, "duration").map(|d| d as u32);
    let isrc = json_get_str(obj_str, "isrc");

    let artist = extract_deezer_field(obj_str, "artist", "name");
    let album = extract_deezer_field(obj_str, "album", "title");
    let cover_url = extract_deezer_cover(obj_str);
    let release_date = json_get_str(obj_str, "release_date");
    let year = release_date
        .as_deref()
        .and_then(|d| d.split('-').next())
        .and_then(|y| y.parse::<i32>().ok());

    Some(Track {
        title,
        artists: artist.map(|a| vec![a]).unwrap_or_default(),
        album,
        album_artist: None,
        track_number: None,
        track_total: None,
        year,
        genre: None,
        isrc,
        duration_secs: duration,
        cover_url,
        youtube_id: Some(probe.video_id.clone()),
    })
}

fn extract_deezer_field(obj_str: &str, obj_key: &str, field_key: &str) -> Option<String> {
    let marker = format!("\"{}\":{{", obj_key);
    if let Some(pos) = obj_str.find(&marker) {
        let after = &obj_str[pos + marker.len()..];
        json_get_str(after, field_key)
    } else {
        None
    }
}

fn extract_deezer_cover(obj_str: &str) -> Option<String> {
    let marker = "\"album\":{";
    if let Some(pos) = obj_str.find(marker) {
        let after = &obj_str[pos + marker.len()..];
        json_get_str(after, "cover_big").or_else(|| json_get_str(after, "cover_medium"))
    } else {
        None
    }
}

// ---------------------------------------------------------------------------
// Spotify metadata provider (requires client_id + client_secret)
// ---------------------------------------------------------------------------

// Simple wrapper since we can't have borrowed fields easily
#[derive(Clone, Default)]
struct SpotifyState {
    token: Option<String>,
    token_time: Option<std::time::Instant>,
    token_ttl: u64,
}

impl SpotifyState {
    fn token_valid(&self) -> bool {
        match (&self.token_time, self.token_ttl) {
            (Some(t), ttl) if ttl > 0 => t.elapsed().as_secs() < ttl.saturating_sub(60),
            _ => false,
        }
    }
}

fn fetch_spotify_token(
    client_id: &str,
    client_secret: &str,
    state: &mut SpotifyState,
) -> Result<String, String> {
    // Return cached token if still valid
    if state.token_valid() {
        if let Some(t) = &state.token {
            return Ok(t.clone());
        }
    }

    let params = [
        ("grant_type", "client_credentials"),
        ("client_id", client_id),
        ("client_secret", client_secret),
    ];

    // Build form body manually
    let body: String = params
        .iter()
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let output = Command::new("curl")
        .args([
            "-sS",
            "-L",
            "--max-time",
            "15",
            "-X",
            "POST",
            "-H",
            "Content-Type: application/x-www-form-urlencoded",
            "-d",
            &body,
            "https://accounts.spotify.com/api/token",
        ])
        .output()
        .map_err(|e| format!("failed to run curl: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("Spotify token request failed: {}", stderr));
    }

    let resp_str = String::from_utf8_lossy(&output.stdout);
    let access_token = json_get_str(&resp_str, "access_token")
        .ok_or_else(|| format!("Spotify token response missing access_token: {}", resp_str))?;
    let expires_in = json_get_num(&resp_str, "expires_in").unwrap_or(3600.0) as u64;

    state.token = Some(access_token.clone());
    state.token_time = Some(std::time::Instant::now());
    state.token_ttl = expires_in;

    Ok(access_token)
}

fn fetch_spotify(
    probe: &ProbeResult,
    client_id: &str,
    client_secret: &str,
    state: &mut SpotifyState,
) -> Result<Vec<MatchCandidate>, String> {
    if client_id.is_empty() || client_secret.is_empty() {
        return Ok(Vec::new());
    }

    let artist = probe.artist.as_deref().unwrap_or("");
    let title = &probe.title;

    if title.is_empty() {
        return Ok(Vec::new());
    }

    let token = fetch_spotify_token(client_id, client_secret, state)?;

    let query = if !artist.is_empty() {
        format!(r#"artist:"{}" track:"{}"#, artist, title)
    } else {
        title.clone()
    };

    let url = format!(
        "https://api.spotify.com/v1/search?q={}&type=track&limit=10&market=from_token",
        url_encode(&query)
    );

    let resp = http_get_with_header(&url, &format!("Authorization: Bearer {}", token))?;

    // Check for 401 (token expired) - retry once
    if resp.contains("\"error\":") && resp.contains("401") {
        state.token = None; // invalidate cache
        let _token = fetch_spotify_token(client_id, client_secret, state)?;
        return fetch_spotify(probe, client_id, client_secret, state);
    }

    let mut candidates = Vec::new();

    // Find "tracks" -> "items" array
    let tracks_marker = "\"tracks\":{";
    if let Some(pos) = resp.find(tracks_marker) {
        let after = &resp[pos + tracks_marker.len()..];
        let items_marker = "\"items\":";
        if let Some(items_pos) = after.find(items_marker) {
            let after_items = &after[items_pos + items_marker.len()..];
            let arr_start = after_items.find('[').unwrap_or(0);
            let arr_content = &after_items[arr_start..];

            let mut depth = 0i32;
            let mut obj_start: Option<usize> = None;
            for (i, c) in arr_content.char_indices() {
                match c {
                    '{' => {
                        if depth == 0 {
                            obj_start = Some(i);
                        }
                        depth += 1;
                    }
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            if let Some(start) = obj_start {
                                let obj_str = &arr_content[start..=i];
                                if let Some(track) = parse_spotify_track(obj_str, probe) {
                                    let score = score_candidate(probe, &track);
                                    candidates.push(MatchCandidate {
                                        track,
                                        score,
                                        provider: "spotify".to_string(),
                                    });
                                }
                                obj_start = None;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    Ok(candidates)
}

fn parse_spotify_track(obj_str: &str, probe: &ProbeResult) -> Option<Track> {
    let title = json_get_str(obj_str, "name")?;
    let duration_ms = json_get_num(obj_str, "duration_ms");
    let duration_secs = duration_ms.map(|ms| (ms / 1000.0) as u32);
    let isrc = json_get_str(obj_str, "isrc");

    // Artists array
    let artists = extract_spotify_artists(obj_str);
    let _primary_artist = artists.first().cloned().unwrap_or_default();

    // Album object
    let album = extract_spotify_field(obj_str, "album", "name");
    let release_date = extract_spotify_field(obj_str, "album", "release_date");
    let year = release_date
        .as_deref()
        .and_then(|d| d.split('-').next())
        .and_then(|y| y.parse::<i32>().ok());
    let cover_url = extract_spotify_cover(obj_str);

    Some(Track {
        title,
        artists,
        album,
        album_artist: None,
        track_number: None,
        track_total: None,
        year,
        genre: None,
        isrc,
        duration_secs,
        cover_url,
        youtube_id: Some(probe.video_id.clone()),
    })
}

fn extract_spotify_artists(obj_str: &str) -> Vec<String> {
    let mut artists = Vec::new();
    let marker = "\"artists\":[";
    let mut pos = 0;
    while let Some(found) = obj_str[pos..].find(marker) {
        let arr_start = pos + found + marker.len();
        let arr_content = &obj_str[arr_start..];
        // Find closing ]
        let mut depth = 0i32;
        let mut arr_end = None;
        for (i, c) in arr_content.char_indices() {
            match c {
                '[' => depth += 1,
                ']' => {
                    depth -= 1;
                    if depth == 0 {
                        arr_end = Some(i);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(end) = arr_end {
            let items = &arr_content[..end];
            // Extract each artist object's name
            let mut depth = 0i32;
            let mut obj_start: Option<usize> = None;
            for (i, c) in items.char_indices() {
                match c {
                    '{' => {
                        if depth == 0 {
                            obj_start = Some(i);
                        }
                        depth += 1;
                    }
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            if let Some(start) = obj_start {
                                if let Some(name) = json_get_str(&items[start..=i], "name") {
                                    artists.push(name);
                                }
                                obj_start = None;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        pos = arr_start;
    }
    artists
}

fn extract_spotify_field(obj_str: &str, obj_key: &str, field_key: &str) -> Option<String> {
    let marker = format!("\"{}\":{{", obj_key);
    if let Some(pos) = obj_str.find(&marker) {
        let after = &obj_str[pos + marker.len()..];
        json_get_str(after, field_key)
    } else {
        None
    }
}

fn extract_spotify_cover(obj_str: &str) -> Option<String> {
    // Find album.images[0].url
    let album_marker = "\"album\":{";
    if let Some(pos) = obj_str.find(album_marker) {
        let after = &obj_str[pos + album_marker.len()..];
        let images_marker = "\"images\":[";
        if let Some(images_pos) = after.find(images_marker) {
            let after_images = &after[images_pos + images_marker.len()..];
            let arr_start = after_images.find('[').unwrap_or(0);
            let arr_content = &after_images[arr_start..];
            // Find first object
            let mut depth = 0i32;
            let mut obj_start: Option<usize> = None;
            for (i, c) in arr_content.char_indices() {
                match c {
                    '{' => {
                        if depth == 0 {
                            obj_start = Some(i);
                        }
                        depth += 1;
                    }
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            if let Some(start) = obj_start {
                                return json_get_str(&arr_content[start..=i], "url");
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Lyrics providers
// ---------------------------------------------------------------------------

fn fetch_lrclib(
    artist: &str,
    title: &str,
    duration_secs: Option<u32>,
) -> Result<Option<Lyrics>, String> {
    let mut url = format!(
        "https://lrclib.net/api/search?q={}&track_name={}",
        url_encode(artist),
        url_encode(title)
    );

    if let Some(d) = duration_secs {
        url.push_str(&format!("&duration={}", d));
    }

    let resp = http_get(&url)?;

    if let Some(synced) = json_get_str(&resp, "synced_lyrics") {
        if !synced.is_empty() {
            return Ok(Some(Lyrics {
                synced: Some(synced.clone()),
                plain: Some(synced),
            }));
        }
    }
    if let Some(plain) = json_get_str(&resp, "plain_lyrics") {
        if !plain.is_empty() {
            return Ok(Some(Lyrics {
                synced: None,
                plain: Some(plain),
            }));
        }
    }

    Ok(None)
}

fn fetch_neteyase(artist: &str, title: &str) -> Result<Option<Lyrics>, String> {
    let query = format!("{} {}", artist, title);
    let url = format!(
        "https://music.163.com/api/search/get?s={}&type=1&limit=5",
        url_encode(&query)
    );

    let resp = http_get(&url)?;

    let song_id = json_get_str(&resp, "id");

    if let Some(id) = song_id {
        let lyric_url = format!(
            "https://music.163.com/api/song/lyric?id={}&lv=1&kv=1&tv=-1",
            id
        );
        let lyric_resp = http_get(&lyric_url)?;

        if let Some(lyric) = json_get_str(&lyric_resp, "lyric") {
            if !lyric.trim().is_empty() {
                return Ok(Some(Lyrics {
                    synced: Some(lyric.clone()),
                    plain: Some(lyric),
                }));
            }
        }
    }

    Ok(None)
}

fn fetch_genius(
    artist: &str,
    title: &str,
    access_token: Option<&String>,
) -> Result<Option<Lyrics>, String> {
    let token = match access_token {
        Some(t) if !t.is_empty() => t.as_str(),
        _ => return Ok(None), // Genius requires a token
    };

    let query = format!("{} {}", artist, title);
    let url = format!("https://api.genius.com/search?q={}", url_encode(&query));

    let resp = http_get_with_header(&url, &format!("Authorization: Bearer {}", token))?;

    // Find first hit -> result
    let hits_marker = "\"hits\":[";
    if let Some(pos) = resp.find(hits_marker) {
        let after = &resp[pos + hits_marker.len()..];
        let arr_start = after.find('[').unwrap_or(0);
        let arr_content = &after[arr_start..];

        // Find first { }
        let mut depth = 0i32;
        let mut obj_start: Option<usize> = None;
        for (i, c) in arr_content.char_indices() {
            match c {
                '{' => {
                    if depth == 0 {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(start) = obj_start {
                            let hit_obj = &arr_content[start..=i];
                            // Find result object inside hit
                            if let Some(result_obj) = extract_json_field_obj(hit_obj, "result") {
                                let _song_title =
                                    json_get_str(&result_obj, "title").unwrap_or_default();
                                let song_url = json_get_str(&result_obj, "url");

                                if let Some(url) = song_url {
                                    // Fetch the song page HTML to extract lyrics
                                    let html = http_get(&url)?;
                                    if let Some(lyrics) = extract_genius_lyrics(&html) {
                                        if !lyrics.trim().is_empty() {
                                            return Ok(Some(Lyrics {
                                                synced: None,
                                                plain: Some(lyrics),
                                            }));
                                        }
                                    }
                                }
                                break; // Only try first hit
                            }
                            obj_start = None;
                        }
                    }
                }
                _ => {}
            }
        }
    }

    Ok(None)
}

/// Extract a nested JSON object field as a raw string (for navigating hit->result)
fn extract_json_field_obj(obj_str: &str, key: &str) -> Option<String> {
    let marker = format!("\"{}\":{{", key);
    if let Some(pos) = obj_str.find(&marker) {
        let after = &obj_str[pos + marker.len()..];
        let mut depth = 0i32;
        let mut obj_start: Option<usize> = None;
        for (i, c) in after.char_indices() {
            match c {
                '{' => {
                    if depth == 0 {
                        obj_start = Some(i);
                    }
                    depth += 1;
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        if let Some(start) = obj_start {
                            return Some(after[start..=i].to_string());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    None
}

/// Extract lyrics from Genius song page HTML
fn extract_genius_lyrics(html: &str) -> Option<String> {
    // Genius puts lyrics in <div class="lyrics"> or similar containers
    let patterns = ["<div class=\"lyrics\">", "<div class=\"Lyrics__Container"];

    for pattern in &patterns {
        if let Some(_re) = regex_lite(pattern) {
            // Simple approach: find the div and extract text between tags
            if let Some(content) = extract_div_content(html, pattern) {
                let text = strip_html_tags(&content);
                if !text.trim().is_empty() {
                    return Some(text);
                }
            }
        }
    }

    None
}

/// Simple regex-like finder for div content (no regex crate dependency)
fn extract_div_content(html: &str, _pattern: &str) -> Option<String> {
    // Look for <div class="lyrics"> or similar
    let start_markers = [
        r#"<div class="lyrics">"#,
        r#"<div class="Lyrics__Container"#,
    ];

    for start_marker in &start_markers {
        if let Some(pos) = html.find(start_marker) {
            let after = &html[pos + start_marker.len()..];
            // Find matching closing </div>
            let mut depth = 0i32;
            let mut end_pos = None;
            for (i, c) in after.char_indices() {
                if c == '<' && after[i..].starts_with("</div>") && depth == 0 {
                    end_pos = Some(i);
                    break;
                }
                if c == '{' {
                    depth += 1;
                }
                if c == '}' {
                    depth -= 1;
                }
            }
            if let Some(end) = end_pos {
                return Some(after[..end].to_string());
            }
        }
    }
    None
}

/// Strip HTML tags from a string
fn strip_html_tags(html: &str) -> String {
    let mut result = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => result.push(c),
            _ => {}
        }
    }
    // Decode common entities
    let result = result
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&#x27;", "'")
        .replace("&#x2F;", "/");
    // Collapse multiple newlines
    let result = result.replace("\r\n", "\n").replace("\r", "\n");
    let mut collapsed = String::new();
    let mut prev_newline = false;
    for c in result.chars() {
        if c == '\n' {
            if !prev_newline {
                collapsed.push(c);
            }
            prev_newline = true;
        } else {
            collapsed.push(c);
            prev_newline = false;
        }
    }
    collapsed.trim().to_string()
}

/// Placeholder for regex without the regex crate (returns None to keep it simple)
fn regex_lite(_pattern: &str) -> Option<()> {
    Some(())
}

// ---------------------------------------------------------------------------
// Tag writing (manual ID3v2 for MP3)
// ---------------------------------------------------------------------------

fn write_id3_tags(
    file_path: &Path,
    track: &Track,
    cover: Option<&CoverArt>,
    lyrics: Option<&Lyrics>,
) -> Result<(), String> {
    let mut frames = Vec::new();

    if !track.title.is_empty() {
        frames.push(make_id3_frame("TIT2", &track.title));
    }
    if !track.artists.is_empty() {
        frames.push(make_id3_frame("TPE1", &track.artists.join(" / ")));
    }
    if let Some(album) = &track.album {
        frames.push(make_id3_frame("TALB", album));
    }
    if let Some(aa) = &track.album_artist {
        frames.push(make_id3_frame("TPE2", aa));
    }
    if let Some(tn) = track.track_number {
        let trck = if let Some(total) = track.track_total {
            format!("{}/{}", tn, total)
        } else {
            tn.to_string()
        };
        frames.push(make_id3_frame("TRCK", &trck));
    }
    if let Some(year) = track.year {
        frames.push(make_id3_frame("TYER", &year.to_string()));
    }
    if let Some(genre) = &track.genre {
        frames.push(make_id3_frame("TCON", genre));
    }
    if let Some(isrc) = &track.isrc {
        frames.push(make_id3_frame("TSRC", isrc));
    }
    if let Some(ytid) = &track.youtube_id {
        frames.push(make_id3_frame_wxxx("YTM_ID", ytid));
    }
    if let Some(lyrics) = &lyrics {
        if let Some(plain) = &lyrics.plain {
            frames.push(make_id3_frame_uslt(plain));
        }
    }
    if let Some(cover) = cover {
        frames.push(make_id3_frame_apic(cover));
    }

    let frame_size: usize = frames.iter().map(|f| f.len()).sum();

    // ID3v2 header
    let mut tag_data = Vec::new();
    tag_data.extend_from_slice(b"ID3");
    tag_data.push(3); // version
    tag_data.push(0); // revision
    tag_data.push(0); // flags
    let size_bytes = encode_synchsafe(frame_size as u32);
    tag_data.extend_from_slice(&size_bytes);

    for frame in frames {
        tag_data.extend_from_slice(&frame);
    }

    // Prepend to file
    let existing = fs::read(file_path).map_err(|e| format!("cannot read file: {}", e))?;
    let mut new_file = Vec::new();
    new_file.extend_from_slice(&tag_data);
    new_file.extend_from_slice(&existing);
    fs::write(file_path, &new_file).map_err(|e| format!("cannot write file: {}", e))?;

    Ok(())
}

fn make_id3_frame(frame_id: &str, content: &str) -> Vec<u8> {
    let mut frame = Vec::new();
    frame.extend_from_slice(frame_id.as_bytes());
    let content_bytes = content.as_bytes();
    let size = content_bytes.len() + 1;
    let size_bytes = encode_synchsafe(size as u32);
    frame.extend_from_slice(&size_bytes);
    frame.push(0);
    frame.push(0);
    frame.push(0x03);
    frame.extend_from_slice(content_bytes);
    frame
}

fn make_id3_frame_wxxx(frame_id: &str, url: &str) -> Vec<u8> {
    let mut frame = Vec::new();
    frame.extend_from_slice(frame_id.as_bytes());
    let mime = b"application/octet-stream";
    let url_bytes = url.as_bytes();
    let content_len = 1 + mime.len() + 1 + url_bytes.len();
    let size_bytes = encode_synchsafe(content_len as u32);
    frame.extend_from_slice(&size_bytes);
    frame.push(0);
    frame.push(0);
    frame.push(0x03);
    frame.extend_from_slice(mime);
    frame.push(0);
    frame.extend_from_slice(url_bytes);
    frame
}

fn make_id3_frame_uslt(lyrics: &str) -> Vec<u8> {
    let mut frame = Vec::new();
    frame.extend_from_slice(b"USLT");
    let lang = b"eng";
    let lyrics_bytes = lyrics.as_bytes();
    let content_len = 1 + 3 + 1 + lyrics_bytes.len();
    let size_bytes = encode_synchsafe(content_len as u32);
    frame.extend_from_slice(&size_bytes);
    frame.push(0);
    frame.push(0);
    frame.push(0x03);
    frame.extend_from_slice(lang);
    frame.push(0);
    frame.extend_from_slice(lyrics_bytes);
    frame
}

fn make_id3_frame_apic(cover: &CoverArt) -> Vec<u8> {
    let mut frame = Vec::new();
    frame.extend_from_slice(b"APIC");
    let mime_bytes = cover.mime_type.as_bytes();
    let picture_type: [u8; 1] = [0x03];
    let data = &cover.data;
    let content_len = 1 + mime_bytes.len() + 1 + 1 + 1 + data.len();
    let size_bytes = encode_synchsafe(content_len as u32);
    frame.extend_from_slice(&size_bytes);
    frame.push(0);
    frame.push(0);
    frame.push(0x03);
    frame.extend_from_slice(mime_bytes);
    frame.push(0);
    frame.extend_from_slice(&picture_type);
    frame.push(0);
    frame.extend_from_slice(data);
    frame
}

fn encode_synchsafe(mut n: u32) -> [u8; 4] {
    let mut result = [0u8; 4];
    for i in 0..4 {
        result[3 - i] = (n & 0x7F) as u8;
        n >>= 7;
    }
    result
}

#[allow(dead_code)]
fn write_mp4_tags(
    _file_path: &Path,
    _track: &Track,
    _cover: Option<&CoverArt>,
    _lyrics: Option<&Lyrics>,
) -> Result<(), String> {
    // MP4 atom tag writing not yet implemented
    Ok(())
}

// ---------------------------------------------------------------------------
// Path templates
// ---------------------------------------------------------------------------

fn sanitize(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0' => result.push('_'),
            c => result.push(c),
        }
    }
    let result = result.trim_end_matches('.').trim_end().to_string();
    if result.is_empty() {
        "Unknown".to_string()
    } else {
        result
    }
}

fn render_template(template: &str, track: &Track) -> String {
    let album_artist = track
        .album_artist
        .clone()
        .or_else(|| track.artists.first().cloned())
        .unwrap_or_default();
    let artist = track.artists.first().cloned().unwrap_or_default();
    let album = track.album.clone().unwrap_or_default();

    let mut result = template.to_string();
    result = result.replace("{album_artist}", &album_artist);
    result = result.replace("{album}", &album);
    result = result.replace("{title}", &track.title);
    result = result.replace("{artist}", &artist);
    result = result.replace(
        "{track}",
        &track
            .track_number
            .map(|n| n.to_string())
            .unwrap_or_else(|| "0".to_string()),
    );
    result = result.replace(
        "{track:02d}",
        &track
            .track_number
            .map(|n| format!("{:02}", n))
            .unwrap_or_else(|| "00".to_string()),
    );
    result = result.replace(
        "{year}",
        &track
            .year
            .map(|y| y.to_string())
            .unwrap_or_else(|| "0000".to_string()),
    );
    result
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

fn cmd_download(args: &[String]) -> Result<(), String> {
    let mut inputs = Vec::new();
    let mut audio_format = "m4a";
    let mut quality = "best";
    let mut output_dir = None;
    let mut template: Option<String> = None;
    let mut providers_str = "musicbrainz,deezer,spotify".to_string();
    let mut lyrics_str = "lrclib,netease".to_string();
    let mut no_lyrics = false;
    let mut dry_run = false;
    let mut _playlist = false;
    let mut force = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--format" => {
                i += 1;
                audio_format = &args[i];
            }
            "--quality" => {
                i += 1;
                quality = &args[i];
            }
            "--output" => {
                i += 1;
                output_dir = Some(args[i].clone());
            }
            "--template" => {
                i += 1;
                template = Some(args[i].clone());
            }
            "--providers" => {
                i += 1;
                providers_str = args[i].clone();
            }
            "--lyrics" => {
                i += 1;
                lyrics_str = args[i].clone();
            }
            "--no-lyrics" => no_lyrics = true,
            "--dry-run" => dry_run = true,
            "--playlist" => _playlist = true,
            "--force" => force = true,
            s if !s.starts_with("--") => inputs.push(s.to_string()),
            _ => return Err(format!("Unknown option: {}", args[i])),
        }
        i += 1;
    }

    if inputs.is_empty() {
        return Err("No input URL or query provided".to_string());
    }

    let config = Config::load()?;
    let ytdlp_bin = &config.ytdlp_bin;

    match check_yt_dlp(ytdlp_bin, &config.ytdlp_extra_args) {
        Ok(v) => println!("yt-dlp: {}", v),
        Err(e) => return Err(format!("yt-dlp not found: {}", e)),
    }

    let out_dir = match output_dir {
        Some(d) => PathBuf::from(d),
        None => config.resolved_output_dir()?,
    };

    let providers: Vec<&str> = providers_str
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();
    let lyrics_providers: Vec<&str> = lyrics_str
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let tmpl = template.unwrap_or_else(|| config.template.clone());

    // Mutable Spotify token state (shared across all downloads)
    let mut spotify_state = SpotifyState::default();
    let genius_token = if config.genius_token.is_empty() {
        None
    } else {
        Some(&config.genius_token)
    };

    for input in &inputs {
        let urls = if input.starts_with("http") {
            vec![input.clone()]
        } else {
            match search_url(ytdlp_bin, input, &config.ytdlp_extra_args) {
                Ok(u) => vec![u],
                Err(e) => {
                    println!("Error resolving '{}': {}", input, e);
                    continue;
                }
            }
        };

        for url in urls {
            if let Err(e) = process_single(
                &url,
                audio_format,
                quality,
                &out_dir,
                &tmpl,
                &providers,
                &lyrics_providers,
                &config,
                dry_run,
                force,
                no_lyrics,
                &mut spotify_state,
                genius_token,
            ) {
                println!("Error processing {}: {}", url, e);
            }
        }
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn process_single(
    url: &str,
    audio_format: &str,
    quality: &str,
    out_dir: &Path,
    template: &str,
    providers: &[&str],
    lyrics_providers: &[&str],
    config: &Config,
    dry_run: bool,
    force: bool,
    no_lyrics: bool,
    spotify_state: &mut SpotifyState,
    genius_token: Option<&String>,
) -> Result<(), String> {
    println!("Processing: {}", url);

    let probe = match probe_yt_dlp(&config.ytdlp_bin, url, &config.ytdlp_extra_args) {
        Ok(p) => p,
        Err(e) => return Err(format!("probe failed: {}", e)),
    };

    if !probe.has_audio {
        return Err("no audio-only stream available".to_string());
    }

    let mut all_candidates: Vec<MatchCandidate> = Vec::new();

    if providers.contains(&"musicbrainz") {
        if let Ok(cands) = fetch_musicbrainz(&probe) {
            all_candidates.extend(cands);
        }
    }
    if providers.contains(&"deezer") {
        if let Ok(cands) = fetch_deezer(&probe) {
            all_candidates.extend(cands);
        }
    }
    if providers.contains(&"spotify") {
        if let Ok(cands) = fetch_spotify(
            &probe,
            &config.spotify_client_id,
            &config.spotify_client_secret,
            spotify_state,
        ) {
            all_candidates.extend(cands);
        }
    }

    let fallback_track = Track {
        title: probe.title.clone(),
        artists: probe
            .artist
            .as_ref()
            .map(|a| vec![a.clone()])
            .unwrap_or_default(),
        album: probe.album.clone(),
        album_artist: probe.artist.clone(),
        track_number: None,
        track_total: None,
        year: probe.release_year,
        genre: None,
        isrc: None,
        duration_secs: probe.duration_secs,
        cover_url: probe.thumbnail.clone(),
        youtube_id: Some(probe.video_id.clone()),
    };
    all_candidates.push(MatchCandidate {
        track: fallback_track,
        score: 0.5,
        provider: "youtube".to_string(),
    });

    let threshold = config.confidence_threshold;
    let best = pick_best(&probe, &all_candidates, threshold);

    let track = match best {
        Some(bc) => {
            println!(
                "Matched '{}' via {} (score={:.2})",
                bc.track.title, bc.provider, bc.score
            );
            bc.track.clone()
        }
        None => {
            println!("No match above threshold, using YouTube metadata");
            all_candidates.last().unwrap().track.clone()
        }
    };

    if dry_run {
        println!("\n=== DRY RUN ===");
        println!("URL: {}", url);
        println!("Title: {}", track.title);
        println!("Artist: {}", track.artists.join(", "));
        println!("Album: {:?}", track.album);
        let rendered = render_template(template, &track);
        let safe: Vec<String> = rendered.split('/').map(sanitize).collect();
        let mut path = out_dir.to_path_buf();
        for part in &safe {
            path.push(part);
        }
        path = path.with_extension(audio_format);
        println!("Output path: {:?}", path);
        return Ok(());
    }

    // Download audio
    let temp_name = format!(".ytmdl_temp_{}.%(ext)s", probe.video_id);
    let temp_path = out_dir.join(&temp_name);
    let temp_template_str = temp_path.to_string_lossy().to_string();

    let downloaded_path = download_audio(
        &config.ytdlp_bin,
        url,
        &temp_template_str,
        audio_format,
        quality,
        &config.ytdlp_extra_args,
    )?;

    println!("Downloaded to: {:?}", downloaded_path);

    // Fetch cover art
    let cover = if let Some(cover_url) = &track.cover_url {
        match http_get_bytes(cover_url) {
            Ok(data) => Some(CoverArt {
                data,
                mime_type: "image/jpeg".to_string(),
            }),
            Err(e) => {
                println!("Warning: cannot fetch cover art: {}", e);
                None
            }
        }
    } else {
        None
    };

    // Fetch lyrics
    let lyrics = if !no_lyrics && !lyrics_providers.is_empty() {
        let mut result = None;
        for lp in lyrics_providers {
            match *lp {
                "lrclib" => {
                    if let Ok(Some(l)) =
                        fetch_lrclib(&track.artists.join(", "), &track.title, track.duration_secs)
                    {
                        result = Some(l);
                        break;
                    }
                }
                "netease" => {
                    if let Ok(Some(l)) = fetch_neteyase(&track.artists.join(", "), &track.title) {
                        result = Some(l);
                        break;
                    }
                }
                "genius" => {
                    if let Some(token) = genius_token {
                        if let Ok(Some(l)) =
                            fetch_genius(&track.artists.join(", "), &track.title, Some(token))
                        {
                            result = Some(l);
                            break;
                        }
                    }
                }
                _ => {}
            }
        }
        result
    } else {
        None
    };

    // Write tags
    if audio_format == "mp3" {
        if let Some(cover) = &cover {
            write_id3_tags(&downloaded_path, &track, Some(cover), lyrics.as_ref())?;
        } else {
            write_id3_tags(&downloaded_path, &track, None, lyrics.as_ref())?;
        }
    } else {
        write_mp4_tags(&downloaded_path, &track, cover.as_ref(), lyrics.as_ref())?;
    }

    // Save .lrc sidecar
    if let Some(lyrics) = &lyrics {
        if let Some(synced) = &lyrics.synced {
            let lrc_path = downloaded_path.with_extension("lrc");
            fs::write(&lrc_path, synced).map_err(|e| format!("cannot write .lrc: {}", e))?;
        }
    }

    // Move to final location
    let rendered = render_template(template, &track);
    let safe: Vec<String> = rendered.split('/').map(sanitize).collect();
    let mut final_path = out_dir.to_path_buf();
    for part in &safe {
        final_path.push(part);
    }
    final_path = final_path.with_extension(audio_format);

    if !force && final_path.exists() {
        let stem = final_path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let parent = final_path.parent().unwrap().to_path_buf();
        let mut counter = 2;
        loop {
            let new_path = parent.join(format!("{} ({}).{}", stem, counter, audio_format));
            if !new_path.exists() {
                final_path = new_path;
                break;
            }
            counter += 1;
            if counter > 999 {
                return Err("too many collisions".to_string());
            }
        }
    }

    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create dir: {}", e))?;
    }

    fs::rename(&downloaded_path, &final_path).map_err(|e| format!("cannot move file: {}", e))?;

    let lrc_temp = downloaded_path.with_extension("lrc");
    if lrc_temp.exists() {
        let lrc_final = final_path.with_extension("lrc");
        fs::rename(&lrc_temp, &lrc_final).ok();
    }

    println!(
        "Saved: {:?} ({} - {})",
        final_path,
        track.artists.join(", "),
        track.title
    );

    Ok(())
}

fn cmd_search(query: &str) -> Result<(), String> {
    let config = Config::load()?;
    let ytdlp_bin = &config.ytdlp_bin;

    let url = if query.starts_with("http") {
        query.to_string()
    } else {
        match search_url(ytdlp_bin, query, &config.ytdlp_extra_args) {
            Ok(u) => u,
            Err(e) => return Err(format!("Error resolving query: {}", e)),
        }
    };

    println!("Resolved URL: {}", url);

    let probe = match probe_yt_dlp(ytdlp_bin, &url, &config.ytdlp_extra_args) {
        Ok(p) => p,
        Err(e) => return Err(format!("Error probing: {}", e)),
    };

    println!("\n--- Probe Result ---");
    println!("ID: {}", probe.video_id);
    println!("Title: {}", probe.title);
    println!("Artist: {:?}", probe.artist);
    println!("Album: {:?}", probe.album);
    println!("Duration: {:?}s", probe.duration_secs);
    println!("Year: {:?}", probe.release_year);
    println!("Has audio: {}", probe.has_audio);

    let mut candidates: Vec<MatchCandidate> = Vec::new();

    if let Ok(cands) = fetch_musicbrainz(&probe) {
        candidates.extend(cands);
    }
    if let Ok(cands) = fetch_deezer(&probe) {
        candidates.extend(cands);
    }

    let fallback = MatchCandidate {
        track: Track {
            title: probe.title.clone(),
            artists: probe
                .artist
                .as_ref()
                .map(|a| vec![a.clone()])
                .unwrap_or_default(),
            album: probe.album.clone(),
            album_artist: probe.artist.clone(),
            track_number: None,
            track_total: None,
            year: probe.release_year,
            genre: None,
            isrc: None,
            duration_secs: probe.duration_secs,
            cover_url: probe.thumbnail.clone(),
            youtube_id: Some(probe.video_id.clone()),
        },
        score: 0.5,
        provider: "youtube".to_string(),
    };
    candidates.push(fallback);

    let threshold = config.confidence_threshold;
    let best = pick_best(&probe, &candidates, threshold);

    match best {
        Some(bc) => {
            println!(
                "\n--- Best Match (score={:.2}, provider={}) ---",
                bc.score, bc.provider
            );
            println!("Title: {}", bc.track.title);
            println!("Artist: {}", bc.track.artists.join(", "));
            println!("Album: {:?}", bc.track.album);
            println!("Year: {:?}", bc.track.year);
            println!("ISRC: {:?}", bc.track.isrc);
        }
        None => println!("\nNo match above threshold {:.2}", threshold),
    }

    Ok(())
}

fn cmd_config(args: &[String]) -> Result<(), String> {
    if args.is_empty() || args[0] != "print" {
        return Err("Usage: ytmusic-dl config print".to_string());
    }
    let config = Config::load()?;
    println!("ytdlp_bin = \"{}\"", config.ytdlp_bin);
    println!("ffmpeg_bin = \"{}\"", config.ffmpeg_bin);
    println!("output_dir = \"{}\"", config.output_dir);
    println!("template = \"{}\"", config.template);
    println!("format = \"{}\"", config.format);
    println!("quality = \"{}\"", config.quality);
    println!("metadata_providers = \"{}\"", config.metadata_providers);
    println!("lyrics_providers = \"{}\"", config.lyrics_providers);
    println!("confidence_threshold = {}", config.confidence_threshold);
    println!("spotify_client_id = \"{}\"", config.spotify_client_id);
    println!(
        "spotify_client_secret = \"{}\"",
        config.spotify_client_secret
    );
    println!(
        "genius_token = \"{}\"",
        if config.genius_token.is_empty() {
            "(not set)"
        } else {
            "(set)"
        }
    );
    Ok(())
}

fn cmd_doctor() -> Result<(), String> {
    println!("=== {} doctor ===", APP_NAME);
    println!("version: {}", APP_VERSION);

    match Command::new("yt-dlp").arg("--version").output() {
        Ok(output) if output.status.success() => {
            println!("yt-dlp: {}", String::from_utf8_lossy(&output.stdout).trim());
        }
        _ => println!("yt-dlp: NOT FOUND (install with: pip install yt-dlp)"),
    }

    match Command::new("ffmpeg").arg("-version").output() {
        Ok(output) if output.status.success() => {
            let version = String::from_utf8_lossy(&output.stdout);
            let first_line = version.lines().next().unwrap_or("");
            println!("ffmpeg: {}", first_line);
        }
        _ => println!("ffmpeg: NOT FOUND"),
    }

    match Command::new("curl").arg("--version").output() {
        Ok(output) if output.status.success() => {
            println!("curl: available");
        }
        _ => println!("curl: NOT FOUND"),
    }

    match http_get("https://musicbrainz.org/ws/2/artist/?fmt=json&limit=1") {
        Ok(_) => println!("network: OK (MusicBrainz reachable)"),
        Err(e) => println!("network: FAILED ({})", e),
    }

    Ok(())
}

fn opt_field(fields: &[&str], idx: usize) -> Option<String> {
    fields.get(idx).and_then(|s| {
        let s = s.trim();
        if s.is_empty() || s == "NA" {
            None
        } else {
            Some(s.to_string())
        }
    })
}

fn url_encode(s: &str) -> String {
    let mut result = String::new();
    for byte in s.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                result.push(byte as char);
            }
            b' ' => result.push('+'),
            _ => {
                result.push('%');
                result.push_str(&format!("{:02X}", byte));
            }
        }
    }
    result
}

/// Simple shell-like splitter that respects quotes
fn shell_split(s: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;

    for ch in s.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_double => {
                escaped = true;
            }
            '\\' if !in_double => {
                current.push(ch);
            }
            '\'' if !in_double => {
                in_single = !in_single;
            }
            '"' if !in_single => {
                in_double = !in_double;
            }
            ' ' if !in_single && !in_double => {
                if !current.is_empty() {
                    result.push(current.clone());
                    current.clear();
                }
            }
            _ => current.push(ch),
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}
