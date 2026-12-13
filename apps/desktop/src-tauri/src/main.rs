#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use motion_core::{Layer, Project, ProjectCommand};
use motion_renderer::{export_mp4_with_assets_controlled, image_dimensions, prefetch_video_frames, render_frame_with_media_cached, render_png_with_media, RenderOptions, VideoQuality, VideoFrameCache};
use base64::Engine as _;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, State};
use motion_ai::{estimate_cost, execute_provider_request, route_task, AiProviderStore, AiRouteRequest, ProviderConfig};

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct RenderJobSnapshot {
    id: String, status: String, stage: String, progress: f64,
    current: u64, total: u64, output_path: String, message: String,
}
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct RenderJobRequest {
    project_json: String, font_path: String, output_path: String, ffmpeg_path: String,
    project_path: String, overwrite: bool, quality: String,
}
#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct RenderJobEntry { snapshot: RenderJobSnapshot, request: RenderJobRequest }
struct RenderJobManager {
    jobs: Vec<RenderJobEntry>,
    cancellations: HashMap<String, Arc<AtomicBool>>,
    worker_running: bool,
    queue_file: Option<PathBuf>,
}
impl Default for RenderJobManager {
    fn default() -> Self {
        Self { jobs: Vec::new(), cancellations: HashMap::new(), worker_running: false, queue_file: None }
    }
}
fn write_manifest(path: &PathBuf, bytes: &[u8]) {
    let temp = PathBuf::from(format!("{}.tmp", path.display()));
    let backup = PathBuf::from(format!("{}.bak", path.display()));
    if fs::write(&temp, bytes).is_err() { return; }
    let had_previous = path.exists();
    if had_previous {
        let _ = fs::remove_file(&backup);
        if fs::rename(path, &backup).is_err() { let _ = fs::remove_file(&temp); return; }
    }
    if fs::rename(&temp, path).is_err() {
        if had_previous { let _ = fs::rename(&backup, path); }
        let _ = fs::remove_file(&temp);
        return;
    }
    if had_previous { let _ = fs::remove_file(&backup); }
}
fn persist_render_job(snapshot: &RenderJobSnapshot) {
    let path = PathBuf::from(format!("{}.motionjob.json", snapshot.output_path));
    if let Ok(bytes) = serde_json::to_vec_pretty(snapshot) { write_manifest(&path, &bytes); }
}
fn persist_render_queue(state: &RenderJobManager) {
    if let Some(path) = &state.queue_file {
        if let Ok(bytes) = serde_json::to_vec_pretty(&state.jobs) { write_manifest(path, &bytes); }
    }
}
fn quality_from_name(name: &str) -> Result<VideoQuality, String> {
    match name {
        "draft" => Ok(VideoQuality::Draft),
        "standard" => Ok(VideoQuality::Standard),
        "high" => Ok(VideoQuality::High),
        "maximum" => Ok(VideoQuality::Maximum),
        _ => Err("Unknown export quality preset.".into()),
    }
}
fn start_render_queue_worker(shared: Arc<Mutex<RenderJobManager>>) {
    std::thread::spawn(move || loop {
        let (entry, cancel) = {
            let mut state = match shared.lock() { Ok(value) => value, Err(_) => return };
            let Some(index) = state.jobs.iter().position(|job| job.snapshot.status == "queued") else {
                state.worker_running = false;
                persist_render_queue(&state);
                return;
            };
            let id = state.jobs[index].snapshot.id.clone();
            state.jobs[index].snapshot.status = "running".into();
            state.jobs[index].snapshot.stage = "rendering".into();
            state.jobs[index].snapshot.message = "Render started".into();
            let cancel = state.cancellations.entry(id.clone())
                .or_insert_with(|| Arc::new(AtomicBool::new(false))).clone();
            let entry = state.jobs[index].clone();
            persist_render_job(&state.jobs[index].snapshot);
            persist_render_queue(&state);
            (entry, cancel)
        };
        let request = &entry.request;
        let job_id = entry.snapshot.id.clone();
        let quality = match quality_from_name(&request.quality) {
            Ok(value) => value,
            Err(error) => {
                if let Ok(mut state) = shared.lock() {
                    if let Some(job) = state.jobs.iter_mut().find(|job| job.snapshot.id == job_id) {
                        job.snapshot.status = "failed".into(); job.snapshot.stage = "failed".into();
                        job.snapshot.message = error;
                        persist_render_job(&job.snapshot);
                    }
                    state.cancellations.remove(&job_id);
                    persist_render_queue(&state);
                }
                continue;
            }
        };
        let project = parse_valid_project(&request.project_json);
        let result = match project {
            Ok(project) => {
                let font = PathBuf::from(&request.font_path);
                let output = PathBuf::from(&request.output_path);
                let ffmpeg = PathBuf::from(&request.ffmpeg_path);
                let asset_root = PathBuf::from(&request.project_path).parent().map(PathBuf::from);
                let update_shared = shared.clone();
                let progress_id = job_id.clone();
                let progress = move |stage: &str, current: u64, total: u64| {
                    if let Ok(mut state) = update_shared.lock() {
                        let mut should_persist = false;
                        if let Some(job) = state.jobs.iter_mut().find(|job| job.snapshot.id == progress_id) {
                            job.snapshot.status = "running".into();
                            job.snapshot.stage = stage.to_string();
                            job.snapshot.current = current;
                            job.snapshot.total = total;
                            job.snapshot.progress = if stage == "encoding" { 0.9 } else if total > 0 { current as f64 / total as f64 * 0.9 } else { 0.0 };
                            job.snapshot.message = if stage == "encoding" { "Encoding MP4 with FFmpeg…".into() } else { format!("Rendering frame {current} of {total}") };
                            should_persist = current % 30 == 0 || current == total || stage == "encoding";
                            if should_persist { persist_render_job(&job.snapshot); }
                        }
                        if should_persist { persist_render_queue(&state); }
                    }
                };
                export_mp4_with_assets_controlled(
                    &project, &font, &output, &ffmpeg, asset_root.as_deref(),
                    RenderOptions::default(), request.overwrite, quality, progress,
                    &|| cancel.load(Ordering::Relaxed),
                )
            }
            Err(error) => {
                if let Ok(mut state) = shared.lock() {
                    if let Some(job) = state.jobs.iter_mut().find(|job| job.snapshot.id == job_id) {
                        job.snapshot.status = "failed".into();
                        job.snapshot.stage = "failed".into();
                        job.snapshot.message = error;
                        persist_render_job(&job.snapshot);
                    }
                    state.cancellations.remove(&job_id);
                    persist_render_queue(&state);
                }
                continue;
            }
        };
        if let Ok(mut state) = shared.lock() {
            if let Some(job) = state.jobs.iter_mut().find(|job| job.snapshot.id == job_id) {
                match result {
                    Ok(()) => {
                        job.snapshot.status = "completed".into(); job.snapshot.stage = "completed".into();
                        job.snapshot.progress = 1.0; job.snapshot.current = job.snapshot.total;
                        job.snapshot.message = format!("Video exported: {}", job.snapshot.output_path);
                    }
                    Err(motion_renderer::RenderError::Cancelled) => {
                        job.snapshot.status = "cancelled".into(); job.snapshot.stage = "cancelled".into();
                        job.snapshot.message = "Render cancelled. Temporary files were cleaned up.".into();
                    }
                    Err(error) => {
                        job.snapshot.status = "failed".into(); job.snapshot.stage = "failed".into();
                        job.snapshot.message = error.to_string();
                    }
                }
                persist_render_job(&job.snapshot);
            }
            state.cancellations.remove(&job_id);
            persist_render_queue(&state);
        }
    });
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
struct MediaAsset {
    id: String,
    name: String,
    relative_path: String,
    kind: String,
    size_bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pixel_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pixel_height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    duration_seconds: Option<f64>,
}

fn media_folder(project_path: &str) -> Result<PathBuf, String> {
    let project = PathBuf::from(project_path);
    if project.extension().and_then(|value| value.to_str()) != Some("motionproj") {
        return Err("Save the project as a .motionproj file before importing media.".into());
    }
    let parent = project.parent().filter(|path| !path.as_os_str().is_empty())
        .ok_or_else(|| "Project folder could not be resolved.".to_string())?;
    let stem = project.file_stem().and_then(|value| value.to_str())
        .ok_or_else(|| "Project filename is invalid.".to_string())?;
    Ok(parent.join(format!("{stem}.assets")))
}

fn media_kind(extension: &str) -> Option<&'static str> {
    match extension.to_ascii_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" | "tif" | "tiff" => Some("image"),
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => Some("video"),
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" => Some("audio"),
        "ttf" | "otf" | "woff" | "woff2" => Some("font"),
        _ => None,
    }
}

fn read_media_manifest(folder: &PathBuf) -> Result<Vec<MediaAsset>, String> {
    let manifest = folder.join("media.json");
    if !manifest.exists() { return Ok(Vec::new()); }
    let bytes = fs::read(manifest).map_err(|error| format!("Could not read media manifest: {error}"))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("Media manifest is invalid: {error}"))
}

