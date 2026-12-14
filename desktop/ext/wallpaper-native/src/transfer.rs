use crate::{
    model::WallpaperEntry,
    paths,
    settings::{AppSettings, BingDownloadSource, DownloadResolution},
};
use anyhow::{Context, Result, anyhow, ensure};
use fs2::FileExt;
use gosh_dl::{DownloadEngine, DownloadOptions, DownloadState, EngineConfig};
use std::{
    fs::OpenOptions,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::sync::OnceCell;

static ENGINE: OnceCell<Arc<DownloadEngine>> = OnceCell::const_new();

pub enum ImageSource {
    Bing(WallpaperEntry),
    Spotlight(crate::spotlight::Photo),
}

impl ImageSource {
    pub fn lookup(key: &str) -> Result<Self> {
        if crate::spotlight::valid_id(key) {
            Ok(Self::Spotlight(crate::spotlight::entry(key)?))
        } else {
            Ok(Self::Bing(crate::catalog::entry(key)?))
        }
    }
}

fn bing_asset(url: &url::Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|h| h == "bing.com" || h.ends_with(".bing.com"))
}

fn ee123_asset(url: &url::Url) -> bool {
    url.scheme() == "https" && url.host_str() == Some("bing.ee123.net")
        && url.port_or_known_default() == Some(443) && url.username().is_empty() && url.password().is_none()
}

fn bing_download_url(photo: &WallpaperEntry, resolution: DownloadResolution, source: BingDownloadSource) -> String {
    match source {
        BingDownloadSource::Official => photo.download_url(resolution),
        BingDownloadSource::Ee123 => format!("https://bing.ee123.net/img/?date={}&size=UHD&imgtype=jpg", photo.date.format("%Y%m%d")),
    }
}

pub(crate) fn image_client() -> Result<&'static reqwest::Client> {
    static CLIENT: std::sync::LazyLock<Result<reqwest::Client, reqwest::Error>> =
        std::sync::LazyLock::new(|| {
            reqwest::Client::builder()
                .timeout(Duration::from_secs(25))
                .redirect(reqwest::redirect::Policy::custom(|step| {
                    let url = step.url();
                    if step.previous().len() < 8 && step.previous().first().is_some_and(|first| {
                        (bing_asset(first) && bing_asset(url)) ||
                            (ee123_asset(first) && (ee123_asset(url) || bing_asset(url))) ||
                            (crate::spotlight::allowed(first) && crate::spotlight::allowed(url))
                    })
                    {
                        step.follow()
                    } else {
                        step.error("原图重定向无效")
                    }
                }))
                .build()
        });
    CLIENT.as_ref().map_err(|e| anyhow!(e.to_string()))
}

/// Read only the original JPEG header. Bing previews and URL size hints can differ from the original.
pub async fn bing_original_size(date: String) -> Result<String> {
    const PREFIX: usize = 128 * 1024;
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);
    let _slot = SLOTS.acquire().await?;
    let entry = crate::catalog::entry(&date)?;
    let source = crate::preferences::load()?.bing_download_source;
    let url = url::Url::parse(&bing_download_url(&entry, DownloadResolution::Original, source))?;
    ensure!(bing_asset(&url) || ee123_asset(&url), "无效的必应原图地址");
    let mut response = image_client()?.get(url)
        .header(reqwest::header::RANGE, format!("bytes=0-{}", PREFIX - 1))
        .timeout(Duration::from_secs(7)).send().await?.error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        bytes.extend_from_slice(&chunk[..chunk.len().min(PREFIX - bytes.len())]);
        if let Ok(size) = imagesize::blob_size(&bytes) {
            ensure!(size.width > 0 && size.height > 0, "无效的原图尺寸");
            return Ok(format!("[{},{}]", size.width, size.height));
        }
        if bytes.len() == PREFIX { break; }
    }
    anyhow::bail!("未读取到必应原图尺寸")
}

fn check_original(path: &Path, id: &str) -> Result<()> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path)?;
    let mut digest = Sha256::new();
    std::io::copy(&mut file, &mut digest)?;
    ensure!(format!("spotlight-{:x}", digest.finalize()) == id, "聚焦原图 SHA-256 不匹配");
    Ok(())
}

// Spotlight supplies one verified original per id. Make a smaller JPEG only
// when the requested dimensions are below that original's dimensions.
fn spotlight_variant(width: u32, height: u32, resolution: DownloadResolution) -> Option<(u32, u32)> {
    let short = match resolution {
        DownloadResolution::Original => return None,
        DownloadResolution::FourK => 2160,
        DownloadResolution::TwoK => 1440,
        DownloadResolution::OneK => 1080,
    };
    let shortest = width.min(height);
    if shortest <= short { return None; }
    let scaled = |n: u32| (u64::from(n) * u64::from(short) / u64::from(shortest)) as u32;
    Some((scaled(width), scaled(height)))
}

fn save_variant(source: &Path, target: &Path, size: (u32, u32), control: &tokio::sync::watch::Sender<crate::queue::State>) -> Result<()> {
    let (width,height) = validate_image(source)?;
    ensure!(within_decode_budget(width,height), "超大图片无法安全缩放，请选择 UHD 原图下载");
    let scaled = image::ImageReader::open(source)?.with_guessed_format()?.decode()?
        .resize_exact(size.0, size.1, image::imageops::FilterType::Lanczos3);
    let mut output = tempfile::NamedTempFile::new_in(target.parent().context("找不到壁纸目录")?)?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(output.as_file_mut(), 94).encode_image(&scaled)?;
    crate::queue::commit(control)?;
    output.persist_noclobber(target).context("无法保存所选分辨率的聚焦壁纸")?;
    Ok(())
}

async fn engine() -> Result<&'static Arc<DownloadEngine>> {
    ENGINE
        .get_or_try_init(|| async {
            let root = paths::app_data_dir()?;
            let mut config = EngineConfig::default()
                .max_concurrent_downloads(4)
                .database_path(root.join("nsh-downloads.sqlite"));
            config.http.max_redirects = 0;
            Ok(DownloadEngine::new(config).await?)
        })
        .await
}

fn verify_download_ending(path: &Path) -> Result<()> {
    let reader = image::ImageReader::open(path)?.with_guessed_format()?;
    if reader.format() == Some(image::ImageFormat::Jpeg) {
        use std::io::{Read, Seek, SeekFrom};
        let mut file = std::fs::File::open(path)?;
        let mut marker = [0u8; 2];
        file.seek(SeekFrom::End(-2))?;
        file.read_exact(&mut marker)?;
        ensure!(marker == [0xff, 0xd9], "JPEG 文件未完整结束");
    }
    Ok(())
}

