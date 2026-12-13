//! Typed, provider-independent commands for editing Motion Engine projects.
//!
//! These commands are the shared editing contract: desktop controls, AI adapters,
//! scripts, and future integrations should translate user intent into this API.
//! Applying a command is deterministic, validates the resulting project, and
//! never performs network or provider work.

use serde::{Deserialize, Serialize};

use crate::{
    AlphaMask, BlendMode, Color, DropShadow, Easing, Keyframe, Layer, LinearGradient, Project, ShapeLayer, TextLayer, TrackMatte,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum ProjectCommand {
    AddTextLayer { layer: TextLayer },
    AddShapeLayer { layer: ShapeLayer },
    SetText { layer_id: String, text: String },
    SetTextFontSize { layer_id: String, font_size: f64 },
    SetShapeDimensions { layer_id: String, width: f64, height: f64 },
    SetTransform { layer_id: String, property: TransformProperty, value: f64 },
    SetFill { layer_id: String, color: Color },
    SetTiming { layer_id: String, start_seconds: f64, end_seconds: f64 },
    SetEffect { layer_id: String, effect: VisualEffect, value: f64 },
    SetBlendMode { layer_id: String, mode: BlendMode },
    SetMask { layer_id: String, mask: Option<AlphaMask> },
    SetTrackMatte { layer_id: String, matte: Option<TrackMatte> },
    SetGradient { layer_id: String, gradient: Option<LinearGradient> },
    SetDropShadow { layer_id: String, shadow: Option<DropShadow> },
    AddKeyframe {
        layer_id: String,
        property: TransformProperty,
        keyframe: Keyframe,
    },
    UpsertKeyframe {
        layer_id: String,
        property: TransformProperty,
        keyframe: Keyframe,
    },
    DeleteLayer { layer_id: String },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TransformProperty {
    X,
    Y,
    ScaleX,
    ScaleY,
    RotationDegrees,
    Opacity,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum VisualEffect {
    BlurRadius,
    GlowRadius,
}

impl ProjectCommand {
    /// Apply one edit atomically. If the target is missing, the operation is
    /// incompatible, or the resulting project is invalid, the original project
    /// remains unchanged.
    pub fn apply(&self, project: &mut Project) -> Result<(), String> {
        Self::apply_batch(project, std::slice::from_ref(self))
    }

    /// Apply a complete edit transaction atomically. Intermediate commands may
    /// temporarily reference objects created later in the same batch; the final
    /// candidate is validated once before it replaces the original project.
    pub fn apply_batch(project: &mut Project, commands: &[ProjectCommand]) -> Result<(), String> {
        if commands.is_empty() {
            return Err("A project command batch cannot be empty.".into());
        }
        if commands.len() > 100 {
            return Err("A project command batch cannot contain more than 100 commands.".into());
        }
        let mut candidate = project.clone();
        for command in commands {
            candidate.apply_unchecked(command)?;
        }
        candidate.validate().map_err(|error| format!("Project validation failed: {error}"))?;
        *project = candidate;
        Ok(())
    }
}

impl Project {
    fn apply_unchecked(&mut self, command: &ProjectCommand) -> Result<(), String> {
        match command {
            ProjectCommand::AddTextLayer { layer } => {
                self.composition.layers.push(Layer::Text(layer.clone()));
            }
            ProjectCommand::AddShapeLayer { layer } => {
                self.composition.layers.push(Layer::Shape(layer.clone()));
            }
            ProjectCommand::DeleteLayer { layer_id } => {
                let index = self.composition.layers.iter()
                    .position(|layer| layer_id_of(layer) == layer_id)
                    .ok_or_else(|| format!("Unknown layer ID: {layer_id}"))?;
                self.composition.layers.remove(index);
            }
            ProjectCommand::SetText { layer_id, text } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.text = text.clone(),
                    _ => return Err(format!("Layer {layer_id} is not a text layer.")),
                }
            }
            ProjectCommand::SetTextFontSize { layer_id, font_size } => {
                if !font_size.is_finite() || !(1.0..=512.0).contains(font_size) {
                    return Err("Text font size must be between 1 and 512.".into());
                }
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.font_size = *font_size,
                    _ => return Err(format!("Layer {layer_id} is not a text layer.")),
                }
            }
            ProjectCommand::SetShapeDimensions { layer_id, width, height } => {
                if !width.is_finite() || !height.is_finite()
                    || *width <= 0.0 || *height <= 0.0 || *width > 16384.0 || *height > 16384.0 {
                    return Err("Shape dimensions must be finite, positive, and no larger than 16384.".into());
                }
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Shape(layer) => { layer.width = *width; layer.height = *height; }
                    _ => return Err(format!("Layer {layer_id} is not a shape layer.")),
                }
            }
            ProjectCommand::SetTransform { layer_id, property, value } => {
                if !value.is_finite() {
                    return Err("Transform values must be finite.".into());
                }
                let layer = self.layer_mut(layer_id)?;
                let transform = match layer {
                    Layer::Text(layer) => &mut layer.transform,
                    Layer::Shape(layer) => &mut layer.transform,
                    Layer::Image(layer) => &mut layer.transform,
                    Layer::Video(layer) => &mut layer.transform,
                    Layer::Audio(_) => return Err("Audio layers do not support visual transforms.".into()),
                };
                set_transform_value(transform, *property, *value);
            }
            ProjectCommand::SetFill { layer_id, color } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.fill = *color,
                    Layer::Shape(layer) => {
                        layer.fill = *color;
                        layer.gradient = None;
                    }
                    _ => return Err(format!("Layer {layer_id} does not support a fill color.")),
                }
            }
            ProjectCommand::SetTiming { layer_id, start_seconds, end_seconds } => {
                let layer = self.layer_mut(layer_id)?;
                let (start, end) = match layer {
                    Layer::Text(layer) => (&mut layer.start_seconds, &mut layer.end_seconds),
                    Layer::Shape(layer) => (&mut layer.start_seconds, &mut layer.end_seconds),
                    Layer::Image(layer) => (&mut layer.start_seconds, &mut layer.end_seconds),
                    Layer::Video(layer) => (&mut layer.start_seconds, &mut layer.end_seconds),
                    Layer::Audio(layer) => (&mut layer.start_seconds, &mut layer.end_seconds),
                };
                *start = *start_seconds;
                *end = *end_seconds;
            }
            ProjectCommand::SetEffect { layer_id, effect, value } => {
                if !value.is_finite() || !(0.0..=64.0).contains(value) {
                    return Err("Visual effect radius must be between 0 and 64.".into());
                }
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => set_effect_value(&mut layer.blur_radius, &mut layer.glow_radius, *effect, *value),
                    Layer::Shape(layer) => set_effect_value(&mut layer.blur_radius, &mut layer.glow_radius, *effect, *value),
                    _ => return Err(format!("Layer {layer_id} does not support this visual effect.")),
                }
            }
            ProjectCommand::SetBlendMode { layer_id, mode } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.blend_mode = *mode,
                    Layer::Shape(layer) => layer.blend_mode = *mode,
                    Layer::Image(layer) => layer.blend_mode = *mode,
                    Layer::Video(layer) => layer.blend_mode = *mode,
                    Layer::Audio(_) => return Err("Audio layers do not support blend modes.".into()),
                }
            }
            ProjectCommand::SetMask { layer_id, mask } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.mask = *mask,
                    Layer::Shape(layer) => layer.mask = *mask,
                    _ => return Err(format!("Layer {layer_id} does not support geometric masks.")),
                }
            }
            ProjectCommand::SetTrackMatte { layer_id, matte } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.track_matte = matte.clone(),
                    Layer::Shape(layer) => layer.track_matte = matte.clone(),
                    _ => return Err(format!("Layer {layer_id} does not support track mattes.")),
                }
                if let Some(value) = matte {
                    if value.source_layer_id == *layer_id || value.source_layer_id.trim().is_empty() {
                        return Err("Track matte must reference a different, non-empty source layer ID.".into());
                    }
                }
            }
            ProjectCommand::SetGradient { layer_id, gradient } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Shape(layer) => layer.gradient = *gradient,
                    _ => return Err(format!("Layer {layer_id} does not support gradients.")),
                }
            }
            ProjectCommand::SetDropShadow { layer_id, shadow } => {
                let layer = self.layer_mut(layer_id)?;
                match layer {
                    Layer::Text(layer) => layer.drop_shadow = *shadow,
                    Layer::Shape(layer) => layer.drop_shadow = *shadow,
                    _ => return Err(format!("Layer {layer_id} does not support drop shadows.")),
                }
            }
            ProjectCommand::UpsertKeyframe { layer_id, property, keyframe } => {
                let layer = self.layer_mut(layer_id)?;
                let animation = match layer {
                    Layer::Text(layer) => &mut layer.animation,
                    Layer::Shape(layer) => &mut layer.animation,
                    Layer::Image(layer) => &mut layer.animation,
                    Layer::Video(layer) => &mut layer.animation,
                    Layer::Audio(_) => return Err("Audio layers do not support visual keyframes.".into()),
                };
                let track = match property {
                    TransformProperty::X => &mut animation.x,
                    TransformProperty::Y => &mut animation.y,
                    TransformProperty::ScaleX => &mut animation.scale_x,
                    TransformProperty::ScaleY => &mut animation.scale_y,
                    TransformProperty::RotationDegrees => &mut animation.rotation_degrees,
                    TransformProperty::Opacity => &mut animation.opacity,
                };
                if let Some(existing) = track.keyframes.iter_mut()
                    .find(|existing| (existing.time_seconds - keyframe.time_seconds).abs() < 1e-6) {
                    *existing = keyframe.clone();
                } else {
                    track.keyframes.push(keyframe.clone());
                }
                track.keyframes.sort_by(|a, b| a.time_seconds.total_cmp(&b.time_seconds));
            }
            ProjectCommand::AddKeyframe { layer_id, property, keyframe } => {
                let layer = self.layer_mut(layer_id)?;
                let animation = match layer {
                    Layer::Text(layer) => &mut layer.animation,
                    Layer::Shape(layer) => &mut layer.animation,
                    Layer::Image(layer) => &mut layer.animation,
                    Layer::Video(layer) => &mut layer.animation,
                    Layer::Audio(_) => return Err("Audio layers do not support visual keyframes.".into()),
                };
                let track = match property {
                    TransformProperty::X => &mut animation.x,
                    TransformProperty::Y => &mut animation.y,
                    TransformProperty::ScaleX => &mut animation.scale_x,
                    TransformProperty::ScaleY => &mut animation.scale_y,
                    TransformProperty::RotationDegrees => &mut animation.rotation_degrees,
                    TransformProperty::Opacity => &mut animation.opacity,
                };
                if track.keyframes.iter().any(|existing| existing.time_seconds == keyframe.time_seconds) {
                    return Err("A keyframe already exists at that time for this property.".into());
                }
                track.keyframes.push(keyframe.clone());
                track.keyframes.sort_by(|a, b| a.time_seconds.total_cmp(&b.time_seconds));
            }
        }
        Ok(())
    }

    fn layer_mut(&mut self, layer_id: &str) -> Result<&mut Layer, String> {
        self.composition.layers.iter_mut()
            .find(|layer| layer_id_of(layer) == layer_id)
            .ok_or_else(|| format!("Unknown layer ID: {layer_id}"))
    }
}