/// Probe optional video metadata when ffprobe is available on PATH.
/// Import remains usable without FFmpeg/ffprobe; unknown fields are left empty.
fn probe_video_metadata(path: &std::path::Path) -> (Option<u32>, Option<u32>, Option<f64>) {
    let output = match Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0",
            "-show_entries", "stream=width,height:format=duration", "-of", "json"])
        .arg(path)
        .output()
    {
        Ok(output) if output.status.success() => output,
        _ => return (None, None, None),
    };
    let value: serde_json::Value = match serde_json::from_slice(&output.stdout) {
        Ok(value) => value,
        Err(_) => return (None, None, None),
    };
    let stream = value.get("streams").and_then(|items| items.as_array())
        .and_then(|items| items.first());
    let width = stream.and_then(|item| item.get("width")).and_then(|value| value.as_u64())
        .and_then(|value| u32::try_from(value).ok()).filter(|value| *value > 0);
    let height = stream.and_then(|item| item.get("height")).and_then(|value| value.as_u64())
        .and_then(|value| u32::try_from(value).ok()).filter(|value| *value > 0);
    let duration = value.get("format").and_then(|item| item.get("duration"))
        .and_then(|value| value.as_str().and_then(|text| text.parse::<f64>().ok())
            .or_else(|| value.as_f64()))
        .filter(|value| value.is_finite() && *value > 0.0);
    (width, height, duration)
}

#[tauri::command]
fn import_project_media(file_paths: Vec<String>, project_path: String) -> Result<Vec<MediaAsset>, String> {
    if file_paths.is_empty() { return Ok(read_media_manifest(&media_folder(&project_path)?)?); }
    let folder = media_folder(&project_path)?;
    fs::create_dir_all(&folder).map_err(|error| format!("Could not create project assets folder: {error}"))?;
    let mut assets = read_media_manifest(&folder)?;
    for source_text in file_paths {
        let source = PathBuf::from(source_text);
        if !source.is_file() { return Err(format!("Media file does not exist: {}", source.display())); }
        let extension = source.extension().and_then(|value| value.to_str())
            .ok_or_else(|| format!("File has no supported extension: {}", source.display()))?;
        let kind = media_kind(extension).ok_or_else(|| format!("Unsupported media type: .{extension}"))?;
        let metadata = fs::metadata(&source).map_err(|error| format!("Could not inspect media file: {error}"))?;
        if metadata.len() > 2 * 1024 * 1024 * 1024 {
            return Err(format!("Media file exceeds the 2 GB import limit: {}", source.display()));
        }
        let dimensions = if kind == "image" {
            Some(image_dimensions(&source).map_err(|error| format!("Invalid image {}: {error}", source.display()))?)
        } else { None };
        let (video_width, video_height, video_duration) = if kind == "video" {
            probe_video_metadata(&source)
        } else { (None, None, None) };
        let original_name = source.file_name().and_then(|value| value.to_str()).unwrap_or("media");
        let safe_stem = source.file_stem().and_then(|value| value.to_str()).unwrap_or("media")
            .chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' })
            .collect::<String>();
        let unique = format!("{}_{}.{}", safe_stem, std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos(), extension);
        let destination = folder.join(&unique);
        fs::copy(&source, &destination).map_err(|error| format!("Could not copy {}: {error}", source.display()))?;
        assets.push(MediaAsset {
            id: format!("media-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos()),
            name: original_name.to_string(),
            relative_path: format!("{}.assets/{}", PathBuf::from(&project_path).file_stem()
                .and_then(|value| value.to_str()).unwrap_or("project"), unique),
            kind: kind.to_string(),
            size_bytes: metadata.len(),
            pixel_width: dimensions.map(|value| value.0).or(video_width),
            pixel_height: dimensions.map(|value| value.1).or(video_height),
            duration_seconds: video_duration,
        });
    }
    let manifest = serde_json::to_vec_pretty(&assets)
        .map_err(|error| format!("Could not serialize media manifest: {error}"))?;
    let manifest_path = folder.join("media.json");
    let temporary_path = folder.join("media.json.tmp");
    fs::write(&temporary_path, manifest)
        .map_err(|error| format!("Could not write temporary media manifest: {error}"))?;
    if manifest_path.exists() {
        fs::remove_file(&manifest_path)
            .map_err(|error| format!("Could not replace media manifest: {error}"))?;
    }
    fs::rename(&temporary_path, &manifest_path)
        .map_err(|error| format!("Could not finalize media manifest: {error}"))?;
    Ok(assets)
}

#[tauri::command]
fn list_project_media(project_path: String) -> Result<Vec<MediaAsset>, String> {
    let folder = media_folder(&project_path)?;
    read_media_manifest(&folder)
}

#[tauri::command]
fn delete_project_media(asset_id: String, project_path: String, project_json: String) -> Result<Vec<MediaAsset>, String> {
    let folder = media_folder(&project_path)?;
    let mut assets = read_media_manifest(&folder)?;
    let index = assets.iter().position(|asset| asset.id == asset_id)
        .ok_or_else(|| "Media asset was not found in this project.".to_string())?;
    let asset = &assets[index];
    let project = parse_valid_project(&project_json)?;
    if project.composition.layers.iter().any(|layer| matches!(layer, Layer::Image(image) if image.source == asset.relative_path) || matches!(layer, Layer::Video(video) if video.source == asset.relative_path) || matches!(layer, Layer::Audio(audio) if audio.source == asset.relative_path)) {
        return Err("This media asset is used by a timeline layer. Remove that layer before deleting the asset.".into());
    }
    let asset = assets.remove(index);
    let relative_path = PathBuf::from(&asset.relative_path);
    let file_name = relative_path.file_name()
        .ok_or_else(|| "Media asset path is invalid.".to_string())?;
    let media_file = folder.join(file_name);
    if media_file.exists() {
        fs::remove_file(&media_file)
            .map_err(|error| format!("Could not remove media file: {error}"))?;
    }
    let manifest = serde_json::to_vec_pretty(&assets)
        .map_err(|error| format!("Could not serialize media manifest: {error}"))?;
    let manifest_path = folder.join("media.json");
    let temporary_path = folder.join("media.json.tmp");
    fs::write(&temporary_path, manifest)
        .map_err(|error| format!("Could not write temporary media manifest: {error}"))?;
    if manifest_path.exists() {
        fs::remove_file(&manifest_path)
            .map_err(|error| format!("Could not replace media manifest: {error}"))?;
    }
    fs::rename(&temporary_path, &manifest_path)
        .map_err(|error| format!("Could not finalize media manifest: {error}"))?;
    Ok(assets)
}

#[tauri::command]
fn audio_waveform(asset_id: String, project_path: String, ffmpeg_path: String) -> Result<Vec<f32>, String> {
    let folder = media_folder(&project_path)?;
    let assets = read_media_manifest(&folder)?;
    let asset = assets.iter().find(|item| item.id == asset_id && item.kind == "audio")
        .ok_or_else(|| "Audio asset was not found in this project.".to_string())?;
    let ffmpeg = PathBuf::from(ffmpeg_path);
    if !ffmpeg.is_file() {
        return Err(format!("FFmpeg executable does not exist: {}", ffmpeg.display()));
    }
    let project = PathBuf::from(&project_path);
    let root = project.parent().ok_or_else(|| "Project folder could not be resolved.".to_string())?
        .canonicalize().map_err(|error| format!("Could not resolve project folder: {error}"))?;
    let media_path = root.join(&asset.relative_path).canonicalize()
        .map_err(|error| format!("Could not resolve audio asset: {error}"))?;
    if !media_path.starts_with(&root) || !media_path.is_file() {
        return Err("Audio asset path is outside the project folder or missing.".into());
    }
    let result = Command::new(&ffmpeg)
        .arg("-hide_banner").arg("-loglevel").arg("error")
        .arg("-i").arg(&media_path)
        .arg("-vn").arg("-t").arg("3600")
        .arg("-ac").arg("1").arg("-ar").arg("2000")
        .arg("-f").arg("f32le").arg("pipe:1")
        .output().map_err(|error| format!("Could not start FFmpeg: {error}"))?;
    if !result.status.success() {
        return Err(format!("FFmpeg audio analysis failed: {}", String::from_utf8_lossy(&result.stderr).trim()));
    }
    let samples = result.stdout.chunks_exact(4)
        .map(|bytes| f32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]).abs())
        .filter(|sample| sample.is_finite())
        .collect::<Vec<_>>();
    if samples.is_empty() {
        return Err("No decodable audio samples were found.".into());
    }
    let bar_count = 160_usize.min(samples.len());
    let mut peaks = Vec::with_capacity(bar_count);
    for bar in 0..bar_count {
        let start = bar * samples.len() / bar_count;
        let end = ((bar + 1) * samples.len() / bar_count).max(start + 1);
        let peak = samples[start..end.min(samples.len())].iter().copied().fold(0.0_f32, f32::max);
        peaks.push(peak.clamp(0.0, 1.0));
    }
    Ok(peaks)
}

#[tauri::command]
fn engine_status() -> serde_json::Value {
    serde_json::json!({
        "name": "Motion Engine",
        "engineVersion": env!("CARGO_PKG_VERSION"),
        "projectSchema": "0.2",
        "renderer": "CPU 2D",
        "available": true,
        "capabilities": [
            "text and shape layers",
            "2D transforms and keyframes",
            "Bezier motion paths",
            "gradients and blend modes",
            "masks, blur, glow and drop shadows",
            "track mattes",
            "validated project file open and save",
            "portable project media import, listing and removal",
            "still image layers with transform animation, PNG preview and bounded decoded-image caching",
            "video clip layers with FFmpeg frame decoding, bounded preview frame caching, batched sequential frame prefetch and MP4 compositing",
            "audio clips with trim, source offset, playback speed, volume, fades and FFmpeg mixing",
            "audio waveform analysis with FFmpeg",
            "PNG composition frame preview",
            "FFmpeg-backed MP4 export with frame progress and cooperative cancellation"
        ],
        "limitations": [
            "3D rendering is not implemented",
            "GPU acceleration is not implemented",
            "real-time audio playback and waveform caching are not implemented",
            "audio streams embedded in video clips are not automatically extracted",
            "shared media preview cache is limited to eight decoded images/video frames or 128 MiB; sequential playback prefetches small batches but still launches FFmpeg once per batch",
            "continuous real-time video playback is not guaranteed"
        ]
    })
}

