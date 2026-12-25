//! Stars, markers, projectiles, explosions, and DOS span raster primitives.
use super::*;

/// Original distant-object marker, in center-relative DOS pixel coordinates.
#[doc(hidden)]
pub fn distant_marker_pixels(x: i16, y: i16) -> Vec<(i16, i16)> {
    if !netwars_spatial::distant_marker_visible(x, y) {
        return Vec::new();
    }
    vec![(x, y - 1), (x - 1, y), (x, y), (x + 1, y), (x, y + 1)]
}

/// Draw the five logical pixels rather than GPU lines with ambiguous endpoints.
#[doc(hidden)]
pub fn draw_distant_marker(x: i16, y: i16, vp: &Viewport, buffer: &mut RenderBuffer) {
    draw_classic_marker(x, y, Color::WHITE, vp, buffer);
}

#[doc(hidden)]
pub fn draw_classic_marker(x: i16, y: i16, color: Color, vp: &Viewport, buffer: &mut RenderBuffer) {
    for (x, y) in distant_marker_pixels(x, y) {
        draw_classic_pixel(x, y, color, vp, buffer);
    }
}

pub(super) fn draw_classic_pixel(
    x: i16,
    y: i16,
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
) {
    let sx = vp.width / 640.0;
    let sy = vp.height / 350.0;
    let x = (320.0 + f32::from(x)) * sx;
    let y = (175.0 + f32::from(y)) * sy;
    buffer.add_polygon(
        vec![
            Point2D::new(x, y),
            Point2D::new(x + sx, y),
            Point2D::new(x + sx, y + sy),
            Point2D::new(x, y + sy),
        ],
        color,
    );
}

/// Original star pixels in center-relative DOS coordinates, clipped separately.
#[doc(hidden)]
pub fn classic_star_pixels(x: i16, y: i16, index: i16) -> Vec<(i16, i16)> {
    let mask = netwars_spatial::star_pixel_mask(x, y, index);
    let mut pixels = Vec::with_capacity(2);
    if mask & 1 != 0 {
        pixels.push((x, y));
    }
    if mask & 2 != 0 {
        pixels.push((x.wrapping_add(1), y));
    }
    pixels
}

#[doc(hidden)]
pub fn draw_classic_star(x: i16, y: i16, index: i16, vp: &Viewport, buffer: &mut RenderBuffer) {
    for (x, y) in classic_star_pixels(x, y, index) {
        draw_classic_pixel(x, y, Color::WHITE, vp, buffer);
    }
}

/// `project_star` without rounding to whole pixels. It also accepts the stars that
/// only a view wider than the DOS screen shows; the display clips the others.
pub(super) fn smooth_star_offset(basis: Basis, star: Axis3) -> Option<(f32, f32)> {
    const MIN_DEPTH: f32 = 0.3 * 16_384.0 * 16_384.0;
    let dot = |a: Axis3| {
        f32::from(a.x) * f32::from(star.x)
            + f32::from(a.y) * f32::from(star.y)
            + f32::from(a.z) * f32::from(star.z)
    };
    let depth = dot(basis.forward);
    (depth > MIN_DEPTH).then(|| {
        (
            dot(basis.right) * 512.0 / depth,
            dot(basis.up) * 384.0 / depth,
        )
    })
}

/// The original star pixels decide the size; `offset` places the star.
pub(super) fn draw_smooth_star(
    offset: (f32, f32),
    index: i16,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
) {
    let mask = netwars_spatial::star_pixel_mask(0, 0, index);
    let center = Point2D::new(
        (320.0 + offset.0) * vp.width / 640.0,
        (175.0 + offset.1) * vp.height / 350.0,
    );
    let radius = if mask & 2 != 0 { 0.85 } else { 0.55 };
    draw_ellipse(
        buffer,
        center,
        radius * vp.width / 640.0 * 4.0 / 3.0,
        radius * vp.height / 350.0,
        0.0,
        Color::WHITE,
    );
}

