// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use crate::uddf::types::Waypoint;

#[derive(Debug, Clone)]
pub struct InterpolatedPoint {
    pub depth: f64,
    pub temperature: Option<f64>,
    pub divetime: f64,
}

pub fn interpolate(waypoints: &[Waypoint], dive_time: f64) -> InterpolatedPoint {
    if waypoints.is_empty() {
        return InterpolatedPoint {
            depth: 0.0,
            temperature: None,
            divetime: dive_time,
        };
    }

    if dive_time <= waypoints[0].divetime {
        return InterpolatedPoint {
            depth: waypoints[0].depth,
            temperature: waypoints[0].temperature,
            divetime: dive_time,
        };
    }

    let last = &waypoints[waypoints.len() - 1];
    if dive_time >= last.divetime {
        return InterpolatedPoint {
            depth: last.depth,
            temperature: last.temperature,
            divetime: dive_time,
        };
    }

    let idx = waypoints.partition_point(|w| w.divetime <= dive_time);

    let before = &waypoints[idx - 1];
    let after = &waypoints[idx];

    let t_range = after.divetime - before.divetime;
    let t = if t_range > 0.0 {
        (dive_time - before.divetime) / t_range
    } else {
        0.0
    };

    let depth = before.depth + t * (after.depth - before.depth);

    let temperature = match (before.temperature, after.temperature) {
        (Some(a), Some(b)) => Some(a + t * (b - a)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };

    InterpolatedPoint {
        depth,
        temperature,
        divetime: dive_time,
    }
}