fn parse_valid_project(project_json: &str) -> Result<Project, String> {
    let project: Project = serde_json::from_str(project_json)
        .map_err(|error| format!("Project JSON could not be parsed: {error}"))?;
    project.validate()
        .map_err(|error| format!("Project validation failed: {error}"))?;
    Ok(project)
}

/// Apply one typed, provider-independent edit to a project.
/// Manual controls and AI adapters use the same validated command contract.
#[tauri::command]
fn apply_project_command(project_json: String, command_json: String) -> Result<String, String> {
    let mut project = parse_valid_project(&project_json)?;
    let command: ProjectCommand = serde_json::from_str(&command_json)
        .map_err(|error| format!("Project command is invalid: {error}"))?;
    command.apply(&mut project)?;
    serde_json::to_string_pretty(&project)
        .map_err(|error| format!("Could not serialize edited project: {error}"))
}

/// Apply a bounded sequence of shared commands as one undoable project edit.
/// If any command fails, the active project remains untouched.
#[tauri::command]
fn apply_project_commands(project_json: String, commands_json: String) -> Result<String, String> {
    let mut project = parse_valid_project(&project_json)?;
    let commands: Vec<ProjectCommand> = serde_json::from_str(&commands_json)
        .map_err(|error| format!("Project command batch is invalid: {error}"))?;
    if commands.is_empty() || commands.len() > 100 {
        return Err("A command batch must contain between 1 and 100 commands.".into());
    }
    ProjectCommand::apply_batch(&mut project, &commands)?;
    serde_json::to_string_pretty(&project)
        .map_err(|error| format!("Could not serialize edited project: {error}"))
}

#[tauri::command]
fn validate_project(project_json: String) -> Result<String, String> {
    let project = parse_valid_project(&project_json)?;
    Ok(project.name)
}

#[tauri::command]
fn save_project(project_json: String, file_path: String) -> Result<String, String> {
    let project = parse_valid_project(&project_json)?;
    let path = PathBuf::from(file_path);
    if path.extension().and_then(|value| value.to_str()) != Some("motionproj") {
        return Err("Project files must use the .motionproj extension.".into());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create project directory: {error}"))?;
        }
    }
    let serialized = serde_json::to_vec_pretty(&project)
        .map_err(|error| format!("Could not serialize project: {error}"))?;
    fs::write(&path, serialized)
        .map_err(|error| format!("Could not save project: {error}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[tauri::command]
fn load_project(file_path: String) -> Result<String, String> {
    let path = PathBuf::from(file_path);
    if path.extension().and_then(|value| value.to_str()) != Some("motionproj") {
        return Err("Project files must use the .motionproj extension.".into());
    }
    let contents = fs::read_to_string(&path)
        .map_err(|error| format!("Could not read project file: {error}"))?;
    let project = parse_valid_project(&contents)?;
    serde_json::to_string(&project)
        .map_err(|error| format!("Could not serialize loaded project: {error}"))
}

#[tauri::command]
fn render_preview(
    project_json: String,
    font_path: String,
    output_path: String,
    time_seconds: f64,
    project_path: String,
    ffmpeg_path: Option<String>,
    overwrite: bool,
) -> Result<String, String> {
    let project = parse_valid_project(&project_json)?;

    if !time_seconds.is_finite()
        || time_seconds < 0.0
        || time_seconds >= project.composition.duration_seconds
    {
        return Err("Preview time must be within the composition duration.".into());
    }

    let font = PathBuf::from(font_path);
    if !font.is_file() {
        return Err(format!("Font file does not exist: {}", font.display()));
    }

    let output = PathBuf::from(output_path);
    if output.extension().and_then(|value| value.to_str()) != Some("png") {
        return Err("Preview output path must use the .png extension.".into());
    }
    if output.exists() && !overwrite {
        return Err(format!("Output already exists: {}", output.display()));
    }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create preview directory: {error}"))?;
        }
    }

    let asset_root = PathBuf::from(&project_path).parent().map(PathBuf::from);
    let ffmpeg = ffmpeg_path.map(PathBuf::from);
    if let Some(path) = &ffmpeg {
        if !path.is_file() { return Err(format!("FFmpeg executable does not exist: {}", path.display())); }
    }
    render_png_with_media(
        &project,
        time_seconds,
        &font,
        &output,
        asset_root.as_deref(),
        ffmpeg.as_deref(),
        RenderOptions::default(),
    )
    .map_err(|error| format!("Preview render failed: {error}"))?;

    let png_bytes = fs::read(&output)
        .map_err(|error| format!("Could not read rendered preview: {error}"))?;
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_bytes)))
}

#[tauri::command]
fn start_render_job(
    project_json: String, font_path: String, output_path: String, ffmpeg_path: String,
    project_path: String, overwrite: bool, quality: String,
    manager: State<'_, Arc<Mutex<RenderJobManager>>>,
) -> Result<String, String> {
    let project = parse_valid_project(&project_json)?;
    if project_path.trim().is_empty() {
        return Err("Save the project before adding render jobs so the queue can be restored after restarting Motion Engine.".into());
    }
    let font = PathBuf::from(&font_path);
    let output = PathBuf::from(&output_path);
    let ffmpeg = PathBuf::from(&ffmpeg_path);
    quality_from_name(&quality)?;
    if !font.is_file() { return Err(format!("Font file does not exist: {}", font.display())); }
    if !ffmpeg.is_file() { return Err(format!("FFmpeg executable does not exist: {}", ffmpeg.display())); }
    if output.extension().and_then(|value| value.to_str()) != Some("mp4") { return Err("Video output path must use the .mp4 extension.".into()); }
    if output.exists() && !overwrite { return Err(format!("Output already exists: {}", output.display())); }
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() { fs::create_dir_all(parent).map_err(|error| format!("Could not create export directory: {error}"))?; }
    }
    let id = format!("render-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_micros());
    let total = (project.composition.duration_seconds * project.composition.fps).ceil() as u64;
    let snapshot = RenderJobSnapshot {
        id: id.clone(), status: "queued".into(), stage: "queued".into(), progress: 0.0,
        current: 0, total, output_path: output.to_string_lossy().into_owned(), message: "Waiting in render queue".into(),
    };
    let request = RenderJobRequest { project_json, font_path, output_path: output_path.clone(), ffmpeg_path,
        project_path: project_path.clone(), overwrite, quality };
    let shared = manager.inner().clone();
    let should_start = {
        let mut state = shared.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
        if state.jobs.iter().filter(|job| ["queued", "running"].contains(&job.snapshot.status.as_str())).count() >= 25 {
            return Err("Render queue limit reached (25 active or waiting jobs).".into());
        }
        if state.jobs.iter().any(|job| job.request.output_path == output_path && ["queued", "running"].contains(&job.snapshot.status.as_str())) {
            return Err("A render for this output path is already queued or running.".into());
        }
        let expected_queue_file = PathBuf::from(format!("{project_path}.renderqueue.json"));
        if state.queue_file.as_ref().is_some_and(|current| current != &expected_queue_file) {
            if !state.jobs.is_empty() {
                return Err("Remove the previous project's finished render history before using a different project's queue.".into());
            }
            state.queue_file = Some(expected_queue_file);
        } else if state.queue_file.is_none() {
            state.queue_file = Some(expected_queue_file);
        }
        state.jobs.push(RenderJobEntry { snapshot: snapshot.clone(), request });
        state.cancellations.insert(id.clone(), Arc::new(AtomicBool::new(false)));
        persist_render_job(&snapshot);
        persist_render_queue(&state);
        if state.worker_running { false } else { state.worker_running = true; true }
    };
    if should_start { start_render_queue_worker(shared); }
    Ok(id)
}

#[tauri::command]
fn list_render_jobs(manager: State<'_, Arc<Mutex<RenderJobManager>>>) -> Result<Vec<RenderJobSnapshot>, String> {
    let state = manager.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
    Ok(state.jobs.iter().map(|job| job.snapshot.clone()).collect())
}

#[tauri::command]
fn cancel_render_job(job_id: String, manager: State<'_, Arc<Mutex<RenderJobManager>>>) -> Result<bool, String> {
    let mut state = manager.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
    let Some(index) = state.jobs.iter().position(|job| job.snapshot.id == job_id) else { return Ok(false); };
    match state.jobs[index].snapshot.status.as_str() {
        "queued" => {
            let snapshot = {
                let job = &mut state.jobs[index];
                job.snapshot.status = "cancelled".into();
                job.snapshot.stage = "cancelled".into();
                job.snapshot.message = "Removed from render queue.".into();
                job.snapshot.clone()
            };
            state.cancellations.remove(&job_id);
            persist_render_job(&snapshot);
            persist_render_queue(&state);
            Ok(true)
        }
        "running" => {
            if let Some(cancel) = state.cancellations.get(&job_id) {
                cancel.store(true, Ordering::Relaxed);
            }
            Ok(true)
        }
        _ => Ok(false),
    }
}

