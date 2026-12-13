# Custom edition / 定制版

Upstream: https://github.com/pandaligx/bing-wallpaper-lib (GPL-3.0), pinned 72a2ab7c845378b3198af230c4ae08bb663dd5b9. Original copyright, history and UI retained.

- Settings → Storage → Bing download source: Official Bing CDN (default) / bing.ee123.net. The archive, thumbnails and Spotlight origins remain upstream. ee123 requests UHD by date; 2K/1K are locally resized. Existing compatible files are reused regardless of provider.
- Bing filename: YYYY-MM-DD - original description.jpg; Spotlight: spotlight-YYYY-MM-DD - title.jpg. Missing title uses source file stem. Resized variants keep size suffix; conflicts are numbered; old Spotlight originals remain reusable.
- Upstream automated publishing/mirroring workflows archived rather than executed on this repository. No upstream signed auto-update key is supplied; custom builds do not auto-update to upstream releases.
- Original source remains GPL-3.0. Third-party wall images retain their respective copyrights.
