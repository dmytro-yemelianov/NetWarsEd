//! Classic model projection, face queues, sorting, and tracing.
use super::*;

pub(super) fn fallback_classic_model() -> ClassicModel {
    ClassicModel {
        vertices: vec![
            [0, 0, 160],
            [0, 0, -160],
            [160, 0, 0],
            [-160, 0, 0],
            [0, 160, 0],
            [0, -160, 0],
        ],
        faces: [
            (2, 4, 0),
            (4, 3, 0),
            (3, 5, 0),
            (5, 2, 0),
            (4, 2, 1),
            (3, 4, 1),
            (5, 3, 1),
            (2, 5, 1),
        ]
        .into_iter()
        .map(|(a, b, c)| crate::classic_models::Face {
            color: 14,
            vertices: vec![a, b, c],
        })
        .collect(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct SmallPoints {
    data: [Point2D; 6],
    len: u8,
}

impl SmallPoints {
    pub(super) const fn empty() -> Self {
        Self {
            data: [Point2D { x: 0.0, y: 0.0 }; 6],
            len: 0,
        }
    }

    pub(super) fn from_slice(pts: &[Point2D]) -> Self {
        let mut data = [Point2D { x: 0.0, y: 0.0 }; 6];
        let len = pts.len().min(6) as u8;
        data[..len as usize].copy_from_slice(&pts[..len as usize]);
        Self { data, len }
    }

    pub(super) fn push(&mut self, p: Point2D) {
        if (self.len as usize) < self.data.len() {
            self.data[self.len as usize] = p;
            self.len += 1;
        }
    }
}

impl Default for SmallPoints {
    fn default() -> Self {
        Self::empty()
    }
}

impl std::ops::Deref for SmallPoints {
    type Target = [Point2D];
    fn deref(&self) -> &[Point2D] {
        &self.data[..self.len as usize]
    }
}

impl std::ops::DerefMut for SmallPoints {
    fn deref_mut(&mut self) -> &mut [Point2D] {
        &mut self.data[..self.len as usize]
    }
}

impl<'a> IntoIterator for &'a SmallPoints {
    type Item = &'a Point2D;
    type IntoIter = std::slice::Iter<'a, Point2D>;
    fn into_iter(self) -> Self::IntoIter {
        use std::ops::Deref;
        self.deref().iter()
    }
}

impl<'a> IntoIterator for &'a mut SmallPoints {
    type Item = &'a mut Point2D;
    type IntoIter = std::slice::IterMut<'a, Point2D>;
    fn into_iter(self) -> Self::IntoIter {
        use std::ops::DerefMut;
        self.deref_mut().iter_mut()
    }
}

impl IntoIterator for SmallPoints {
    type Item = Point2D;
    type IntoIter = std::iter::Take<std::array::IntoIter<Point2D, 6>>;
    fn into_iter(self) -> Self::IntoIter {
        self.data.into_iter().take(self.len as usize)
    }
}

impl From<Vec<Point2D>> for SmallPoints {
    fn from(v: Vec<Point2D>) -> Self {
        Self::from_slice(&v)
    }
}

pub(super) struct QueuedFace {
    pub(super) depth: i32,
    pub(super) order: u64,
    pub(super) points: SmallPoints,
    pub(super) color: Color,
    pub(super) projectile: Option<QueuedProjectile>,
}

pub(super) struct QueuedProjectile {
    pub(super) center: Point2D,
    pub(super) pixel: Point2D,
    pub(super) kind: i16,
    pub(super) radius: i16,
    pub(super) inner_radius: i16,
    pub(super) x: i16,
    pub(super) y: i16,
    pub(super) offset: Point2D,
}

/// Project local vertices and order visible faces using generated DOS rules.
#[cfg(test)]
pub(super) fn queue_classic_model(
    observer: &Flight,
    vp: &Viewport,
    (buffer, faces, priority): (&mut RenderBuffer, &mut Vec<QueuedFace>, u8),
    (pos, basis): (Vec3, Basis),
    model: &ClassicModel,
    exponent: i16,
) {
    queue_classic_model_mode(
        observer,
        vp,
        (buffer, faces, priority),
        (pos, basis),
        model,
        exponent,
        (false, false),
    );
}

pub(super) fn queue_classic_model_mode(
    observer: &Flight,
    vp: &Viewport,
    (buffer, faces, priority): (&mut RenderBuffer, &mut Vec<QueuedFace>, u8),
    (pos, basis): (Vec3, Basis),
    model: &ClassicModel,
    exponent: i16,
    (wireframe, smooth): (bool, bool),
) {
    let view = netwars_spatial::model_view(observer, pos, basis, exponent);
    if view.mode == 0 {
        return;
    }
    let screen = |x: i16, y: i16| {
        Point2D::new(
            vp.width * (0.5 + f32::from(x) / 640.0),
            vp.height * (0.5 + f32::from(y) / 350.0),
        )
    };
    if view.mode == 1 {
        draw_distant_marker(view.center_screen.0, view.center_screen.1, vp, buffer);
        return;
    }
    let mut projected = [None; 48];
    for (i, &v) in model.vertices.iter().enumerate() {
        if i < 48 {
            projected[i] = netwars_spatial::model_vertex(
                &view,
                Axis3 {
                    x: v[0],
                    y: v[1],
                    z: v[2],
                },
                exponent,
            );
        }
    }
    let mut smooth_points = [None; 48];
    if smooth {
        for (i, &vertex) in model.vertices.iter().enumerate() {
            if i < 48 {
                smooth_points[i] = smooth_model_vertex(observer, pos, basis, vertex, exponent, vp);
            }
        }
    }
    let mut edges = if wireframe {
        Some(std::collections::HashSet::new())
    } else {
        None
    };
    for face in &model.faces {
        let mut face_vertices = [netwars_spatial::ModelVertex {
            x: 0,
            y: 0,
            depth: 0,
            depth_key: 0,
        }; 6];
        let face_v_count = face.vertices.len();
        if face_v_count > 6 {
            continue;
        }
        let mut valid = true;
        for (idx, &v_idx) in face.vertices.iter().enumerate() {
            if let Some(pv) = projected.get(v_idx).copied().flatten() {
                face_vertices[idx] = pv;
            } else {
                valid = false;
                break;
            }
        }
        if !valid {
            continue;
        }
        let vertices = &face_vertices[..face_v_count];
        if vertices.len() >= 3
            && !netwars_spatial::face_visible([
                (vertices[0].x, vertices[0].y),
                (vertices[1].x, vertices[1].y),
                (vertices[2].x, vertices[2].y),
            ])
        {
            continue;
        }
        if wireframe && vertices.len() >= 3 {
            let color = match face.color {
                0 | 8 => 7,
                1..=7 => face.color + 8,
                value => value,
            };
            let edges = edges.as_mut().expect("edges initialized for wireframe");
            for i in 0..vertices.len() {
                let next = (i + 1) % vertices.len();
                let a = face.vertices[i];
                let b = face.vertices[next];
                if !edges.insert((a.min(b), a.max(b))) {
                    continue;
                }
                let mut points = SmallPoints::empty();
                points.push(
                    smooth_points
                        .get(a)
                        .copied()
                        .flatten()
                        .unwrap_or_else(|| screen(vertices[i].x, vertices[i].y)),
                );
                points.push(
                    smooth_points
                        .get(b)
                        .copied()
                        .flatten()
                        .unwrap_or_else(|| screen(vertices[next].x, vertices[next].y)),
                );
                faces.push(QueuedFace {
                    depth: vertices[i].depth_key,
                    order: (u64::from(priority) << 32) | faces.len() as u64,
                    points,
                    color: ega_color(color),
                    projectile: None,
                });
            }
            continue;
        }
        let mut points = SmallPoints::empty();
        for (v, &index) in vertices.iter().zip(&face.vertices) {
            points.push(
                smooth_points
                    .get(index)
                    .copied()
                    .flatten()
                    .unwrap_or_else(|| screen(v.x, v.y)),
            );
        }
        faces.push(QueuedFace {
            depth: vertices.iter().map(|v| v.depth_key).max().unwrap_or(0),
            order: (u64::from(priority) << 32) | faces.len() as u64,
            points,
            color: ega_color(face.color),
            projectile: None,
        });
    }
}

pub(super) fn smooth_model_vertex(
    observer: &Flight,
    pos: Vec3,
    basis: Basis,
    vertex: [i16; 3],
    exponent: i16,
    vp: &Viewport,
) -> Option<Point2D> {
    let axis = |v: Axis3| {
        [
            f64::from(v.x) / 16384.0,
            f64::from(v.y) / 16384.0,
            f64::from(v.z) / 16384.0,
        ]
    };
    let [right, up, forward] = [axis(basis.right), axis(basis.up), axis(basis.forward)];
    let scale = 2.0_f64.powi(i32::from(exponent));
    let world = [
        (pos.x as f64 - observer.pos.x as f64) / 65536.0,
        (pos.y as f64 - observer.pos.y as f64) / 65536.0,
        (pos.z as f64 - observer.pos.z as f64) / 65536.0,
    ];
    let world = std::array::from_fn::<_, 3, _>(|i| {
        world[i]
            + scale
                * (right[i] * f64::from(vertex[0])
                    + up[i] * f64::from(vertex[1])
                    + forward[i] * f64::from(vertex[2]))
    });
    let dot = |direction: Axis3| {
        let v = axis(direction);
        world.iter().zip(v).map(|(x, y)| x * y).sum::<f64>()
    };
    let z = dot(observer.basis.forward);
    if z <= 0.0 {
        return None;
    }
    Some(Point2D::new(
        vp.width * (0.5 + (512.0 * dot(observer.basis.right) / z / 640.0) as f32),
        vp.height * (0.5 + (384.0 * dot(observer.basis.up) / z / 350.0) as f32),
    ))
}

#[cfg(test)]
pub(super) fn draw_queued_faces(
    buffer: &mut RenderBuffer,
    faces: &mut [QueuedFace],
    vp: &Viewport,
) {
    draw_queued_faces_mode(buffer, faces, vp, false, false);
}

pub(super) fn draw_queued_faces_mode(
    buffer: &mut RenderBuffer,
    faces: &mut [QueuedFace],
    vp: &Viewport,
    wireframe: bool,
    smooth_geometry: bool,
) {
    sort_queued_faces_mode(faces, wireframe);
    for face in faces {
        if let Some(projectile) = &face.projectile {
            if smooth_geometry {
                let radius = (f32::from(projectile.radius) + 0.5).max(0.5);
                let inner = if projectile.kind == 0 {
                    0.0
                } else {
                    (f32::from(projectile.inner_radius).max(0.0) / radius).min(0.95)
                };
                draw_ellipse(
                    buffer,
                    projectile.center,
                    radius * projectile.pixel.x * 4.0 / 3.0,
                    radius * projectile.pixel.y,
                    inner,
                    face.color,
                );
            } else {
                draw_queued_projectile(buffer, projectile, face.color);
            }
        } else if smooth_geometry {
            if face.points.len() == 2 {
                buffer.add_line(face.points[0], face.points[1], face.color, 0.75);
            } else if face.points.len() >= 3 {
                buffer.add_polygon(face.points.to_vec(), face.color);
            }
        } else {
            let mut points_buf = [(0i16, 0i16); 6];
            let len = face.points.len().min(6);
            for (i, p) in face.points[..len].iter().enumerate() {
                points_buf[i] = (
                    (p.x * 640.0 / vp.width - 320.0).round() as i16,
                    (p.y * 350.0 / vp.height - 175.0).round() as i16,
                );
            }
            let points = &points_buf[..len];
            let spans = if points.len() == 2 {
                crate::line::classic_line_spans(points[0].0, points[0].1, points[1].0, points[1].1)
            } else {
                crate::polygon::classic_polygon_spans(points)
            };
            draw_classic_spans(&spans, face.color, vp, buffer);
        }
    }
}

pub(super) fn sort_queued_faces(faces: &mut [QueuedFace]) {
    sort_queued_faces_mode(faces, false);
}

pub(super) fn sort_queued_faces_mode(faces: &mut [QueuedFace], wireframe: bool) {
    if wireframe {
        faces.sort_unstable_by(|a, b| b.order.cmp(&a.order));
    } else {
        faces.sort_unstable_by(|a, b| b.depth.cmp(&a.depth).then(a.order.cmp(&b.order)));
    }
}

/// Exposes a model queue for the local DOS CPU oracle.
#[doc(hidden)]
pub struct ClassicQueueFace {
    pub depth: i32,
    pub color: u8,
    pub kind: i16,
    pub points: Vec<(i16, i16)>,
}

pub(super) fn trace_queue_face(face: &QueuedFace) -> ClassicQueueFace {
    let color = (0..16)
        .find(|&index| ega_color(index) == face.color)
        .unwrap();
    let points = if let Some(p) = &face.projectile {
        vec![
            (
                (p.center.x - 320.0).round() as i16,
                (p.center.y - 175.0).round() as i16,
            ),
            (p.radius, if p.kind == 1 { p.inner_radius } else { 0 }),
        ]
    } else {
        face.points
            .iter()
            .map(|p| ((p.x - 320.0).round() as i16, (p.y - 175.0).round() as i16))
            .collect()
    };
    let kind = face
        .projectile
        .as_ref()
        .map_or(face.points.len() as i16, |p| p.kind);
    ClassicQueueFace {
        depth: face.depth,
        color,
        kind,
        points,
    }
}

/// Exposes the mission explosion queue for comparison with a local DOS image.
#[doc(hidden)]
pub fn trace_explosion_queue(
    observer: &Flight,
    position: Vec3,
    age: i16,
    directions: &[Axis3],
) -> Vec<ClassicQueueFace> {
    let mut faces = Vec::new();
    queue_explosion(
        observer,
        position,
        age,
        directions,
        &Viewport::new(640.0, 350.0),
        &mut faces,
        0,
    );
    sort_queued_faces(&mut faces);
    faces
        .into_iter()
        .map(|face| {
            let projectile = face.projectile.unwrap();
            ClassicQueueFace {
                depth: face.depth,
                color: (0..16)
                    .find(|&index| ega_color(index) == face.color)
                    .unwrap(),
                kind: projectile.kind,
                points: vec![
                    (
                        (projectile.center.x - 320.0).round() as i16,
                        (projectile.center.y - 175.0).round() as i16,
                    ),
                    (projectile.radius, 0),
                ],
            }
        })
        .collect()
}

#[doc(hidden)]
pub fn trace_classic_model_queue(
    observer: &Flight,
    models: &[(Vec3, Basis, &ClassicModel, i16)],
) -> Vec<ClassicQueueFace> {
    trace_classic_model_queue_mode(observer, models, false)
}

#[doc(hidden)]
pub fn trace_classic_model_queue_mode(
    observer: &Flight,
    models: &[(Vec3, Basis, &ClassicModel, i16)],
    wireframe: bool,
) -> Vec<ClassicQueueFace> {
    let mut buffer = RenderBuffer::new();
    let mut faces = Vec::new();
    let viewport = Viewport::new(640.0, 350.0);
    for &(position, basis, model, exponent) in models {
        queue_classic_model_mode(
            observer,
            &viewport,
            (&mut buffer, &mut faces, 0),
            (position, basis),
            model,
            exponent,
            (wireframe, false),
        );
    }
    sort_queued_faces_mode(&mut faces, wireframe);
    faces
        .into_iter()
        .map(|face| {
            let color = (0..16)
                .find(|&index| ega_color(index) == face.color)
                .unwrap();
            let points: Vec<_> = face
                .points
                .into_iter()
                .map(|p| ((p.x - 320.0).round() as i16, (p.y - 175.0).round() as i16))
                .collect();
            ClassicQueueFace {
                depth: face.depth,
                color,
                kind: points.len() as i16,
                points,
            }
        })
        .collect()
}

pub(super) fn draw_classic_model(
    camera: &Camera,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    center: Point3D,
    basis: Basis,
    model: &ClassicModel,
    scale: f32,
) {
    for face in &model.faces {
        let edge_count = if face.vertices.len() == 2 {
            1
        } else {
            face.vertices.len()
        };
        for i in 0..edge_count {
            let a = model.vertices[face.vertices[i]];
            let b = model.vertices[face.vertices[(i + 1) % face.vertices.len()]];
            line(
                camera,
                vp,
                buffer,
                translate(center, classic_vertex(a, basis, scale)),
                translate(center, classic_vertex(b, basis, scale)),
                ega_color(face.color),
            );
        }
    }
}

pub(super) fn draw_preview_enemy(
    camera: &Camera,
    vp: &Viewport,
    buffer: &mut RenderBuffer,
    center: Point3D,
    basis: Basis,
    mesh: &WireframeMesh,
    (locked, kind): (bool, i16),
) {
    for &(a, b) in &mesh.edges {
        let p = translate(center, transform(mesh.vertices[a], basis));
        let q = translate(center, transform(mesh.vertices[b], basis));
        let color = if locked {
            Color::YELLOW
        } else if kind == 4 {
            Color::rgb(1.0, 0.55, 0.05)
        } else if kind == 1 {
            Color::rgb(0.9, 0.3, 0.25)
        } else if kind == 3 {
            Color::rgb(1.0, 0.35, 0.85)
        } else {
            Color::RED
        };
        line(camera, vp, buffer, p, q, color);
    }
}