#[tauri::command]
fn move_render_job(job_id: String, direction: i32, manager: State<'_, Arc<Mutex<RenderJobManager>>>) -> Result<bool, String> {
    let mut state = manager.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
    let Some(index) = state.jobs.iter().position(|job| job.snapshot.id == job_id && job.snapshot.status == "queued") else { return Ok(false); };
    let queued: Vec<usize> = state.jobs.iter().enumerate().filter(|(_, job)| job.snapshot.status == "queued").map(|(index, _)| index).collect();
    let Some(position) = queued.iter().position(|&value| value == index) else { return Ok(false); };
    let target = if direction < 0 { position.checked_sub(1) } else if position + 1 < queued.len() { Some(position + 1) } else { None };
    if let Some(target) = target {
        state.jobs.swap(index, queued[target]);
        persist_render_queue(&state);
        Ok(true)
    } else { Ok(false) }
}

#[tauri::command]
fn requeue_render_job(job_id: String, manager: State<'_, Arc<Mutex<RenderJobManager>>>) -> Result<String, String> {
    let shared = manager.inner().clone();
    let (new_id, should_start) = {
        let mut state = shared.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
        let Some(original) = state.jobs.iter().find(|job| job.snapshot.id == job_id) else {
            return Err("Render job was not found.".into());
        };
        if !["interrupted", "failed", "cancelled"].contains(&original.snapshot.status.as_str()) {
            return Err("Only interrupted, failed or cancelled jobs can be requeued.".into());
        }
        let request = original.request.clone();
        if state.jobs.iter().filter(|job| ["queued", "running"].contains(&job.snapshot.status.as_str())).count() >= 25 {
            return Err("Render queue limit reached (25 active or waiting jobs).".into());
        }
        if state.jobs.iter().any(|job| job.request.output_path == request.output_path && ["queued", "running"].contains(&job.snapshot.status.as_str())) {
            return Err("A render for this output path is already queued or running.".into());
        }
        let id = format!("render-{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_micros());
        let total = state.jobs.iter().find(|job| job.snapshot.id == job_id).map(|job| job.snapshot.total).unwrap_or(0);
        let snapshot = RenderJobSnapshot {
            id: id.clone(), status: "queued".into(), stage: "queued".into(), progress: 0.0,
            current: 0, total, output_path: request.output_path.clone(),
            message: "Requeued from frame 1".into(),
        };
        state.jobs.push(RenderJobEntry { snapshot: snapshot.clone(), request });
        state.cancellations.insert(id.clone(), Arc::new(AtomicBool::new(false)));
        persist_render_job(&snapshot);
        persist_render_queue(&state);
        let should_start = if state.worker_running { false } else { state.worker_running = true; true };
        (id, should_start)
    };
    if should_start { start_render_queue_worker(shared); }
    Ok(new_id)
}

#[tauri::command]
fn remove_render_job(job_id: String, manager: State<'_, Arc<Mutex<RenderJobManager>>>) -> Result<bool, String> {
    let mut state = manager.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
    let Some(index) = state.jobs.iter().position(|job| job.snapshot.id == job_id) else { return Ok(false); };
    if ["queued", "running"].contains(&state.jobs[index].snapshot.status.as_str()) { return Ok(false); }
    state.jobs.remove(index);
    persist_render_queue(&state);
    Ok(true)
}

#[tauri::command]
fn restore_render_queue(project_path: String, manager: State<'_, Arc<Mutex<RenderJobManager>>>) -> Result<Vec<RenderJobSnapshot>, String> {
    let shared = manager.inner().clone();
    let (jobs, should_start) = {
        let mut state = shared.lock().map_err(|_| "Render queue is unavailable.".to_string())?;
        let path = PathBuf::from(format!("{project_path}.renderqueue.json"));
        if state.queue_file.as_ref().is_some_and(|current| current != &path) {
            if state.jobs.iter().any(|job| ["queued", "running"].contains(&job.snapshot.status.as_str())) {
                return Err("Finish or cancel the previous project's active render jobs before switching its queue.".into());
            }
            state.jobs.clear();
            state.cancellations.clear();
            state.queue_file = Some(path.clone());
        }
        if state.jobs.is_empty() {
            state.queue_file = Some(path.clone());
            if path.is_file() {
                let bytes = fs::read(&path).map_err(|error| format!("Could not read render queue: {error}"))?;
                state.jobs = serde_json::from_slice(&bytes).map_err(|error| format!("Render queue file is invalid: {error}"))?;
                let mut queued_ids = Vec::new();
                for job in &mut state.jobs {
                    if job.snapshot.status == "running" {
                        job.snapshot.status = "interrupted".into();
                        job.snapshot.stage = "interrupted".into();
                        job.snapshot.message = "The app closed during this render. Requeue it to restart from frame 1.".into();
                        persist_render_job(&job.snapshot);
                    }
                    if job.snapshot.status == "queued" { queued_ids.push(job.snapshot.id.clone()); }
                }
                for id in queued_ids { state.cancellations.insert(id, Arc::new(AtomicBool::new(false))); }
                persist_render_queue(&state);
            }
        }
        let should_start = !state.worker_running && state.jobs.iter().any(|job| job.snapshot.status == "queued");
        if should_start { state.worker_running = true; }
        (state.jobs.iter().map(|job| job.snapshot.clone()).collect::<Vec<_>>(), should_start)
    };
    if should_start { start_render_queue_worker(shared); }
    Ok(jobs)
}

#[tauri::command]
fn inspect_render_recovery(output_path: String) -> Result<Option<RenderJobSnapshot>, String> {
    let manifest = PathBuf::from(format!("{}.motionjob.json", output_path));
    if !manifest.is_file() { return Ok(None); }
    let bytes = fs::read(&manifest).map_err(|error| format!("Could not read previous render record: {error}"))?;
    let mut snapshot: RenderJobSnapshot = serde_json::from_slice(&bytes)
        .map_err(|error| format!("Previous render record is invalid: {error}"))?;
    if snapshot.status == "queued" || snapshot.status == "running" {
        snapshot.status = "interrupted".into();
        snapshot.stage = "interrupted".into();
        snapshot.message = "The previous render was interrupted. A new export will start from frame 1.".into();
        persist_render_job(&snapshot);
    }
    Ok(Some(snapshot))
}

#[tauri::command]
fn prefetch_preview_video_frames(
    project_json: String,
    start_frame: u32,
    frame_count: u32,
    project_path: String,
    ffmpeg_path: String,
    video_cache: State<'_, Mutex<VideoFrameCache>>,
) -> Result<usize, String> {
    let project = parse_valid_project(&project_json)?;
    let ffmpeg = PathBuf::from(ffmpeg_path);
    if !ffmpeg.is_file() { return Err(format!("FFmpeg executable does not exist: {}", ffmpeg.display())); }
    let asset_root = PathBuf::from(&project_path).parent().map(PathBuf::from);
    let mut cache = video_cache.lock().map_err(|_| "Video frame cache is unavailable.".to_string())?;
    prefetch_video_frames(&project, start_frame, frame_count, asset_root.as_deref(), Some(&ffmpeg), &mut cache)
        .map_err(|error| format!("Video prefetch failed: {error}"))
}

#[tauri::command]
fn render_preview_frame(
    project_json: String,
    font_path: String,
    time_seconds: f64,
    project_path: String,
    ffmpeg_path: Option<String>,
    video_cache: State<'_, Mutex<VideoFrameCache>>,
) -> Result<String, String> {
    let project = parse_valid_project(&project_json)?;
    if !time_seconds.is_finite()
        || time_seconds < 0.0
        || time_seconds >= project.composition.duration_seconds
    {
        return Err("Preview time must be within the composition duration.".into());
    }
    let font = PathBuf::from(font_path);
    if !font.is_file() {
        return Err(format!("Font file does not exist: {}", font.display()));
    }
    let asset_root = PathBuf::from(&project_path).parent().map(PathBuf::from);
    let ffmpeg = ffmpeg_path.map(PathBuf::from);
    if let Some(path) = &ffmpeg {
        if !path.is_file() { return Err(format!("FFmpeg executable does not exist: {}", path.display())); }
    }
    let mut cache = video_cache.lock().map_err(|_| "Video frame cache is unavailable.".to_string())?;
    let pixels = render_frame_with_media_cached(&project, time_seconds, &font, asset_root.as_deref(), ffmpeg.as_deref(), RenderOptions::default(), &mut cache)
        .map_err(|error| format!("Preview render failed: {error}"))?;
    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(
            &mut png_bytes,
            project.composition.width,
            project.composition.height,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()
            .map_err(|error| format!("PNG header encoding failed: {error}"))?;
        writer.write_image_data(&pixels)
            .map_err(|error| format!("PNG frame encoding failed: {error}"))?;
    }
    Ok(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png_bytes)))
}


fn ai_provider_store_path(app: &AppHandle) -> Result<PathBuf, String> {
    let directory = app.path().app_config_dir()
        .map_err(|error| format!("Could not locate the application config directory: {error}"))?;
    fs::create_dir_all(&directory)
        .map_err(|error| format!("Could not create application config directory: {error}"))?;
    Ok(directory.join("ai-providers.v1.json"))
}

