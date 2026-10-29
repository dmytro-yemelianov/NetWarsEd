//! DOS 0239 polygon scan conversion for projected convex model faces.

fn slope(a: (i16, i16), b: (i16, i16)) -> i32 {
    netwars_spatial::polygon_edge_slope(a.0, a.1, b.0, b.1)
}

fn edge_at(start: (i16, i16), step: i32, y: i16) -> i32 {
    (i32::from(start.0) << 16).wrapping_add(step.wrapping_mul(i32::from(y.wrapping_sub(start.1))))
}

/// Inclusive logical VGA spans for a convex, ordered 3–5 vertex face.
#[doc(hidden)]
pub fn classic_polygon_spans(points: &[(i16, i16)]) -> Vec<(i16, i16, i16)> {
    if !(3..=5).contains(&points.len()) {
        return Vec::new();
    }
    let count = points.len();
    let next = |index: usize| (index + 1) % count;
    let prev = |index: usize| (index + count - 1) % count;
    let mut min = 0;
    let mut max = 0;
    for i in 1..count {
        if points[i].1 < points[min].1 {
            min = i;
        }
        if points[i].1 > points[max].1 {
            max = i;
        }
    }
    if points[min].1 == points[max].1 || points[max].1 < -175 || points[min].1 > 174 {
        return Vec::new();
    }
    let mut forward = min;
    let mut backward = min;
    let mut x_forward = 0i32;
    let mut x_backward = 0i32;
    let mut step_forward = 0i32;
    let mut step_backward = 0i32;
    let first_y = points[min].1.max(-175);
    if points[min].1 < -175 {
        while points[forward].1 < -175 {
            forward = next(forward);
        }
        let start = prev(forward);
        step_forward = slope(points[start], points[forward]);
        x_forward = edge_at(points[start], step_forward, first_y);
        while points[backward].1 < -175 {
            backward = prev(backward);
        }
        let start = next(backward);
        step_backward = slope(points[start], points[backward]);
        x_backward = edge_at(points[start], step_backward, first_y);
    }
    let last_y = points[max].1.min(174);
    let mut spans = Vec::new();
    for y in first_y..=last_y {
        if points[forward].1 == y {
            let mut start;
            loop {
                start = forward;
                forward = next(forward);
                if points[start].1 != points[forward].1 {
                    break;
                }
            }
            step_forward = slope(points[start], points[forward]);
            x_forward = i32::from(points[start].0) << 16;
        }
        if points[backward].1 == y {
            let mut start;
            loop {
                start = backward;
                backward = prev(backward);
                if points[start].1 != points[backward].1 {
                    break;
                }
            }
            step_backward = slope(points[start], points[backward]);
            x_backward = i32::from(points[start].0) << 16;
        }
        let a = (x_forward >> 16) as i16;
        let b = (x_backward >> 16) as i16;
        let left = a.min(b);
        let right = a.max(b);
        if left <= 319 && right >= -320 {
            spans.push((left.max(-320), right.min(319), y));
        }
        x_forward = x_forward.wrapping_add(step_forward);
        x_backward = x_backward.wrapping_add(step_backward);
    }
    spans
}