// Keep the decoder's allocation guard separate from the original-file save policy.
// A large JPEG can be saved byte-for-byte without allocating its full pixel buffer.
const MAX_FULL_DECODE_PIXELS: u64 = 64 * 1024 * 1024;
const MAX_LARGE_JPEG_BYTES: u64 = 256 * 1024 * 1024;

fn within_decode_budget(width: u32, height: u32) -> bool {
    width <= 16384 && height <= 16384
        && u64::from(width) * u64::from(height) <= MAX_FULL_DECODE_PIXELS
}

pub fn validate_image(path: &Path) -> Result<(u32, u32)> {
    let reader = image::ImageReader::open(path)?.with_guessed_format()?;
    let jpeg = reader.format() == Some(image::ImageFormat::Jpeg);
    let (width, height) = if jpeg {
        // Read dimensions from the JPEG header, without initializing a full decoder.
        let size = imagesize::size(path).context("无法读取 JPEG 图片尺寸")?;
        (u32::try_from(size.width)?, u32::try_from(size.height)?)
    } else {
        reader.into_dimensions()?
    };
    ensure!(width > 0 && height > 0, "无效的图片尺寸");
    if !within_decode_budget(width, height) {
        ensure!(jpeg && width <= 65535 && height <= 65535, "图片超过解码限制");
        ensure!(std::fs::metadata(path)?.len() <= MAX_LARGE_JPEG_BYTES, "超大 JPEG 文件超过保存大小上限");
        // The transfer also checks the reported content length. Spotlight additionally
        // checks SHA-256. For oversized JPEGs this is structural validation, not
        // proof that every compressed scan can be decoded.
        verify_download_ending(path)?;
        return Ok((width, height));
    }
    image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()
        .context("图片未完整下载")?;
    Ok((width, height))
}

fn minimum_resolution(resolution: DownloadResolution) -> (u32,u32) {
    match resolution {
        DownloadResolution::Original | DownloadResolution::FourK => (3840,2160),
        DownloadResolution::TwoK => (2560,1440),
        DownloadResolution::OneK => (1920,1080),
    }
}
fn meets_resolution((w,h):(u32,u32), resolution: DownloadResolution) -> bool {
    let (long,short) = minimum_resolution(resolution);
    w.max(h) >= long && w.min(h) >= short
}
fn enforce_resolution(size:(u32,u32), resolution:DownloadResolution, strict:bool) -> Result<()> {
    if strict && !meets_resolution(size,resolution) {
        let (w,h) = size;
        let (rw,rh) = minimum_resolution(resolution);
        anyhow::bail!("queue:resolution:{w}×{h} < {rw}×{rh}");
    }
    Ok(())
}

/// Pick a destination without replacing an existing original or an aria2 partial.
#[cfg(test)]
fn destination(root:&Path, entry:&WallpaperEntry, resolution:DownloadResolution) -> Result<(PathBuf,bool)> {
    destination_with_policy(root,entry,resolution,None)
}
fn destination_with_policy(
    root: &Path,
    entry: &WallpaperEntry,
    resolution: DownloadResolution,
    minimum: Option<DownloadResolution>,
) -> Result<(PathBuf, bool)> {
    let original = root.join(entry.download_file_name());
    let suffix = match resolution {
        DownloadResolution::Original => "uhd",
        DownloadResolution::FourK => "4k",
        DownloadResolution::TwoK => "2k",
        DownloadResolution::OneK => "1k",
    };
    let alternate = original.with_extension(format!("{suffix}.jpg"));
    let mut available = None;
    for (path, known_resolution) in [(&original, false), (&alternate, true)] {
        let mut marker = path.as_os_str().to_owned();
        marker.push(".aria2");
        if Path::new(&marker).try_exists()? {
            continue;
        }
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(metadata) => Some(metadata),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(error.into()),
        };
        if let Some(metadata) = metadata {
            if !metadata.file_type().is_file() {
                continue;
            }
        } else {
            available.get_or_insert_with(|| path.clone());
            continue;
        }
        if let Ok(dimensions) = validate_image(path) {
            let matches = match resolution {
                DownloadResolution::FourK => dimensions == (3840, 2160),
                DownloadResolution::TwoK => dimensions == (2560, 1440),
                DownloadResolution::OneK => dimensions == (1920, 1080),
                DownloadResolution::Original => meets_resolution(dimensions,DownloadResolution::FourK),
            };
            if minimum.is_none_or(|min| meets_resolution(dimensions,min)) &&
                (matches || (known_resolution && !matches!(resolution, DownloadResolution::Original | DownloadResolution::FourK))) {
                return Ok((path.clone(), true));
            }
        }
    }
    if let Some(path) = available { return Ok((path,false)); }
    // Earlier releases could label a 1080p file as UHD. Preserve it and
    // allocate a new name for the correctly requested original.
    if minimum.is_some() || matches!(resolution, DownloadResolution::Original | DownloadResolution::FourK) {
        for n in 2..=10000 {
            let candidate = original.with_extension(format!("{suffix}.{n}.jpg"));
            if candidate.try_exists()? {
                if std::fs::symlink_metadata(&candidate)?.file_type().is_file()
                    && validate_image(&candidate).is_ok_and(|(w,h)| minimum.is_none_or(|min| meets_resolution((w,h),min)) && match resolution {
                        DownloadResolution::Original => meets_resolution((w,h),DownloadResolution::FourK),
                        DownloadResolution::FourK => (w,h) == (3840,2160),
                        DownloadResolution::TwoK => (w,h) == (2560,1440),
                        DownloadResolution::OneK => (w,h) == (1920,1080),
                    }) { return Ok((candidate,true)); }
            } else if !candidate.with_extension("jpg.aria2").try_exists()? {
                return Ok((candidate,false));
            }
        }
    }
    anyhow::bail!("现有文件与下载目标冲突，已保留原文件")
}

// A photo ID lock prevents duplicate downloads of one image. A separate date
// lock protects final filename allocation across different photos with equal
// titles, including scheduled jobs in a different process.
fn spotlight_save_lock(root: &Path, date: chrono::NaiveDate) -> Result<std::fs::File> {
    let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .open(root.join(".bing-downloads").join(format!("spotlight-names-{date}.lock")))?;
    fs2::FileExt::lock_exclusive(&lock)?;
    Ok(lock)
}

fn spotlight_regular(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_file())
}