fn read_ai_provider_store(app: &AppHandle) -> Result<AiProviderStore, String> {
    let path = ai_provider_store_path(app)?;
    if !path.exists() { return Ok(AiProviderStore::default()); }
    let bytes = fs::read(&path).map_err(|error| format!("Could not read AI provider settings: {error}"))?;
    let store: AiProviderStore = serde_json::from_slice(&bytes)
        .map_err(|error| format!("AI provider settings are invalid: {error}"))?;
    store.validate().map_err(|error| error.to_string())?;
    Ok(store)
}

fn write_ai_provider_store(app: &AppHandle, store: &AiProviderStore) -> Result<(), String> {
    store.validate().map_err(|error| error.to_string())?;
    let path = ai_provider_store_path(app)?;
    let bytes = serde_json::to_vec_pretty(store)
        .map_err(|error| format!("Could not serialize AI provider settings: {error}"))?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, bytes)
        .map_err(|error| format!("Could not write AI provider settings: {error}"))?;
    if path.exists() {
        let backup = path.with_extension("json.bak");
        let _ = fs::remove_file(&backup);
        fs::rename(&path, &backup)
            .map_err(|error| format!("Could not stage existing AI provider settings: {error}"))?;
        if let Err(error) = fs::rename(&temporary, &path) {
            let _ = fs::rename(&backup, &path);
            let _ = fs::remove_file(&temporary);
            return Err(format!("Could not save AI provider settings: {error}"));
        }
        let _ = fs::remove_file(backup);
    } else {
        fs::rename(&temporary, &path)
            .map_err(|error| format!("Could not finalize AI provider settings: {error}"))?;
    }
    Ok(())
}

fn ai_credential_entry(provider_id: &str) -> Result<keyring::Entry, String> {
    if provider_id.is_empty() || provider_id.len() > 64
        || !provider_id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    {
        return Err("Provider ID may contain only letters, numbers, '-' and '_'.".into());
    }
    keyring::Entry::new("com.motionengine.studio.ai", provider_id)
        .map_err(|error| format!("Could not access the operating-system credential store: {error}"))
}

#[derive(serde::Serialize)]
struct AiTextTaskResult {
    text: String,
    provider_id: String,
    model_id: String,
    input_tokens: Option<u64>,
    output_tokens: Option<u64>,
    estimated_cost_micros: u64,
    usage_estimated: bool,
    billing_note: Option<String>,
}

#[derive(serde::Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum AiEditOperation {
    AddText {
        id: String, text: String, #[serde(default)] font_family: Option<String>,
        font_size: f64, fill: String, start_seconds: f64, end_seconds: f64, x: f64, y: f64,
    },
    AddShape {
        id: String, shape: String, width: f64, height: f64, fill: String,
        start_seconds: f64, end_seconds: f64, x: f64, y: f64,
    },
    SetText { layer_id: String, text: String },
    SetTiming { layer_id: String, start_seconds: f64, end_seconds: f64 },
    SetMask { layer_id: String, shape: String, x: f64, y: f64, width: f64, height: f64, #[serde(default)] inverted: bool, #[serde(default)] feather: f64 },
    ClearMask { layer_id: String },
    SetTrackMatte { layer_id: String, source_layer_id: String, mode: String },
    ClearTrackMatte { layer_id: String },
    SetBlendMode { layer_id: String, mode: String },
    SetFill { layer_id: String, fill: String },
    SetGradient { layer_id: String, start_color: String, end_color: String, angle_degrees: f64 },
    ClearGradient { layer_id: String },
    SetDropShadow { layer_id: String, color: String, offset_x: f64, offset_y: f64, blur_radius: f64 },
    ClearDropShadow { layer_id: String },
    SetEffect { layer_id: String, effect: String, value: f64 },
    SetTransform { layer_id: String, property: String, value: f64 },
    AddKeyframe { layer_id: String, property: String, time_seconds: f64, value: f64, #[serde(default)] easing: Option<String> },
}

#[derive(serde::Deserialize)]
struct AiEditPlan {
    version: u32,
    summary: String,
    operations: Vec<AiEditOperation>,
}

#[derive(serde::Serialize)]
struct AiEditPreview {
    project_json: String,
    summary: String,
    changes: Vec<String>,
    affected_layer_ids: Vec<String>,
}

fn ai_plan_color(value: &str) -> Result<serde_json::Value, String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if (hex.len() != 6 && hex.len() != 8) || !hex.is_ascii() {
        return Err("AI plan colors must use ASCII #RRGGBB or #RRGGBBAA.".into());
    }
    let parse = |start: usize| u8::from_str_radix(&hex[start..start + 2], 16)
        .map(|part| part as f64 / 255.0)
        .map_err(|_| "AI plan contains an invalid hex color.".to_string());
    Ok(serde_json::json!({
        "r": parse(0)?, "g": parse(2)?, "b": parse(4)?,
        "a": if hex.len() == 8 { parse(6)? } else { 1.0 }
    }))
}

fn validate_ai_transform_value(property: &str, value: f64) -> Result<(), String> {
    if !value.is_finite() { return Err("AI transform values must be finite.".into()); }
    let valid = match property {
        "x" | "y" => (-1_000_000.0..=1_000_000.0).contains(&value),
        "scale_x" | "scale_y" => (-100.0..=100.0).contains(&value),
        "rotation_degrees" => (-360_000.0..=360_000.0).contains(&value),
        "opacity" => (0.0..=1.0).contains(&value),
        _ => false,
    };
    if !valid { return Err(format!("AI value for {property} is outside the supported range.")); }
    Ok(())
}

fn strip_ai_json_fence(raw: &str) -> &str {
    let trimmed = raw.trim();
    let Some(after_open) = trimmed.strip_prefix("```") else { return trimmed; };
    let after_language = after_open.strip_prefix("json")
        .or_else(|| after_open.strip_prefix("JSON"))
        .unwrap_or(after_open);
    after_language.strip_suffix("```").unwrap_or(after_language).trim()
}

fn ai_transform_property(value: &str) -> Result<motion_core::TransformProperty, String> {
    match value {
        "x" => Ok(motion_core::TransformProperty::X),
        "y" => Ok(motion_core::TransformProperty::Y),
        "scale_x" => Ok(motion_core::TransformProperty::ScaleX),
        "scale_y" => Ok(motion_core::TransformProperty::ScaleY),
        "rotation_degrees" => Ok(motion_core::TransformProperty::RotationDegrees),
        "opacity" => Ok(motion_core::TransformProperty::Opacity),
        _ => Err("AI transform operation contains an unsupported property.".into()),
    }
}

fn ai_parse_enum<T: serde::de::DeserializeOwned>(value: &str, label: &str) -> Result<T, String> {
    serde_json::from_value(serde_json::Value::String(value.to_string()))
        .map_err(|_| format!("Unsupported AI {label}: {value}"))
}

