//! DOS 1641 clipping and 8a45 VGA line traversal.

fn intersect_x(x0: i16, y0: i16, x1: i16, y1: i16, x: i16) -> i16 {
    netwars_spatial::line_boundary_intersection(x0, y0, x1, y1, x)
}

fn intersect_y(x0: i16, y0: i16, x1: i16, y1: i16, y: i16) -> i16 {
    netwars_spatial::line_boundary_intersection(y0, x0, y1, x1, y)
}

/// Logical pixels written by the original clipped line routine, in draw order.
#[doc(hidden)]
pub fn classic_line_pixels(mut x0: i16, mut y0: i16, mut x1: i16, mut y1: i16) -> Vec<(i16, i16)> {
    if y1 < y0 {
        std::mem::swap(&mut x0, &mut x1);
        std::mem::swap(&mut y0, &mut y1);
    }
    if x0.max(x1) < -320 || x0.min(x1) > 319 {
        return Vec::new();
    }
    if y0 < -175 {
        x0 = intersect_y(x0, y0, x1, y1, -175);
        y0 = -175;
    }
    if y1 > 174 {
        x1 = intersect_y(x0, y0, x1, y1, 174);
        y1 = 174;
    }
    if x1 < x0 {
        if x0 > 319 {
            y0 = intersect_x(x0, y0, x1, y1, 319);
            x0 = 319;
        }
        if x1 < -320 {
            y1 = intersect_x(x0, y0, x1, y1, -320);
            x1 = -320;
        }
    } else {
        if x1 > 319 {
            y1 = intersect_x(x0, y0, x1, y1, 319);
            x1 = 319;
        }
        if x0 < -320 {
            y0 = intersect_x(x0, y0, x1, y1, -320);
            x0 = -320;
        }
    }
    if !(-175..=174).contains(&y0) || !(-175..=174).contains(&y1) {
        return Vec::new();
    }
    raster_line(x0, y0, x1, y1)
}

/// Group consecutive in-viewport pixels on the same row into inclusive spans.
#[doc(hidden)]
pub fn classic_line_spans(x0: i16, y0: i16, x1: i16, y1: i16) -> Vec<(i16, i16, i16)> {
    pixels_to_spans(classic_line_pixels(x0, y0, x1, y1))
}

/// Original direct 8a45 writes, before restricting them to visible rows.
#[doc(hidden)]
pub fn classic_direct_line_pixels(x0: i16, y0: i16, x1: i16, y1: i16) -> Vec<(i16, i16)> {
    raster_line(x0, y0, x1, y1)
}

/// Visible spans for direct 8a45 calls, including EGA address wrapping.
#[doc(hidden)]
pub fn classic_direct_line_spans(x0: i16, y0: i16, x1: i16, y1: i16) -> Vec<(i16, i16, i16)> {
    pixels_to_spans(classic_direct_line_pixels(x0, y0, x1, y1))
}

fn pixels_to_spans(pixels: Vec<(i16, i16)>) -> Vec<(i16, i16, i16)> {
    let mut spans: Vec<(i16, i16, i16)> = Vec::new();
    for (x, y) in pixels {
        if !(-175..=174).contains(&y) {
            continue;
        }
        if let Some(last) = spans.last_mut() {
            if last.2 == y
                && (i32::from(x) == i32::from(last.0) - 1 || i32::from(x) == i32::from(last.1) + 1)
            {
                last.0 = last.0.min(x);
                last.1 = last.1.max(x);
                continue;
            }
        }
        spans.push((x, x, y));
    }
    spans
}

fn raster_line(mut x0: i16, mut y0: i16, mut x1: i16, mut y1: i16) -> Vec<(i16, i16)> {
    let dx = x0.wrapping_sub(x1).wrapping_abs();
    let dy = y0.wrapping_sub(y1).wrapping_abs();
    let x_major = dx > dy;
    if (x_major && x0 >= x1) || (!x_major && y0 >= y1) {
        std::mem::swap(&mut x0, &mut x1);
        std::mem::swap(&mut y0, &mut y1);
    }
    let major = if x_major {
        x1.wrapping_sub(x0)
    } else {
        y1.wrapping_sub(y0)
    };
    let minor = if x_major {
        y1.wrapping_sub(y0).wrapping_abs()
    } else {
        x1.wrapping_sub(x0).wrapping_abs()
    };
    let x_direction = if x1 < x0 { -1 } else { 1 };
    let y_direction = if y1 < y0 { -1 } else { 1 };
    // 8b9d addresses EGA planar memory in bytes and chooses a one-bit mask.
    // Keeping the address also preserves its wrapping behavior near edges.
    let screen_x = x0.wrapping_add(320) as u16;
    let mut bit = (screen_x & 7) as i16;
    let mut offset = (y0.wrapping_add(175) as u16)
        .wrapping_mul(80)
        .wrapping_add(screen_x >> 3);
    let mut error = (major as u16 >> 1) as i16;
    let mut pixels = Vec::new();
    for _ in 0..=major as u16 {
        let row = offset / 80;
        let column = offset % 80;
        pixels.push(((column * 8) as i16 + bit - 320, row as i16 - 175));
        let advance_x = |offset: &mut u16, bit: &mut i16, direction: i16| {
            *bit += direction;
            if *bit == 8 {
                *bit = 0;
                *offset = offset.wrapping_add(1);
            } else if *bit == -1 {
                *bit = 7;
                *offset = offset.wrapping_sub(1);
            }
        };
        error = error.wrapping_add(minor);
        let advance_minor = error >= major;
        if advance_minor {
            error = error.wrapping_sub(major);
        }
        if x_major {
            if advance_minor {
                offset = offset.wrapping_add_signed(y_direction * 80);
            }
            advance_x(&mut offset, &mut bit, 1);
        } else {
            if advance_minor {
                advance_x(&mut offset, &mut bit, x_direction);
            }
            offset = offset.wrapping_add(80);
        }
    }
    pixels
}
