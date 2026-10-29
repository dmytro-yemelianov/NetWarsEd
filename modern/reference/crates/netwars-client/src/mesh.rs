//! 3D vector wireframe meshes and coordinate transformations.

use crate::draw::{Color, Point3D};

/// A 3D wireframe mesh consisting of local vertices and line edges.
#[derive(Clone, Debug, PartialEq)]
pub struct WireframeMesh {
    pub name: &'static str,
    pub vertices: Vec<Point3D>,
    pub edges: Vec<(usize, usize)>,
    pub default_color: Color,
}

impl WireframeMesh {
    pub fn new(
        name: &'static str,
        vertices: Vec<Point3D>,
        edges: Vec<(usize, usize)>,
        default_color: Color,
    ) -> Self {
        for &(i, j) in &edges {
            assert!(
                i < vertices.len() && j < vertices.len(),
                "Edge index out of bounds in mesh {name}"
            );
        }
        Self {
            name,
            vertices,
            edges,
            default_color,
        }
    }

    /// Transforms model vertices into world space given world position (x, y, z) and yaw heading in radians.
    /// In local coordinates: +X is forward (nose), +Y is left wing, +Z is dorsal (up).
    pub fn transform_to_world(
        &self,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        heading_rad: f32,
    ) -> Vec<(Point3D, Point3D)> {
        let cos_h = heading_rad.cos();
        let sin_h = heading_rad.sin();

        let world_vertices: Vec<Point3D> = self
            .vertices
            .iter()
            .map(|v| {
                let wx = pos_x + (v.x * cos_h - v.y * sin_h);
                let wy = pos_y + (v.x * sin_h + v.y * cos_h);
                let wz = pos_z + v.z;
                Point3D::new(wx, wy, wz)
            })
            .collect();

        self.edges
            .iter()
            .map(|&(i, j)| (world_vertices[i], world_vertices[j]))
            .collect()
    }
}

/// Player Interceptor: delta-wing fighter with cockpit canopy and dorsal fin.
pub fn interceptor() -> WireframeMesh {
    let vertices = vec![
        Point3D::new(90.0, 0.0, 0.0),    // 0: Nose tip
        Point3D::new(-60.0, 55.0, 0.0),  // 1: Left wingtip
        Point3D::new(-60.0, -55.0, 0.0), // 2: Right wingtip
        Point3D::new(-50.0, 0.0, 0.0),   // 3: Rear engine center
        Point3D::new(-10.0, 0.0, 25.0),  // 4: Cockpit top
        Point3D::new(-50.0, 0.0, 30.0),  // 5: Dorsal fin tip
    ];

    let edges = vec![
        (0, 1), // Nose to Left wing
        (1, 3), // Left wing to Rear center
        (3, 2), // Rear center to Right wing
        (2, 0), // Right wing to Nose
        (0, 4), // Nose to Cockpit
        (4, 3), // Cockpit to Rear center
        (4, 5), // Cockpit to Fin
        (5, 3), // Fin to Rear center
        (4, 1), // Cockpit to Left wing
        (4, 2), // Cockpit to Right wing
    ];

    WireframeMesh::new("Interceptor", vertices, edges, Color::CYAN)
}

/// Hostile Scout: angular needle-ship.
pub fn scout() -> WireframeMesh {
    let vertices = vec![
        Point3D::new(80.0, 0.0, 0.0),     // 0: Forward beak
        Point3D::new(-40.0, 40.0, 15.0),  // 1: Upper-left pylon
        Point3D::new(-40.0, -40.0, 15.0), // 2: Upper-right pylon
        Point3D::new(-50.0, 0.0, -20.0),  // 3: Ventral tail
    ];

    let edges = vec![(0, 1), (1, 2), (2, 0), (0, 3), (1, 3), (2, 3)];

    WireframeMesh::new("Scout", vertices, edges, Color::RED)
}

/// Rotating Space Satellite / Station: wireframe octahedron.
pub fn satellite() -> WireframeMesh {
    let r = 40.0;
    let vertices = vec![
        Point3D::new(0.0, 0.0, r),  // 0: Top
        Point3D::new(r, 0.0, 0.0),  // 1: East
        Point3D::new(0.0, r, 0.0),  // 2: North
        Point3D::new(-r, 0.0, 0.0), // 3: West
        Point3D::new(0.0, -r, 0.0), // 4: South
        Point3D::new(0.0, 0.0, -r), // 5: Bottom
    ];

    let edges = vec![
        (0, 1),
        (0, 2),
        (0, 3),
        (0, 4),
        (1, 2),
        (2, 3),
        (3, 4),
        (4, 1),
        (5, 1),
        (5, 2),
        (5, 3),
        (5, 4),
    ];

    WireframeMesh::new("Satellite", vertices, edges, Color::YELLOW)
}

/// Projectile: streamlined glowing line segment.
pub fn projectile() -> WireframeMesh {
    let vertices = vec![
        Point3D::new(25.0, 0.0, 0.0),  // 0: Head
        Point3D::new(-25.0, 0.0, 0.0), // 1: Tail
    ];

    let edges = vec![(0, 1)];

    WireframeMesh::new("Projectile", vertices, edges, Color::YELLOW)
}