fn spotlight_destination(root: &Path, p: &crate::spotlight::Photo, variant: Option<(u32,u32)>) -> Result<(PathBuf,bool,Option<PathBuf>)> {
    let legacy = root.join(format!("{}_{}.jpg", p.date, p.id));
    let ext = if p.url.split('?').next().unwrap_or("").to_ascii_lowercase().ends_with(".png") { "png" } else { "jpg" };
    let stem = p.download_file_stem();
    let mut original = root.join(format!("{stem}.{ext}"));
    let mut original_ready = false;
    if spotlight_regular(&legacy) && check_original(&legacy, &p.id).is_ok() {
        original = legacy;
        original_ready = true;
    } else {
        for n in 1..=10000 {
            original = if n == 1 { root.join(format!("{stem}.{ext}")) } else { root.join(format!("{stem} ({n}).{ext}")) };
            if !original.try_exists()? { break; }
            if spotlight_regular(&original) && check_original(&original,&p.id).is_ok() {
                original_ready = true;
                break;
            }
            ensure!(n < 10000, "无法分配不重复的聚焦文件名");
        }
    }
    if let Some((w,h)) = variant {
        let marker = spotlight_variant_marker(root,p,(w,h));
        // Only trust a filename recorded after a successful save.
        if let Ok(name) = std::fs::read_to_string(marker) {
            let candidate = root.join(&name);
            if candidate.parent() == Some(root) && spotlight_regular(&candidate)
                && validate_image(&candidate).is_ok_and(|size| size == (w,h)) {
                return Ok((candidate,true,None));
            }
        }
        for n in 1..=10000 {
            let candidate = if n == 1 { original.with_extension(format!("{w}x{h}.jpg")) }
                else { root.join(format!("{stem} ({n}).{w}x{h}.jpg")) };
            if !candidate.try_exists()? {
                return Ok((candidate,false,original_ready.then_some(original)));
            }
        }
        anyhow::bail!("无法分配不重复的聚焦文件名");
    }
    Ok((original,original_ready,None))
}

fn spotlight_variant_marker(root: &Path,p: &crate::spotlight::Photo,(w,h):(u32,u32)) -> PathBuf {
    root.join(".bing-downloads").join(format!("{}-{w}x{h}.saved-name",p.id))
}

fn remember_spotlight_variant(root: &Path,p: &crate::spotlight::Photo,size:(u32,u32),path:&Path) -> Result<()> {
    let name = path.file_name().and_then(|n|n.to_str()).context("无效的壁纸文件名")?;
    paths::write_atomic(&spotlight_variant_marker(root,p,size),name.as_bytes())
}

fn save_spotlight_variant(root:&Path,p:&crate::spotlight::Photo,original:&Path,size:(u32,u32),control:&tokio::sync::watch::Sender<crate::queue::State>) -> Result<(PathBuf,bool)> {
    // Hold the date lock only during final allocation and save, never during network I/O.
    let _name_lock = spotlight_save_lock(root,p.date)?;
    let (path,existing,_) = spotlight_destination(root,p,Some(size))?;
    if existing { crate::queue::commit(control)?; return Ok((path,true)); }
    save_variant(original,&path,size,control)?;
    remember_spotlight_variant(root,p,size,&path)?;
    Ok((path,false))
}

pub async fn download(entry: WallpaperEntry, settings: AppSettings) -> Result<PathBuf> {
    Ok(download_with_status(entry, settings).await?.0)
}

pub async fn download_with_status(
    entry: WallpaperEntry,
    settings: AppSettings,
) -> Result<(PathBuf, bool)> {
    controlled_download(
        ImageSource::Bing(entry),
        settings,
        tokio::sync::watch::channel(crate::queue::State::Running).0,
    )
    .await
}

pub async fn controlled_download(
    entry: ImageSource,
    settings: AppSettings,
    control: tokio::sync::watch::Sender<crate::queue::State>,
) -> Result<(PathBuf, bool)> {
    use crate::queue;
    let mut receiver = control.subscribe();
    queue::check(*receiver.borrow_and_update())?;
    let root = settings.effective_download_dir()?;
    let staging = root.join(".bing-downloads");
    std::fs::create_dir_all(&staging)?;
    let resolution = settings.download_resolution;
    let bing_source = settings.bing_download_source;
    let minimum = settings.skip_low_resolution.then_some(settings.minimum_download_resolution);
    if let (Some(min), ImageSource::Spotlight(p)) = (minimum,&entry) {
        // The pinned original dimensions allow us to skip without downloading.
        let output = spotlight_variant(p.width,p.height,resolution).unwrap_or((p.width,p.height));
        enforce_resolution(output,min,true)?;
    }
    let id = match &entry {
        ImageSource::Bing(p) => p.date.to_string(),
        ImageSource::Spotlight(p) => p.id.clone(),
    };
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(staging.join(format!("{id}.lock")))?;
    lock.try_lock_exclusive().context("该日期已有下载任务")?;
    let variant = match &entry {
        ImageSource::Spotlight(p) => spotlight_variant(p.width, p.height, resolution),
        ImageSource::Bing(_) => None,
    };
    let selection_root = root.clone();
    let (final_path, existing, local_original, entry) = tokio::task::spawn_blocking(move || {
        let root = selection_root;
        match entry {
        ImageSource::Bing(p) => destination_with_policy(&root, &p, resolution,minimum)
            .map(|(path, ready)| (path, ready, None, ImageSource::Bing(p))),
        ImageSource::Spotlight(p) => {
            let (path, existing, original) = spotlight_destination(&root, &p, variant)?;
            Ok((path, existing, original, ImageSource::Spotlight(p)))
        }
        }
    })
    .await??;
    if existing {
        queue::commit(&control)?;
        return Ok((final_path, true));
    }
    if let (Some(original), Some(size), ImageSource::Spotlight(p)) = (local_original, variant, &entry) {
        let p = p.clone();
        return tokio::task::spawn_blocking(move || {
            let result = save_spotlight_variant(&root,&p,&original,size,&control);
            drop(lock);
            result
        }).await?;
    }
    // A card, carousel and explicit save of the same original share one request.
    // Pause/cancel also interrupts waiting for the card, before any target is created.
    let (temp, length, _media) = match &entry {
        ImageSource::Spotlight(photo) => {
            let media = tokio::select! {
                result = crate::spotlight_media::acquire(&photo.id) => result?,
                _ = receiver.changed() => { queue::check(*receiver.borrow())?; anyhow::bail!("任务已结束"); }
            };
            let temp = if let Some(bytes) = crate::spotlight_media::stored(&photo.id).await? {
                tokio::task::spawn_blocking(move || stage_bytes(&staging, &bytes)).await??
            } else {
                queue::check(*receiver.borrow_and_update())?;
                spotlight_download(photo, &staging, &mut receiver).await?
            };
            (temp, None, Some(media))
        }
        ImageSource::Bing(photo) => {
            // Fetch the original for every output mode; only resize down locally.
            // New partial names prevent resuming an old, differently sized object.
            let temporary = format!("{}-{resolution:?}-{bing_source:?}-source-original.part", photo.date);
            let url = bing_download_url(photo, DownloadResolution::Original, bing_source);
            let parsed = url::Url::parse(&url)?;
            ensure!(bing_asset(&parsed) || ee123_asset(&parsed), "无效的壁纸原图地址");
            let origin = tokio::select! {
                result = probe(image_client()?, &url, None) => result,
                _ = receiver.changed() => { queue::check(*receiver.borrow())?; anyhow::bail!("任务已结束"); }
            };
            let (origin, temporary) = match origin {
                Ok(origin) => (origin,temporary),
                Err(error) if bing_source == BingDownloadSource::Official && url != photo.url => {
                    // A historic UHD asset may not exist. Try the recorded URL
                    // from the same official provider before judging resolution.
                    log::warn!("UHD unavailable for {}: {error:#}",photo.date);
                    ensure!(bing_asset(&url::Url::parse(&photo.url)?), "无效的壁纸原图地址");
                    let origin = tokio::select! {
                        result = probe(image_client()?, &photo.url, None) => result?,
                        _ = receiver.changed() => { queue::check(*receiver.borrow())?; anyhow::bail!("任务已结束"); }
                    };
                    (origin,format!("{}-{resolution:?}-Official-source-archive.part",photo.date))
                }
                Err(error) => return Err(error),
            };
            let partial = fetch_controlled(&origin, &staging, &temporary, &mut receiver).await?;
            (tempfile::TempPath::try_from_path(partial)?, origin.length, None)
        }
    };
    tokio::task::spawn_blocking(move || {
        if let Some(bytes) = length {
            ensure!(std::fs::metadata(&temp)?.len() == bytes, "图片下载长度错误");
        }
        verify_download_ending(&temp)?;
        let dimensions = validate_image(&temp)?;
        let output_variant = spotlight_variant(dimensions.0,dimensions.1,resolution);
        if let Some(min) = minimum {
            enforce_resolution(output_variant.unwrap_or(dimensions),min,true)?;
        }
        if let ImageSource::Spotlight(photo) = &entry {
            ensure!(dimensions == (photo.width, photo.height), "聚焦原图尺寸不符");
            check_original(&temp,&photo.id)?;
            if let Some(size) = variant {
                return save_spotlight_variant(&root,photo,&temp,size,&control);
            }
            let _name_lock = spotlight_save_lock(&root,photo.date)?;
            let (path,existing,_) = spotlight_destination(&root,photo,None)?;
            queue::commit(&control)?;
            if existing { return Ok((path,true)); }
            temp.persist_noclobber(&path).context("无法保存下载的聚焦壁纸")?;
            return Ok((path,false));
        }
        // Official and ee123 share exactly the same policy. An original below
        // the requested output size is kept unchanged when it passes the
        // independent minimum (or filtering is disabled). Never enlarge it.
        let variant = output_variant;
        if let Some(size) = variant {
            save_variant(&temp, &final_path, size, &control)?;
        } else {
            queue::commit(&control)?;
            temp.persist_noclobber(&final_path).context("无法保存下载的壁纸")?;
        }
        drop(lock);
        Ok((final_path, false))
    })
    .await?
}

