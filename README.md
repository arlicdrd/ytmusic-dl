# ytmusic-dl

Download audio from YouTube Music with metadata and lyrics, built in Rust.

**Audio-only.** Never downloads video. Enriches files with metadata from
MusicBrainz, Deezer, and Spotify, plus lyrics from LRCLIB and NetEase.

Built, tested, and released entirely via GitHub Actions.

## Features

- 🎵 **Audio-only downloads** via `yt-dlp` (`-f ba/bestaudio --extract-audio`)
- 🏷️ **Metadata matching** from MusicBrainz, Deezer, and Spotify (optional)
- 📝 **Lyrics** from LRCLIB (synced + plain) and NetEase
- 🖼️ **Cover art** embedding (ID3v2 APIC for MP3)
- 📁 **Organized library** with configurable path templates
- 🔍 **Dry-run mode** to preview matches before downloading
- ⚙️ **TOML config** with environment variable overrides
- 🦀 **Zero-dependency Rust** (stdlib only) — static musl binary
- 🚀 **GitHub Actions CI/CD** — builds, tests, and releases on every tag

## Requirements

| Tool | Purpose |
|------|---------|
| `yt-dlp` | YouTube audio extraction |
| `ffmpeg` | Audio conversion/post-processing |
| `curl` | HTTP requests for metadata/lyrics |

Install on Fedora/RHEL:

```bash
sudo dnf install yt-dlp ffmpeg curl
```

Or via pip:

```bash
pip install yt-dlp
```

## Installation

### From GitHub Releases (recommended)

Download the static binary from the [Releases](https://github.com/arlic/ytmusic-dl/releases) page:

```bash
# x86_64 Linux
curl -L https://github.com/arlic/ytmusic-dl/releases/latest/download/ytmusic-dl-x86_64-unknown-linux-musl.tar.gz | tar xz
sudo install ytmusic-dl /usr/local/bin/
```

### From source

```bash
git clone https://github.com/arlic/ytmusic-dl.git
cd ytmusic-dl
cargo build --release --target x86_64-unknown-linux-musl
```

## Usage

```bash
# Download a single track
ytmusic-dl download "https://music.youtube.com/watch?v=..."

# Download by search query
ytmusic-dl download "Queen Bohemian Rhapsody"

# Download multiple
ytmusic-dl download "URL1" "URL2" "Query 3"

# Dry run (preview match, no download)
ytmusic-dl download "URL" --dry-run

# Specify output format and directory
ytmusic-dl download "URL" --format mp3 --output ~/Music --quality best

# Custom path template
ytmusic-dl download "URL" --template "{album_artist}/{album}/{track:02d} - {title}"

# Disable lyrics
ytmusic-dl download "URL" --no-lyrics

# Overwrite existing files
ytmusic-dl download "URL" --force

# Resolve match without downloading
ytmusic-dl search "Queen Bohemian Rhapsody"

# Check dependencies
ytmusic-dl doctor

# Show config
ytmusic-dl config print
```

### Options

| Option | Default | Description |
|--------|---------|-------------|
| `--format` | `m4a` | `m4a`, `mp3`, `opus`, `flac` |
| `--quality` | `best` | `best` or `0-10` |
| `--output` | `~/Music` | Output directory |
| `--template` | `{album_artist}/{album}/{track:02d} - {title}` | Path template |
| `--providers` | `musicbrainz,deezer,spotify` | Metadata providers |
| `--lyrics` | `lrclib,netease` | Lyrics providers |
| `--no-lyrics` | false | Disable lyrics fetching |
| `--dry-run` | false | Preview only, no download |
| `--playlist` | false | Process playlists |
| `--force` | false | Overwrite existing files |

### Configuration

Config file: `~/.config/ytmusic-dl/config.toml`

```toml
[download]
format = "m4a"
quality = "best"
output_dir = "~/Music"
template = "{album_artist}/{album}/{track:02d} - {title}"

[metadata]
providers = "musicbrainz,deezer,spotify"
confidence_threshold = 0.85

[lyrics]
providers = "lrclib,netease"
embed_synced = true
save_lrc = true

[spotify]
client_id = ""
client_secret = ""

[ytdlp]
bin = "yt-dlp"
extra_args = ["--js-runtimes", "deno"]
```

Environment variables override config:

```bash
export YTMDL_SPOTIFY_CLIENT_ID="your_id"
export YTMDL_SPOTIFY_CLIENT_SECRET="your_secret"
export YTMDL_YTDLP_EXTRA_ARGS="--js-runtimes deno"
export YTMDL_OUTPUT_DIR="/mnt/music"
```

### YouTube JS runtime

YouTube frequently updates its player, requiring a JavaScript runtime for
signature solving. If downloads fail with `Signature solving failed`, install
[Deno](https://deno.land/) and add to your config:

```toml
[ytdlp]
extra_args = ["--js-runtimes", "deno"]
```

Or via env:

```bash
export YTMDL_YTDLP_EXTRA_ARGS="--js-runtimes deno --remote-components ejs:github"
```

## Metadata & Lyrics

### Metadata providers (in priority order)

| Provider | Auth | Notes |
|----------|------|-------|
| MusicBrainz | None | Always available, good coverage |
| Deezer | None | Good fallback, provides cover art |
| Spotify | Client ID/Secret | Only if credentials configured |

### Lyrics providers (in priority order)

| Provider | Auth | Notes |
|----------|------|-------|
| LRCLIB | None | Synced + plain lyrics |
| NetEase | None | Fallback (unofficial API) |
| Genius | Token | Only if `YTMDL_GENIUS_TOKEN` set |

Missing credentials cause a provider to be skipped with a warning — the app
never fails entirely due to a missing API key.

## Output

Files are tagged with:

- Title, artist, album artist, album, track/disc number, year, genre
- ISRC, source IDs (YouTube, Spotify, MusicBrainz, Deezer)
- Cover art (embedded)
- Lyrics (unsynced ID3v2 USLT for MP3)
- `.lrc` sidecar file for synced lyrics

Output layout example:

```
Music/
  Queen/
    A Night at the Opera/
      11 - Bohemian Rhapsody.m4a
      11 - Bohemian Rhapsody.lrc
```

## GitHub Actions

All builds and releases happen in GitHub Actions:

- **`.github/workflows/ci.yml`** — fmt, clippy, tests on every PR/push
- **`.github/workflows/release.yml`** — builds static musl binaries for
  `x86_64` and `aarch64`, creates a GitHub Release on tags matching `v*`

No local build steps are required for releases.

## Legal / Disclaimer

This tool is for personal use with content you have the right to access.
It does not bypass DRM or paid access controls. Users are responsible for
complying with YouTube's Terms of Service and applicable copyright law in
their jurisdiction.

The author is not responsible for misuse of this software.