#[tauri::command]
fn preview_ai_edit_plan(project_json: String, plan_json: String) -> Result<AiEditPreview, String> {
    let mut project: Project = parse_valid_project(&project_json)?;
    let plan_text = strip_ai_json_fence(&plan_json);
    let plan: AiEditPlan = serde_json::from_str(plan_text)
        .map_err(|error| format!("AI response is not a valid editable plan: {error}"))?;
    if plan.version != 1 { return Err("Unsupported AI edit-plan version.".into()); }
    if plan.summary.trim().is_empty() || plan.summary.len() > 1000 {
        return Err("AI plan summary must contain 1–1000 characters.".into());
    }
    if plan.operations.is_empty() || plan.operations.len() > 20 {
        return Err("AI plan must contain between 1 and 20 operations.".into());
    }
    if project.composition.layers.len() > 100 {
        return Err("AI editing is limited to projects with at most 100 existing layers.".into());
    }

    let duration = project.composition.duration_seconds;
    let mut commands = Vec::with_capacity(plan.operations.len());
    let mut changes = Vec::with_capacity(plan.operations.len());
    let mut affected_layer_ids = Vec::with_capacity(plan.operations.len());

    for operation in plan.operations {
        let (command, description) = match operation {
            AiEditOperation::AddText { id, text, font_family, font_size, fill, start_seconds, end_seconds, x, y } => {
                if id.trim().is_empty() || id.len() > 64
                    || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
                    || text.len() > 2000
                    || font_family.as_ref().is_some_and(|name| name.len() > 100 || name.chars().any(char::is_control))
                    || !font_size.is_finite() || !(1.0..=512.0).contains(&font_size)
                    || !x.is_finite() || !y.is_finite() || x.abs() > 1_000_000.0 || y.abs() > 1_000_000.0
                    || !start_seconds.is_finite() || !end_seconds.is_finite()
                    || start_seconds < 0.0 || end_seconds <= start_seconds || end_seconds > duration {
                    return Err("AI text-layer operation contains invalid ID, text, font, position, or timing.".into());
                }
                let color: motion_core::Color = serde_json::from_value(ai_plan_color(&fill)?)
                    .map_err(|error| format!("Invalid AI text color: {error}"))?;
                let label = format!("Add text layer “{}”", text.chars().take(48).collect::<String>());
                (ProjectCommand::AddTextLayer { layer: motion_core::TextLayer {
                    id, text, font_family: font_family.unwrap_or_else(|| "Arial".into()),
                    font_size, fill: color, start_seconds, end_seconds,
                    transform: motion_core::Transform { x, y, ..Default::default() },
                    animation: Default::default(), blend_mode: Default::default(), motion_path: None,
                    mask: None, blur_radius: 0.0, glow_radius: 0.0, drop_shadow: None, track_matte: None,
                }}, label)
            }
            AiEditOperation::AddShape { id, shape, width, height, fill, start_seconds, end_seconds, x, y } => {
                if id.trim().is_empty() || id.len() > 64
                    || !id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
                    || !["rectangle","ellipse"].contains(&shape.as_str())
                    || !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0
                    || width > 8192.0 || height > 8192.0 || !x.is_finite() || !y.is_finite()
                    || x.abs() > 1_000_000.0 || y.abs() > 1_000_000.0
                    || !start_seconds.is_finite() || !end_seconds.is_finite()
                    || start_seconds < 0.0 || end_seconds <= start_seconds || end_seconds > duration {
                    return Err("AI shape-layer operation contains an invalid ID, shape, size, position, or timing.".into());
                }
                let color: motion_core::Color = serde_json::from_value(ai_plan_color(&fill)?)
                    .map_err(|error| format!("Invalid AI shape color: {error}"))?;
                let shape_kind = ai_parse_enum::<motion_core::ShapeKind>(&shape, "shape")?;
                let label = format!("Add {shape} shape layer");
                (ProjectCommand::AddShapeLayer { layer: motion_core::ShapeLayer {
                    id, shape: shape_kind, width, height, fill: color, gradient: None,
                    start_seconds, end_seconds,
                    transform: motion_core::Transform { x, y, ..Default::default() },
                    animation: Default::default(), blend_mode: Default::default(), motion_path: None,
                    mask: None, blur_radius: 0.0, glow_radius: 0.0, drop_shadow: None, track_matte: None,
                }}, label)
            }
            AiEditOperation::SetText { layer_id, text } => {
                if text.len() > 2000 { return Err("AI text content exceeds 2000 characters.".into()); }
                (ProjectCommand::SetText { layer_id: layer_id.clone(), text },
                    format!("Update text on layer {layer_id}"))
            }
            AiEditOperation::SetTiming { layer_id, start_seconds, end_seconds } => {
                if !start_seconds.is_finite() || !end_seconds.is_finite()
                    || start_seconds < 0.0 || end_seconds <= start_seconds || end_seconds > duration {
                    return Err(format!("Layer timing must satisfy 0 <= start < end <= composition duration ({duration:.3}s)."));
                }
                (ProjectCommand::SetTiming { layer_id: layer_id.clone(), start_seconds, end_seconds },
                    format!("Set layer {layer_id} timing to {start_seconds:.2}–{end_seconds:.2}s"))
            }
            AiEditOperation::SetMask { layer_id, shape, x, y, width, height, inverted, feather } => {
                if !["rectangle","ellipse"].contains(&shape.as_str()) || !x.is_finite() || !y.is_finite()
                    || !width.is_finite() || !height.is_finite() || width <= 0.0 || height <= 0.0
                    || width > 16384.0 || height > 16384.0 || x.abs() > 1_000_000.0 || y.abs() > 1_000_000.0
                    || !feather.is_finite() || !(0.0..=256.0).contains(&feather) {
                    return Err("AI mask requires a rectangle or ellipse, valid dimensions/position, and feather from 0 to 256.".into());
                }
                let mask_shape = ai_parse_enum::<motion_core::MaskShape>(&shape, "mask shape")?;
                (ProjectCommand::SetMask { layer_id: layer_id.clone(), mask: Some(motion_core::AlphaMask {
                    shape: mask_shape, x, y, width, height, inverted, feather,
                })}, format!("Apply {shape} alpha mask to layer {layer_id}"))
            }
            AiEditOperation::ClearMask { layer_id } =>
                (ProjectCommand::SetMask { layer_id: layer_id.clone(), mask: None },
                    format!("Remove alpha mask from layer {layer_id}")),
            AiEditOperation::SetTrackMatte { layer_id, source_layer_id, mode } => {
                if source_layer_id == layer_id || source_layer_id.trim().is_empty()
                    || !["alpha","alpha_inverted","luma","luma_inverted"].contains(&mode.as_str()) {
                    return Err("Track matte requires a different source layer and a supported alpha/luma mode.".into());
                }
                let matte_mode = ai_parse_enum::<motion_core::TrackMatteMode>(&mode, "track matte mode")?;
                (ProjectCommand::SetTrackMatte { layer_id: layer_id.clone(), matte: Some(motion_core::TrackMatte {
                    source_layer_id: source_layer_id.clone(), mode: matte_mode,
                })}, format!("Set {mode} track matte on layer {layer_id} using {source_layer_id}"))
            }
            AiEditOperation::ClearTrackMatte { layer_id } =>
                (ProjectCommand::SetTrackMatte { layer_id: layer_id.clone(), matte: None },
                    format!("Remove track matte from layer {layer_id}")),
            AiEditOperation::SetBlendMode { layer_id, mode } => {
                let blend = ai_parse_enum::<motion_core::BlendMode>(&mode, "blend mode")?;
                (ProjectCommand::SetBlendMode { layer_id: layer_id.clone(), mode: blend },
                    format!("Set {mode} blend mode on layer {layer_id}"))
            }
            AiEditOperation::SetFill { layer_id, fill } => {
                let color: motion_core::Color = serde_json::from_value(ai_plan_color(&fill)?)
                    .map_err(|error| format!("Invalid AI fill color: {error}"))?;
                (ProjectCommand::SetFill { layer_id: layer_id.clone(), color },
                    format!("Set fill color on layer {layer_id}"))
            }
            AiEditOperation::SetGradient { layer_id, start_color, end_color, angle_degrees } => {
                if !angle_degrees.is_finite() || angle_degrees.abs() > 360_000.0 {
                    return Err("AI gradient angle must be finite and within ±360000 degrees.".into());
                }
                let start: motion_core::Color = serde_json::from_value(ai_plan_color(&start_color)?)
                    .map_err(|error| format!("Invalid gradient start color: {error}"))?;
                let end: motion_core::Color = serde_json::from_value(ai_plan_color(&end_color)?)
                    .map_err(|error| format!("Invalid gradient end color: {error}"))?;
                (ProjectCommand::SetGradient { layer_id: layer_id.clone(), gradient: Some(motion_core::LinearGradient {
                    start, end, angle_degrees,
                })}, format!("Set linear gradient on layer {layer_id}"))
            }
            AiEditOperation::ClearGradient { layer_id } =>
                (ProjectCommand::SetGradient { layer_id: layer_id.clone(), gradient: None },
                    format!("Remove gradient from layer {layer_id}")),
            AiEditOperation::SetDropShadow { layer_id, color, offset_x, offset_y, blur_radius } => {
                if !offset_x.is_finite() || !offset_y.is_finite()
                    || offset_x.abs() > 16384.0 || offset_y.abs() > 16384.0
                    || !blur_radius.is_finite() || !(0.0..=256.0).contains(&blur_radius) {
                    return Err("AI drop shadow requires finite offsets within ±16384 and blur from 0 to 256.".into());
                }
                let shadow_color: motion_core::Color = serde_json::from_value(ai_plan_color(&color)?)
                    .map_err(|error| format!("Invalid drop-shadow color: {error}"))?;
                (ProjectCommand::SetDropShadow { layer_id: layer_id.clone(), shadow: Some(motion_core::DropShadow {
                    color: shadow_color, offset_x, offset_y, blur_radius,
                })}, format!("Set drop shadow on layer {layer_id}"))
            }
            AiEditOperation::ClearDropShadow { layer_id } =>
                (ProjectCommand::SetDropShadow { layer_id: layer_id.clone(), shadow: None },
                    format!("Remove drop shadow from layer {layer_id}")),
            AiEditOperation::SetEffect { layer_id, effect, value } => {
                if !value.is_finite() || !(0.0..=64.0).contains(&value) {
                    return Err("AI effect radius must be between 0 and 64.".into());
                }
                let effect_kind = match effect.as_str() {
                    "blur_radius" => motion_core::VisualEffect::BlurRadius,
                    "glow_radius" => motion_core::VisualEffect::GlowRadius,
                    _ => return Err("AI effect operation supports blur_radius or glow_radius.".into()),
                };
                (ProjectCommand::SetEffect { layer_id: layer_id.clone(), effect: effect_kind, value },
                    format!("Set {effect} to {value:.1} on layer {layer_id}"))
            }
            AiEditOperation::SetTransform { layer_id, property, value } => {
                validate_ai_transform_value(&property, value)?;
                let property_kind = ai_transform_property(&property)?;
                (ProjectCommand::SetTransform { layer_id: layer_id.clone(), property: property_kind, value },
                    format!("Set {property} on layer {layer_id}"))
            }
            AiEditOperation::AddKeyframe { layer_id, property, time_seconds, value, easing } => {
                if !time_seconds.is_finite() || time_seconds < 0.0 || time_seconds > duration {
                    return Err("AI keyframe time must be within the composition duration.".into());
                }
                validate_ai_transform_value(&property, value)?;
                let property_kind = ai_transform_property(&property)?;
                let easing_name = easing.unwrap_or_else(|| "ease_in_out".into());
                let easing_kind = ai_parse_enum::<motion_core::Easing>(&easing_name, "keyframe easing")?;
                (ProjectCommand::AddKeyframe { layer_id: layer_id.clone(), property: property_kind,
                    keyframe: motion_core::Keyframe { time_seconds, value, easing: easing_kind }},
                    format!("Add {property} keyframe at {time_seconds:.2}s on layer {layer_id}"))
            }
        };
        let affected_id = match &command {
            ProjectCommand::AddTextLayer { layer } => layer.id.clone(),
            ProjectCommand::AddShapeLayer { layer } => layer.id.clone(),
            ProjectCommand::SetText { layer_id, .. }
            | ProjectCommand::SetTextFontSize { layer_id, .. }
            | ProjectCommand::SetShapeDimensions { layer_id, .. }
            | ProjectCommand::SetTransform { layer_id, .. }
            | ProjectCommand::SetFill { layer_id, .. }
            | ProjectCommand::SetTiming { layer_id, .. }
            | ProjectCommand::SetEffect { layer_id, .. }
            | ProjectCommand::SetBlendMode { layer_id, .. }
            | ProjectCommand::SetMask { layer_id, .. }
            | ProjectCommand::SetTrackMatte { layer_id, .. }
            | ProjectCommand::SetGradient { layer_id, .. }
            | ProjectCommand::SetDropShadow { layer_id, .. }
            | ProjectCommand::AddKeyframe { layer_id, .. }
            | ProjectCommand::UpsertKeyframe { layer_id, .. }
            | ProjectCommand::DeleteLayer { layer_id } => layer_id.clone(),
        };
        if !affected_layer_ids.contains(&affected_id) {
            affected_layer_ids.push(affected_id);
        }
        commands.push(command);
        changes.push(description);
    }

    ProjectCommand::apply_batch(&mut project, &commands)?;
    if project.composition.layers.len() > 120 {
        return Err("AI plan would exceed the 120-layer safety limit.".into());
    }
    Ok(AiEditPreview {
        project_json: serde_json::to_string_pretty(&project).map_err(|error| error.to_string())?,
        summary: plan.summary,
        changes,
        affected_layer_ids,
    })
}