/// Probe the same immutable source used by the viewer. Keep normal transfers
/// on gosh-dl (including resume). A server which rejects HEAD/range requests
/// or serves incorrect bytes gets a second chance through the other routes,
/// always starting from byte zero in a new temporary file.
async fn spotlight_download(
    photo: &crate::spotlight::Photo,
    staging: &Path,
    receiver: &mut tokio::sync::watch::Receiver<crate::queue::State>,
) -> Result<tempfile::TempPath> {
    use crate::{queue, spotlight_origin};
    let routes = spotlight_origin::candidates(photo)?;
    let primary = spotlight_origin::for_engine(&routes).context("找不到聚焦原图")?;
    let alternate = routes.iter().find(|r| r.microsoft() && r.url != primary.url);
    let probe_limit = if alternate.is_some() { 2 } else if routes.len() > 1 { 4 } else { 25 };
    let attempt = async {
        // A streaming Microsoft edge may report the compressed HEAD length,
        // ignore bytes=0-0 and still deliver a byte-perfect JPEG. Avoid both
        // extra requests and compare the actual file to the pinned digest.
        let origin = if primary.stream_only() {
            Origin::stream(primary.url.clone())
        } else {
            tokio::select! {
                result = tokio::time::timeout(Duration::from_secs(probe_limit), probe(primary.client()?, primary.url.as_str(), None)) =>
                    result.context("聚焦原图连接超时")??,
                _ = receiver.changed() => { queue::check(*receiver.borrow())?; anyhow::bail!("任务已结束"); }
            }
        };
        ensure!(origin.length.is_none_or(|n| n <= crate::spotlight_media::MAX_IMAGE), "聚焦原图超过大小上限");
        // Resume only on the same service. The filename also carries the
        // unmodified photo ID used by the progress and cancellation handlers.
        let host = primary.url.host_str().context("无效的聚焦原图主机")?;
        let suffix = if routes.len() == 1 { "original" } else { host };
        let destination = format!("{}-{suffix}.part", photo.id);
        if let Some(bytes) = run_engine(
            engine().await?, &origin, staging, &destination, receiver,
            alternate.map(|route| (route, photo)),
        ).await? {
            let staging = staging.to_owned();
            return tokio::task::spawn_blocking(move || stage_bytes(&staging, &bytes)).await?;
        }
        let partial = staging.join(&destination);
        let hash = photo.id.clone();
        let temp = tokio::task::spawn_blocking(move || {
            let temp = tempfile::TempPath::try_from_path(partial)?;
            let len = std::fs::metadata(&temp)?.len();
            ensure!(len <= crate::spotlight_media::MAX_IMAGE && origin.length.is_none_or(|n|len==n), "图片下载长度错误");
            check_original(&temp, &hash)?;
            Ok::<_,anyhow::Error>(temp)
        }).await??;
        primary.verified();
        Ok(temp)
    }.await;
    let failure = match attempt {
        Ok(temp) => return Ok(temp),
        Err(error) => error,
    };
    queue::check(*receiver.borrow_and_update())?;
    if routes.len() == 1 { return Err(failure); }
    let bytes = tokio::select! {
        data = spotlight_origin::fallback(photo, routes) => data.with_context(||format!("聚焦原图下载失败 · {failure:#}"))?,
        _ = receiver.changed() => { queue::check(*receiver.borrow())?; anyhow::bail!("任务已结束"); }
    };
    let staging = staging.to_owned();
    tokio::task::spawn_blocking(move || stage_bytes(&staging, &bytes)).await?
}

fn stage_bytes(staging: &Path, bytes: &[u8]) -> Result<tempfile::TempPath> {
    use std::io::Write;
    let mut temp = tempfile::NamedTempFile::new_in(staging)?;
    temp.write_all(bytes)?;
    Ok(temp.into_temp_path())
}

