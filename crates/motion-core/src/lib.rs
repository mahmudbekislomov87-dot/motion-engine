pub mod commands;
pub use commands::{ProjectCommand, TransformProperty, VisualEffect};

//! Motion Engine's provider-independent 2D scene and animation foundation.
//!
//! The core stores portable project data and evaluates keyframes. Rendering is
//! deliberately kept separate so the same project can use different backends.

use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Project {
    pub schema_version: String,
    pub name: String,
    pub composition: Composition,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Composition {
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub duration_seconds: f64,
    pub layers: Vec<Layer>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Layer {
    Text(TextLayer),
    Shape(ShapeLayer),
    Image(ImageLayer),
    Video(VideoLayer),
    Audio(AudioLayer),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TextLayer {
    pub id: String,
    pub text: String,
    pub font_family: String,
    pub font_size: f64,
    pub fill: Color,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub transform: Transform,
    #[serde(default)]
    pub animation: TransformAnimation,
    #[serde(default)]
    pub blend_mode: BlendMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion_path: Option<BezierMotionPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<AlphaMask>,
    #[serde(default)]
    pub blur_radius: f64,
    #[serde(default)]
    pub glow_radius: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_shadow: Option<DropShadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_matte: Option<TrackMatte>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ShapeLayer {
    pub id: String,
    pub shape: ShapeKind,
    pub width: f64,
    pub height: f64,
    pub fill: Color,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<LinearGradient>,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub transform: Transform,
    #[serde(default)]
    pub animation: TransformAnimation,
    #[serde(default)]
    pub blend_mode: BlendMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion_path: Option<BezierMotionPath>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mask: Option<AlphaMask>,
    #[serde(default)]
    pub blur_radius: f64,
    #[serde(default)]
    pub glow_radius: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_shadow: Option<DropShadow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub track_matte: Option<TrackMatte>,
}

/// A still image source referenced relative to the project directory.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ImageLayer {
    pub id: String,
    pub source: String,
    pub width: f64,
    pub height: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub transform: Transform,
    #[serde(default)]
    pub animation: TransformAnimation,
    #[serde(default)]
    pub blend_mode: BlendMode,
}

/// A video clip that samples source frames at composition time.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct VideoLayer {
    pub id: String,
    pub source: String,
    pub width: f64,
    pub height: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
    #[serde(default)]
    pub source_in_seconds: f64,
    #[serde(default = "default_playback_rate")]
    pub playback_rate: f64,
    pub transform: Transform,
    #[serde(default)]
    pub animation: TransformAnimation,
    #[serde(default)]
    pub blend_mode: BlendMode,
}

fn default_playback_rate() -> f64 { 1.0 }

/// An audio clip mixed into the final composition.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AudioLayer {
    pub id: String,
    pub source: String,
    pub start_seconds: f64,
    pub end_seconds: f64,
    #[serde(default)]
    pub source_in_seconds: f64,
    #[serde(default = "default_audio_volume")]
    pub volume: f64,
    #[serde(default = "default_playback_rate")]
    pub playback_rate: f64,
    #[serde(default)]
    pub fade_in_seconds: f64,
    #[serde(default)]
    pub fade_out_seconds: f64,
}

fn default_audio_volume() -> f64 { 1.0 }

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct LinearGradient {
    pub start: Color,
    pub end: Color,
    /// Direction in degrees: 0 is left-to-right, 90 is top-to-bottom.
    pub angle_degrees: f64,
}

/// A colored shadow cast by the alpha silhouette of a layer.
/// Matte extraction method applied to a target layer's rendered pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrackMatteMode {
    #[default]
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

/// References another layer as the visibility source for this layer.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TrackMatte {
    pub source_layer_id: String,
    #[serde(default)]
    pub mode: TrackMatteMode,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct DropShadow {
    pub color: Color,
    pub offset_x: f64,
    pub offset_y: f64,
    pub blur_radius: f64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum MaskShape {
    Rectangle,
    Ellipse,
}

/// A geometric alpha mask in the layer's unscaled local coordinate space.
/// Pixels inside the mask are kept; inverted masks keep pixels outside it.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct AlphaMask {
    pub shape: MaskShape,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    #[serde(default)]
    pub inverted: bool,
    /// Soft transition width in layer-local pixels; zero preserves a hard edge.
    #[serde(default)]
    pub feather: f64,
}

impl AlphaMask {
    pub fn contains(&self, local_x: f64, local_y: f64) -> bool {
        let dx = local_x - self.x;
        let dy = local_y - self.y;
        let inside = match self.shape {
            MaskShape::Rectangle => dx.abs() <= self.width / 2.0 && dy.abs() <= self.height / 2.0,
            MaskShape::Ellipse => {
                (dx / (self.width / 2.0)).powi(2)
                    + (dy / (self.height / 2.0)).powi(2) <= 1.0
            }
        };
        if self.inverted { !inside } else { inside }
    }

    /// Return mask coverage in the inclusive range 0..=1.
    /// Feather is measured in composition-independent layer-local pixels.
    pub fn coverage(&self, local_x: f64, local_y: f64) -> f64 {
        let dx = local_x - self.x;
        let dy = local_y - self.y;
        let signed_distance = match self.shape {
            MaskShape::Rectangle => {
                let qx = dx.abs() - self.width / 2.0;
                let qy = dy.abs() - self.height / 2.0;
                let outside = qx.max(0.0).hypot(qy.max(0.0));
                let inside = qx.max(qy).min(0.0);
                -(outside + inside)
            }
            MaskShape::Ellipse => {
                let nx = dx / (self.width / 2.0);
                let ny = dy / (self.height / 2.0);
                (1.0 - nx.hypot(ny)) * (self.width.min(self.height) / 2.0)
            }
        };
        let distance = if self.inverted { -signed_distance } else { signed_distance };
        if self.feather <= 0.0 {
            return if distance >= 0.0 { 1.0 } else { 0.0 };
        }
        let t = ((distance / self.feather) + 0.5).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    fn validate(&self) -> Result<(), ProjectError> {
        if !self.x.is_finite()
            || !self.y.is_finite()
            || !self.width.is_finite()
            || !self.height.is_finite()
            || self.width <= 0.0
            || self.height <= 0.0
            || !self.feather.is_finite()
            || !(0.0..=256.0).contains(&self.feather)
        {
            return Err(ProjectError::InvalidMask);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Add,
    Overlay,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct PathPoint {
    pub x: f64,
    pub y: f64,
}

/// One timed cubic Bezier segment. The easing curve controls progress along
/// the segment's time interval; the four points define its spatial curve.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct BezierSegment {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub start: PathPoint,
    pub control1: PathPoint,
    pub control2: PathPoint,
    pub end: PathPoint,
    #[serde(default)]
    pub easing: Easing,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct BezierMotionPath {
    pub segments: Vec<BezierSegment>,
}

impl BezierMotionPath {
    /// Evaluate the path at timeline time. Before/after the path, hold its
    /// first/last endpoint. Adjacent segments must be continuous.
    pub fn evaluate(&self, time_seconds: f64) -> Option<PathPoint> {
        let first = self.segments.first()?;
        if time_seconds <= first.start_seconds {
            return Some(first.start);
        }
        for segment in &self.segments {
            if time_seconds <= segment.end_seconds {
                let raw = ((time_seconds - segment.start_seconds)
                    / (segment.end_seconds - segment.start_seconds))
                    .clamp(0.0, 1.0);
                let t = segment.easing.apply(raw);
                let u = 1.0 - t;
                let x = u.powi(3) * segment.start.x
                    + 3.0 * u.powi(2) * t * segment.control1.x
                    + 3.0 * u * t.powi(2) * segment.control2.x
                    + t.powi(3) * segment.end.x;
                let y = u.powi(3) * segment.start.y
                    + 3.0 * u.powi(2) * t * segment.control1.y
                    + 3.0 * u * t.powi(2) * segment.control2.y
                    + t.powi(3) * segment.end.y;
                return Some(PathPoint { x, y });
            }
        }
        self.segments.last().map(|segment| segment.end)
    }

    fn validate(&self, duration_seconds: f64) -> Result<(), ProjectError> {
        if self.segments.is_empty() {
            return Err(ProjectError::EmptyMotionPath);
        }
        let mut previous: Option<&BezierSegment> = None;
        for segment in &self.segments {
            if !segment.start_seconds.is_finite()
                || !segment.end_seconds.is_finite()
                || segment.start_seconds < 0.0
                || segment.end_seconds > duration_seconds
                || segment.end_seconds <= segment.start_seconds
            {
                return Err(ProjectError::InvalidMotionPath);
            }
            for point in [segment.start, segment.control1, segment.control2, segment.end] {
                if !point.x.is_finite() || !point.y.is_finite() {
                    return Err(ProjectError::InvalidMotionPath);
                }
            }
            if let Some(previous_segment) = previous {
                let time_contiguous =
                    (previous_segment.end_seconds - segment.start_seconds).abs() <= 1e-9;
                let position_contiguous =
                    (previous_segment.end.x - segment.start.x).abs() <= 1e-6
                    && (previous_segment.end.y - segment.start.y).abs() <= 1e-6;
                if !time_contiguous || !position_contiguous {
                    return Err(ProjectError::DiscontinuousMotionPath);
                }
            }
            previous = Some(segment);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum ShapeKind {
    Rectangle,
    Ellipse,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
    pub a: f64,
}

impl Default for Color {
    fn default() -> Self {
        Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }
    }
}

/// Static transform values. Position is measured in composition pixels.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
pub struct Transform {
    pub x: f64,
    pub y: f64,
    pub scale_x: f64,
    pub scale_y: f64,
    pub rotation_degrees: f64,
    /// Opacity is normalized to the inclusive range 0.0..=1.0.
    pub opacity: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_degrees: 0.0,
            opacity: 1.0,
        }
    }
}

/// Interpolation used from this keyframe to the next keyframe.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Easing {
    #[default]
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}

impl Easing {
    fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::EaseIn => t * t,
            Self::EaseOut => 1.0 - (1.0 - t) * (1.0 - t),
            Self::EaseInOut => {
                if t < 0.5 { 2.0 * t * t }
                else { 1.0 - (-2.0 * t + 2.0).powi(2) / 2.0 }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Keyframe {
    pub time_seconds: f64,
    pub value: f64,
    #[serde(default)]
    pub easing: Easing,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct ScalarTrack {
    pub keyframes: Vec<Keyframe>,
}

impl ScalarTrack {
    /// Evaluate this track at a timeline time. Values outside the keyframe
    /// range hold the nearest endpoint; an empty track returns the base value.
    pub fn evaluate(&self, time_seconds: f64, base_value: f64) -> f64 {
        if time_seconds.is_nan() {
            return base_value;
        }
        match self.keyframes.as_slice() {
            [] => base_value,
            [only] => only.value,
            frames if time_seconds <= frames[0].time_seconds => frames[0].value,
            frames if time_seconds >= frames[frames.len() - 1].time_seconds => {
                frames[frames.len() - 1].value
            }
            frames => {
                let right_index = frames
                    .partition_point(|frame| frame.time_seconds < time_seconds);
                let left = &frames[right_index - 1];
                let right = &frames[right_index];
                let span = right.time_seconds - left.time_seconds;
                let raw_t = (time_seconds - left.time_seconds) / span;
                let t = left.easing.apply(raw_t);
                left.value + (right.value - left.value) * t
            }
        }
    }

    fn validate(&self, duration_seconds: f64) -> Result<(), ProjectError> {
        let mut previous_time = None;
        for frame in &self.keyframes {
            if !frame.time_seconds.is_finite()
                || !frame.value.is_finite()
                || frame.time_seconds < 0.0
                || frame.time_seconds > duration_seconds
            {
                return Err(ProjectError::InvalidKeyframe);
            }
            if let Some(previous) = previous_time {
                if frame.time_seconds <= previous {
                    return Err(ProjectError::KeyframesNotStrictlyIncreasing);
                }
            }
            previous_time = Some(frame.time_seconds);
        }
        Ok(())
    }
}

/// Independent animated tracks for each 2D transform channel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
pub struct TransformAnimation {
    #[serde(default)]
    pub x: ScalarTrack,
    #[serde(default)]
    pub y: ScalarTrack,
    #[serde(default)]
    pub scale_x: ScalarTrack,
    #[serde(default)]
    pub scale_y: ScalarTrack,
    #[serde(default)]
    pub rotation_degrees: ScalarTrack,
    #[serde(default)]
    pub opacity: ScalarTrack,
}

impl TransformAnimation {
    pub fn evaluate(&self, time_seconds: f64, base: Transform) -> Transform {
        self.evaluate_with_motion_path(time_seconds, base, None)
    }

    pub fn evaluate_with_motion_path(
        &self,
        time_seconds: f64,
        base: Transform,
        motion_path: Option<&BezierMotionPath>,
    ) -> Transform {
        let mut transform = Transform {
            x: self.x.evaluate(time_seconds, base.x),
            y: self.y.evaluate(time_seconds, base.y),
            scale_x: self.scale_x.evaluate(time_seconds, base.scale_x),
            scale_y: self.scale_y.evaluate(time_seconds, base.scale_y),
            rotation_degrees: self.rotation_degrees.evaluate(
                time_seconds, base.rotation_degrees,
            ),
            opacity: self.opacity.evaluate(time_seconds, base.opacity).clamp(0.0, 1.0),
        };
        if let Some(point) = motion_path.and_then(|path| path.evaluate(time_seconds)) {
            transform.x = point.x;
            transform.y = point.y;
        }
        transform
    }

    fn validate(&self, duration_seconds: f64) -> Result<(), ProjectError> {
        self.x.validate(duration_seconds)?;
        self.y.validate(duration_seconds)?;
        self.scale_x.validate(duration_seconds)?;
        self.scale_y.validate(duration_seconds)?;
        self.rotation_degrees.validate(duration_seconds)?;
        self.opacity.validate(duration_seconds)?;
        for frame in &self.opacity.keyframes {
            if !(0.0..=1.0).contains(&frame.value) {
                return Err(ProjectError::InvalidOpacity);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Error, PartialEq)]
pub enum ProjectError {
    #[error("unsupported project schema version: expected 0.2")]
    UnsupportedSchemaVersion,
    #[error("layer IDs must be unique within a composition")]
    DuplicateLayerId,
    #[error("composition width and height must be greater than zero")]
    InvalidDimensions,
    #[error("fps must be finite and greater than zero")]
    InvalidFps,
    #[error("duration_seconds must be finite and greater than zero")]
    InvalidDuration,
    #[error("layer id must not be empty")]
    EmptyLayerId,
    #[error("layer time range must be within the composition duration")]
    InvalidLayerTiming,
    #[error("text font size must be finite and greater than zero")]
    InvalidFontSize,
    #[error("shape width and height must be finite and greater than zero")]
    InvalidShapeSize,
    #[error("color channels must be within 0.0..=1.0")]
    InvalidColor,
    #[error("linear gradient angle must be finite")]
    InvalidGradientAngle,
    #[error("alpha mask dimensions, feather, and position must be finite and within supported ranges")]
    InvalidMask,
    #[error("Gaussian blur radius must be finite and between 0 and 64 pixels")]
    InvalidBlurRadius,
    #[error("drop shadow color, offsets, or blur radius are invalid")]
    InvalidDropShadow,
    #[error("track matte source layer does not exist or references itself")]
    InvalidTrackMatte,
    #[error("Bezier motion path must contain at least one segment")]
    EmptyMotionPath,
    #[error("Bezier motion path contains invalid time or coordinates")]
    InvalidMotionPath,
    #[error("Bezier motion path segments must be continuous in time and position")]
    DiscontinuousMotionPath,
    #[error("transform values must be finite")]
    InvalidTransform,
    #[error("keyframe time and value must be finite and time must be in the composition")]
    InvalidKeyframe,
    #[error("keyframe times must be strictly increasing")]
    KeyframesNotStrictlyIncreasing,
    #[error("opacity keyframes must be within 0.0..=1.0")]
    InvalidOpacity,
    #[error("image source must be a safe project-relative path")]
    InvalidImageSource,
    #[error("video source must be a safe project-relative path")]
    InvalidVideoSource,
    #[error("video playback rate and source offset are invalid")]
    InvalidVideoTiming,
    #[error("audio source must be a safe project-relative path")]
    InvalidAudioSource,
    #[error("audio clip volume, timing, or fade settings are invalid")]
    InvalidAudioSettings,
}

impl Project {
    pub fn validate(&self) -> Result<(), ProjectError> {
        if self.schema_version != "0.2" {
            return Err(ProjectError::UnsupportedSchemaVersion);
        }

        let comp = &self.composition;
        if comp.width == 0 || comp.height == 0 {
            return Err(ProjectError::InvalidDimensions);
        }
        if !comp.fps.is_finite() || comp.fps <= 0.0 {
            return Err(ProjectError::InvalidFps);
        }
        if !comp.duration_seconds.is_finite() || comp.duration_seconds <= 0.0 {
            return Err(ProjectError::InvalidDuration);
        }

        let mut layer_ids = HashSet::with_capacity(comp.layers.len());
        for layer in &comp.layers {
            let layer_id = match layer {
                Layer::Text(text) => &text.id,
                Layer::Shape(shape) => &shape.id,
                Layer::Image(image) => &image.id,
                Layer::Video(video) => &video.id,
                Layer::Audio(audio) => &audio.id,
            };
            if !layer_ids.insert(layer_id.as_str()) {
                return Err(ProjectError::DuplicateLayerId);
            }

            match layer {
                Layer::Text(text) => {
                    validate_common(
                        &text.id, &text.start_seconds, &text.end_seconds,
                        comp.duration_seconds, &text.fill,
                    )?;
                    if !text.font_size.is_finite() || text.font_size <= 0.0 {
                        return Err(ProjectError::InvalidFontSize);
                    }
                    validate_transform(text.transform)?;
                    text.animation.validate(comp.duration_seconds)?;
                    if let Some(path) = &text.motion_path {
                        path.validate(comp.duration_seconds)?;
                    }
                    if let Some(mask) = &text.mask {
                        mask.validate()?;
                    }
                    validate_blur_radius(text.blur_radius)?;
                    validate_blur_radius(text.glow_radius)?;
                    if let Some(shadow) = text.drop_shadow { validate_drop_shadow(shadow)?; }
                }
                Layer::Image(image) => {
                    validate_common(
                        &image.id, &image.start_seconds, &image.end_seconds,
                        comp.duration_seconds, &Color::default(),
                    )?;
                    let source_path = Path::new(&image.source);
                    if image.source.trim().is_empty()
                        || image.source.contains('\\')
                        || image.source.contains(':')
                        || source_path.is_absolute()
                        || source_path.components().any(|part| matches!(part, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)))
                    {
                        return Err(ProjectError::InvalidImageSource);
                    }
                    if !image.width.is_finite() || !image.height.is_finite()
                        || image.width <= 0.0 || image.height <= 0.0
                    {
                        return Err(ProjectError::InvalidShapeSize);
                    }
                    validate_transform(image.transform)?;
                    image.animation.validate(comp.duration_seconds)?;
                }
                Layer::Video(video) => {
                    validate_common(&video.id, &video.start_seconds, &video.end_seconds, comp.duration_seconds, &Color::default())?;
                    let source_path = Path::new(&video.source);
                    if video.source.trim().is_empty()
                        || video.source.contains('\\')
                        || video.source.contains(':')
                        || source_path.is_absolute()
                        || source_path.components().any(|part| matches!(part, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)))
                    { return Err(ProjectError::InvalidVideoSource); }
                    if !video.width.is_finite() || !video.height.is_finite() || video.width <= 0.0 || video.height <= 0.0 {
                        return Err(ProjectError::InvalidShapeSize);
                    }
                    if !video.source_in_seconds.is_finite() || video.source_in_seconds < 0.0
                        || !video.playback_rate.is_finite() || !(0.05..=8.0).contains(&video.playback_rate)
                    { return Err(ProjectError::InvalidVideoTiming); }
                    validate_transform(video.transform)?;
                    video.animation.validate(comp.duration_seconds)?;
                }
                Layer::Audio(audio) => {
                    validate_common(&audio.id, &audio.start_seconds, &audio.end_seconds, comp.duration_seconds, &Color::default())?;
                    let source_path = Path::new(&audio.source);
                    if audio.source.trim().is_empty()
                        || audio.source.contains('\\')
                        || audio.source.contains(':')
                        || source_path.is_absolute()
                        || source_path.components().any(|part| matches!(part, std::path::Component::ParentDir | std::path::Component::RootDir | std::path::Component::Prefix(_)))
                    { return Err(ProjectError::InvalidAudioSource); }
                    let clip_duration = audio.end_seconds - audio.start_seconds;
                    if !audio.source_in_seconds.is_finite() || audio.source_in_seconds < 0.0
                        || !audio.volume.is_finite() || !(0.0..=4.0).contains(&audio.volume)
                        || !audio.playback_rate.is_finite() || !(0.05..=8.0).contains(&audio.playback_rate)
                        || !audio.fade_in_seconds.is_finite() || audio.fade_in_seconds < 0.0
                        || !audio.fade_out_seconds.is_finite() || audio.fade_out_seconds < 0.0
                        || audio.fade_in_seconds > clip_duration
                        || audio.fade_out_seconds > clip_duration
                    { return Err(ProjectError::InvalidAudioSettings); }
                }
                Layer::Shape(shape) => {
                    validate_common(
                        &shape.id, &shape.start_seconds, &shape.end_seconds,
                        comp.duration_seconds, &shape.fill,
                    )?;
                    if !shape.width.is_finite() || !shape.height.is_finite()
                        || shape.width <= 0.0 || shape.height <= 0.0
                    {
                        return Err(ProjectError::InvalidShapeSize);
                    }
                    validate_transform(shape.transform)?;
                    if let Some(gradient) = shape.gradient {
                        validate_color(&gradient.start)?;
                        validate_color(&gradient.end)?;
                        if !gradient.angle_degrees.is_finite() {
                            return Err(ProjectError::InvalidGradientAngle);
                        }
                    }
                    shape.animation.validate(comp.duration_seconds)?;
                    if let Some(path) = &shape.motion_path {
                        path.validate(comp.duration_seconds)?;
                    }
                    if let Some(mask) = &shape.mask {
                        mask.validate()?;
                    }
                    validate_blur_radius(shape.blur_radius)?;
                    validate_blur_radius(shape.glow_radius)?;
                    if let Some(shadow) = shape.drop_shadow { validate_drop_shadow(shadow)?; }
                }
            }
        }
        for layer in &comp.layers {
            let (layer_id, matte) = match layer {
                Layer::Text(text) => (text.id.as_str(), text.track_matte.as_ref()),
                Layer::Shape(shape) => (shape.id.as_str(), shape.track_matte.as_ref()),
                Layer::Image(image) => (image.id.as_str(), None),
                Layer::Video(video) => (video.id.as_str(), None),
                Layer::Audio(audio) => (audio.id.as_str(), None),
            };
            if let Some(matte) = matte {
                if matte.source_layer_id.trim().is_empty()
                    || !layer_ids.contains(matte.source_layer_id.as_str())
                    || matte.source_layer_id == layer_id
                {
                    return Err(ProjectError::InvalidTrackMatte);
                }
            }
        }
        Ok(())
    }

    /// Return the evaluated transform for a layer at a given composition time.
    /// A layer outside its active interval still has a calculable transform;
    /// renderers should use its start/end interval to decide visibility.
    pub fn evaluate_layer_transform(
        &self,
        layer_id: &str,
        time_seconds: f64,
    ) -> Option<Transform> {
        self.composition.layers.iter().find_map(|layer| match layer {
            Layer::Text(layer) if layer.id == layer_id => {
                Some(layer.animation.evaluate_with_motion_path(
                    time_seconds, layer.transform, layer.motion_path.as_ref(),
                ))
            }
            Layer::Shape(layer) if layer.id == layer_id => {
                Some(layer.animation.evaluate_with_motion_path(
                    time_seconds, layer.transform, layer.motion_path.as_ref(),
                ))
            }
            Layer::Image(layer) if layer.id == layer_id => {
                Some(layer.animation.evaluate(time_seconds, layer.transform))
            }
            Layer::Video(layer) if layer.id == layer_id => {
                Some(layer.animation.evaluate(time_seconds, layer.transform))
            }
            _ => None,
        })
    }
}

fn validate_drop_shadow(shadow: DropShadow) -> Result<(), ProjectError> {
    if !shadow.offset_x.is_finite() || !shadow.offset_y.is_finite()
        || shadow.offset_x.abs() > 10_000.0 || shadow.offset_y.abs() > 10_000.0
        || !shadow.blur_radius.is_finite()
        || !(0.0..=64.0).contains(&shadow.blur_radius)
        || validate_color(&shadow.color).is_err()
    {
        return Err(ProjectError::InvalidDropShadow);
    }
    Ok(())
}

fn validate_blur_radius(radius: f64) -> Result<(), ProjectError> {
    if !radius.is_finite() || !(0.0..=64.0).contains(&radius) {
        return Err(ProjectError::InvalidBlurRadius);
    }
    Ok(())
}

fn validate_transform(transform: Transform) -> Result<(), ProjectError> {
    for value in [
        transform.x,
        transform.y,
        transform.scale_x,
        transform.scale_y,
        transform.rotation_degrees,
        transform.opacity,
    ] {
        if !value.is_finite() {
            return Err(ProjectError::InvalidTransform);
        }
    }
    if !(0.0..=1.0).contains(&transform.opacity) {
        return Err(ProjectError::InvalidOpacity);
    }
    Ok(())
}

fn validate_common(
    id: &str,
    start_seconds: &f64,
    end_seconds: &f64,
    duration_seconds: f64,
    fill: &Color,
) -> Result<(), ProjectError> {
    if id.trim().is_empty() {
        return Err(ProjectError::EmptyLayerId);
    }
    if !start_seconds.is_finite()
        || !end_seconds.is_finite()
        || *start_seconds < 0.0
        || *end_seconds <= *start_seconds
        || *end_seconds > duration_seconds
    {
        return Err(ProjectError::InvalidLayerTiming);
    }
    validate_color(fill)?;
    Ok(())
}

fn validate_color(color: &Color) -> Result<(), ProjectError> {
    for channel in [color.r, color.g, color.b, color.a] {
        if !channel.is_finite() || !(0.0..=1.0).contains(&channel) {
            return Err(ProjectError::InvalidColor);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_project() -> Project {
        Project {
            schema_version: "0.2".into(),
            name: "First Motion".into(),
            composition: Composition {
                width: 1920,
                height: 1080,
                fps: 30.0,
                duration_seconds: 5.0,
                layers: vec![Layer::Text(TextLayer {
                    id: "title-1".into(),
                    text: "Hello Motion Engine".into(),
                    font_family: "Arial".into(),
                    font_size: 72.0,
                    fill: Color::default(),
                    start_seconds: 0.0,
                    end_seconds: 5.0,
                    transform: Transform { x: 100.0, y: 540.0, ..Transform::default() },
                    blend_mode: BlendMode::Normal,
                    motion_path: None,
                    mask: None,
                    blur_radius: 0.0,
                    glow_radius: 0.0,
                    drop_shadow: None,
                    track_matte: None,
                    animation: TransformAnimation {
                        x: ScalarTrack {
                            keyframes: vec![
                                Keyframe { time_seconds: 0.0, value: 100.0, easing: Easing::EaseOut },
                                Keyframe { time_seconds: 2.0, value: 960.0, easing: Easing::Linear },
                            ],
                            ..ScalarTrack::default()
                        },
                        ..TransformAnimation::default()
                    },
                })],
            },
        }
    }

    #[test]
    fn accepts_valid_project() {
        assert_eq!(sample_project().validate(), Ok(()));
    }

    #[test]
    fn accepts_video_layer_with_safe_relative_source_and_playback_rate() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Video(VideoLayer {
            id: "video-1".into(), source: "Demo.assets/clip.mp4".into(),
            width: 1280.0, height: 720.0, start_seconds: 0.0, end_seconds: 5.0,
            source_in_seconds: 1.25, playback_rate: 1.5,
            transform: Transform::default(), animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal,
        }));
        assert_eq!(project.validate(), Ok(()));
    }

    #[test]
    fn rejects_unsafe_video_source_and_invalid_playback_rate() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Video(VideoLayer {
            id: "video-unsafe".into(), source: "../outside.mp4".into(),
            width: 1280.0, height: 720.0, start_seconds: 0.0, end_seconds: 5.0,
            source_in_seconds: 0.0, playback_rate: 1.0,
            transform: Transform::default(), animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal,
        }));
        assert_eq!(project.validate(), Err(ProjectError::InvalidVideoSource));
        if let Some(Layer::Video(video)) = project.composition.layers.last_mut() {
            video.source = "Demo.assets/clip.mp4".into();
            video.playback_rate = 0.0;
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidVideoTiming));
    }

    #[test]
    fn accepts_audio_layer_with_relative_source_and_fades() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Audio(AudioLayer {
            id: "audio-1".into(), source: "Demo.assets/music.wav".into(),
            start_seconds: 0.5, end_seconds: 4.5, source_in_seconds: 1.0,
            volume: 0.75, playback_rate: 1.0, fade_in_seconds: 0.5, fade_out_seconds: 1.0,
        }));
        assert_eq!(project.validate(), Ok(()));
    }

    #[test]
    fn rejects_unsafe_audio_paths_and_invalid_mix_settings() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Audio(AudioLayer {
            id: "audio-bad".into(), source: "../outside.wav".into(),
            start_seconds: 0.0, end_seconds: 2.0, source_in_seconds: 0.0,
            volume: 1.0, playback_rate: 1.0, fade_in_seconds: 0.0, fade_out_seconds: 0.0,
        }));
        assert_eq!(project.validate(), Err(ProjectError::InvalidAudioSource));
        if let Some(Layer::Audio(audio)) = project.composition.layers.last_mut() {
            audio.source = "Demo.assets/music.wav".into();
            audio.volume = 5.0;
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidAudioSettings));
    }

    #[test]
    fn accepts_project_with_relative_image_layer() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Image(ImageLayer {
            id: "photo-1".into(),
            source: "Demo.assets/photo.png".into(),
            width: 640.0,
            height: 360.0,
            start_seconds: 0.0,
            end_seconds: 5.0,
            transform: Transform::default(),
            animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal,
        }));
        assert_eq!(project.validate(), Ok(()));
    }

    #[test]
    fn rejects_image_layer_path_traversal() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Image(ImageLayer {
            id: "photo-unsafe".into(),
            source: "../outside.png".into(),
            width: 640.0,
            height: 360.0,
            start_seconds: 0.0,
            end_seconds: 5.0,
            transform: Transform::default(),
            animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal,
        }));
        assert_eq!(project.validate(), Err(ProjectError::InvalidImageSource));
        if let Some(Layer::Image(image)) = project.composition.layers.last_mut() {
            image.source = r"..\outside.png".into();
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidImageSource));
    }


    #[test]
    fn validates_drop_shadow_parameters() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.drop_shadow = Some(DropShadow {
                color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.65 },
                offset_x: 8.0,
                offset_y: 12.0,
                blur_radius: 6.0,
            });
        }
        assert_eq!(project.validate(), Ok(()));
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.drop_shadow.as_mut().unwrap().blur_radius = 65.0;
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidDropShadow));
    }

    #[test]
    fn validates_track_matte_source_references() {
        let mut project = sample_project();
        let mut matte_layer = match &project.composition.layers[0] {
            Layer::Text(layer) => Layer::Text(layer.clone()),
            Layer::Shape(layer) => Layer::Shape(layer.clone()),
            Layer::Image(layer) => Layer::Image(layer.clone()),
            Layer::Video(layer) => Layer::Video(layer.clone()),
            Layer::Audio(layer) => Layer::Audio(layer.clone()),
        };
        if let Layer::Text(layer) = &mut matte_layer { layer.id = "matte".into(); }
        project.composition.layers.push(matte_layer);
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.track_matte = Some(TrackMatte {
                source_layer_id: "matte".into(),
                mode: TrackMatteMode::Alpha,
            });
        }
        assert_eq!(project.validate(), Ok(()));
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.track_matte.as_mut().unwrap().source_layer_id = "missing".into();
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidTrackMatte));
    }

    #[test]
    fn rejects_unsupported_schema_version() {
        let mut project = sample_project();
        project.schema_version = "99.0".into();
        assert_eq!(project.validate(), Err(ProjectError::UnsupportedSchemaVersion));
    }

    #[test]
    fn rejects_duplicate_layer_ids() {
        let mut project = sample_project();
        project.composition.layers.push(project.composition.layers[0].clone());
        assert_eq!(project.validate(), Err(ProjectError::DuplicateLayerId));
    }

    #[test]
    fn rejects_zero_width() {
        let mut project = sample_project();
        project.composition.width = 0;
        assert_eq!(project.validate(), Err(ProjectError::InvalidDimensions));
    }

    #[test]
    fn interpolates_linear_keyframes() {
        let track = ScalarTrack {
            keyframes: vec![
                Keyframe { time_seconds: 0.0, value: 0.0, easing: Easing::Linear },
                Keyframe { time_seconds: 2.0, value: 100.0, easing: Easing::Linear },
            ],
        };
        assert!((track.evaluate(1.0, 999.0) - 50.0).abs() < 1e-9);
    }

    #[test]
    fn applies_ease_in_interpolation() {
        let track = ScalarTrack {
            keyframes: vec![
                Keyframe { time_seconds: 0.0, value: 0.0, easing: Easing::EaseIn },
                Keyframe { time_seconds: 2.0, value: 100.0, easing: Easing::Linear },
            ],
        };
        assert!((track.evaluate(1.0, 0.0) - 25.0).abs() < 1e-9);
    }

    #[test]
    fn holds_endpoint_values_outside_keyframe_range() {
        let track = ScalarTrack {
            keyframes: vec![
                Keyframe { time_seconds: 1.0, value: 10.0, easing: Easing::Linear },
                Keyframe { time_seconds: 3.0, value: 30.0, easing: Easing::Linear },
            ],
        };
        assert_eq!(track.evaluate(0.0, 0.0), 10.0);
        assert_eq!(track.evaluate(4.0, 0.0), 30.0);
    }

    #[test]
    fn rejects_unsorted_or_duplicate_keyframes() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.animation.x.keyframes.push(Keyframe {
                time_seconds: 1.0,
                value: 500.0,
                easing: Easing::Linear,
            });
        }
        assert_eq!(
            project.validate(),
            Err(ProjectError::KeyframesNotStrictlyIncreasing)
        );
    }

    #[test]
    fn evaluates_layer_transform() {
        let project = sample_project();
        let transform = project.evaluate_layer_transform("title-1", 1.0).unwrap();
        assert!((transform.x - 745.0).abs() < 1e-9);
        assert_eq!(transform.opacity, 1.0);
    }

    #[test]
    fn accepts_shape_with_valid_linear_gradient() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Shape(ShapeLayer {
            id: "gradient-card".into(),
            shape: ShapeKind::Rectangle,
            width: 200.0,
            height: 100.0,
            fill: Color::default(),
            gradient: Some(LinearGradient {
                start: Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 },
                end: Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 },
                angle_degrees: 0.0,
            }),
            start_seconds: 0.0,
            end_seconds: 5.0,
            transform: Transform::default(),
            animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal,
            motion_path: None,
            mask: None,
            blur_radius: 0.0,
                    glow_radius: 0.0,
                    drop_shadow: None,
            track_matte: None,
        }));
        assert_eq!(project.validate(), Ok(()));
    }

    #[test]
    fn rejects_non_finite_gradient_angle() {
        let mut project = sample_project();
        project.composition.layers.push(Layer::Shape(ShapeLayer {
            id: "bad-gradient".into(),
            shape: ShapeKind::Rectangle,
            width: 200.0,
            height: 100.0,
            fill: Color::default(),
            gradient: Some(LinearGradient {
                start: Color::default(),
                end: Color::default(),
                angle_degrees: f64::NAN,
            }),
            start_seconds: 0.0,
            end_seconds: 5.0,
            transform: Transform::default(),
            animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal,
            motion_path: None,
            mask: None,
            blur_radius: 0.0,
                    glow_radius: 0.0,
                    drop_shadow: None,
            track_matte: None,
        }));
        assert_eq!(project.validate(), Err(ProjectError::InvalidGradientAngle));
    }

    #[test]
    fn alpha_mask_keeps_inside_and_inverts_outside() {
        let mask = AlphaMask {
            shape: MaskShape::Ellipse,
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 50.0,
            inverted: false,
            feather: 0.0,
        };
        assert!(mask.contains(0.0, 0.0));
        assert!(!mask.contains(60.0, 0.0));
        let inverted = AlphaMask { inverted: true, ..mask };
        assert!(!inverted.contains(0.0, 0.0));
        assert!(inverted.contains(60.0, 0.0));
    }

    #[test]
    fn feathered_mask_has_a_smooth_coverage_transition() {
        let mask = AlphaMask {
            shape: MaskShape::Rectangle,
            x: 0.0,
            y: 0.0,
            width: 20.0,
            height: 20.0,
            inverted: false,
            feather: 8.0,
        };
        assert_eq!(mask.coverage(0.0, 0.0), 1.0);
        assert_eq!(mask.coverage(14.0, 0.0), 0.0);
        let edge = mask.coverage(10.0, 0.0);
        assert!(edge > 0.0 && edge < 1.0);
        let inverted = AlphaMask { inverted: true, ..mask };
        assert!(inverted.coverage(0.0, 0.0) < 0.01);
        assert!(inverted.coverage(14.0, 0.0) > 0.99);
    }

    #[test]
    fn rejects_excessive_mask_feather() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.mask = Some(AlphaMask {
                shape: MaskShape::Ellipse, x: 0.0, y: 0.0,
                width: 40.0, height: 40.0, inverted: false, feather: 257.0,
            });
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidMask));
    }

    #[test]
    fn rejects_non_finite_or_excessive_blur_radius() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.blur_radius = 65.0;
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidBlurRadius));
    }

    #[test]
    fn rejects_invalid_alpha_mask_dimensions() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.mask = Some(AlphaMask {
                shape: MaskShape::Rectangle,
                x: 0.0,
                y: 0.0,
                width: 0.0,
                height: 20.0,
                inverted: false,
                feather: 0.0,
            });
        }
        assert_eq!(project.validate(), Err(ProjectError::InvalidMask));
    }

    #[test]
    fn evaluates_cubic_bezier_motion_path() {
        let path = BezierMotionPath {
            segments: vec![BezierSegment {
                start_seconds: 0.0,
                end_seconds: 2.0,
                start: PathPoint { x: 0.0, y: 0.0 },
                control1: PathPoint { x: 0.0, y: 100.0 },
                control2: PathPoint { x: 100.0, y: 100.0 },
                end: PathPoint { x: 100.0, y: 0.0 },
                easing: Easing::Linear,
            }],
        };
        let middle = path.evaluate(1.0).unwrap();
        assert!((middle.x - 50.0).abs() < 1e-9);
        assert!((middle.y - 75.0).abs() < 1e-9);
        assert_eq!(path.evaluate(-1.0).unwrap().x, 0.0);
        assert_eq!(path.evaluate(3.0).unwrap().x, 100.0);
    }

    #[test]
    fn motion_path_overrides_transform_position_but_keeps_other_channels() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.motion_path = Some(BezierMotionPath {
                segments: vec![BezierSegment {
                    start_seconds: 0.0,
                    end_seconds: 2.0,
                    start: PathPoint { x: 10.0, y: 20.0 },
                    control1: PathPoint { x: 20.0, y: 20.0 },
                    control2: PathPoint { x: 80.0, y: 20.0 },
                    end: PathPoint { x: 90.0, y: 20.0 },
                    easing: Easing::Linear,
                }],
            });
        }
        let transform = project.evaluate_layer_transform("title-1", 1.0).unwrap();
        assert!((transform.x - 50.0).abs() < 1e-9);
        assert!((transform.y - 20.0).abs() < 1e-9);
        assert_eq!(transform.opacity, 1.0);
    }

    #[test]
    fn rejects_discontinuous_bezier_segments() {
        let mut project = sample_project();
        if let Layer::Text(layer) = &mut project.composition.layers[0] {
            layer.motion_path = Some(BezierMotionPath {
                segments: vec![
                    BezierSegment {
                        start_seconds: 0.0,
                        end_seconds: 1.0,
                        start: PathPoint { x: 0.0, y: 0.0 },
                        control1: PathPoint { x: 1.0, y: 1.0 },
                        control2: PathPoint { x: 2.0, y: 1.0 },
                        end: PathPoint { x: 3.0, y: 0.0 },
                        easing: Easing::Linear,
                    },
                    BezierSegment {
                        start_seconds: 1.0,
                        end_seconds: 2.0,
                        start: PathPoint { x: 5.0, y: 0.0 },
                        control1: PathPoint { x: 6.0, y: 1.0 },
                        control2: PathPoint { x: 7.0, y: 1.0 },
                        end: PathPoint { x: 8.0, y: 0.0 },
                        easing: Easing::Linear,
                    },
                ],
            });
        }
        assert_eq!(
            project.validate(),
            Err(ProjectError::DiscontinuousMotionPath)
        );
    }

    #[test]
    fn loads_and_validates_gradient_example_project() {
        let json = include_str!("../../../examples/first-render.json");
        let project: Project = serde_json::from_str(json).unwrap();
        assert_eq!(project.validate(), Ok(()));
        assert!(matches!(
            &project.composition.layers[0],
            Layer::Shape(shape) if shape.gradient.is_some()
        ));
        assert!(matches!(
            &project.composition.layers[1],
            Layer::Shape(shape)
                if shape.motion_path.is_some() && shape.blend_mode == BlendMode::Normal
        ));
        assert!(matches!(
            &project.composition.layers[1],
            Layer::Shape(shape) if shape.blur_radius == 2.0
        ));
        assert!(matches!(
            &project.composition.layers[0],
            Layer::Shape(shape) if shape.mask.is_some()
        ));
    }

    #[test]
    fn serializes_project_as_json() {
        let project = sample_project();
        let json = serde_json::to_string_pretty(&project).unwrap();
        let decoded: Project = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, project);
    }
}