#[tauri::command]
async fn execute_ai_text_task(
    app: AppHandle,
    budget_lock: State<'_, Arc<Mutex<()>>>,
    request: AiRouteRequest,
    prompt: String,
) -> Result<AiTextTaskResult, String> {
    if prompt.trim().is_empty() || prompt.chars().count() > 1_000_000 {
        return Err("Prompt must contain 1–1,000,000 characters.".into());
    }

    let (provider, model_snapshot, model_id, api_key, reserved_cost) = {
        let _guard = budget_lock.lock().map_err(|_| "AI budget lock is unavailable.")?;
        let mut store = read_ai_provider_store(&app)?;
        let route = route_task(&store, &request).map_err(|error| error.to_string())?;
        let selected = route.selected;
        let provider = store.providers.iter_mut()
            .find(|item| item.id == selected.provider_id)
            .ok_or_else(|| "Selected AI provider is no longer configured.".to_string())?;
        let model = provider.models.iter()
            .find(|item| item.id == selected.model_id && item.enabled)
            .ok_or_else(|| "Selected AI model is no longer enabled.".to_string())?;
        let key = ai_credential_entry(&provider.id)?.get_password()
            .map_err(|_| "The selected provider API key is missing from the operating-system credential store.".to_string())?;
        let provider_copy = provider.clone();
        let model_snapshot = model.clone();
        let model_id = model.id.clone();
        let reserved_cost = selected.estimated_cost_micros;
        provider.monthly_spend_micros = provider.monthly_spend_micros.saturating_add(reserved_cost);
        write_ai_provider_store(&app, &store)?;
        (provider_copy, model_snapshot, model_id, key, reserved_cost)
    };

    let response = execute_provider_request(&provider, &model_id, &prompt, &api_key).await;
    match response {
        Ok(response) => {
            let mut billing_note = None;
            let usage_estimated = response.input_tokens.is_none() || response.output_tokens.is_none();
            let final_cost = estimate_cost(
                &model_snapshot,
                response.input_tokens.unwrap_or(request.input_tokens),
                response.output_tokens.unwrap_or(request.expected_output_tokens),
            );
            {
                let _guard = budget_lock.lock().map_err(|_| "AI budget lock is unavailable after the provider request.")?;
                match read_ai_provider_store(&app) {
                    Ok(mut store) => {
                        if let Some(provider) = store.providers.iter_mut().find(|item| item.id == provider.id) {
                            provider.monthly_spend_micros = provider.monthly_spend_micros
                                .saturating_sub(reserved_cost).saturating_add(final_cost);
                            if let Err(error) = write_ai_provider_store(&app, &store) {
                                billing_note = Some(format!("Usage was returned, but the local spending ledger could not be updated: {error}"));
                            }
                        } else {
                            billing_note = Some("Usage was returned, but the provider was removed before its spending ledger could be updated.".into());
                        }
                    }
                    Err(error) => billing_note = Some(format!("Usage was returned, but the local spending ledger could not be read: {error}")),
                }
            }
            Ok(AiTextTaskResult {
                text: response.text,
                provider_id: provider.id,
                model_id,
                input_tokens: response.input_tokens,
                output_tokens: response.output_tokens,
                estimated_cost_micros: final_cost,
                usage_estimated,
                billing_note,
            })
        }
        Err(error) => {
            let _guard = budget_lock.lock().map_err(|_| "AI budget lock is unavailable while releasing the reservation.")?;
            if let Ok(mut store) = read_ai_provider_store(&app) {
                if let Some(item) = store.providers.iter_mut().find(|item| item.id == provider.id) {
                    item.monthly_spend_micros = item.monthly_spend_micros.saturating_sub(reserved_cost);
                }
                let _ = write_ai_provider_store(&app, &store);
            }
            Err(error.to_string())
        }
    }
}

#[tauri::command]
fn plan_ai_route(app: AppHandle, budget_lock: State<'_, Arc<Mutex<()>>>, request: AiRouteRequest) -> Result<motion_ai::AiRouteDecision, String> {
    let _guard = budget_lock.lock().map_err(|_| "AI budget lock is unavailable.")?;
    let store = read_ai_provider_store(&app)?;
    route_task(&store, &request).map_err(|error| error.to_string())
}

#[tauri::command]
fn list_ai_providers(app: AppHandle) -> Result<Vec<ProviderConfig>, String> {
    Ok(read_ai_provider_store(&app)?.providers)
}

#[tauri::command]
fn save_ai_provider(
    app: AppHandle,
    budget_lock: State<'_, Arc<Mutex<()>>>,
    mut provider: ProviderConfig,
    api_key: Option<String>,
) -> Result<Vec<ProviderConfig>, String> {
    let _guard = budget_lock.lock().map_err(|_| "AI budget lock is unavailable.")?;
    provider.validate().map_err(|error| error.to_string())?;
    let entry = ai_credential_entry(&provider.id)?;
    if let Some(secret) = api_key {
        let secret = secret.trim();
        if secret.is_empty() || secret.len() > 8192 || secret.chars().any(char::is_control) {
            return Err("API key must be non-empty, at most 8192 characters, and contain no control characters.".into());
        }
        entry.set_password(secret)
            .map_err(|error| format!("Could not save API key in the operating-system credential store: {error}"))?;
        provider.credential_configured = true;
    } else {
        provider.credential_configured = entry.get_password().is_ok();
    }

    let mut store = read_ai_provider_store(&app)?;
    if let Some(existing) = store.providers.iter().find(|item| item.id == provider.id) {
        provider.monthly_spend_micros = existing.monthly_spend_micros;
    }
    store.upsert(provider).map_err(|error| error.to_string())?;
    write_ai_provider_store(&app, &store)?;
    Ok(store.providers)
}

#[tauri::command]
fn remove_ai_provider(app: AppHandle, budget_lock: State<'_, Arc<Mutex<()>>>, provider_id: String) -> Result<Vec<ProviderConfig>, String> {
    let _guard = budget_lock.lock().map_err(|_| "AI budget lock is unavailable.")?;
    let mut store = read_ai_provider_store(&app)?;
    store.remove(&provider_id);
    write_ai_provider_store(&app, &store)?;
    if let Ok(entry) = ai_credential_entry(&provider_id) {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {},
            Err(error) => return Err(format!("Provider was removed, but its saved credential could not be deleted: {error}")),
        }
    }
    Ok(store.providers)
}

#[cfg(test)]
mod ai_edit_plan_tests {
    use super::*;

    fn empty_project() -> String {
        serde_json::json!({
            "schema_version":"0.2",
            "name":"AI Plan Test",
            "composition":{"width":1920,"height":1080,"fps":30.0,"duration_seconds":10.0,"layers":[]}
        }).to_string()
    }