pub(crate) async fn fetch(origin: &Origin, staging: &Path, temporary: &str) -> Result<PathBuf> {
    let (_control, mut receiver) = tokio::sync::watch::channel(crate::queue::State::Running);
    fetch_controlled(origin, staging, temporary, &mut receiver).await
}

async fn fetch_controlled(
    origin: &Origin,
    staging: &Path,
    temporary: &str,
    control: &mut tokio::sync::watch::Receiver<crate::queue::State>,
) -> Result<PathBuf> {
    fetch_with_engine(engine().await?, origin, staging, temporary, control).await
}

async fn fetch_with_engine(
    engine: &DownloadEngine,
    origin: &Origin,
    staging: &Path,
    temporary: &str,
    control: &mut tokio::sync::watch::Receiver<crate::queue::State>,
) -> Result<PathBuf> {
    run_engine(engine, origin, staging, temporary, control, None).await?;
    Ok(staging.join(temporary))
}

// The engine owns its resumable .part file until it completes or drains.
// A second Microsoft reader can only win with a complete, verified original
// in memory. Never replace or append to an engine file from another source.
pub(crate) async fn run_engine(
    engine: &DownloadEngine,
    origin: &Origin,
    staging: &Path,
    temporary: &str,
    control: &mut tokio::sync::watch::Receiver<crate::queue::State>,
    alternate: Option<(&crate::spotlight_origin::Route, &crate::spotlight::Photo)>,
) -> Result<Option<Vec<u8>>> {
    use crate::queue::{self, State};
    use std::{
        collections::BTreeMap,
        sync::{LazyLock, Mutex},
    };
    use tokio::sync::Semaphore;
    static HOSTS: LazyLock<Mutex<BTreeMap<String, Arc<Semaphore>>>> =
        LazyLock::new(|| Mutex::new(BTreeMap::new()));
    let host = origin.url.host_str().context("无效的下载主机")?;
    let slots = HOSTS
        .lock()
        .map_err(|_| anyhow!("连接池不可用"))?
        .entry(host.to_owned())
        .or_insert_with(|| Arc::new(Semaphore::new(16)))
        .clone();
    queue::check(*control.borrow_and_update())?;
    let _permit = tokio::select! {
        permit = slots.acquire_many(origin.connections as u32) => permit?,
        _ = control.changed() => { queue::check(*control.borrow())?; anyhow::bail!("任务已结束"); }
    };
    let url = origin.url.as_str();
    let previous = engine.list().into_iter().find(|s| {
        s.metadata.url.as_deref() == Some(url)
            && s.metadata.save_dir == staging
            && s.metadata.filename.as_deref() == Some(temporary)
            && !matches!(s.state, DownloadState::Completed)
    });
    let id = match previous {
        Some(task) => {
            if matches!(
                task.state,
                DownloadState::Error { .. } | DownloadState::Paused
            ) {
                engine.resume(task.id).await?;
            }
            task.id
        }
        None => {
            engine
                .add_http(
                    url,
                    DownloadOptions::new()
                        .save_dir(staging)
                        .filename(temporary)
                        .max_connections(origin.connections),
                )
                .await?
        }
    };
    // A successful probe can still be followed by a stalled body. Limit
    // this failover to Spotlight originals with verified alternate hosts.
    let mut idle = (alternate.is_some() || (temporary.starts_with("spotlight-")
        && (crate::spotlight_origin::is_microsoft_host(host)
            || crate::spotlight_origin::archive_host(host))))
        .then(|| (0, std::time::Instant::now()));
    let mut may_start = alternate.is_some();
    let mut competing = false;
    let mut last_backup_bytes = 0;
    let rescue = async {
        let (route, photo) = alternate?;
        let bytes = crate::spotlight_origin::request(route, photo).await.ok()?;
        Some((route, bytes))
    };
    tokio::pin!(rescue);
    loop {
        let requested = *control.borrow_and_update();
        if requested == State::Cancelled {
            engine.cancel(id, true).await?;
            queue::check(requested)?;
        } else if requested == State::Paused {
            if !engine
                .status(id)
                .is_some_and(|s| s.state == DownloadState::Completed)
            {
                engine.pause(id).await?;
            }
            queue::check(requested)?;
        }
        let status = engine.status(id).ok_or_else(|| anyhow!("下载已取消"))?;
        if let Some((received, since)) = &mut idle {
            // A healthy backup may take more than the original idle timeout.
            // Keep it running as long as either reader is making progress.
            let backup_bytes = alternate
                .filter(|_| competing)
                .and_then(|(_, photo)| crate::spotlight_origin::leading_transfer(&photo.id))
                .map_or(0, |(n, _, _)| n);
            if !status.state.is_active() || *received != status.progress.completed_size
                || last_backup_bytes != backup_bytes
            {
                *received = status.progress.completed_size;
                last_backup_bytes = backup_bytes;
                *since = std::time::Instant::now();
            } else if since.elapsed() >= Duration::from_secs(9) {
                // Stop the stalled task before the full set of routes is tried.
                engine.cancel(id, true).await?;
                anyhow::bail!("聚焦原图传输停滞");
            } else if may_start {
                // Give a cold connection three progress ticks. On a partial
                // transfer tolerate longer gaps. Do not cancel a live stream.
                let wait_ms = if *received == 0 { 750 } else { 2_000 };
                if since.elapsed() >= Duration::from_millis(wait_ms) {
                    competing = true;
                    may_start = false;
                }
            }
        }
        match status.state {
            DownloadState::Completed => break,
            DownloadState::Error { message, .. } if !competing => return Err(anyhow!(message)),
            DownloadState::Paused => return Err(anyhow!("下载已暂停")),
            _ => {
                tokio::select! {
                    biased;
                    _ = control.changed() => (),
                    result = &mut rescue, if competing => {
                        competing = false;
                        if let Some((route, bytes)) = result {
                            engine.cancel(id, true).await?;
                            queue::check(*control.borrow())?;
                            route.verified();
                            return Ok(Some(bytes));
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(250)) => (),
                }
            }
        }
    }
    Ok(None)
}

pub(crate) struct Origin {
    url: url::Url,
    length: Option<u64>,
    connections: usize,
}

impl Origin {
    pub(crate) fn stream(url: url::Url) -> Self {
        Self { url, length: None, connections: 1 }
    }
}

/// Resolve redirects with the selected provider's policy, then test a real byte range.
pub(crate) async fn probe(
    client: &reqwest::Client,
    url: &str,
    expected: Option<u64>,
) -> Result<Origin> {
    use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, RANGE};
    let head = client.head(url).send().await?;
    let mut length = expected.or_else(|| {
        head.status()
            .is_success()
            .then(|| {
                head.headers()
                    .get(CONTENT_LENGTH)?
                    .to_str()
                    .ok()?
                    .parse()
                    .ok()
            })
            .flatten()
    });
    let mut final_url = head.url().clone();
    let mut connections = 1;
    if matches!(head.status().as_u16(), 403 | 405 | 501)
        || length.is_none_or(|size| size >= 2 * 1024 * 1024)
    {
        let reply = client
            .get(final_url)
            .header(RANGE, "bytes=0-0")
            .send()
            .await?
            .error_for_status()?;
        final_url = reply.url().clone();
        if reply.status() == reqwest::StatusCode::PARTIAL_CONTENT {
            let size: u64 = reply
                .headers()
                .get(CONTENT_RANGE)
                .and_then(|raw| raw.to_str().ok())
                .and_then(|s| s.strip_prefix("bytes 0-0/"))
                .context("服务器返回了错误的 Range")?
                .parse()?;
            ensure!(
                size > 0 && length.is_none_or(|n| n == size),
                "下载对象已改变"
            );
            length = Some(size);
            connections = (size / (1024 * 1024)).clamp(1, 16) as usize;
        } else if length.is_none() {
            length = reply
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok()?.parse().ok());
        }
    } else {
        head.error_for_status()?;
    }
    Ok(Origin {
        url: final_url,
        length,
        connections,
    })
}