pub(super) fn draw_ellipse(
    buffer: &mut RenderBuffer,
    center: Point2D,
    rx: f32,
    ry: f32,
    inner: f32,
    color: Color,
) {
    const SEGMENTS: usize = 16;
    let point = |angle: f32, factor: f32| {
        Point2D::new(
            center.x + rx * angle.cos() * factor,
            center.y + ry * angle.sin() * factor,
        )
    };
    if inner <= 0.0 {
        buffer.add_polygon(
            (0..SEGMENTS)
                .map(|i| point(std::f32::consts::TAU * i as f32 / SEGMENTS as f32, 1.0))
                .collect(),
            color,
        );
    } else {
        for i in 0..SEGMENTS {
            let a = std::f32::consts::TAU * i as f32 / SEGMENTS as f32;
            let b = std::f32::consts::TAU * (i + 1) as f32 / SEGMENTS as f32;
            buffer.add_polygon(
                vec![
                    point(a, 1.0),
                    point(b, 1.0),
                    point(b, inner),
                    point(a, inner),
                ],
                color,
            );
        }
    }
}

pub(super) fn queue_projectile(
    observer: &Flight,
    pos: Vec3,
    ttl: i16,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    let Some(p) = netwars_spatial::projectile_primitive(observer, pos, ttl) else {
        return;
    };
    queue_disc(p, vp, faces, priority);
}

/// Also shows the shots that the original view volume leaves out at the sides.
pub(super) fn queue_projectile_smooth(
    observer: &Flight,
    pos: Vec3,
    ttl: i16,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    if netwars_spatial::projectile_primitive(observer, pos, ttl).is_some() {
        queue_projectile(observer, pos, ttl, vp, faces, priority);
        return;
    }
    let depth = view_axis(observer, pos, observer.basis.forward);
    let x = view_axis(observer, pos, observer.basis.right) * 512.0 / depth;
    let y = view_axis(observer, pos, observer.basis.up) * 384.0 / depth;
    if depth <= 512.0 || x.abs() > 1_500.0 || y.abs() > 1_000.0 {
        return;
    }
    // The same shot straight ahead has the same depth, size and color.
    let ahead = |axis: i16| (f64::from(depth) * f64::from(axis) * 4.0) as i64;
    let forward = observer.basis.forward;
    let pos = Vec3 {
        x: observer.pos.x + ahead(forward.x),
        y: observer.pos.y + ahead(forward.y),
        z: observer.pos.z + ahead(forward.z),
    };
    if let Some(mut p) = netwars_spatial::projectile_primitive(observer, pos, ttl) {
        (p.x, p.y) = (x as i16, y as i16);
        queue_disc(p, vp, faces, priority);
    }
}

pub(super) fn queue_explosion(
    observer: &Flight,
    pos: Vec3,
    age: i16,
    directions: &[Axis3],
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    queue_explosion_smooth(
        observer,
        vp,
        faces,
        ExplosionRender {
            pos,
            age,
            smooth_age: None,
            size: 0.0,
            directions,
            priority,
        },
    );
}

pub(super) struct ExplosionRender<'a> {
    pub(super) pos: Vec3,
    pub(super) age: i16,
    pub(super) smooth_age: Option<u32>,
    /// Radius of the destroyed object, for the flash and debris of smooth explosions.
    pub(super) size: f32,
    pub(super) directions: &'a [Axis3],
    pub(super) priority: u8,
}

