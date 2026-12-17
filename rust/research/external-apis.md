# Primary-Source Research: External HTTP APIs

## 1. MET Norway Locationforecast 2.0
- Endpoint: `https://api.met.no/weatherapi/locationforecast/2.0/complete?lat={lat:.2f}&lon={lon:.2f}`
- Requirement: Custom identifying `User-Agent` header (e.g. `NeedleMac/1.0 github.com/needle-rust`).
- Response shape: GeoJSON `Feature`:
  - `properties.meta.updated_at`, `properties.meta.units`
  - `properties.timeseries[]`:
    - `time`: ISO-8601 UTC timestamp
    - `data.instant.details`: `air_temperature`, `wind_speed`, `relative_humidity`, `air_pressure_at_sea_level`, `cloud_area_fraction`, `ultraviolet_index_clear_sky`
    - `data.next_1_hours.summary.symbol_code` & `details.precipitation_amount`
    - `data.next_6_hours.summary.symbol_code` & `details.{air_temperature_min, air_temperature_max, precipitation_amount}`

## 2. LRCLIB Synced Lyrics API
- Endpoint:
  - Exact lookup: `https://lrclib.net/api/get?track_name=...&artist_name=...&album_name=...&duration=...`
  - Search fallback: `https://lrclib.net/api/search?track_name=...&artist_name=...`
- Response fields:
  - `id`, `trackName`, `artistName`, `albumName`, `duration`, `instrumental`, `plainLyrics`, `syncedLyrics` (standard LRC `[mm:ss.xx] line` format).

## 3. Artwork Fallback Lookup
- iTunes Search API: `https://itunes.apple.com/search?term=...&entity=song&limit=3` (`artworkUrl100` upscaled to `600x600bb.jpg`).
- YouTube thumbnail pattern when video ID is extracted: `https://i.ytimg.com/vi/{video_id}/hqdefault.jpg`.
