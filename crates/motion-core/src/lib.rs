//! Motion Engine's provider-independent scene and animation foundation.
//!
//! This crate currently defines and validates project data. Rendering,
//! compositing, effects, and GPU execution will be added in later milestones.

use serde::{Deserialize, Serialize};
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
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TextLayer {
    pub id: String,
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub font_size: f64,
    pub start_seconds: f64,
    pub end_seconds: f64,
}

#[derive(Debug, Error, PartialEq)]
pub enum ProjectError {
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
    #[error("text layer font_size must be greater than zero")]
    InvalidFontSize,
}

impl Project {
    pub fn validate(&self) -> Result<(), ProjectError> {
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

        for layer in &comp.layers {
            match layer {
                Layer::Text(text) => {
                    if text.id.trim().is_empty() {
                        return Err(ProjectError::EmptyLayerId);
                    }
                    if !text.font_size.is_finite() || text.font_size <= 0.0 {
                        return Err(ProjectError::InvalidFontSize);
                    }
                    if !text.start_seconds.is_finite()
                        || !text.end_seconds.is_finite()
                        || text.start_seconds < 0.0
                        || text.end_seconds <= text.start_seconds
                        || text.end_seconds > comp.duration_seconds
                    {
                        return Err(ProjectError::InvalidLayerTiming);
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_project() -> Project {
        Project {
            schema_version: "0.1".into(),
            name: "First Motion".into(),
            composition: Composition {
                width: 1920,
                height: 1080,
                fps: 30.0,
                duration_seconds: 5.0,
                layers: vec![Layer::Text(TextLayer {
                    id: "title-1".into(),
                    text: "Hello Motion Engine".into(),
                    x: 960.0,
                    y: 540.0,
                    font_size: 72.0,
                    start_seconds: 0.0,
                    end_seconds: 5.0,
                })],
            },
        }
    }

    #[test]
    fn accepts_a_valid_project() {
        assert_eq!(sample_project().validate(), Ok(()));
    }

    #[test]
    fn rejects_zero_width() {
        let mut project = sample_project();
        project.composition.width = 0;
        assert_eq!(project.validate(), Err(ProjectError::InvalidDimensions));
    }
}