pub(super) fn queue_explosion_smooth(
    observer: &Flight,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    explosion: ExplosionRender<'_>,
) {
    let ExplosionRender {
        pos,
        age,
        smooth_age,
        size,
        directions,
        priority,
    } = explosion;
    let whole_age = smooth_age.map_or(age, |value| (value >> 16).min(i16::MAX as u32) as i16);
    let fraction = smooth_age.map_or(0.0, |value| (value & 0xffff) as f32 / 65_536.0);
    let smooth_age = smooth_age
        .filter(|_| size > 0.0)
        .map(|value| value as f32 / 65_536.0);
    if let Some(age) = smooth_age {
        queue_flash(observer, pos, age, size, vp, faces, priority);
    }
    // Debris starts as large chunks and burns down to the original specks.
    let debris = smooth_age.and_then(|age| {
        let scale = smooth_scale(observer, pos)?;
        Some((size * 0.2 * (1.0 - age / 64.0).max(0.0) * scale).clamp(0.9, 14.0))
    });
    let Some(view) = netwars_spatial::explosion_view(observer, pos, whole_age) else {
        return;
    };
    let next_view = if fraction > 0.0 {
        whole_age
            .checked_add(1)
            .and_then(|next| netwars_spatial::explosion_view(observer, pos, next))
    } else {
        None
    };
    for (index, &direction) in directions.iter().enumerate() {
        if let Some(fragment) =
            netwars_spatial::explosion_fragment(observer, &view, direction, index as i16)
        {
            queue_disc(fragment, vp, faces, priority);
            if let Some(projectile) = faces.last_mut().and_then(|face| face.projectile.as_mut()) {
                projectile.smooth_radius = debris;
            }
            if let Some(next) = next_view.as_ref().and_then(|next| {
                netwars_spatial::explosion_fragment(observer, next, direction, index as i16)
            }) {
                let dx = (i32::from(next.x) - i32::from(fragment.x)) as f32 * fraction;
                let dy = (i32::from(next.y) - i32::from(fragment.y)) as f32 * fraction;
                if let Some(projectile) = faces.last_mut().and_then(|face| face.projectile.as_mut())
                {
                    projectile.offset = Point2D::new(dx, dy);
                    projectile.center.x += dx * vp.width / 640.0;
                    projectile.center.y += dy * vp.height / 350.0;
                }
            }
        }
    }
}

/// Logical rows per world unit at this position, if it is ahead of the viewer.
fn smooth_scale(observer: &Flight, pos: Vec3) -> Option<f32> {
    let depth = view_axis(observer, pos, observer.basis.forward);
    (depth > 512.0).then_some(384.0 / depth)
}

fn view_axis(observer: &Flight, pos: Vec3, axis: Axis3) -> f32 {
    let along = |a: i64, b: i64, axis: i16| (a - b) as f64 / 65_536.0 * f64::from(axis) / 16_384.0;
    (along(pos.x, observer.pos.x, axis.x)
        + along(pos.y, observer.pos.y, axis.y)
        + along(pos.z, observer.pos.z, axis.z)) as f32
}

/// A short fireball, so a kill reads as one even when its debris is tiny.
fn queue_flash(
    observer: &Flight,
    pos: Vec3,
    age: f32,
    size: f32,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    const LENGTH: f32 = 12.0;
    let Some(scale) = smooth_scale(observer, pos).filter(|_| age < LENGTH) else {
        return;
    };
    let pixel = Point2D::new(vp.width / 640.0, vp.height / 350.0);
    let center = Point2D::new(
        vp.width * 0.5
            + view_axis(observer, pos, observer.basis.right) * scale * 4.0 / 3.0 * pixel.x,
        vp.height * 0.5 + view_axis(observer, pos, observer.basis.up) * scale * pixel.y,
    );
    let t = age / LENGTH;
    let radius = (size * scale).clamp(6.0, 90.0);
    for (reach, color) in [
        (1.0 + 1.2 * t, Color::rgba(1.0, 0.35, 0.1, 0.55 * (1.0 - t))),
        (0.8 + 0.6 * t, Color::rgba(1.0, 0.8, 0.3, 0.8 * (1.0 - t))),
        (0.6 * (1.0 - t), Color::rgba(1.0, 1.0, 0.9, 1.0 - t)),
    ] {
        faces.push(QueuedFace {
            depth: i32::MIN,
            order: (u64::from(priority) << 32) | faces.len() as u64,
            points: SmallPoints::empty(),
            color,
            projectile: Some(QueuedProjectile {
                center,
                pixel,
                kind: 0,
                radius: 0,
                inner_radius: 0,
                x: 0,
                y: 0,
                offset: Point2D::new(0.0, 0.0),
                smooth_radius: Some(radius * reach),
            }),
        });
    }
}

pub(super) fn queue_disc(
    p: netwars_spatial::ProjectilePrimitive,
    vp: &Viewport,
    faces: &mut Vec<QueuedFace>,
    priority: u8,
) {
    let center = Point2D::new(
        vp.width * (0.5 + f32::from(p.x) / 640.0),
        vp.height * (0.5 + f32::from(p.y) / 350.0),
    );
    let scale = |radius: i16| {
        Point2D::new(
            f32::from(radius) * vp.width / 640.0,
            f32::from(radius) * vp.height / 350.0,
        )
    };
    faces.push(QueuedFace {
        depth: i32::from(p.depth),
        order: (u64::from(priority) << 32) | faces.len() as u64,
        points: SmallPoints::empty(),
        color: ega_color(p.color as u8),
        projectile: Some(QueuedProjectile {
            center,
            pixel: scale(1),
            kind: p.kind,
            radius: p.outer,
            inner_radius: p.inner,
            x: p.x,
            y: p.y,
            offset: Point2D::new(0.0, 0.0),
            smooth_radius: None,
        }),
    });
}

