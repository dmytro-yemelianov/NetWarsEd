//! Retained original mission projectile scanlines, independent of DOS assets.
#[path = "support/mission_trace.rs"]
#[allow(dead_code)]
mod mission_trace;
#[path = "../../netwars-spatial/tests/support/missile_wire.rs"]
#[allow(dead_code)]
mod wire;

use netwars_client::spatial::classic_projectile_spans;
use std::collections::BTreeMap;

fn normalized(mut spans: Vec<(i16, i16, i16)>) -> Vec<(i16, i16, i16)> {
    spans.sort_unstable_by_key(|&(left, right, y)| (y, left, right));
    let mut merged: Vec<(i16, i16, i16)> = Vec::new();
    for (left, right, y) in spans {
        if let Some(last) = merged.last_mut() {
            if last.2 == y && i32::from(left) <= i32::from(last.1) + 1 {
                last.1 = last.1.max(right);
                continue;
            }
        }
        merged.push((left, right, y));
    }
    merged
}

#[test]
fn controlled_mission_shots_and_impact_rasters_match_original() {
    let fixture = include_str!("fixtures/dos-mission-projectile-raster-v206.txt");
    let mut scenarios: BTreeMap<&str, BTreeMap<usize, Vec<i16>>> = BTreeMap::new();
    for line in fixture
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let (head, expected) = line.split_once('\t').unwrap();
        let mut fields = head.split_whitespace();
        let scenario = fields.next().unwrap();
        let tick = fields.next().unwrap().parse().unwrap();
        let values = expected
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        assert!(scenarios
            .entry(scenario)
            .or_default()
            .insert(tick, values)
            .is_none());
    }
    let mut checked = 0;
    let mut primitives = 0;
    for (scenario, samples) in scenarios {
        let mut scene = mission_trace::scene(scenario);
        for tick in 1..=*samples.keys().last().unwrap() {
            mission_trace::step(&mut scene, scenario, tick);
            let Some(expected) = samples.get(&tick) else {
                continue;
            };
            let faces = scene
                .trace_mission_queue()
                .into_iter()
                .filter(|face| face.kind <= 1 && (face.kind == 1 || face.color == 15));
            let mut records = Vec::new();
            let mut count = 0;
            for face in faces {
                count += 1;
                let (x, y) = face.points[0];
                let (outer, inner) = face.points[1];
                let spans = normalized(classic_projectile_spans(face.kind, x, y, outer, inner));
                records.extend([
                    face.kind,
                    i16::from(face.color),
                    x,
                    y,
                    outer,
                    inner,
                    spans.len() as i16,
                ]);
                for (left, right, y) in spans {
                    records.extend([left, right, y]);
                }
            }
            let mut actual = vec![count];
            actual.extend(records);
            assert_eq!(&actual, expected, "{scenario} tick {tick}");
            primitives += count as usize;
            checked += 1;
        }
    }
    assert!(checked >= 25 && primitives >= 50);
}