    #[test]
    fn accepts_json_code_fences_from_ai_providers() {
        let plan = serde_json::json!({
            "version":1,
            "summary":"Fenced plan",
            "operations":[
                {"op":"add_text","id":"fenced-title","text":"HELLO","font_size":48.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":4.0,"x":100.0,"y":100.0}
            ]
        });
        let fenced = format!("```json{}{}{}", char::from(10), plan, char::from(10));
        let fenced = format!("{}{}", fenced, "```");
        let preview = preview_ai_edit_plan(empty_project(), fenced).unwrap();
        let project: Project = serde_json::from_str(&preview.project_json).unwrap();
        project.validate().unwrap();
        assert_eq!(project.composition.layers.len(), 1);
        assert_eq!(preview.affected_layer_ids, vec!["fenced-title"]);
    }

    #[test]
    fn previews_text_shape_and_keyframe_operations_as_valid_project_data() {
        let plan = serde_json::json!({
            "version":1,
            "summary":"Create an animated title card",
            "operations":[
                {"op":"add_text","id":"ai-title-1","text":"MOTION ENGINE","font_size":72.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":960.0,"y":540.0},
                {"op":"add_keyframe","layer_id":"ai-title-1","property":"y","time_seconds":0.0,"value":620.0,"easing":"ease_out"},
                {"op":"add_shape","id":"ai-shape-1","shape":"ellipse","width":320.0,"height":320.0,"fill":"#FF8800","start_seconds":0.0,"end_seconds":5.0,"x":960.0,"y":540.0}
            ]
        });
        let preview = preview_ai_edit_plan(empty_project(), plan.to_string()).unwrap();
        let project: Project = serde_json::from_str(&preview.project_json).unwrap();
        project.validate().unwrap();
        assert_eq!(project.composition.layers.len(), 2);
        assert_eq!(preview.changes.len(), 3);
    }

    #[test]
    fn previews_layer_timing_edits_and_rejects_invalid_ranges() {
        let valid = serde_json::json!({
            "version":1,
            "summary":"Retiming a title",
            "operations":[
                {"op":"add_text","id":"timed-title","text":"HELLO","font_size":64.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":100.0,"y":100.0},
                {"op":"set_timing","layer_id":"timed-title","start_seconds":2.0,"end_seconds":8.0}
            ]
        });
        let preview = preview_ai_edit_plan(empty_project(), valid.to_string()).unwrap();
        let project: Project = serde_json::from_str(&preview.project_json).unwrap();
        project.validate().unwrap();
        let layer = &project.composition.layers[0];
        assert_eq!(layer.start_seconds, 2.0);
        assert_eq!(layer.end_seconds, 8.0);
        assert_eq!(preview.changes.len(), 2);

        let invalid = serde_json::json!({
            "version":1,
            "summary":"Invalid timing",
            "operations":[
                {"op":"add_text","id":"bad-range","text":"HELLO","font_size":64.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":100.0,"y":100.0},
                {"op":"set_timing","layer_id":"bad-range","start_seconds":8.0,"end_seconds":8.0}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), invalid.to_string()).is_err());
    }

    #[test]
    fn previews_masks_mattes_and_blend_modes_with_validation() {
        let plan = serde_json::json!({
            "version":1,"summary":"Add alpha mask and matte compositing",
            "operations":[
                {"op":"add_shape","id":"matte-source","shape":"ellipse","width":300.0,"height":300.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":200.0,"y":200.0},
                {"op":"add_text","id":"matte-target","text":"MASKED","font_size":64.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":200.0,"y":200.0},
                {"op":"set_mask","layer_id":"matte-target","shape":"ellipse","x":0.0,"y":0.0,"width":240.0,"height":160.0,"inverted":false,"feather":12.0},
                {"op":"set_track_matte","layer_id":"matte-target","source_layer_id":"matte-source","mode":"luma"},
                {"op":"set_blend_mode","layer_id":"matte-target","mode":"screen"}
            ]
        });
        let preview = preview_ai_edit_plan(empty_project(), plan.to_string()).unwrap();
        let project: Project = serde_json::from_str(&preview.project_json).unwrap();
        project.validate().unwrap();
        assert_eq!(preview.changes.len(), 5);
        let invalid = serde_json::json!({
            "version":1,"summary":"Invalid matte",
            "operations":[
                {"op":"add_text","id":"self-matte","text":"X","font_size":40.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":4.0,"x":10.0,"y":10.0},
                {"op":"set_track_matte","layer_id":"self-matte","source_layer_id":"self-matte","mode":"alpha"}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), invalid.to_string()).is_err());
    }

    #[test]
    fn previews_gradients_and_drop_shadows_through_shared_commands() {
        let plan = serde_json::json!({
            "version":1,
            "summary":"Add gradient and shadow styling",
            "operations":[
                {"op":"add_shape","id":"gradient-bg","shape":"rectangle","width":900.0,"height":500.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":450.0,"y":250.0},
                {"op":"set_gradient","layer_id":"gradient-bg","start_color":"#FF5500","end_color":"#2211AA","angle_degrees":45.0},
                {"op":"add_text","id":"shadow-title","text":"MOTION","font_size":80.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":450.0,"y":250.0},
                {"op":"set_drop_shadow","layer_id":"shadow-title","color":"#000000AA","offset_x":8.0,"offset_y":12.0,"blur_radius":24.0}
            ]
        });
        let preview = preview_ai_edit_plan(empty_project(), plan.to_string()).unwrap();
        let project: Project = serde_json::from_str(&preview.project_json).unwrap();
        project.validate().unwrap();
        assert_eq!(preview.changes.len(), 4);
        let Layer::Shape(shape) = &project.composition.layers[0] else { panic!("expected shape layer") };
        assert_eq!(shape.gradient.unwrap().angle_degrees, 45.0);
        let Layer::Text(text) = &project.composition.layers[1] else { panic!("expected text layer") };
        assert_eq!(text.drop_shadow.unwrap().blur_radius, 24.0);
    }

    #[test]
    fn rejects_invalid_ai_gradient_and_drop_shadow_values() {
        let invalid_gradient = serde_json::json!({
            "version":1,"summary":"Invalid gradient",
            "operations":[
                {"op":"add_shape","id":"gradient-bg","shape":"rectangle","width":100.0,"height":100.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":50.0,"y":50.0},
                {"op":"set_gradient","layer_id":"gradient-bg","start_color":"#FFFFFF","end_color":"#000000","angle_degrees":1e100}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), invalid_gradient.to_string()).is_err());

        let invalid_shadow = serde_json::json!({
            "version":1,"summary":"Invalid shadow",
            "operations":[
                {"op":"add_text","id":"shadow-title","text":"X","font_size":40.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":10.0,"y":10.0},
                {"op":"set_drop_shadow","layer_id":"shadow-title","color":"#000000","offset_x":0.0,"offset_y":0.0,"blur_radius":300.0}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), invalid_shadow.to_string()).is_err());
    }

    #[test]
    fn previews_fill_and_effect_edits_on_supported_layers() {
        let plan = serde_json::json!({
            "version":1,
            "summary":"Style the title",
            "operations":[
                {"op":"add_text","id":"styled-title","text":"HELLO","font_size":64.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":5.0,"x":100.0,"y":100.0},
                {"op":"set_fill","layer_id":"styled-title","fill":"#22AA88"},
                {"op":"set_effect","layer_id":"styled-title","effect":"glow_radius","value":18.0},
                {"op":"set_effect","layer_id":"styled-title","effect":"blur_radius","value":2.0}
            ]
        });
        let preview = preview_ai_edit_plan(empty_project(), plan.to_string()).unwrap();
        let project: Project = serde_json::from_str(&preview.project_json).unwrap();
        project.validate().unwrap();
        assert_eq!(preview.changes.len(), 4);
    }

    #[test]
    fn rejects_unknown_layers_duplicate_ids_and_unsupported_shapes() {
        let unknown_layer = serde_json::json!({
            "version":1,"summary":"Invalid","operations":[
                {"op":"set_text","layer_id":"missing","text":"No"}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), unknown_layer.to_string()).is_err());

        let duplicate_id = serde_json::json!({
            "version":1,"summary":"Duplicate","operations":[
                {"op":"add_text","id":"same","text":"A","font_size":40.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":2.0,"x":10.0,"y":10.0},
                {"op":"add_text","id":"same","text":"B","font_size":40.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":2.0,"x":20.0,"y":20.0}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), duplicate_id.to_string()).is_err());

        let bad_shape = serde_json::json!({
            "version":1,"summary":"Bad shape","operations":[
                {"op":"add_shape","id":"bad","shape":"triangle","width":10.0,"height":10.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":2.0,"x":0.0,"y":0.0}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), bad_shape.to_string()).is_err());
    }

    #[test]
    fn rejects_invalid_colors_and_out_of_composition_timing() {
        let bad_color = serde_json::json!({
            "version":1,"summary":"Bad color","operations":[
                {"op":"add_text","id":"bad-color","text":"A","font_size":40.0,"fill":"not-a-color","start_seconds":0.0,"end_seconds":2.0,"x":0.0,"y":0.0}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), bad_color.to_string()).is_err());

        let bad_timing = serde_json::json!({
            "version":1,"summary":"Bad timing","operations":[
                {"op":"add_text","id":"bad-time","text":"A","font_size":40.0,"fill":"#FFFFFF","start_seconds":0.0,"end_seconds":12.0,"x":0.0,"y":0.0}
            ]
        });
        assert!(preview_ai_edit_plan(empty_project(), bad_timing.to_string()).is_err());
    }
}

fn main() {
    tauri::Builder::default()
        .manage(Mutex::new(VideoFrameCache::default()))
        .manage(Arc::new(Mutex::new(RenderJobManager::default())))
        .manage(Arc::new(Mutex::new(())))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            engine_status,
            import_project_media,
            list_project_media,
            delete_project_media,
            audio_waveform,
            validate_project,
            apply_project_command,
            apply_project_commands,
            save_project,
            load_project,
            render_preview,
            render_preview_frame,
            prefetch_preview_video_frames,
            start_render_job,
            list_render_jobs,
            cancel_render_job,
            move_render_job,
            requeue_render_job,
            remove_render_job,
            restore_render_queue,
            inspect_render_recovery,
            list_ai_providers,
            plan_ai_route,
            execute_ai_text_task,
            preview_ai_edit_plan,
            save_ai_provider,
            remove_ai_provider
        ])
        .run(tauri::generate_context!())
        .expect("error while running Motion Engine Studio");
}
