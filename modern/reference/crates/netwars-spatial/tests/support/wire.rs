use netwars_spatial::{Axis3, Basis, Flight, Input, Output, Vec3};

pub fn state_words(s: &Flight) -> Vec<i64> {
    let mut words = vec![s.pos.x, s.pos.y, s.pos.z, s.vel.x, s.vel.y, s.vel.z];
    for a in [s.basis.forward, s.basis.right, s.basis.up] {
        words.extend([i64::from(a.x), i64::from(a.y), i64::from(a.z)]);
    }
    words.extend([
        i64::from(s.pitch_rate),
        i64::from(s.yaw_rate),
        i64::from(s.throttle),
        i64::from(s.fire_gate),
    ]);
    words
}
pub fn request(s: &Flight, i: Input) -> String {
    let mut words = state_words(s);
    words.extend(
        [
            i.pitch_up,
            i.pitch_down,
            i.yaw_left,
            i.yaw_right,
            i.accelerate,
            i.decelerate,
            i.fire,
        ]
        .map(i64::from),
    );
    format!("flight {}", join(&words))
}
pub fn response(o: Output) -> String {
    let mut words = state_words(&o.state);
    words.push(i64::from(o.shot.is_some()));
    let shot = o.shot.unwrap_or_default();
    words.extend([
        shot.pos.x, shot.pos.y, shot.pos.z, shot.vel.x, shot.vel.y, shot.vel.z,
    ]);
    join(&words)
}
fn join(words: &[i64]) -> String {
    words
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}
#[allow(dead_code)]
pub fn parse(line: &str) -> Result<(Flight, Input), String> {
    let mut tokens = line.split_whitespace();
    if tokens.next() != Some("flight") {
        return Err("expected flight".into());
    }
    let w: Vec<i64> = tokens
        .map(|s| s.parse::<i64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if w.len() != 26 {
        return Err("expected 19 state words + 7 flags".into());
    }
    let axis = |k: usize| -> Result<Axis3, String> {
        let narrow = |i: usize| i16::try_from(w[i]).map_err(|e| e.to_string());
        Ok(Axis3 {
            x: narrow(k)?,
            y: narrow(k + 1)?,
            z: narrow(k + 2)?,
        })
    };
    if w[19..].iter().any(|v| ![0, 1].contains(v)) {
        return Err("flags must be boolean".into());
    }
    let s = Flight {
        pos: Vec3 {
            x: w[0],
            y: w[1],
            z: w[2],
        },
        vel: Vec3 {
            x: w[3],
            y: w[4],
            z: w[5],
        },
        basis: Basis {
            forward: axis(6)?,
            right: axis(9)?,
            up: axis(12)?,
        },
        pitch_rate: i16::try_from(w[15]).map_err(|e| e.to_string())?,
        yaw_rate: i16::try_from(w[16]).map_err(|e| e.to_string())?,
        throttle: i32::try_from(w[17]).map_err(|e| e.to_string())?,
        fire_gate: i16::try_from(w[18]).map_err(|e| e.to_string())?,
    };
    Ok((
        s,
        Input {
            pitch_up: w[19] != 0,
            pitch_down: w[20] != 0,
            yaw_left: w[21] != 0,
            yaw_right: w[22] != 0,
            accelerate: w[23] != 0,
            decelerate: w[24] != 0,
            fire: w[25] != 0,
        },
    ))
}