pub fn progress() -> Result<String> {
    let mut rows = Vec::new();
    let mut direct: std::collections::HashMap<_, _> = crate::queue::running_originals()
        .into_iter()
        .filter_map(|key| crate::spotlight_origin::leading_transfer(&key).map(|p| (key, p)))
        .collect();
    if let Some(engine) = ENGINE.get() {
        for job in engine
            .list()
            .into_iter()
            .filter(|job| job.state.is_active())
        {
            let key = job.metadata.filename.as_deref().and_then(transfer_key);
            let mut total = key.and_then(crate::spotlight_media::original_length)
                .map(u64::from)
                .or(job.progress.total_size);
            let mut received = job.progress.completed_size;
            let mut speed = job.progress.download_speed;
            if let Some((n, len, rate)) = key.and_then(|key| direct.remove(key))
                && u64::from(n) > received
            {
                received = u64::from(n);
                total = (len > 0).then_some(u64::from(len)).or(total);
                speed = rate;
            }
            rows.push(
                serde_json::json!({"id":job.id.to_string(), "date":key, "update":job.metadata.filename.as_deref() == Some("update.partial"), "name":job.metadata.name,
                "received":received, "total":total,
                "speed":speed,"state":job.state.to_aria2_status()}),
            );
        }
    }
    // A failed probe can leave only the verified HTTPS path in flight.
    for (key, (received, total, speed)) in direct {
        rows.push(serde_json::json!({
            "id": key, "date": key, "update": false, "received": received,
            "total": (total > 0).then_some(total), "speed": speed, "state": "active"
        }));
    }
    Ok(serde_json::to_string(&rows)?)
}

pub async fn discard_paused(date: &str) -> Result<()> {
    crate::queue::validate_key(date)?;
    let prefix = format!("{date}-");
    let engine = engine().await?;
    for task in engine.list() {
        if matches!(
            task.state,
            DownloadState::Paused | DownloadState::Error { .. }
        ) && task.metadata.save_dir.ends_with(".bing-downloads")
            && task
                .metadata
                .filename
                .as_deref()
                .is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".part"))
        {
            engine.cancel(task.id, true).await?;
        }
    }
    Ok(())
}

fn transfer_key(filename: &str) -> Option<&str> {
    // Hostnames such as res-2.cdn.office.net contain their own dashes.
    let split = if filename.starts_with("spotlight-") { "spotlight-".len() + 64 } else { 10 };
    let (key, suffix) = filename.split_at_checked(split)?;
    suffix.strip_prefix('-')?;
    crate::queue::validate_key(key).ok().map(|()| key)
}

