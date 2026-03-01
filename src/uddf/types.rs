// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

#[derive(Debug, Clone)]
pub struct Waypoint {
    pub depth: f64,
    pub divetime: f64,
    pub temperature: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct DiveMetadata {
    pub datetime: Option<String>,
    pub dive_number: Option<u32>,
    pub greatest_depth: Option<f64>,
    pub dive_duration: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct DiveProfile {
    pub metadata: DiveMetadata,
    pub waypoints: Vec<Waypoint>,
    pub max_depth: f64,
    pub total_duration: f64,
}
