use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::error::{AppError, AppResult};
use crate::platform::process::ResourceLimits;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Renderer {
    D3d11,
    Vulkan,
    OpenGl,
}

/// A named bundle of temporary client tweaks, applied per launched process.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PerformanceProfile {
    pub id: String,
    pub name: String,
    /// Frame-rate target. Above 60 unlocks; below 60 throttles background clients.
    pub fps_cap: Option<u32>,
    /// Forced graphics quality level, 1–21.
    pub graphics_quality: Option<u8>,
    pub renderer: Option<Renderer>,
    /// Extra FastFlags merged last. Roblox ignores flags outside its allow-list.
    pub fflags: Map<String, Value>,
    pub limits: ResourceLimits,
}

const FLAG_PREFIXES: &[&str] = &[
    "FFlag", "DFFlag", "SFFlag", "FInt", "DFInt", "FString", "DFString", "FLog", "DFLog",
];

impl PerformanceProfile {
    pub fn validate(&self) -> AppResult<()> {
        if self.name.trim().is_empty() {
            return Err(AppError::Invalid("Profile name cannot be empty".into()));
        }
        if let Some(fps) = self.fps_cap {
            if !(1..=1000).contains(&fps) {
                return Err(AppError::Invalid("FPS cap must be between 1 and 1000".into()));
            }
        }
        if let Some(q) = self.graphics_quality {
            if !(1..=21).contains(&q) {
                return Err(AppError::Invalid("Graphics quality must be between 1 and 21".into()));
            }
        }
        if let Some(p) = self.limits.cpu_rate_percent {
            if !(1..=100).contains(&p) {
                return Err(AppError::Invalid("CPU cap must be between 1 and 100%".into()));
            }
        }
        for (key, value) in &self.fflags {
            if !FLAG_PREFIXES.iter().any(|p| key.starts_with(p)) || key.len() > 128 {
                return Err(AppError::Invalid(format!("'{key}' is not a FastFlag name")));
            }
            if value.is_object() || value.is_array() || value.is_null() {
                return Err(AppError::Invalid(format!("'{key}' must be a string, number or boolean")));
            }
        }
        Ok(())
    }

    /// The full FastFlag set this profile writes into `ClientAppSettings.json`.
    pub fn fast_flags(&self) -> Map<String, Value> {
        let mut flags = Map::new();
        if let Some(fps) = self.fps_cap {
            flags.insert("DFIntTaskSchedulerTargetFps".into(), fps.into());
        }
        if let Some(q) = self.graphics_quality {
            flags.insert("DFIntDebugFRMQualityLevelOverride".into(), q.into());
        }
        if let Some(r) = self.renderer {
            let key = match r {
                Renderer::D3d11 => "FFlagDebugGraphicsPreferD3D11",
                Renderer::Vulkan => "FFlagDebugGraphicsPreferVulkan",
                Renderer::OpenGl => "FFlagDebugGraphicsPreferOpenGL",
            };
            flags.insert(key.into(), true.into());
        }
        for (k, v) in &self.fflags {
            flags.insert(k.clone(), v.clone());
        }
        flags
    }
}
