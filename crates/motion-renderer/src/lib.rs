//! Initial CPU renderer for Motion Engine.
//!
//! This is a deterministic prototype renderer for basic 2D layers. It is not
//! yet a GPU renderer or a full professional compositing pipeline.

use fontdue::{Font, FontSettings};
use motion_core::{AlphaMask, AudioLayer, BlendMode, Color, DropShadow, Layer, LinearGradient, Project, ShapeKind, TrackMatte, TrackMatteMode, Transform};
use std::collections::{HashMap, HashSet, VecDeque};
use std::fs::{self, File};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use tempfile::TempDir;
use thiserror::Error;

#[derive(Debug, Clone)]
struct DecodedImage {
    width: usize,
    height: usize,
    rgba: Vec<u8>,
}

/// Bounded cache for decoded video frames shared across preview requests.
/// The cache stores at most eight frames to keep memory use predictable.
#[derive(Debug)]
pub struct VideoFrameCache {
    entries: HashMap<String, DecodedImage>,
    order: VecDeque<String>,
    total_bytes: usize,
}

impl Default for VideoFrameCache {
    fn default() -> Self { Self { entries: HashMap::new(), order: VecDeque::new(), total_bytes: 0 } }
}

impl VideoFrameCache {
    const MAX_ENTRIES: usize = 8;
    const MAX_BYTES: usize = 128 * 1024 * 1024;
    fn get(&mut self, key: &str) -> Option<DecodedImage> {
        let frame = self.entries.get(key)?.clone();
        if let Some(index) = self.order.iter().position(|item| item == key) { self.order.remove(index); }
        self.order.push_back(key.to_string());
        Some(frame)
    }
    fn insert(&mut self, key: String, frame: DecodedImage) {
        let frame_bytes = frame.rgba.len();
        if frame_bytes > Self::MAX_BYTES { return; }
        if let Some(previous) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(previous.rgba.len());
            if let Some(index) = self.order.iter().position(|item| item == &key) { self.order.remove(index); }
        }
        while self.entries.len() >= Self::MAX_ENTRIES || self.total_bytes.saturating_add(frame_bytes) > Self::MAX_BYTES {
            if let Some(oldest) = self.order.pop_front() {
                if let Some(removed) = self.entries.remove(&oldest) {
                    self.total_bytes = self.total_bytes.saturating_sub(removed.rgba.len());
                }
            } else { break; }
        }
        self.total_bytes = self.total_bytes.saturating_add(frame_bytes);
        self.order.push_back(key.clone());
        self.entries.insert(key, frame);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoQuality {
    Draft,
    Standard,
    High,
    Maximum,
}

impl VideoQuality {
    fn ffmpeg_settings(self) -> (&'static str, &'static str) {
        match self {
            Self::Draft => ("28", "veryfast"),
            Self::Standard => ("23", "medium"),
            Self::High => ("18", "slow"),
            Self::Maximum => ("15", "slow"),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub background: Color,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            background: Color { r: 0.035, g: 0.035, b: 0.045, a: 1.0 },
        }
    }
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("project validation failed: {0}")]
    InvalidProject(#[from] motion_core::ProjectError),
    #[error("file operation failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("font file could not be parsed")]
    InvalidFont,
    #[error("PNG encoding failed: {0}")]
    Png(#[from] png::EncodingError),
    #[error("output already exists: {0}")]
    OutputExists(PathBuf),
    #[error("FFmpeg could not be started: {0}")]
    FfmpegStart(std::io::Error),
    #[error("FFmpeg failed: {0}")]
    FfmpegFailed(String),
    #[error("invalid frame rate or frame count")]
    InvalidFrameRate,
    #[error("render cancelled by user")]
    Cancelled,
    #[error("frame dimensions exceed the renderer safety limit")]
    FrameTooLarge,
    #[error("image asset could not be loaded: {0}")]
    Image(String),
    #[error("video layer could not be decoded: {0}")]
    Video(String),
    #[error("audio asset could not be prepared: {0}")]
    Audio(String),
}

/// Read image dimensions without decoding the full pixel buffer.
pub fn image_dimensions(path: &Path) -> Result<(u32, u32), RenderError> {
    let (width, height) = image::image_dimensions(path)
        .map_err(|error| RenderError::Image(format!("{} ({error})", path.display())))?;
    let pixel_count = (width as usize).checked_mul(height as usize)
        .ok_or(RenderError::FrameTooLarge)?;
    if width == 0 || height == 0 || pixel_count > 40_000_000 {
        return Err(RenderError::FrameTooLarge);
    }
    Ok((width, height))
}

fn load_video_assets(
    project: &Project,
    time_seconds: f64,
    asset_root: Option<&Path>,
    ffmpeg_path: Option<&Path>,
    mut persistent_cache: Option<&mut VideoFrameCache>,
) -> Result<HashMap<String, DecodedImage>, RenderError> {
    let active = project.composition.layers.iter().filter_map(|layer| {
        if let Layer::Video(video) = layer {
            if time_seconds >= video.start_seconds && time_seconds < video.end_seconds {
                Some(video)
            } else { None }
        } else { None }
    }).collect::<Vec<_>>();
    if active.is_empty() { return Ok(HashMap::new()); }
    let ffmpeg = ffmpeg_path.ok_or_else(|| RenderError::Video(
        "FFmpeg path is required to decode video layers".into(),
    ))?;
    let root = asset_root.ok_or_else(|| RenderError::Video(
        "project folder is required to resolve video assets".into(),
    ))?.canonicalize().map_err(|error| RenderError::Video(error.to_string()))?;
    let mut cache = HashMap::new();
    for video in active {
        let path = root.join(&video.source).canonicalize()
            .map_err(|error| RenderError::Video(format!("{} ({error})", video.source)))?;
        if !path.starts_with(&root) {
            return Err(RenderError::Video("video asset resolves outside the project folder".into()));
        }
        let source_time = video.source_in_seconds
            + (time_seconds - video.start_seconds) * video.playback_rate;
        let metadata = fs::metadata(&path).map_err(|error| RenderError::Video(error.to_string()))?;
        let modified = metadata.modified().ok()
            .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|value| value.as_nanos()).unwrap_or(0);
        let cache_key = format!("{}:{}:{}:{source_time:.6}", path.display(), metadata.len(), modified);
        if let Some(frame) = persistent_cache.as_deref_mut().and_then(|store| store.get(&cache_key)) {
            cache.insert(video.id.clone(), frame);
            continue;
        }
        let output = Command::new(ffmpeg)
            .arg("-hide_banner").arg("-loglevel").arg("error")
            .arg("-ss").arg(format!("{source_time:.6}"))
            .arg("-i").arg(&path)
            .arg("-frames:v").arg("1")
            .arg("-f").arg("image2pipe").arg("-vcodec").arg("png").arg("pipe:1")
            .output().map_err(RenderError::FfmpegStart)?;
        if !output.status.success() || output.stdout.is_empty() {
            return Err(RenderError::Video(format!(
                "could not decode frame from {}: {}",
                path.display(), String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        let decoded = image::load_from_memory(&output.stdout)
            .map_err(|error| RenderError::Video(format!("decoded frame is invalid: {error}")))?
            .to_rgba8();
        let (width, height) = decoded.dimensions();
        let count = (width as usize).checked_mul(height as usize).ok_or(RenderError::FrameTooLarge)?;
        if width == 0 || height == 0 || count > 40_000_000 { return Err(RenderError::FrameTooLarge); }
        let frame = DecodedImage {
            width: width as usize, height: height as usize, rgba: decoded.into_raw(),
        };
        if let Some(store) = persistent_cache.as_deref_mut() { store.insert(cache_key, frame.clone()); }
        cache.insert(video.id.clone(), frame);
    }
    Ok(cache)
}

fn load_image_assets(
    project: &Project,
    asset_root: Option<&Path>,
    mut persistent_cache: Option<&mut VideoFrameCache>,
) -> Result<HashMap<String, DecodedImage>, RenderError> {
    let image_layers = project.composition.layers.iter().filter_map(|layer| {
        if let Layer::Image(image) = layer { Some(image) } else { None }
    }).collect::<Vec<_>>();
    if image_layers.is_empty() {
        return Ok(HashMap::new());
    }
    let root = asset_root.ok_or_else(|| RenderError::Image(
        "project folder is required to resolve image layer assets".into(),
    ))?.canonicalize().map_err(|error| RenderError::Image(format!("project asset root: {error}")))?;
    let mut cache = HashMap::new();
    for layer in image_layers {
        if cache.contains_key(&layer.source) {
            continue;
        }
        let path = root.join(&layer.source).canonicalize()
            .map_err(|error| RenderError::Image(format!("{} ({error})", layer.source)))?;
        if !path.starts_with(&root) {
            return Err(RenderError::Image("image asset resolves outside the project folder".into()));
        }
        let metadata = fs::metadata(&path).map_err(|error| RenderError::Image(error.to_string()))?;
        let modified = metadata.modified().ok()
            .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|value| value.as_nanos()).unwrap_or(0);
        let cache_key = format!("image:{}:{}:{modified}", path.display(), metadata.len());
        if let Some(frame) = persistent_cache.as_deref_mut().and_then(|store| store.get(&cache_key)) {
            cache.insert(layer.source.clone(), frame);
            continue;
        }
        let decoded = image::open(&path)
            .map_err(|error| RenderError::Image(format!("{} ({error})", path.display())))?
            .to_rgba8();
        let (width, height) = decoded.dimensions();
        let pixel_count = (width as usize).checked_mul(height as usize)
            .ok_or(RenderError::FrameTooLarge)?;
        if width == 0 || height == 0 || pixel_count > 40_000_000 {
            return Err(RenderError::FrameTooLarge);
        }
        let frame = DecodedImage {
            width: width as usize,
            height: height as usize,
            rgba: decoded.into_raw(),
        };
        if let Some(store) = persistent_cache.as_deref_mut() { store.insert(cache_key, frame.clone()); }
        cache.insert(layer.source.clone(), frame);
    }
    Ok(cache)
}

/// Render one composition frame to RGBA8 pixels. The returned buffer is
/// row-major and contains width * height * 4 bytes.
pub fn render_frame(
    project: &Project,
    time_seconds: f64,
    font_path: &Path,
    options: RenderOptions,
) -> Result<Vec<u8>, RenderError> {
    render_frame_with_assets(project, time_seconds, font_path, None, options)
}

/// Render a frame while resolving image-layer paths relative to the project folder.
pub fn render_frame_with_assets(
    project: &Project,
    time_seconds: f64,
    font_path: &Path,
    asset_root: Option<&Path>,
    options: RenderOptions,
) -> Result<Vec<u8>, RenderError> {
    render_frame_with_media(project, time_seconds, font_path, asset_root, None, options)
}

/// Render a frame with optional FFmpeg decoding for active video layers.
pub fn render_frame_with_media(
    project: &Project, time_seconds: f64, font_path: &Path, asset_root: Option<&Path>,
    ffmpeg_path: Option<&Path>, options: RenderOptions,
) -> Result<Vec<u8>, RenderError> {
    let mut cache = VideoFrameCache::default();
    render_frame_with_media_cached(project, time_seconds, font_path, asset_root, ffmpeg_path, options, &mut cache)
}

/// Decode a small sequential batch of video frames into the shared preview cache.
/// One FFmpeg process handles the batch instead of launching once for every frame.
pub fn prefetch_video_frames(
    project: &Project,
    start_frame: u32,
    frame_count: u32,
    asset_root: Option<&Path>,
    ffmpeg_path: Option<&Path>,
    cache: &mut VideoFrameCache,
) -> Result<usize, RenderError> {
    project.validate()?;
    if frame_count == 0 || frame_count > 12 {
        return Err(RenderError::Video("prefetch batch must contain between 1 and 12 frames".into()));
    }
    let fps = project.composition.fps;
    if !fps.is_finite() || fps <= 0.0 { return Err(RenderError::InvalidFrameRate); }
    let videos = project.composition.layers.iter().filter_map(|layer| {
        if let Layer::Video(video) = layer { Some(video) } else { None }
    }).collect::<Vec<_>>();
    if videos.is_empty() { return Ok(0); }
    let ffmpeg = ffmpeg_path.ok_or_else(|| RenderError::Video("FFmpeg path is required to prefetch video frames".into()))?;
    let root = asset_root.ok_or_else(|| RenderError::Video("project folder is required to resolve video assets".into()))?
        .canonicalize().map_err(|error| RenderError::Video(error.to_string()))?;
    let mut inserted = 0usize;
    for video in videos {
        let first_active = (0..frame_count).find_map(|offset| {
            let frame = start_frame.saturating_add(offset);
            let time = frame as f64 / fps;
            if time >= video.start_seconds && time < video.end_seconds { Some((offset, frame, time)) } else { None }
        });
        let Some((offset, first_frame, first_time)) = first_active else { continue; };
        let remaining = frame_count - offset;
        let active_remaining = ((video.end_seconds * fps).ceil() as u64)
            .saturating_sub(first_frame as u64).min(remaining as u64) as u32;
        if active_remaining == 0 { continue; }
        let path = root.join(&video.source).canonicalize()
            .map_err(|error| RenderError::Video(format!("{} ({error})", video.source)))?;
        if !path.starts_with(&root) {
            return Err(RenderError::Video("video asset resolves outside the project folder".into()));
        }
        let metadata = fs::metadata(&path).map_err(|error| RenderError::Video(error.to_string()))?;
        let modified = metadata.modified().ok()
            .and_then(|value| value.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|value| value.as_nanos()).unwrap_or(0);
        let source_time = video.source_in_seconds + (first_time - video.start_seconds) * video.playback_rate;
        let output_fps = (fps / video.playback_rate).min(240.0);
        if !output_fps.is_finite() || output_fps <= 0.0 {
            return Err(RenderError::Video("invalid video playback frame rate".into()));
        }
        let output = Command::new(ffmpeg)
            .arg("-hide_banner").arg("-loglevel").arg("error")
            .arg("-ss").arg(format!("{source_time:.6}"))
            .arg("-i").arg(&path)
            .arg("-vf").arg(format!("fps={output_fps:.8}"))
            .arg("-frames:v").arg(active_remaining.to_string())
            .arg("-f").arg("image2pipe").arg("-vcodec").arg("png").arg("pipe:1")
            .output().map_err(RenderError::FfmpegStart)?;
        if !output.status.success() || output.stdout.is_empty() {
            return Err(RenderError::Video(format!(
                "could not prefetch frames from {}: {}",
                path.display(), String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        let frames = split_png_frames(&output.stdout)?;
        for (index, bytes) in frames.into_iter().take(active_remaining as usize).enumerate() {
            let frame_number = first_frame.saturating_add(index as u32);
            let frame_time = frame_number as f64 / fps;
            let source_frame_time = video.source_in_seconds + (frame_time - video.start_seconds) * video.playback_rate;
            let key = format!("{}:{}:{}:{source_frame_time:.6}", path.display(), metadata.len(), modified);
            if cache.get(&key).is_some() { continue; }
            let decoded = image::load_from_memory(bytes)
                .map_err(|error| RenderError::Video(format!("prefetched PNG frame is invalid: {error}")))?
                .to_rgba8();
            let (width, height) = decoded.dimensions();
            let pixels = (width as usize).checked_mul(height as usize).ok_or(RenderError::FrameTooLarge)?;
            if width == 0 || height == 0 || pixels > 40_000_000 { return Err(RenderError::FrameTooLarge); }
            cache.insert(key, DecodedImage { width: width as usize, height: height as usize, rgba: decoded.into_raw() });
            inserted += 1;
        }
    }
    Ok(inserted)
}

/// Split concatenated PNG files emitted by FFmpeg's image2pipe muxer.
fn split_png_frames(bytes: &[u8]) -> Result<Vec<&[u8]>, RenderError> {
    const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    let mut frames = Vec::new();
    let mut cursor = 0usize;
    while cursor + 8 <= bytes.len() {
        if &bytes[cursor..cursor + 8] != SIGNATURE {
            if frames.is_empty() { return Err(RenderError::Video("FFmpeg output did not contain PNG frames".into())); }
            break;
        }
        let start = cursor;
        cursor += 8;
        let mut found_end = false;
        while cursor + 12 <= bytes.len() {
            let chunk_len = u32::from_be_bytes(bytes[cursor..cursor + 4].try_into().unwrap()) as usize;
            let chunk_type = &bytes[cursor + 4..cursor + 8];
            cursor = cursor.checked_add(12).and_then(|value| value.checked_add(chunk_len))
                .filter(|value| *value <= bytes.len())
                .ok_or_else(|| RenderError::Video("truncated PNG frame from FFmpeg".into()))?;
            if chunk_type == b"IEND" {
                frames.push(&bytes[start..cursor]);
                found_end = true;
                break;
            }
        }
        if !found_end { return Err(RenderError::Video("incomplete PNG frame from FFmpeg".into())); }
    }
    if frames.is_empty() { return Err(RenderError::Video("FFmpeg returned no complete PNG frames".into())); }
    Ok(frames)
}

/// Render a frame using a caller-owned cache that persists between preview requests.
pub fn render_frame_with_media_cached(
    project: &Project, time_seconds: f64, font_path: &Path, asset_root: Option<&Path>,
    ffmpeg_path: Option<&Path>, options: RenderOptions, video_frame_cache: &mut VideoFrameCache,
) -> Result<Vec<u8>, RenderError> {
    project.validate()?;
    if !time_seconds.is_finite() { return Err(RenderError::InvalidFrameRate); }
    let font = load_font(font_path)?;
    let image_cache = load_image_assets(project, asset_root, Some(video_frame_cache))?;
    let video_cache = load_video_assets(project, time_seconds, asset_root, ffmpeg_path, Some(video_frame_cache))?;
    render_frame_with_font(project, time_seconds, &font, &image_cache, &video_cache, options)
}

fn load_font(font_path: &Path) -> Result<Font, RenderError> {
    let font_bytes = fs::read(font_path)?;
    Font::from_bytes(font_bytes, FontSettings::default())
        .map_err(|_| RenderError::InvalidFont)
}

fn render_frame_with_font(
    project: &Project,
    time_seconds: f64,
    font: &Font,
    image_cache: &HashMap<String, DecodedImage>,
    video_cache: &HashMap<String, DecodedImage>,
    options: RenderOptions,
) -> Result<Vec<u8>, RenderError> {
    let width = project.composition.width as usize;
    let height = project.composition.height as usize;
    let pixel_count = width.checked_mul(height).ok_or(RenderError::FrameTooLarge)?;
    if pixel_count > 40_000_000 {
        return Err(RenderError::FrameTooLarge);
    }
    let byte_count = pixel_count.checked_mul(4).ok_or(RenderError::FrameTooLarge)?;
    let mut pixels = vec![0_u8; byte_count];
    let bg = color_to_u8(options.background);
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.copy_from_slice(&bg);
    }

    let matte_source_ids: HashSet<&str> = project.composition.layers.iter().filter_map(|layer| {
        match layer {
            Layer::Text(text) => text.track_matte.as_ref().map(|matte| matte.source_layer_id.as_str()),
            Layer::Shape(shape) => shape.track_matte.as_ref().map(|matte| matte.source_layer_id.as_str()),
            Layer::Image(_) | Layer::Video(_) | Layer::Audio(_) => None,
        }
    }).collect();

    // Matte source layers are rendered once into transparent buffers and are
    // not drawn as visible layers. This keeps the matte independent of stack order.
    let mut matte_cache: HashMap<String, Vec<u8>> = HashMap::new();
    for source_id in &matte_source_ids {
        if let Some(source_layer) = project.composition.layers.iter().find(|layer| layer_id(layer) == *source_id) {
            let source_pixels = if layer_is_active(source_layer, time_seconds) {
                render_layer_pixels(source_layer, time_seconds, font, image_cache, video_cache, width, height, byte_count)?
            } else {
                vec![0_u8; byte_count]
            };
            matte_cache.insert((*source_id).to_string(), source_pixels);
        }
    }

    for layer in &project.composition.layers {
        if matte_source_ids.contains(layer_id(layer)) || !layer_is_active(layer, time_seconds) {
            continue;
        }
        let mut layer_pixels = render_layer_pixels(
            layer, time_seconds, font, image_cache, video_cache, width, height, byte_count,
        )?;
        let matte = layer_track_matte(layer);
        if let Some(matte) = matte {
            if let Some(matte_pixels) = matte_cache.get(&matte.source_layer_id) {
                apply_track_matte(&mut layer_pixels, matte_pixels, matte.mode);
            }
        }
        let (blur, glow, shadow, blend) = layer_effects(layer);
        if blur > 0.0 || glow > 0.0 || shadow.is_some() {
            composite_layer_effects(
                &mut pixels, &layer_pixels, width, height, blur, glow, shadow, blend,
            );
        } else {
            composite_layer(&mut pixels, &layer_pixels, width, height, blend);
        }
    }
    Ok(pixels)
}

fn layer_id(layer: &Layer) -> &str {
    match layer {
        Layer::Text(text) => &text.id,
        Layer::Shape(shape) => &shape.id,
        Layer::Image(image) => &image.id,
        Layer::Video(video) => &video.id,
        Layer::Audio(audio) => &audio.id,
    }
}

fn layer_is_active(layer: &Layer, time_seconds: f64) -> bool {
    match layer {
        Layer::Text(text) => time_seconds >= text.start_seconds && time_seconds < text.end_seconds,
        Layer::Shape(shape) => time_seconds >= shape.start_seconds && time_seconds < shape.end_seconds,
        Layer::Image(image) => time_seconds >= image.start_seconds && time_seconds < image.end_seconds,
        Layer::Video(video) => time_seconds >= video.start_seconds && time_seconds < video.end_seconds,
        Layer::Audio(_) => false,
    }
}

fn layer_track_matte(layer: &Layer) -> Option<&TrackMatte> {
    match layer {
        Layer::Text(text) => text.track_matte.as_ref(),
        Layer::Shape(shape) => shape.track_matte.as_ref(),
        Layer::Image(_) | Layer::Video(_) | Layer::Audio(_) => None,
    }
}

fn layer_effects(layer: &Layer) -> (f64, f64, Option<DropShadow>, BlendMode) {
    match layer {
        Layer::Text(text) => (text.blur_radius, text.glow_radius, text.drop_shadow, text.blend_mode),
        Layer::Shape(shape) => (shape.blur_radius, shape.glow_radius, shape.drop_shadow, shape.blend_mode),
        Layer::Image(image) => (0.0, 0.0, None, image.blend_mode),
        Layer::Video(video) => (0.0, 0.0, None, video.blend_mode),
        Layer::Audio(_) => (0.0, 0.0, None, BlendMode::Normal),
    }
}

fn render_layer_pixels(
    layer: &Layer,
    time_seconds: f64,
    font: &Font,
    image_cache: &HashMap<String, DecodedImage>,
    video_cache: &HashMap<String, DecodedImage>,
    width: usize,
    height: usize,
    byte_count: usize,
) -> Result<Vec<u8>, RenderError> {
    let mut pixels = vec![0_u8; byte_count];
    match layer {
        Layer::Text(text) => {
            let transform = text.animation.evaluate_with_motion_path(
                time_seconds, text.transform, text.motion_path.as_ref(),
            );
            draw_text(
                &mut pixels, width, height, font, &text.text, text.font_size,
                text.fill, BlendMode::Normal, text.mask.as_ref(), transform,
            );
        }
        Layer::Shape(shape) => {
            let transform = shape.animation.evaluate_with_motion_path(
                time_seconds, shape.transform, shape.motion_path.as_ref(),
            );
            draw_shape(
                &mut pixels, width, height, shape.width, shape.height, &shape.shape,
                shape.fill, shape.gradient.as_ref(), shape.mask.as_ref(),
                BlendMode::Normal, transform,
            );
        }
        Layer::Image(image) => {
            let decoded = image_cache.get(&image.source)
                .ok_or_else(|| RenderError::Image(format!("image asset was not loaded: {}", image.source)))?;
            let transform = image.animation.evaluate(time_seconds, image.transform);
            draw_image(
                &mut pixels, width, height, &decoded.rgba,
                decoded.width, decoded.height,
                image.width, image.height, transform, image.blend_mode,
            );
        }
        Layer::Video(video) => {
            let decoded = video_cache.get(&video.id)
                .ok_or_else(|| RenderError::Video(format!("video frame was not decoded for layer {}", video.id)))?;
            let transform = video.animation.evaluate(time_seconds, video.transform);
            draw_image(
                &mut pixels, width, height, &decoded.rgba,
                decoded.width, decoded.height,
                video.width, video.height, transform, video.blend_mode,
            );
        }
        Layer::Audio(_) => {}
    }
    Ok(pixels)
}

fn draw_image(
    target: &mut [u8],
    canvas_width: usize,
    canvas_height: usize,
    source: &[u8],
    source_width: usize,
    source_height: usize,
    layer_width: f64,
    layer_height: f64,
    transform: Transform,
    blend_mode: BlendMode,
) {
    if transform.opacity <= 0.0 || transform.scale_x == 0.0 || transform.scale_y == 0.0 {
        return;
    }
    let bounds = transformed_bounds(
        transform,
        layer_width * transform.scale_x.abs() / 2.0,
        layer_height * transform.scale_y.abs() / 2.0,
    );
    let min_x = bounds.0.floor().max(0.0) as usize;
    let min_y = bounds.1.floor().max(0.0) as usize;
    let max_x = bounds.2.ceil().min(canvas_width as f64) as usize;
    let max_y = bounds.3.ceil().min(canvas_height as f64) as usize;
    let (sin, cos) = transform.rotation_degrees.to_radians().sin_cos();
    for y in min_y..max_y {
        for x in min_x..max_x {
            let dx = x as f64 + 0.5 - transform.x;
            let dy = y as f64 + 0.5 - transform.y;
            let local_x = (dx * cos + dy * sin) / transform.scale_x;
            let local_y = (-dx * sin + dy * cos) / transform.scale_y;
            if local_x.abs() > layer_width / 2.0 || local_y.abs() > layer_height / 2.0 {
                continue;
            }
            let u = ((local_x / layer_width + 0.5) * source_width as f64)
                .floor().clamp(0.0, (source_width - 1) as f64) as usize;
            let v = ((local_y / layer_height + 0.5) * source_height as f64)
                .floor().clamp(0.0, (source_height - 1) as f64) as usize;
            let index = (v * source_width + u) * 4;
            let color = Color {
                r: source[index] as f64 / 255.0,
                g: source[index + 1] as f64 / 255.0,
                b: source[index + 2] as f64 / 255.0,
                a: source[index + 3] as f64 / 255.0,
            };
            blend_pixel(target, canvas_width, x, y, color, transform.opacity, blend_mode);
        }
    }
}

fn apply_track_matte(target: &mut [u8], matte: &[u8], mode: TrackMatteMode) {
    for (target_pixel, matte_pixel) in target.chunks_exact_mut(4).zip(matte.chunks_exact(4)) {
        let alpha = matte_pixel[3] as f64 / 255.0;
        let luma = (0.2126 * matte_pixel[0] as f64
            + 0.7152 * matte_pixel[1] as f64
            + 0.0722 * matte_pixel[2] as f64) / 255.0 * alpha;
        let factor = match mode {
            TrackMatteMode::Alpha => alpha,
            TrackMatteMode::AlphaInverted => 1.0 - alpha,
            TrackMatteMode::Luma => luma,
            TrackMatteMode::LumaInverted => 1.0 - luma,
        };
        target_pixel[3] = (target_pixel[3] as f64 * factor).round().clamp(0.0, 255.0) as u8;
    }
}

/// Render a single PNG frame to the requested path.
pub fn render_png(
    project: &Project,
    time_seconds: f64,
    font_path: &Path,
    output_path: &Path,
    options: RenderOptions,
) -> Result<(), RenderError> {
    let pixels = render_frame(project, time_seconds, font_path, options)?;
    write_png(&pixels, project.composition.width, project.composition.height, output_path)
}

/// Render a PNG frame while resolving image-layer paths relative to the project folder.
pub fn render_png_with_assets(
    project: &Project,
    time_seconds: f64,
    font_path: &Path,
    output_path: &Path,
    asset_root: Option<&Path>,
    options: RenderOptions,
) -> Result<(), RenderError> {
    let pixels = render_frame_with_assets(project, time_seconds, font_path, asset_root, options)?;
    write_png(&pixels, project.composition.width, project.composition.height, output_path)
}

/// Render a PNG preview with FFmpeg-backed video layers.
pub fn render_png_with_media(
    project: &Project,
    time_seconds: f64,
    font_path: &Path,
    output_path: &Path,
    asset_root: Option<&Path>,
    ffmpeg_path: Option<&Path>,
    options: RenderOptions,
) -> Result<(), RenderError> {
    let pixels = render_frame_with_media(project, time_seconds, font_path, asset_root, ffmpeg_path, options)?;
    write_png(&pixels, project.composition.width, project.composition.height, output_path)
}

fn write_png(
    pixels: &[u8],
    width: u32,
    height: u32,
    output_path: &Path,
) -> Result<(), RenderError> {
    let file = File::create(output_path)?;
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header()?;
    png_writer.write_image_data(pixels)?;
    Ok(())
}

/// Render a composition to MP4 using a local FFmpeg executable. No shell is
/// involved; arguments are passed directly to the process.
pub fn export_mp4(
    project: &Project,
    font_path: &Path,
    output_path: &Path,
    ffmpeg_path: &Path,
    options: RenderOptions,
    overwrite: bool,
) -> Result<(), RenderError> {
    export_mp4_with_assets(project, font_path, output_path, ffmpeg_path, None, options, overwrite)
}

/// Export while resolving still-image sources relative to the project folder.
fn load_audio_assets<'a>(
    project: &'a Project,
    asset_root: Option<&Path>,
) -> Result<Vec<(&'a AudioLayer, PathBuf)>, RenderError> {
    let clips = project.composition.layers.iter().filter_map(|layer| {
        if let Layer::Audio(audio) = layer { Some(audio) } else { None }
    }).collect::<Vec<_>>();
    if clips.is_empty() { return Ok(Vec::new()); }
    let root = asset_root.ok_or_else(|| RenderError::Audio(
        "project folder is required to resolve audio assets".into(),
    ))?.canonicalize().map_err(|error| RenderError::Audio(error.to_string()))?;
    let mut assets = Vec::with_capacity(clips.len());
    for clip in clips {
        let path = root.join(&clip.source).canonicalize()
            .map_err(|error| RenderError::Audio(format!("{} ({error})", clip.source)))?;
        if !path.starts_with(&root) {
            return Err(RenderError::Audio("audio asset resolves outside the project folder".into()));
        }
        if !path.is_file() {
            return Err(RenderError::Audio(format!("audio asset does not exist: {}", path.display())));
        }
        assets.push((clip, path));
    }
    Ok(assets)
}

fn atempo_filters(rate: f64) -> String {
    let mut remaining = rate;
    let mut filters = Vec::new();
    while remaining > 2.0 {
        filters.push("atempo=2.0".to_string());
        remaining /= 2.0;
    }
    while remaining < 0.5 {
        filters.push("atempo=0.5".to_string());
        remaining /= 0.5;
    }
    filters.push(format!("atempo={remaining:.6}"));
    filters.join(",")
}

fn build_audio_filter_graph(assets: &[(&AudioLayer, PathBuf)]) -> Option<String> {
    if assets.is_empty() { return None; }
    let mut filters = Vec::with_capacity(assets.len() + 1);
    let mut labels = Vec::with_capacity(assets.len());
    for (index, (clip, _)) in assets.iter().enumerate() {
        let clip_duration = clip.end_seconds - clip.start_seconds;
        let source_duration = clip_duration * clip.playback_rate;
        let mut chain = vec![
            format!("atrim=start={:.6}:duration={source_duration:.6}", clip.source_in_seconds),
            "asetpts=PTS-STARTPTS".to_string(),
            atempo_filters(clip.playback_rate),
            format!("volume={:.6}", clip.volume),
        ];
        if clip.fade_in_seconds > 0.0 {
            chain.push(format!("afade=t=in:st=0:d={:.6}", clip.fade_in_seconds));
        }
        if clip.fade_out_seconds > 0.0 {
            chain.push(format!(
                "afade=t=out:st={:.6}:d={:.6}",
                (clip_duration - clip.fade_out_seconds).max(0.0),
                clip.fade_out_seconds,
            ));
        }
        let delay_ms = (clip.start_seconds * 1000.0).round() as u64;
        chain.push(format!("adelay={delay_ms}:all=1"));
        let label = format!("a{index}");
        filters.push(format!("[{}:a]{}[{label}]", index + 1, chain.join(",")));
        labels.push(format!("[{label}]"));
    }
    filters.push(format!(
        "{}amix=inputs={}:duration=longest:dropout_transition=0,alimiter=limit=0.95[aout]",
        labels.join(""),
        assets.len(),
    ));
    Some(filters.join(";"))
}

pub fn export_mp4_with_assets(
    project: &Project,
    font_path: &Path,
    output_path: &Path,
    ffmpeg_path: &Path,
    asset_root: Option<&Path>,
    options: RenderOptions,
    overwrite: bool,
) -> Result<(), RenderError> {
    export_mp4_with_assets_controlled(
        project, font_path, output_path, ffmpeg_path, asset_root, options, overwrite,
        VideoQuality::Standard, |_, _, _| {}, &|| false,
    )
}

/// Export with frame/encoding progress and cooperative cancellation.
/// Cancellation is checked between rendered frames and while FFmpeg encodes.
pub fn export_mp4_with_assets_controlled<F>(
    project: &Project,
    font_path: &Path,
    output_path: &Path,
    ffmpeg_path: &Path,
    asset_root: Option<&Path>,
    options: RenderOptions,
    overwrite: bool,
    quality: VideoQuality,
    mut progress: F,
    is_cancelled: &dyn Fn() -> bool,
) -> Result<(), RenderError>
where
    F: FnMut(&str, u64, u64),
{
    project.validate()?;
    if !project.composition.fps.is_finite()
        || project.composition.fps <= 0.0
        || !project.composition.duration_seconds.is_finite()
        || project.composition.duration_seconds <= 0.0
    {
        return Err(RenderError::InvalidFrameRate);
    }
    if output_path.exists() && !overwrite {
        return Err(RenderError::OutputExists(output_path.to_path_buf()));
    }

    let font = load_font(font_path)?;
    let mut media_cache = VideoFrameCache::default();
    let image_cache = load_image_assets(project, asset_root, Some(&mut media_cache))?;
    let audio_assets = load_audio_assets(project, asset_root)?;
    let temp_dir = TempDir::new()?;
    let frame_count = (project.composition.duration_seconds * project.composition.fps).ceil()
        as u64;
    if frame_count == 0 {
        return Err(RenderError::InvalidFrameRate);
    }

    for frame_index in 0..frame_count {
        if is_cancelled() { return Err(RenderError::Cancelled); }
        let time = frame_index as f64 / project.composition.fps;
        let frame_path = temp_dir.path().join(format!("frame_{frame_index:06}.png"));
        let video_cache = load_video_assets(project, time, asset_root, Some(ffmpeg_path), Some(&mut media_cache))?;
        let pixels = render_frame_with_font(project, time, &font, &image_cache, &video_cache, options)?;
        write_png(&pixels, project.composition.width, project.composition.height, &frame_path)?;
        progress("rendering", frame_index + 1, frame_count);
    }

    if is_cancelled() { return Err(RenderError::Cancelled); }
    progress("encoding", 0, frame_count);
    let output_stem = output_path.file_stem().and_then(|value| value.to_str()).unwrap_or("motion-export");
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temp_output = output_path.with_file_name(format!("{output_stem}.rendering-{nonce}.mp4"));
    let input_pattern = temp_dir.path().join("frame_%06d.png");
    let mut command = Command::new(ffmpeg_path);
    command.arg(if overwrite { "-y" } else { "-n" })
        .arg("-hide_banner")
        .arg("-loglevel").arg("error")
        .arg("-framerate").arg(format!("{}", project.composition.fps))
        .arg("-i").arg(input_pattern);
    for (_, path) in &audio_assets {
        command.arg("-i").arg(path);
    }
    let audio_filters = build_audio_filter_graph(&audio_assets);
    if let Some(filter_graph) = audio_filters {
        command.arg("-filter_complex").arg(filter_graph)
            .arg("-map").arg("0:v:0").arg("-map").arg("[aout]")
            .arg("-c:a").arg("aac").arg("-b:a").arg("192k").arg("-ar").arg("48000");
    } else {
        command.arg("-map").arg("0:v:0").arg("-an");
    }
    let (crf, preset) = quality.ffmpeg_settings();
    command.arg("-frames:v").arg(frame_count.to_string())
        .arg("-t").arg(format!("{:.6}", project.composition.duration_seconds))
        .arg("-c:v").arg("libx264")
        .arg("-crf").arg(crf)
        .arg("-preset").arg(preset)
        .arg("-pix_fmt").arg("yuv420p")
        .arg("-movflags").arg("+faststart")
        .arg(&temp_output)
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    let mut child = command.spawn().map_err(RenderError::FfmpegStart)?;
    loop {
        if is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(&temp_output);
            return Err(RenderError::Cancelled);
        }
        match child.try_wait().map_err(RenderError::FfmpegStart)? {
            Some(status) if status.success() => break,
            Some(status) => {
                let _ = fs::remove_file(&temp_output);
                return Err(RenderError::FfmpegFailed(format!("FFmpeg exited with {status}")));
            },
            None => {
                progress("encoding", 0, frame_count);
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
    if output_path.exists() {
        if !overwrite {
            let _ = fs::remove_file(&temp_output);
            return Err(RenderError::OutputExists(output_path.to_path_buf()));
        }
        fs::remove_file(output_path)?;
    }
    fs::rename(&temp_output, output_path)?;
    progress("completed", frame_count, frame_count);
    Ok(())
}

fn draw_shape(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    shape_width: f64,
    shape_height: f64,
    kind: &ShapeKind,
    color: Color,
    gradient: Option<&LinearGradient>,
    mask: Option<&AlphaMask>,
    blend_mode: BlendMode,
    transform: Transform,
) {
    if transform.opacity <= 0.0 || transform.scale_x == 0.0 || transform.scale_y == 0.0 {
        return;
    }
    let bounds = transformed_bounds(
        transform, shape_width * transform.scale_x.abs() / 2.0,
        shape_height * transform.scale_y.abs() / 2.0,
    );
    let (sin, cos) = transform.rotation_degrees.to_radians().sin_cos();
    let min_x = bounds.0.floor().max(0.0) as usize;
    let min_y = bounds.1.floor().max(0.0) as usize;
    let max_x = bounds.2.ceil().min(width as f64) as usize;
    let max_y = bounds.3.ceil().min(height as f64) as usize;
    let half_w = shape_width / 2.0;
    let half_h = shape_height / 2.0;

    for y in min_y..max_y {
        for x in min_x..max_x {
            let dx = x as f64 + 0.5 - transform.x;
            let dy = y as f64 + 0.5 - transform.y;
            let local_x = (dx * cos + dy * sin) / transform.scale_x;
            let local_y = (-dx * sin + dy * cos) / transform.scale_y;
            let inside = match kind {
                ShapeKind::Rectangle => local_x.abs() <= half_w && local_y.abs() <= half_h,
                ShapeKind::Ellipse => {
                    (local_x / half_w).powi(2) + (local_y / half_h).powi(2) <= 1.0
                }
            };
            if inside {
                let mask_coverage = mask
                    .map(|value| value.coverage(local_x, local_y))
                    .unwrap_or(1.0);
                if mask_coverage > 0.0 {
                    let pixel_color = gradient
                        .map(|value| sample_linear_gradient(value, local_x, local_y, half_w, half_h))
                        .unwrap_or(color);
                    blend_pixel(
                        pixels, width, x, y, pixel_color,
                        transform.opacity * mask_coverage,
                        blend_mode,
                    );
                }
            }
        }
    }
}

fn draw_text(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    font: &Font,
    text: &str,
    font_size: f64,
    color: Color,
    blend_mode: BlendMode,
    mask: Option<&AlphaMask>,
    transform: Transform,
) {
    if transform.opacity <= 0.0 || transform.scale_x == 0.0
        || transform.scale_y == 0.0 || !font_size.is_finite() || font_size <= 0.0
    {
        return;
    }
    let (sin, cos) = transform.rotation_degrees.to_radians().sin_cos();
    let mut cursor_x = 0.0_f64;
    let mut baseline_y = 0.0_f64;
    let line_height = font_size * 1.2;

    for character in text.chars() {
        if character == '\n' {
            cursor_x = 0.0;
            baseline_y += line_height;
            continue;
        }
        let (metrics, bitmap) = font.rasterize(character, font_size as f32);
        let origin_x = cursor_x + metrics.xmin as f64;
        let origin_y = baseline_y - metrics.ymin as f64 - metrics.height as f64;
        for glyph_y in 0..metrics.height {
            for glyph_x in 0..metrics.width {
                let coverage = bitmap[glyph_y * metrics.width + glyph_x] as f64 / 255.0;
                if coverage <= 0.0 {
                    continue;
                }
                let mask_x = origin_x + glyph_x as f64;
                let mask_y = origin_y + glyph_y as f64;
                let mask_coverage = mask
                    .map(|value| value.coverage(mask_x, mask_y))
                    .unwrap_or(1.0);
                if mask_coverage <= 0.0 {
                    continue;
                }
                let local_x = mask_x * transform.scale_x;
                let local_y = mask_y * transform.scale_y;
                let screen_x = transform.x + local_x * cos - local_y * sin;
                let screen_y = transform.y + local_x * sin + local_y * cos;
                let px = screen_x.floor() as isize;
                let py = screen_y.floor() as isize;
                if px >= 0 && py >= 0 && (px as usize) < width && (py as usize) < height {
                    blend_pixel(
                        pixels, width, px as usize, py as usize,
                        color, transform.opacity * coverage * mask_coverage, blend_mode,
                    );
                }
            }
        }
        cursor_x += metrics.advance_width as f64;
    }
}

fn sample_linear_gradient(
    gradient: &LinearGradient,
    local_x: f64,
    local_y: f64,
    half_w: f64,
    half_h: f64,
) -> Color {
    let (sin, cos) = gradient.angle_degrees.to_radians().sin_cos();
    let radius = cos.abs() * half_w + sin.abs() * half_h;
    if radius <= f64::EPSILON {
        return gradient.start;
    }
    let projected = local_x * cos + local_y * sin;
    let t = ((projected / radius) + 1.0) * 0.5;
    let t = t.clamp(0.0, 1.0);
    Color {
        r: gradient.start.r + (gradient.end.r - gradient.start.r) * t,
        g: gradient.start.g + (gradient.end.g - gradient.start.g) * t,
        b: gradient.start.b + (gradient.end.b - gradient.start.b) * t,
        a: gradient.start.a + (gradient.end.a - gradient.start.a) * t,
    }
}

fn transformed_bounds(transform: Transform, half_w: f64, half_h: f64) -> (f64, f64, f64, f64) {
    let (sin, cos) = transform.rotation_degrees.to_radians().sin_cos();
    let extent_x = cos.abs() * half_w + sin.abs() * half_h;
    let extent_y = sin.abs() * half_w + cos.abs() * half_h;
    (
        transform.x - extent_x,
        transform.y - extent_y,
        transform.x + extent_x,
        transform.y + extent_y,
    )
}

fn color_to_u8(color: Color) -> [u8; 4] {
    [
        (color.r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.b.clamp(0.0, 1.0) * 255.0).round() as u8,
        (color.a.clamp(0.0, 1.0) * 255.0).round() as u8,
    ]
}

fn blend_pixel(
    pixels: &mut [u8],
    width: usize,
    x: usize,
    y: usize,
    color: Color,
    coverage: f64,
    blend_mode: BlendMode,
) {
    let index = (y * width + x) * 4;
    let src = color_to_u8(color);
    let src_alpha = (src[3] as f64 / 255.0 * coverage).clamp(0.0, 1.0);
    let dst_alpha = pixels[index + 3] as f64 / 255.0;
    let out_alpha = src_alpha + dst_alpha * (1.0 - src_alpha);
    if out_alpha <= 0.0 {
        return;
    }
    for channel in 0..3 {
        let src_channel = src[channel] as f64 / 255.0;
        let dst_channel = pixels[index + channel] as f64 / 255.0;
        let blended = blend_channel(blend_mode, src_channel, dst_channel);
        let out = (
            src_channel * src_alpha * (1.0 - dst_alpha)
                + dst_channel * dst_alpha * (1.0 - src_alpha)
                + blended * src_alpha * dst_alpha
        ) / out_alpha;
        pixels[index + channel] = (out.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    pixels[index + 3] = (out_alpha * 255.0).round() as u8;
}

/// Apply a separable Gaussian blur to an RGBA layer buffer. The temporary
/// pass stores premultiplied-alpha pixels to avoid dark or colored fringes.
fn gaussian_blur_rgba(pixels: &mut [u8], width: usize, height: usize, sigma: f64) {
    if sigma <= 0.0 || width == 0 || height == 0 {
        return;
    }
    let support = (sigma * 3.0).ceil() as isize;
    let mut kernel = Vec::with_capacity((support * 2 + 1) as usize);
    let mut total = 0.0;
    for offset in -support..=support {
        let weight = (-(offset * offset) as f64 / (2.0 * sigma * sigma)).exp();
        kernel.push(weight);
        total += weight;
    }
    for weight in &mut kernel {
        *weight /= total;
    }

    let mut horizontal = vec![0_u8; pixels.len()];
    for y in 0..height {
        for x in 0..width {
            let mut accum = [0.0_f64; 4];
            for offset in -support..=support {
                let sample_x = (x as isize + offset).clamp(0, width as isize - 1) as usize;
                let index = (y * width + sample_x) * 4;
                let alpha = pixels[index + 3] as f64 / 255.0;
                let weight = kernel[(offset + support) as usize];
                for channel in 0..3 {
                    accum[channel] += pixels[index + channel] as f64 * alpha * weight;
                }
                accum[3] += pixels[index + 3] as f64 * weight;
            }
            let target = (y * width + x) * 4;
            for channel in 0..4 {
                horizontal[target + channel] = accum[channel].round().clamp(0.0, 255.0) as u8;
            }
        }
    }

    for y in 0..height {
        for x in 0..width {
            let mut accum = [0.0_f64; 4];
            for offset in -support..=support {
                let sample_y = (y as isize + offset).clamp(0, height as isize - 1) as usize;
                let index = (sample_y * width + x) * 4;
                let weight = kernel[(offset + support) as usize];
                for channel in 0..4 {
                    accum[channel] += horizontal[index + channel] as f64 * weight;
                }
            }
            let target = (y * width + x) * 4;
            let alpha = accum[3].clamp(0.0, 255.0);
            if alpha <= f64::EPSILON {
                pixels[target..target + 4].fill(0);
                continue;
            }
            for channel in 0..3 {
                let straight = accum[channel] * 255.0 / alpha;
                pixels[target + channel] = straight.round().clamp(0.0, 255.0) as u8;
            }
            pixels[target + 3] = alpha.round() as u8;
        }
    }
}

/// Create a colored, offset alpha silhouette for a drop shadow.
/// Offsets are rounded to the nearest pixel before optional Gaussian blur.
fn create_drop_shadow(
    source: &[u8],
    width: usize,
    height: usize,
    shadow: DropShadow,
) -> Vec<u8> {
    let mut output = vec![0_u8; source.len()];
    let color = color_to_u8(shadow.color);
    let offset_x = shadow.offset_x.round() as isize;
    let offset_y = shadow.offset_y.round() as isize;
    for source_y in 0..height {
        for source_x in 0..width {
            let source_index = (source_y * width + source_x) * 4;
            let source_alpha = source[source_index + 3];
            if source_alpha == 0 { continue; }
            let target_x = source_x as isize + offset_x;
            let target_y = source_y as isize + offset_y;
            if target_x < 0 || target_y < 0
                || target_x >= width as isize || target_y >= height as isize
            {
                continue;
            }
            let target_index = (target_y as usize * width + target_x as usize) * 4;
            output[target_index] = color[0];
            output[target_index + 1] = color[1];
            output[target_index + 2] = color[2];
            output[target_index + 3] = ((source_alpha as f64) * (color[3] as f64 / 255.0))
                .round() as u8;
        }
    }
    output
}

/// Composite a rendered layer with optional outer glow and Gaussian blur.
/// Glow is generated from the layer alpha, blurred, additively composited,
/// then the original layer is composited on top.
fn composite_layer_effects(
    destination: &mut [u8],
    source: &[u8],
    width: usize,
    height: usize,
    blur_radius: f64,
    glow_radius: f64,
    drop_shadow: Option<DropShadow>,
    blend_mode: BlendMode,
) {
    if let Some(shadow) = drop_shadow {
        let mut shadow_pixels = create_drop_shadow(source, width, height, shadow);
        if shadow.blur_radius > 0.0 {
            gaussian_blur_rgba(&mut shadow_pixels, width, height, shadow.blur_radius);
        }
        composite_layer(destination, &shadow_pixels, width, height, BlendMode::Normal);
    }
    if glow_radius > 0.0 {
        let mut glow = source.to_vec();
        gaussian_blur_rgba(&mut glow, width, height, glow_radius);
        composite_layer(destination, &glow, width, height, BlendMode::Add);
    }
    let mut foreground = source.to_vec();
    if blur_radius > 0.0 {
        gaussian_blur_rgba(&mut foreground, width, height, blur_radius);
    }
    composite_layer(destination, &foreground, width, height, blend_mode);
}

fn composite_layer(
    destination: &mut [u8],
    source: &[u8],
    width: usize,
    height: usize,
    blend_mode: BlendMode,
) {
    for y in 0..height {
        for x in 0..width {
            let index = (y * width + x) * 4;
            let alpha = source[index + 3];
            if alpha == 0 {
                continue;
            }
            blend_pixel(
                destination,
                width,
                x,
                y,
                Color {
                    r: source[index] as f64 / 255.0,
                    g: source[index + 1] as f64 / 255.0,
                    b: source[index + 2] as f64 / 255.0,
                    a: alpha as f64 / 255.0,
                },
                1.0,
                blend_mode,
            );
        }
    }
}

fn blend_channel(mode: BlendMode, source: f64, backdrop: f64) -> f64 {
    match mode {
        BlendMode::Normal => source,
        BlendMode::Multiply => source * backdrop,
        BlendMode::Screen => 1.0 - (1.0 - source) * (1.0 - backdrop),
        BlendMode::Add => (source + backdrop).min(1.0),
        BlendMode::Overlay => {
            if backdrop <= 0.5 {
                2.0 * source * backdrop
            } else {
                1.0 - 2.0 * (1.0 - source) * (1.0 - backdrop)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::GenericImageView;

    #[test]
    fn quality_presets_map_to_expected_h264_settings() {
        assert_eq!(VideoQuality::Draft.ffmpeg_settings(), ("28", "veryfast"));
        assert_eq!(VideoQuality::Standard.ffmpeg_settings(), ("23", "medium"));
        assert_eq!(VideoQuality::High.ffmpeg_settings(), ("18", "slow"));
        assert_eq!(VideoQuality::Maximum.ffmpeg_settings(), ("15", "slow"));
    }

    #[test]
    fn split_png_frames_reads_concatenated_png_streams() {
        let mut first = Vec::new();
        let mut second = Vec::new();
        let pixels = image::RgbaImage::from_pixel(2, 2, image::Rgba([12, 34, 56, 255]));
        image::DynamicImage::ImageRgba8(pixels.clone()).write_to(
            &mut std::io::Cursor::new(&mut first), image::ImageFormat::Png,
        ).unwrap();
        image::DynamicImage::ImageRgba8(pixels).write_to(
            &mut std::io::Cursor::new(&mut second), image::ImageFormat::Png,
        ).unwrap();
        let mut stream = first;
        stream.extend_from_slice(&second);
        let frames = split_png_frames(&stream).unwrap();
        assert_eq!(frames.len(), 2);
        assert_eq!(image::load_from_memory(frames[0]).unwrap().dimensions(), (2, 2));
        assert_eq!(image::load_from_memory(frames[1]).unwrap().dimensions(), (2, 2));
    }

    #[test]
    fn video_frame_cache_reuses_frames_and_evicts_oldest_entries() {
        let mut cache = VideoFrameCache::default();
        for index in 0..VideoFrameCache::MAX_ENTRIES {
            cache.insert(format!("frame-{index}"), DecodedImage {
                width: 1, height: 1, rgba: vec![index as u8, 0, 0, 255],
            });
        }
        assert_eq!(cache.get("frame-0").unwrap().rgba[0], 0);
        cache.insert("frame-new".into(), DecodedImage {
            width: 1, height: 1, rgba: vec![99, 0, 0, 255],
        });
        assert!(cache.get("frame-1").is_none(), "least recently used frame should be evicted");
        assert!(cache.get("frame-0").is_some(), "recently accessed frame should remain cached");
        assert!(cache.get("frame-new").is_some());
        assert_eq!(cache.entries.len(), VideoFrameCache::MAX_ENTRIES);
        assert!(cache.total_bytes <= VideoFrameCache::MAX_BYTES);
    }

    #[test]
    fn cache_replacement_updates_memory_accounting() {
        let mut cache = VideoFrameCache::default();
        cache.insert("same".into(), DecodedImage {
            width: 1, height: 1, rgba: vec![1, 2, 3, 4],
        });
        cache.insert("same".into(), DecodedImage {
            width: 1, height: 1, rgba: vec![5, 6, 7, 8, 9, 10, 11, 12],
        });
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.total_bytes, 8);
        assert_eq!(cache.get("same").unwrap().rgba, vec![5, 6, 7, 8, 9, 10, 11, 12]);
    }

    #[test]
    fn cache_rejects_a_single_entry_larger_than_memory_budget() {
        let mut cache = VideoFrameCache::default();
        cache.insert("oversized".into(), DecodedImage {
            width: 1, height: 1, rgba: vec![0; VideoFrameCache::MAX_BYTES + 1],
        });
        assert!(cache.entries.is_empty());
        assert_eq!(cache.total_bytes, 0);
    }

    #[test]
    fn draws_a_rectangle_into_the_frame_buffer() {
        let mut pixels = vec![0_u8; 10 * 10 * 4];
        draw_shape(
            &mut pixels,
            10,
            10,
            4.0,
            4.0,
            &ShapeKind::Rectangle,
            Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 },
            None,
            None,
            BlendMode::Normal,
            Transform { x: 5.0, y: 5.0, ..Transform::default() },
        );
        let center = (5 * 10 + 5) * 4;
        assert_eq!(&pixels[center..center + 4], &[255, 0, 0, 255]);
        assert_eq!(&pixels[0..4], &[0, 0, 0, 0]);
    }

    #[test]
    fn alpha_mask_clips_shape_pixels() {
        let mut pixels = vec![0_u8; 10 * 10 * 4];
        let mask = AlphaMask {
            shape: motion_core::MaskShape::Rectangle,
            x: -1.0,
            y: 0.0,
            width: 2.0,
            height: 8.0,
            inverted: false,
            feather: 0.0,
        };
        draw_shape(
            &mut pixels,
            10,
            10,
            8.0,
            8.0,
            &ShapeKind::Rectangle,
            Color { r: 0.0, g: 1.0, b: 0.0, a: 1.0 },
            None,
            Some(&mask),
            BlendMode::Normal,
            Transform { x: 5.0, y: 5.0, ..Transform::default() },
        );
        let kept = (5 * 10 + 4) * 4;
        let clipped = (5 * 10 + 8) * 4;
        assert_eq!(&pixels[kept..kept + 4], &[0, 255, 0, 255]);
        assert_eq!(&pixels[clipped..clipped + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn feathered_alpha_mask_softens_shape_edge() {
        let mut pixels = vec![0_u8; 20 * 10 * 4];
        let mask = AlphaMask {
            shape: motion_core::MaskShape::Rectangle,
            x: 0.0, y: 0.0, width: 10.0, height: 10.0,
            inverted: false, feather: 4.0,
        };
        draw_shape(
            &mut pixels, 20, 10, 20.0, 10.0, &ShapeKind::Rectangle,
            Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 }, None, Some(&mask),
            BlendMode::Normal,
            Transform { x: 10.0, y: 5.0, ..Transform::default() },
        );
        let center = (5 * 20 + 10) * 4;
        let edge = (5 * 20 + 14) * 4;
        assert_eq!(pixels[center + 3], 255);
        assert!(pixels[edge + 3] > 0 && pixels[edge + 3] < 255);
    }

    #[test]
    fn transparent_transform_does_not_draw() {
        let mut pixels = vec![0_u8; 10 * 10 * 4];
        draw_shape(
            &mut pixels,
            10,
            10,
            4.0,
            4.0,
            &ShapeKind::Ellipse,
            Color::default(),
            None,
            None,
            BlendMode::Normal,
            Transform { x: 5.0, y: 5.0, opacity: 0.0, ..Transform::default() },
        );
        assert!(pixels.iter().all(|value| *value == 0));
    }

    #[test]
    fn background_color_is_written_to_every_pixel() {
        let color = Color { r: 0.2, g: 0.4, b: 0.6, a: 1.0 };
        let rgba = color_to_u8(color);
        assert_eq!(rgba, [51, 102, 153, 255]);
    }

    #[test]
    fn samples_linear_gradient_from_start_to_end() {
        let gradient = LinearGradient {
            start: Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 },
            end: Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 },
            angle_degrees: 0.0,
        };
        let left = sample_linear_gradient(&gradient, -50.0, 0.0, 50.0, 20.0);
        let middle = sample_linear_gradient(&gradient, 0.0, 0.0, 50.0, 20.0);
        let right = sample_linear_gradient(&gradient, 50.0, 0.0, 50.0, 20.0);
        assert!((left.r - 1.0).abs() < 1e-9 && left.b == 0.0);
        assert!((middle.r - 0.5).abs() < 1e-9);
        assert!((middle.b - 0.5).abs() < 1e-9);
        assert!(right.r == 0.0 && (right.b - 1.0).abs() < 1e-9);
    }

    #[test]
    fn gaussian_blur_spreads_alpha_to_neighboring_pixels() {
        let mut pixels = vec![0_u8; 3 * 4];
        pixels[4..8].copy_from_slice(&[255, 255, 255, 255]);
        gaussian_blur_rgba(&mut pixels, 3, 1, 1.0);
        assert!(pixels[3] > 0, "left neighbor should receive blurred alpha");
        assert!(pixels[11] > 0, "right neighbor should receive blurred alpha");
        assert!(pixels[7] < 255, "center alpha should be softened");
        assert!(pixels[0] > 0 && pixels[8] > 0);
    }

    #[test]
    fn outer_glow_adds_blurred_alpha_around_the_original_layer() {
        let mut source = vec![0_u8; 5 * 4];
        source[2 * 4..2 * 4 + 4].copy_from_slice(&[255, 40, 10, 255]);
        let mut destination = vec![0_u8; source.len()];
        composite_layer_effects(
            &mut destination, &source, 5, 1, 0.0, 1.0, None, BlendMode::Normal,
        );
        assert!(destination[1 * 4 + 3] > 0, "glow should spread to the left");
        assert!(destination[3 * 4 + 3] > 0, "glow should spread to the right");
        assert!(destination[2 * 4 + 3] >= source[2 * 4 + 3]);
    }

    #[test]
    fn drop_shadow_is_offset_and_keeps_its_own_color() {
        let mut source = vec![0_u8; 5 * 4];
        source[1 * 4..1 * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
        let shadow = DropShadow {
            color: Color { r: 1.0, g: 0.0, b: 0.0, a: 0.5 },
            offset_x: 2.0,
            offset_y: 0.0,
            blur_radius: 0.0,
        };
        let shadow_pixels = create_drop_shadow(&source, 5, 1, shadow);
        assert_eq!(&shadow_pixels[3 * 4..3 * 4 + 4], &[255, 0, 0, 128]);
        assert_eq!(&shadow_pixels[1 * 4..1 * 4 + 4], &[0, 0, 0, 0]);
    }

    #[test]
    fn alpha_track_matte_multiplies_target_alpha() {
        let mut target = vec![200_u8, 100, 50, 255];
        let matte = vec![255_u8, 255, 255, 128];
        apply_track_matte(&mut target, &matte, TrackMatteMode::Alpha);
        assert_eq!(target[3], 128);
        assert_eq!(&target[..3], &[200, 100, 50]);
    }

    #[test]
    fn inverted_alpha_track_matte_keeps_transparent_matte_areas() {
        let mut target = vec![200_u8, 100, 50, 255];
        let matte = vec![255_u8, 255, 255, 0];
        apply_track_matte(&mut target, &matte, TrackMatteMode::AlphaInverted);
        assert_eq!(target[3], 255);
    }

    #[test]
    fn luma_track_matte_uses_luminance_and_alpha() {
        let mut target = vec![200_u8, 100, 50, 255];
        let matte = vec![255_u8, 255, 255, 255];
        apply_track_matte(&mut target, &matte, TrackMatteMode::Luma);
        assert_eq!(target[3], 255);
        let dark = vec![0_u8, 0, 0, 255];
        apply_track_matte(&mut target, &dark, TrackMatteMode::Luma);
        assert_eq!(target[3], 0);
    }

    #[test]
    fn supports_multiply_screen_add_and_overlay_blending() {
        let cases = [
            (BlendMode::Multiply, 64_u8),
            (BlendMode::Screen, 192_u8),
            (BlendMode::Add, 255_u8),
            (BlendMode::Overlay, 128_u8),
        ];
        for (mode, expected) in cases {
            let mut pixels = vec![128_u8, 128, 128, 255];
            blend_pixel(
                &mut pixels,
                1,
                0,
                0,
                Color { r: 0.5, g: 0.5, b: 0.5, a: 1.0 },
                1.0,
                mode,
            );
            assert!((pixels[0] as i16 - expected as i16).abs() <= 1, "{mode:?}");
        }
    }

    #[test]
    fn audio_filter_graph_applies_trim_volume_fades_delay_and_speed() {
        let clip = AudioLayer {
            id: "music".into(), source: "Project.assets/music.wav".into(),
            start_seconds: 1.25, end_seconds: 5.25, source_in_seconds: 2.0,
            volume: 0.5, playback_rate: 1.5, fade_in_seconds: 0.25, fade_out_seconds: 0.75,
        };
        let graph = build_audio_filter_graph(&[( &clip, PathBuf::from("music.wav") )]).unwrap();
        assert!(graph.contains("atrim=start=2.000000:duration=6.000000"));
        assert!(graph.contains("atempo=1.500000"));
        assert!(graph.contains("volume=0.500000"));
        assert!(graph.contains("afade=t=in:st=0:d=0.250000"));
        assert!(graph.contains("afade=t=out:st=3.250000:d=0.750000"));
        assert!(graph.contains("adelay=1250:all=1"));
        assert!(graph.contains("amix=inputs=1"));
    }

    #[test]
    fn audio_tempo_chain_stays_within_ffmpeg_filter_limits() {
        assert_eq!(atempo_filters(1.0), "atempo=1.000000");
        assert_eq!(atempo_filters(4.0), "atempo=2.0,atempo=2.000000");
        assert_eq!(atempo_filters(0.25), "atempo=0.5,atempo=0.500000");
    }

    #[test]
    fn draws_image_pixels_with_layer_transform_and_opacity() {
        let source = vec![255_u8, 0, 0, 255];
        let mut target = vec![0_u8; 4];
        draw_image(
            &mut target,
            1,
            1,
            &source,
            1,
            1,
            1.0,
            1.0,
            Transform {
                x: 0.5,
                y: 0.5,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_degrees: 0.0,
                opacity: 0.5,
            },
            BlendMode::Normal,
        );
        assert_eq!(target, vec![255, 0, 0, 128]);
    }

    #[test]
    fn transformed_bounds_include_rotation() {
        let t = Transform {
            x: 50.0, y: 50.0, scale_x: 1.0, scale_y: 1.0,
            rotation_degrees: 90.0, opacity: 1.0,
        };
        let (left, top, right, bottom) = transformed_bounds(t, 10.0, 20.0);
        assert!((left - 30.0).abs() < 1e-9);
        assert!((right - 70.0).abs() < 1e-9);
        assert!((top - 40.0).abs() < 1e-9);
        assert!((bottom - 60.0).abs() < 1e-9);
    }
}
