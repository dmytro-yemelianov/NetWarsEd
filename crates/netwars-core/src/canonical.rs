//! Canonical text representation of game state.
//!
//! Emits one key=value line per field, ships then projectiles then scalars,
//! in index order. A hash is only an indicator; canonical diffs are field-level.

use netwars_kernel::types::*;

/// Render the complete GameState into a canonical, field-per-line string.
pub fn record(state: &GameState) -> String {
    let mut out = String::with_capacity(32768);

    for i in 0..MAX_SHIPS {
        let sh = &state.ships[i];
        out.push_str(&format!("ship.{}.alive={}\n", i, sh.alive));
        out.push_str(&format!("ship.{}.generation={}\n", i, sh.generation));
        out.push_str(&format!("ship.{}.pos.x={}\n", i, sh.pos.x));
        out.push_str(&format!("ship.{}.pos.y={}\n", i, sh.pos.y));
        out.push_str(&format!("ship.{}.vel.x={}\n", i, sh.vel.x));
        out.push_str(&format!("ship.{}.vel.y={}\n", i, sh.vel.y));
        out.push_str(&format!("ship.{}.heading={}\n", i, sh.heading));
        out.push_str(&format!("ship.{}.cooldown={}\n", i, sh.cooldown));
        out.push_str(&format!("ship.{}.hp={}\n", i, sh.hp));
        out.push_str(&format!("ship.{}.score={}\n", i, sh.score));
    }

    for i in 0..MAX_PROJECTILES {
        let p = &state.projectiles[i];
        out.push_str(&format!("projectile.{}.alive={}\n", i, p.alive));
        out.push_str(&format!("projectile.{}.generation={}\n", i, p.generation));
        out.push_str(&format!("projectile.{}.pos.x={}\n", i, p.pos.x));
        out.push_str(&format!("projectile.{}.pos.y={}\n", i, p.pos.y));
        out.push_str(&format!("projectile.{}.vel.x={}\n", i, p.vel.x));
        out.push_str(&format!("projectile.{}.vel.y={}\n", i, p.vel.y));
        out.push_str(&format!("projectile.{}.ttl={}\n", i, p.ttl));
        out.push_str(&format!("projectile.{}.owner.index={}\n", i, p.owner.index));
        out.push_str(&format!(
            "projectile.{}.owner.generation={}\n",
            i, p.owner.generation
        ));
    }

    out.push_str(&format!("tick={}\n", state.tick));
    out.push_str(&format!("rng={}\n", state.rng));

    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldDiff {
    pub field: String,
    pub left: String,
    pub right: String,
}

/// Compare two canonical records line by line, returning all differing fields.
pub fn diff(a: &str, b: &str) -> Vec<FieldDiff> {
    let mut diffs = Vec::new();
    let lines_a: Vec<&str> = a.lines().collect();
    let lines_b: Vec<&str> = b.lines().collect();

    let max_len = lines_a.len().max(lines_b.len());
    for i in 0..max_len {
        let la = lines_a.get(i).copied().unwrap_or("");
        let lb = lines_b.get(i).copied().unwrap_or("");

        let (k_a, v_a) = parse_line(la);
        let (k_b, v_b) = parse_line(lb);

        if k_a == k_b {
            if v_a != v_b {
                diffs.push(FieldDiff {
                    field: k_a.to_string(),
                    left: v_a.to_string(),
                    right: v_b.to_string(),
                });
            }
        } else {
            diffs.push(FieldDiff {
                field: if !k_a.is_empty() {
                    k_a.to_string()
                } else {
                    k_b.to_string()
                },
                left: v_a.to_string(),
                right: v_b.to_string(),
            });
        }
    }

    diffs
}

fn parse_line(line: &str) -> (&str, &str) {
    match line.split_once('=') {
        Some((k, v)) => (k.trim(), v.trim()),
        None => (line.trim(), ""),
    }
}
