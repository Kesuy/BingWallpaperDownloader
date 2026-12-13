# Implementation notes

- Settings → Storage: Official Bing CDN (default) or bing.ee123.net. The archive and Spotlight origins remain unchanged.
- ee123 requests UHD by date; 2K/1K are locally resized. Compatible existing files are reused regardless of provider.
- Bing and Spotlight naming use date and original title. Missing Spotlight titles use source filenames. Conflicts are numbered and resized variants retain their size suffix.
- Upstream publishing and synchronization workflows are archived and not executed. Automatic upstream software updates are disabled for builds without a signing key.
- Existing internal profile identifiers are retained for settings and scheduled-task compatibility.

See [NOTICE](NOTICE.md) and [LICENSE](LICENSE) for legal and source notices.