pub(super) fn draw_queued_projectile(
    buffer: &mut RenderBuffer,
    p: &QueuedProjectile,
    color: Color,
) {
    let vp = Viewport::new(p.pixel.x * 640.0, p.pixel.y * 350.0);
    let spans = classic_projectile_spans(p.kind, p.x, p.y, p.radius, p.inner_radius);
    draw_classic_spans_offset(&spans, color, &vp, buffer, p.offset);
}

pub(super) fn draw_direct_classic_line(
    x1: i16,
    y1: i16,
    x2: i16,
    y2: i16,
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
) {
    let spans = crate::line::classic_direct_line_spans(x1, y1, x2, y2);
    draw_classic_spans(&spans, color, vp, buffer);
}

#[doc(hidden)]
pub fn draw_classic_spans(
    spans: &[(i16, i16, i16)],
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
) {
    draw_classic_spans_offset(spans, color, vp, buffer, Point2D::new(0.0, 0.0));
}

pub(super) fn draw_classic_spans_offset(
    spans: &[(i16, i16, i16)],
    color: Color,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    offset: Point2D,
) {
    let sx = vp.width / 640.0;
    let sy = vp.height / 350.0;
    for &(x1, x2, y) in spans {
        let left = (320.0 + f32::from(x1) + offset.x) * sx;
        let right = (321.0 + f32::from(x2) + offset.x) * sx;
        let top = (175.0 + f32::from(y) + offset.y) * sy;
        let bottom = top + sy;
        buffer.add_polygon(
            vec![
                Point2D::new(left, top),
                Point2D::new(right, top),
                Point2D::new(right, bottom),
                Point2D::new(left, bottom),
            ],
            color,
        );
    }
}

/// DOS 139e/1496 circle and ring scanlines, clipped to the normal viewport.
#[doc(hidden)]
pub fn classic_projectile_spans(
    kind: i16,
    x: i16,
    y: i16,
    outer: i16,
    inner: i16,
) -> Vec<(i16, i16, i16)> {
    let mut spans = Vec::new();
    if outer > 128 || y.wrapping_sub(outer) > 174 || y.wrapping_add(outer) < -175 {
        return spans;
    }
    if kind == 0 && outer <= 1 {
        if netwars_spatial::distant_marker_visible(x, y) {
            spans.extend([(x, x, y - 1), (x - 1, x + 1, y), (x, x, y + 1)]);
        }
        return spans;
    }
    let width = |radius: i16, dy: i16| {
        let value = radius
            .wrapping_mul(radius)
            .wrapping_sub(dy.wrapping_mul(dy)) as u16;
        netwars_spatial::circle_width_lookup(i64::from(value))
    };
    let mut add = |a: i16, b: i16, row: i16| {
        if !(-175..=174).contains(&row) {
            return;
        }
        let (left, right) = if a <= b { (a, b) } else { (b, a) };
        if left <= 319 && right >= -320 {
            spans.push((left.max(-320), right.min(319), row));
        }
    };
    for dy in (1..=outer).rev() {
        let w = width(outer, dy);
        for row in [y.wrapping_add(dy), y.wrapping_sub(dy)] {
            if kind == 0 || dy >= inner {
                add(x.wrapping_sub(w), x.wrapping_add(w), row);
            } else {
                let inside = width(inner, dy);
                add(x.wrapping_sub(w), x.wrapping_sub(inside), row);
                add(x.wrapping_add(w), x.wrapping_add(inside), row);
            }
        }
    }
    let w = width(outer, 0);
    if kind == 0 {
        add(x.wrapping_sub(w), x.wrapping_add(w), y);
    } else {
        let inside = width(inner, 0);
        add(x.wrapping_sub(w), x.wrapping_sub(inside), y);
        add(x.wrapping_add(w), x.wrapping_add(inside), y);
    }
    spans
}
