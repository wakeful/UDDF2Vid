// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use std::fmt;

use clap::ValueEnum;

#[derive(Clone, Copy, ValueEnum)]
pub enum Units {
    Metric,
    Imperial,
}

impl fmt::Display for Units {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Units::Metric => write!(f, "metric"),
            Units::Imperial => write!(f, "imperial"),
        }
    }
}

impl Units {
    pub fn depth(&self, meters: f64) -> f64 {
        match self {
            Units::Metric => meters,
            Units::Imperial => meters * 3.28084,
        }
    }

    pub fn temperature(&self, kelvin: f64) -> f64 {
        let celsius = kelvin - 273.15;
        match self {
            Units::Metric => celsius,
            Units::Imperial => celsius * 9.0 / 5.0 + 32.0,
        }
    }

    pub fn depth_label(&self) -> &'static str {
        match self {
            Units::Metric => "m",
            Units::Imperial => "ft",
        }
    }

    pub fn temp_label(&self) -> &'static str {
        match self {
            Units::Metric => "°C",
            Units::Imperial => "°F",
        }
    }
}

pub struct DiveTime(pub u64);

impl fmt::Display for DiveTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{:02}", self.0 / 60, self.0 % 60)
    }
}