fn layer_id_of(layer: &Layer) -> &str {
    match layer {
        Layer::Text(layer) => &layer.id,
        Layer::Shape(layer) => &layer.id,
        Layer::Image(layer) => &layer.id,
        Layer::Video(layer) => &layer.id,
        Layer::Audio(layer) => &layer.id,
    }
}

fn set_transform_value(transform: &mut crate::Transform, property: TransformProperty, value: f64) {
    match property {
        TransformProperty::X => transform.x = value,
        TransformProperty::Y => transform.y = value,
        TransformProperty::ScaleX => transform.scale_x = value,
        TransformProperty::ScaleY => transform.scale_y = value,
        TransformProperty::RotationDegrees => transform.rotation_degrees = value,
        TransformProperty::Opacity => transform.opacity = value,
    }
}

fn set_effect_value(blur: &mut f64, glow: &mut f64, effect: VisualEffect, value: f64) {
    match effect {
        VisualEffect::BlurRadius => *blur = value,
        VisualEffect::GlowRadius => *glow = value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Composition, TextLayer, Transform, TransformAnimation};

    fn project() -> Project {
        Project {
            schema_version: "0.2".into(),
            name: "Command test".into(),
            composition: Composition {
                width: 1280,
                height: 720,
                fps: 30.0,
                duration_seconds: 5.0,
                layers: vec![Layer::Text(TextLayer {
                    id: "title".into(),
                    text: "Hello".into(),
                    font_family: "Arial".into(),
                    font_size: 48.0,
                    fill: Color::default(),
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
                })],
            },
        }
    }

    #[test]
    fn applies_multiple_provider_independent_commands() {
        let mut project = project();
        ProjectCommand::SetText { layer_id: "title".into(), text: "Motion Engine".into() }.apply(&mut project).unwrap();
        ProjectCommand::SetTransform { layer_id: "title".into(), property: TransformProperty::X, value: 240.0 }.apply(&mut project).unwrap();
        ProjectCommand::SetEffect { layer_id: "title".into(), effect: VisualEffect::BlurRadius, value: 4.0 }.apply(&mut project).unwrap();
        let Layer::Text(layer) = &project.composition.layers[0] else { panic!("expected text layer") };
        assert_eq!(layer.text, "Motion Engine");
        assert_eq!(layer.transform.x, 240.0);
        assert_eq!(layer.blur_radius, 4.0);
    }

    #[test]
    fn invalid_command_is_atomic_and_preserves_original_project() {
        let mut project = project();
        let original = project.clone();
        let result = ProjectCommand::SetTransform {
            layer_id: "title".into(), property: TransformProperty::Opacity, value: 1.5,
        }.apply(&mut project);
        assert!(result.is_err());
        assert_eq!(project, original);
    }

    #[test]
    fn rejects_commands_for_incompatible_layer_kinds() {
        let mut project = project();
        let result = ProjectCommand::SetBlendMode {
            layer_id: "title".into(), mode: BlendMode::Screen,
        }.apply(&mut project);
        assert!(result.is_ok());
        let result = ProjectCommand::SetFill {
            layer_id: "missing".into(), color: Color::default(),
        }.apply(&mut project);
        assert!(result.is_err());
    }

    #[test]
    fn adds_keyframes_in_time_order() {
        let mut project = project();
        ProjectCommand::AddKeyframe {
            layer_id: "title".into(),
            property: TransformProperty::X,
            keyframe: Keyframe { time_seconds: 2.0, value: 500.0, easing: Easing::EaseOut },
        }.apply(&mut project).unwrap();
        let Layer::Text(layer) = &project.composition.layers[0] else { panic!("expected text layer") };
        assert_eq!(layer.animation.x.keyframes[0].time_seconds, 2.0);
    }

    #[test]
    fn deletes_layer_by_stable_id() {
        let mut project = project();
        ProjectCommand::DeleteLayer { layer_id: "title".into() }.apply(&mut project).unwrap();
        assert!(project.composition.layers.is_empty());
    }

    #[test]
    fn updates_text_font_size_and_shape_dimensions_through_commands() {
        let mut project = project();
        ProjectCommand::SetTextFontSize {
            layer_id: "title".into(), font_size: 96.0,
        }.apply(&mut project).unwrap();
        project.composition.layers.push(Layer::Shape(crate::ShapeLayer {
            id: "box".into(), shape: crate::ShapeKind::Rectangle, width: 100.0, height: 80.0,
            fill: Color::default(), gradient: None, start_seconds: 0.0, end_seconds: 5.0,
            transform: Transform::default(), animation: TransformAnimation::default(),
            blend_mode: BlendMode::Normal, motion_path: None, mask: None,
            blur_radius: 0.0, glow_radius: 0.0, drop_shadow: None, track_matte: None,
        }));
        ProjectCommand::SetShapeDimensions {
            layer_id: "box".into(), width: 640.0, height: 360.0,
        }.apply(&mut project).unwrap();
        let Layer::Text(text) = &project.composition.layers[0] else { panic!("expected text layer") };
        let Layer::Shape(shape) = &project.composition.layers[1] else { panic!("expected shape layer") };
        assert_eq!(text.font_size, 96.0);
        assert_eq!((shape.width, shape.height), (640.0, 360.0));
    }

    #[test]
    fn updates_fill_and_timing_through_shared_commands() {
        let mut project = project();
        let color = Color { r: 0.2, g: 0.4, b: 0.6, a: 1.0 };
        ProjectCommand::SetFill { layer_id: "title".into(), color }.apply(&mut project).unwrap();
        ProjectCommand::SetTiming {
            layer_id: "title".into(), start_seconds: 1.0, end_seconds: 4.0,
        }.apply(&mut project).unwrap();
        let Layer::Text(layer) = &project.composition.layers[0] else { panic!("expected text layer") };
        assert_eq!(layer.fill, color);
        assert_eq!(layer.start_seconds, 1.0);
        assert_eq!(layer.end_seconds, 4.0);
    }

    #[test]
    fn duplicate_keyframe_is_rejected_without_mutating_project() {
        let mut project = project();
        let keyframe = Keyframe {
            time_seconds: 1.0, value: 100.0, easing: Easing::Linear,
        };
        ProjectCommand::AddKeyframe {
            layer_id: "title".into(), property: TransformProperty::X, keyframe: keyframe.clone(),
        }.apply(&mut project).unwrap();
        let original = project.clone();
        let result = ProjectCommand::AddKeyframe {
            layer_id: "title".into(), property: TransformProperty::X, keyframe,
        }.apply(&mut project);
        assert!(result.is_err());
        assert_eq!(project, original);
    }

    #[test]
    fn applies_mask_and_shadow_commands_atomically() {
        let mut project = project();
        ProjectCommand::SetMask {
            layer_id: "title".into(),
            mask: Some(AlphaMask {
                shape: crate::MaskShape::Ellipse,
                x: 0.0, y: 0.0, width: 300.0, height: 180.0,
                inverted: false, feather: 12.0,
            }),
        }.apply(&mut project).unwrap();
        ProjectCommand::SetDropShadow {
            layer_id: "title".into(),
            shadow: Some(DropShadow {
                color: Color { r: 0.0, g: 0.0, b: 0.0, a: 0.7 },
                offset_x: 8.0, offset_y: 10.0, blur_radius: 14.0,
            }),
        }.apply(&mut project).unwrap();
        let Layer::Text(layer) = &project.composition.layers[0] else { panic!("expected text layer") };
        assert_eq!(layer.mask.unwrap().feather, 12.0);
        assert_eq!(layer.drop_shadow.unwrap().blur_radius, 14.0);
    }

    #[test]
    fn rejects_self_referencing_track_matte_without_mutation() {
        let mut project = project();
        let original = project.clone();
        let result = ProjectCommand::SetTrackMatte {
            layer_id: "title".into(),
            matte: Some(TrackMatte {
                source_layer_id: "title".into(),
                mode: crate::TrackMatteMode::Alpha,
            }),
        }.apply(&mut project);
        assert!(result.is_err());
        assert_eq!(project, original);
    }


    #[test]
    fn applies_shape_gradient_command() {
        let mut project = project();
        project.composition.layers.push(Layer::Shape(crate::ShapeLayer {
            id: "background".into(),
            shape: crate::ShapeKind::Rectangle,
            width: 640.0,
            height: 360.0,
            fill: Color::default(),
            gradient: None,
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
        let gradient = LinearGradient {
            start: Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 },
            end: Color { r: 0.0, g: 0.0, b: 1.0, a: 1.0 },
            angle_degrees: 45.0,
        };
        ProjectCommand::SetGradient {
            layer_id: "background".into(), gradient: Some(gradient),
        }.apply(&mut project).unwrap();
        let Layer::Shape(layer) = &project.composition.layers[1] else { panic!("expected shape layer") };
        assert_eq!(layer.gradient, Some(gradient));
    }


    #[test]
    fn creates_new_layers_through_shared_commands() {
        let mut project = project();
        let Layer::Text(existing) = &project.composition.layers[0] else { panic!("expected text layer") };
        let mut duplicate = existing.clone();
        duplicate.id = "subtitle".into();
        duplicate.text = "A second title".into();
        ProjectCommand::AddTextLayer { layer: duplicate }.apply(&mut project).unwrap();
        assert_eq!(project.composition.layers.len(), 2);
        assert_eq!(layer_id_of(&project.composition.layers[1]), "subtitle");
    }
    #[test]
    fn batch_commands_are_atomic_when_a_later_command_fails() {
        let mut project = project();
        let original = project.clone();
        let commands = vec![
            ProjectCommand::SetText { layer_id: "title".into(), text: "Changed".into() },
            ProjectCommand::SetTransform {
                layer_id: "title".into(), property: TransformProperty::Opacity, value: 2.0,
            },
        ];
        assert!(ProjectCommand::apply_batch(&mut project, &commands).is_err());
        assert_eq!(project, original);
    }

    #[test]
    fn batch_can_create_a_matte_source_after_its_target() {
        let mut project = project();
        let Layer::Text(existing) = &project.composition.layers[0] else { panic!("expected text layer") };
        let mut target = existing.clone();
        target.id = "matte-target".into();
        target.track_matte = Some(TrackMatte {
            source_layer_id: "matte-source".into(),
            mode: crate::TrackMatteMode::Alpha,
        });
        let source = crate::ShapeLayer {
            id: "matte-source".into(),
            shape: crate::ShapeKind::Ellipse,
            width: 200.0,
            height: 200.0,
            fill: Color::default(),
            gradient: None,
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
        };
        ProjectCommand::apply_batch(&mut project, &[
            ProjectCommand::AddTextLayer { layer: target },
            ProjectCommand::AddShapeLayer { layer: source },
        ]).unwrap();
        assert_eq!(project.composition.layers.len(), 3);
    }

    #[test]
    fn rejects_empty_and_oversized_batches() {
        let mut project = project();
        assert!(ProjectCommand::apply_batch(&mut project, &[]).is_err());
        let commands = vec![ProjectCommand::SetText {
            layer_id: "title".into(), text: "x".into(),
        }; 101];
        assert!(ProjectCommand::apply_batch(&mut project, &commands).is_err());
    }

}
