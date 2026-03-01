// Copyright 2026 variHQ OÜ
// SPDX-License-Identifier: BSD-3-Clause

use anyhow::{Context, Result, bail};
use quick_xml::Reader;
use quick_xml::escape::unescape;
use quick_xml::events::Event;
use std::fs;
use std::path::Path;

use super::types::{DiveMetadata, DiveProfile, Waypoint};

pub fn parse_uddf(path: &Path, dive_index: usize) -> Result<DiveProfile> {
    let xml = fs::read_to_string(path)
        .with_context(|| format!("Failed to read file: {}", path.display()))?;

    let xml = strip_namespace(&xml);
    let mut dives = parse_dives(&xml)?;

    if dive_index >= dives.len() {
        bail!(
            "Dive index {} out of range, file contains {} dive(s)",
            dive_index,
            dives.len()
        );
    }

    Ok(dives.swap_remove(dive_index))
}

/// Iteratively strip all xmlns="..." attributes from XML.
fn strip_namespace(xml: &str) -> String {
    let mut result = xml.to_string();
    while let Some(start) = result.find("xmlns=") {
        let after = &result[start + 6..];
        let Some(quote) = after.bytes().next() else {
            break;
        };
        if quote != b'"' && quote != b'\'' {
            break;
        }
        let Some(end) = after[1..].find(quote as char) else {
            break;
        };
        let remove_start = if start > 0 && result.as_bytes()[start - 1] == b' ' {
            start - 1
        } else {
            start
        };
        let remove_end = start + 6 + 1 + end + 1;
        result.replace_range(remove_start..remove_end, "");
    }
    result
}

enum ParseContext {
    Root,
    Dive,
    InfoBefore,
    InfoAfter,
    Samples,
    Waypoint,
}

fn parse_dives(xml: &str) -> Result<Vec<DiveProfile>> {
    let mut reader = Reader::from_str(xml);
    let mut dives = Vec::new();

    let mut ctx = ParseContext::Root;
    let mut current_tag: Vec<u8> = Vec::new();
    let mut waypoints: Vec<Waypoint> = Vec::new();
    let mut metadata = DiveMetadata::default();

    let mut wp_depth: Option<f64> = None;
    let mut wp_divetime: Option<f64> = None;
    let mut wp_temperature: Option<f64> = None;

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let name = e.name();
                let tag = name.as_ref();
                current_tag.clear();
                current_tag.extend_from_slice(tag);

                match tag {
                    b"dive" => {
                        ctx = ParseContext::Dive;
                        waypoints.clear();
                        metadata = DiveMetadata::default();
                    }
                    b"informationbeforedive" => ctx = ParseContext::InfoBefore,
                    b"informationafterdive" => ctx = ParseContext::InfoAfter,
                    b"samples" => ctx = ParseContext::Samples,
                    b"waypoint" if matches!(ctx, ParseContext::Samples) => {
                        ctx = ParseContext::Waypoint;
                        wp_depth = None;
                        wp_divetime = None;
                        wp_temperature = None;
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => match e.name().as_ref() {
                b"dive" => {
                    ctx = ParseContext::Root;
                    let max_depth = waypoints.iter().map(|w| w.depth).fold(0.0_f64, f64::max);
                    let total_duration = waypoints.last().map(|w| w.divetime).unwrap_or(0.0);

                    let mut final_waypoints = std::mem::take(&mut waypoints);
                    if let Some(first) = final_waypoints.first()
                        && first.depth > 0.0
                        && first.divetime > 0.0
                    {
                        final_waypoints.insert(
                            0,
                            Waypoint {
                                depth: 0.0,
                                divetime: 0.0,
                                temperature: first.temperature,
                            },
                        );
                    }

                    dives.push(DiveProfile {
                        metadata: std::mem::take(&mut metadata),
                        waypoints: final_waypoints,
                        max_depth,
                        total_duration,
                    });
                }
                b"informationbeforedive" => ctx = ParseContext::Dive,
                b"informationafterdive" => ctx = ParseContext::Dive,
                b"samples" => ctx = ParseContext::Dive,
                b"waypoint" if matches!(ctx, ParseContext::Waypoint) => {
                    ctx = ParseContext::Samples;
                    if let (Some(depth), Some(divetime)) = (wp_depth, wp_divetime) {
                        waypoints.push(Waypoint {
                            depth,
                            divetime,
                            temperature: wp_temperature,
                        });
                    }
                }
                _ => {}
            },
            Ok(Event::Text(e)) => {
                if matches!(ctx, ParseContext::Root) {
                    continue;
                }
                let decoded = e.decode().context("failed to decode XML text")?;
                let text = unescape(&decoded).context("failed to decode XML entity")?;
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }

                match ctx {
                    ParseContext::Waypoint => match current_tag.as_slice() {
                        b"depth" => wp_depth = text.parse().ok(),
                        b"divetime" => wp_divetime = text.parse().ok(),
                        b"temperature" => wp_temperature = text.parse().ok(),
                        _ => {}
                    },
                    ParseContext::InfoBefore => match current_tag.as_slice() {
                        b"datetime" => metadata.datetime = Some(text.to_string()),
                        b"divenumber" => metadata.dive_number = text.parse().ok(),
                        _ => {}
                    },
                    ParseContext::InfoAfter => match current_tag.as_slice() {
                        b"greatestdepth" => metadata.greatest_depth = text.parse().ok(),
                        b"diveduration" => metadata.dive_duration = text.parse().ok(),
                        _ => {}
                    },
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => bail!("XML parse error: {}", e),
            _ => {}
        }
    }

    Ok(dives)
}