pub async fn pause(id: &str) -> Result<()> {
    if crate::spotlight::valid_id(id) {
        ensure!(crate::queue::stop(id, false)?, "找不到下载任务");
        return Ok(());
    }
    let engine = engine().await?;
    let job = engine
        .list()
        .into_iter()
        .find(|job| job.id.to_string() == id)
        .context("找不到下载任务")?;
    engine.pause(job.id).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transfer_keys_support_hyphenated_spotlight_cdn_names() {
        let id = format!("spotlight-{}", "c".repeat(64));
        for host in ["res-2.cdn.office.net", "res.cdn.office.net", "original"] {
            assert_eq!(transfer_key(&format!("{id}-{host}.part")), Some(id.as_str()));
        }
        assert_eq!(transfer_key("2026-12-12-FourK.part"), Some("2026-12-12"));
        assert_eq!(transfer_key("spotlight-invalid-cdn.part"), None);
        assert_eq!(transfer_key("update.partial"), None);
    }

    #[test]
    fn spotlight_generic_titles_and_same_name_originals_do_not_collide() {
        use sha2::{Digest,Sha256};
        let dir = tempfile::tempdir().unwrap();
        let make = |subject:&str, color:u8, title:&str| {
            let bytes = vec![color; 16];
            let id = format!("spotlight-{:x}",Sha256::digest(&bytes));
            let photo: crate::spotlight::Photo = serde_json::from_value(serde_json::json!({
                "id":id,"date":"2026-12-12","url":format!("https://res.public.onecdn.static.microsoft/creativeservice/uuid_desktop-b020_ds_{subject}_gettyimages-1_3840x2160.jpg"),
                "width":3840,"height":2160,"title":title,"description":"","copyright":""
            })).unwrap();
            (photo,bytes)
        };
        let (a,bytes) = make("icebergs",1,"Windows Spotlight");
        let (b,_) = make("angkorwat",2,"Windows 焦點");
        assert_eq!(a.download_file_stem(),"spotlight-2026-12-12 - icebergs");
        assert_eq!(b.download_file_stem(),"spotlight-2026-12-12 - angkorwat");
        let (c,other) = make("icebergs",3,"Windows Spotlight");
        let (path,_,_) = spotlight_destination(dir.path(),&a,None).unwrap();
        assert_eq!(spotlight_destination(dir.path(),&c,None).unwrap().0,path);
        std::fs::write(&path,bytes).unwrap();
        let (second,ready,_) = spotlight_destination(dir.path(),&c,None).unwrap();
        assert!(!ready && second != path);
        assert!(second.ends_with("spotlight-2026-12-12 - icebergs (2).jpg"));
        std::fs::write(&second,other).unwrap();
        assert_eq!(spotlight_destination(dir.path(),&c,None).unwrap(),(second,true,None));
        assert_eq!(spotlight_destination(dir.path(),&a,None).unwrap(),(path,true,None));
    }

    #[test]
    fn spotlight_sizes_reuse_originals_and_save_smaller_separate_files() {
        use sha2::{Digest, Sha256};
        use DownloadResolution::*;
        assert_eq!(spotlight_variant(3840, 2160, Original), None);
        assert_eq!(spotlight_variant(3840, 2160, FourK), None);
        assert_eq!(spotlight_variant(1920, 1080, FourK), None);
        assert_eq!(spotlight_variant(3840, 2160, TwoK), Some((2560, 1440)));
        let dir = tempfile::tempdir().unwrap();
        let seed = dir.path().join("fixture.jpg");
        image::RgbImage::new(2048, 1152).save(&seed).unwrap();
        let id = format!("spotlight-{:x}", Sha256::digest(std::fs::read(&seed).unwrap()));
        let photo: crate::spotlight::Photo = serde_json::from_value(serde_json::json!({
            "id":id, "date":"2024-07-30", "url":"", "width":2048, "height":1152,
            "title":"", "description":"", "copyright":""
        })).unwrap();
        let original = dir.path().join(format!("{}_{}.jpg", photo.date, id));
        std::fs::rename(seed, &original).unwrap();
        crate::runtime().unwrap().block_on(async {
            let get = |download_resolution| controlled_download(ImageSource::Spotlight(photo.clone()),
                AppSettings { download_dir: Some(dir.path().to_owned()), download_resolution, ..Default::default() },
                tokio::sync::watch::channel(crate::queue::State::Running).0);
            let (small, reused) = get(OneK).await.unwrap();
            assert!(!reused && small != original);
            assert_eq!(validate_image(&small).unwrap(), (1920, 1080));
            assert_eq!(get(OneK).await.unwrap(), (small, true));
            assert_eq!(get(FourK).await.unwrap(), (original.clone(), true));
            check_original(&original, &id).unwrap();
        });
    }
    #[test]
    fn pauses_resumes_and_cancels_a_running_http_transfer() {
        use crate::queue::State;
        use tokio::{
            io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
            net::TcpListener,
            sync::watch,
        };
        const SIZE: usize = 1024 * 1024;
        crate::runtime().unwrap().block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let origin = Origin { url: format!("http://{}/photo",listener.local_addr().unwrap()).parse().unwrap(),
                length: Some(SIZE as u64), connections: 1 };
            let server = tokio::spawn(async move {
                while let Ok((socket,_)) = listener.accept().await {
                    tokio::spawn(async move {
                        let (input,mut output) = socket.into_split();
                        let mut lines = BufReader::new(input).lines();
                        let head = lines.next_line().await?.unwrap_or_default().starts_with("HEAD");
                        let mut range = None;
                        while let Some(line) = lines.next_line().await? {
                            if line.is_empty() { break; }
                            if let Some(spec) = line.to_ascii_lowercase().strip_prefix("range: bytes=")
                                && let Some((a,b)) = spec.split_once('-') {
                                range = Some((a.parse::<usize>().unwrap_or(0),b.parse::<usize>().unwrap_or(SIZE-1)));
                            }
                        }
                        let (start,end) = range.unwrap_or((0,SIZE-1));
                        let length = end-start+1;
                        let status = if range.is_some() { format!("206 Partial Content\r\nContent-Range: bytes {start}-{end}/{SIZE}") } else { "200 OK".into() };
                        output.write_all(format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nAccept-Ranges: bytes\r\nETag: \"fixture\"\r\nConnection: close\r\n\r\n").as_bytes()).await?;
                        if !head {
                            for offset in (0..length).step_by(4096) {
                                output.write_all(&[0x5a;4096][..4096.min(length-offset)]).await?;
                                tokio::time::sleep(Duration::from_millis(5)).await;
                            }
                        }
                        Ok::<(),std::io::Error>(())
                    });
                }
            });
            let root = tempfile::tempdir().unwrap();
            let engine = DownloadEngine::new(EngineConfig::default().database_path(root.path().join("db"))).await.unwrap();
            let fetch = |name: &'static str, mut rx: watch::Receiver<State>| {
                let engine = engine.clone(); let dir = root.path().to_owned(); let url = origin.url.clone();
                tokio::spawn(async move {
                    fetch_with_engine(&engine,&Origin { url, length:Some(SIZE as u64), connections:1 },&dir,name,&mut rx).await
                })
            };
            tokio::time::timeout(Duration::from_secs(30),async {
                for (name,stop) in [("resume.part",State::Paused),("cancel.part",State::Cancelled)] {
                    let (control,rx) = watch::channel(State::Running);
                    let task = fetch(name,rx);
                    loop {
                        if engine.list().iter().any(|s| s.metadata.filename.as_deref()==Some(name) && s.progress.completed_size>0) { break }
                        tokio::time::sleep(Duration::from_millis(15)).await;
                    }
                    control.send_replace(stop);
                    let error = task.await.unwrap().unwrap_err().to_string();
                    if stop == State::Paused {
                        assert_eq!(error,"queue:paused");
                        assert!(engine.list().iter().any(|s| s.state==DownloadState::Paused));
                        control.send_replace(State::Running);
                        let file = fetch(name,control.subscribe()).await.unwrap().unwrap();
                        assert_eq!(std::fs::read(file).unwrap(),vec![0x5a;SIZE]);
                    } else {
                        assert_eq!(error,"queue:cancelled");
                        assert!(!root.path().join(name).exists());
                    }
                }
            }).await.expect("transfer controls timed out");
            engine.shutdown().await.unwrap();
            server.abort();
        });
    }
    #[test]
    fn detects_real_range_support_and_changed_content() {
        use std::io::{BufRead, BufReader, Write};
        fn probe_fixture(range: &str) -> Result<Origin> {
            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            let url = format!("http://{}/wallpaper", listener.local_addr()?);
            let range = range.to_owned();
            let server = std::thread::spawn(move || {
                for response in ["200 OK\r\nContent-Length: 4194304".to_owned(), range] {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut reader = BufReader::new(&stream);
                    let mut line = String::new();
                    while reader.read_line(&mut line).unwrap() > 0 && line != "\r\n" {
                        line.clear();
                    }
                    write!(stream, "HTTP/1.1 {response}\r\nConnection: close\r\n\r\n").unwrap();
                }
            });
            let result = crate::runtime()?.block_on(probe(&reqwest::Client::new(), &url, None));
            server.join().unwrap();
            result
        }
        assert_eq!(
            probe_fixture(
                "206 Partial Content\r\nContent-Range: bytes 0-0/4194304\r\nContent-Length: 1"
            )
            .unwrap()
            .connections,
            4
        );
        assert_eq!(
            probe_fixture("200 OK\r\nContent-Length: 4194304")
                .unwrap()
                .connections,
            1
        );
        assert!(
            probe_fixture(
                "206 Partial Content\r\nContent-Range: bytes 0-0/4194303\r\nContent-Length: 1"
            )
            .is_err()
        );
    }

    #[test]
    #[ignore = "downloads one real Bing wallpaper into an isolated temporary user directory"]
    fn fetches_validates_and_reuses_a_real_bing_wallpaper() {
        let root = tempfile::tempdir().unwrap();
        let entry = crate::archive::bundled_entries()
            .into_iter()
            .find(|e| e.date.to_string() == "2026-11-26")
            .unwrap();
        let settings = AppSettings {
            download_dir: Some(root.path().join("images")),
            download_resolution: DownloadResolution::OneK,
            ..Default::default()
        };
        crate::runtime().unwrap().block_on(async {
            let mut config = EngineConfig::default().database_path(root.path().join("test.sqlite"));
            config.http.max_redirects = 0;
            let engine = DownloadEngine::new(config).await.unwrap();
            assert!(ENGINE.set(engine).is_ok());
            let output = download(entry.clone(), settings.clone()).await.unwrap();
            assert_eq!(validate_image(&output).unwrap(), (1920, 1080));
            let stamp = output.metadata().unwrap().modified().unwrap();
            assert_eq!(download(entry, settings).await.unwrap(), output);
            assert_eq!(output.metadata().unwrap().modified().unwrap(), stamp);
            ENGINE.get().unwrap().shutdown().await.unwrap();
        });
    }

    #[test]
    fn aria2_partial_and_existing_original_survive_repeated_selection() {
        let temp = tempfile::tempdir().unwrap();
        let entry = crate::archive::bundled_entries().pop().unwrap();
        let original = temp.path().join(entry.download_file_name());
        std::fs::write(&original, b"previous download").unwrap();
        std::fs::write(original.with_extension("jpg.aria2"), b"resume").unwrap();
        let (path, ready) = destination(temp.path(), &entry, DownloadResolution::OneK).unwrap();
        assert!(!ready);
        assert_eq!(path, original.with_extension("1k.jpg"));
        image::RgbImage::new(8, 8).save(&path).unwrap();
        assert_eq!(
            destination(temp.path(), &entry, DownloadResolution::OneK).unwrap(),
            (path, true)
        );
        assert_eq!(std::fs::read(&original).unwrap(), b"previous download");
        assert!(original.with_extension("jpg.aria2").is_file());
        // A completed alternate remains usable if the old transfer was cleared elsewhere.
        std::fs::remove_file(original.with_extension("jpg.aria2")).unwrap();
        std::fs::remove_file(&original).unwrap();
        assert_eq!(
            destination(temp.path(), &entry, DownloadResolution::OneK).unwrap(),
            (original.with_extension("1k.jpg"), true)
        );
    }

    #[test]
    fn strict_resolution_checks_actual_dimensions_without_upscaling() {
        use DownloadResolution::*;
        assert!(!meets_resolution((1920,1080),Original));
        assert!(!meets_resolution((3000,2000),Original));
        assert!(meets_resolution((3840,2160),Original));
        assert!(meets_resolution((2160,3840),FourK));
        assert!(meets_resolution((2560,1440),TwoK));
        assert!(!meets_resolution((1920,1080),TwoK));
        assert!(meets_resolution((1920,1080),OneK));
        assert!(enforce_resolution((1920,1080),Original,false).is_ok());
        assert!(enforce_resolution((1920,1080),Original,true).unwrap_err().to_string().starts_with("queue:resolution:"));
        assert!(enforce_resolution((1920,1080),OneK,true).is_ok());
        assert!(enforce_resolution((1920,1080),TwoK,true).is_err());
        assert_eq!(spotlight_variant(1920,1080,FourK),None);
        assert_eq!(spotlight_variant(1920,1080,Original),None);
        assert_eq!(spotlight_variant(7680,4320,Original),None);
        assert_eq!(spotlight_variant(3840,2160,TwoK),Some((2560,1440)));
    }

    #[test]
    fn oversized_jpeg_original_uses_header_and_end_marker_without_full_decode() {
        // Patch the SOF of a tiny JPEG to exercise the large-image validation
        // branch without allocating hundreds of megabytes in a unit test.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.jpg");
        image::RgbImage::new(8,8).save(&path).unwrap();
        let mut bytes = std::fs::read(&path).unwrap();
        let sof = bytes.windows(2).position(|p| p == [0xff,0xc0] || p == [0xff,0xc2]).unwrap();
        bytes[sof+5..sof+7].copy_from_slice(&7000u16.to_be_bytes());
        bytes[sof+7..sof+9].copy_from_slice(&12000u16.to_be_bytes());
        std::fs::write(&path,&bytes).unwrap();
        assert!(!within_decode_budget(12000,7000));
        assert_eq!(validate_image(&path).unwrap(),(12000,7000));
        bytes.truncate(bytes.len()-2);
        std::fs::write(&path,&bytes).unwrap();
        assert!(validate_image(&path).is_err());
    }

    #[test]
    fn previous_1080p_uhd_file_does_not_block_new_uhd_download() {
        let temp = tempfile::tempdir().unwrap();
        let entry = crate::archive::bundled_entries().pop().unwrap();
        let original = temp.path().join(entry.download_file_name());
        let low = original.with_extension("uhd.jpg");
        image::RgbImage::new(1920,1080).save(&original).unwrap();
        image::RgbImage::new(1920,1080).save(&low).unwrap();
        let (path,reused) = destination(temp.path(),&entry,DownloadResolution::Original).unwrap();
        assert!(!reused);
        assert_ne!(path,original);
        assert_ne!(path,low);
        assert!(original.is_file() && low.is_file());
    }

    #[test]
    fn download_reuse_requires_a_regular_file_at_the_destination() {
        let temp = tempfile::tempdir().unwrap();
        let entry = crate::archive::bundled_entries().pop().unwrap();
        let target = temp.path().join(entry.download_file_name()).with_extension("uhd.jpg");
        std::fs::create_dir(&target).unwrap();
        assert!(destination(temp.path(), &entry, DownloadResolution::Original).is_ok());
        std::fs::remove_dir(&target).unwrap();
        let image = temp.path().join("existing.jpg");
        image::RgbImage::new(32, 18).save(&image).unwrap();
        #[cfg(windows)]
        let link = std::os::windows::fs::symlink_file(&image, &target);
        #[cfg(unix)]
        let link = std::os::unix::fs::symlink(&image, &target);
        // Non-developer Windows accounts can lack the symbolic-link privilege.
        if cfg!(windows) && link.as_ref().is_err_and(|e| e.raw_os_error() == Some(1314)) {
            return;
        }
        link.unwrap();
        assert!(destination(temp.path(), &entry, DownloadResolution::Original).is_ok());
        assert!(target.is_symlink() && image.is_file());
    }
}
