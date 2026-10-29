//! Chase camera and perspective viewport projection engine.

use crate::draw::{Point2D, Point3D, Viewport};
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub eye: Point3D,
    pub target: Point3D,
    pub up: Point3D,
    pub fov_y: f32,
    pub near_z: f32,
    pub far_z: f32,
    classic_projection: bool,
}

impl Camera {
    pub fn new(
        eye: Point3D,
        target: Point3D,
        up: Point3D,
        fov_y: f32,
        near_z: f32,
        far_z: f32,
    ) -> Self {
        Self {
            eye,
            target,
            up,
            fov_y: fov_y.clamp(0.1, PI - 0.1),
            near_z: near_z.max(0.1),
            far_z: far_z.max(near_z + 1.0),
            classic_projection: false,
        }
    }

    /// DOS mission view: the caller supplies the player's forward and up axes.
    pub fn classic(forward: Point3D, up: Point3D) -> Self {
        let mut camera = Self::new(
            Point3D::new(0.0, 0.0, 0.0),
            forward,
            up,
            60.0 * PI / 180.0,
            5.0,
            50000.0,
        );
        camera.classic_projection = true;
        camera
    }

    /// Creates a third-person chase camera tracking a ship at (ship_x, ship_y, 0.0) facing heading_rad.
    pub fn new_chase(
        ship_x: f32,
        ship_y: f32,
        heading_rad: f32,
        distance: f32,
        altitude: f32,
    ) -> Self {
        let cos_h = heading_rad.cos();
        let sin_h = heading_rad.sin();

        // Eye sits behind the ship (-heading) and above the plane (+altitude)
        let eye = Point3D::new(
            ship_x - distance * cos_h,
            ship_y - distance * sin_h,
            altitude,
        );

        // Look toward a point ahead of the ship
        let target = Point3D::new(ship_x + 150.0 * cos_h, ship_y + 150.0 * sin_h, 0.0);

        Self::new(
            eye,
            target,
            Point3D::new(0.0, 0.0, 1.0),
            60.0 * PI / 180.0,
            5.0,
            12000.0,
        )
    }

    /// Transforms world coordinate to camera space:
    /// Returns Point3D where:
    ///   x: right
    ///   y: up
    ///   z: depth in front of camera
    pub fn world_to_camera(&self, p: Point3D) -> Point3D {
        // Forward vector
        let f_x = self.target.x - self.eye.x;
        let f_y = self.target.y - self.eye.y;
        let f_z = self.target.z - self.eye.z;
        let f_len = (f_x * f_x + f_y * f_y + f_z * f_z).sqrt().max(1e-5);
        let (f_x, f_y, f_z) = (f_x / f_len, f_y / f_len, f_z / f_len);

        // Right vector: cross(forward, up)
        let r_x = f_y * self.up.z - f_z * self.up.y;
        let r_y = f_z * self.up.x - f_x * self.up.z;
        let r_z = f_x * self.up.y - f_y * self.up.x;
        let r_len = (r_x * r_x + r_y * r_y + r_z * r_z).sqrt().max(1e-5);
        let (r_x, r_y, r_z) = (r_x / r_len, r_y / r_len, r_z / r_len);

        // Orthogonal up vector: cross(right, forward)
        let u_x = r_y * f_z - r_z * f_y;
        let u_y = r_z * f_x - r_x * f_z;
        let u_z = r_x * f_y - r_y * f_x;

        // Vector from eye to point
        let v_x = p.x - self.eye.x;
        let v_y = p.y - self.eye.y;
        let v_z = p.z - self.eye.z;

        Point3D::new(
            v_x * r_x + v_y * r_y + v_z * r_z,
            v_x * u_x + v_y * u_y + v_z * u_z,
            v_x * f_x + v_y * f_y + v_z * f_z,
        )
    }

    /// Projects a camera-space point (x, y, z) into screen coordinates.
    pub fn camera_to_screen(&self, c: Point3D, vp: &Viewport) -> Point2D {
        if self.classic_projection {
            return Point2D::new(
                vp.width * (0.5 + c.x / c.z * (512.0 / 640.0)),
                vp.height * (0.5 + c.y / c.z * (384.0 / 350.0)),
            );
        }
        let tan_half_fov = (self.fov_y * 0.5).tan();
        let aspect = vp.aspect_ratio();

        let ndc_x = c.x / (c.z * tan_half_fov * aspect);
        let ndc_y = c.y / (c.z * tan_half_fov);

        vp.ndc_to_screen(Point2D::new(ndc_x, ndc_y))
    }

    /// Projects a 3D line segment into screen space, performing near-plane clipping.
    pub fn project_line(
        &self,
        p1: Point3D,
        p2: Point3D,
        vp: &Viewport,
    ) -> Option<(Point2D, Point2D)> {
        let mut c1 = self.world_to_camera(p1);
        let mut c2 = self.world_to_camera(p2);

        // If both points behind near clipping plane, discard
        if c1.z < self.near_z && c2.z < self.near_z {
            return None;
        }

        // If both points beyond far plane, discard
        if c1.z > self.far_z && c2.z > self.far_z {
            return None;
        }

        // Clip against near plane
        if c1.z < self.near_z {
            let t = (self.near_z - c1.z) / (c2.z - c1.z);
            c1.x += t * (c2.x - c1.x);
            c1.y += t * (c2.y - c1.y);
            c1.z = self.near_z;
        } else if c2.z < self.near_z {
            let t = (self.near_z - c2.z) / (c1.z - c2.z);
            c2.x += t * (c1.x - c2.x);
            c2.y += t * (c1.y - c2.y);
            c2.z = self.near_z;
        }

        let s1 = self.camera_to_screen(c1, vp);
        let s2 = self.camera_to_screen(c2, vp);

        Some((s1, s2))
    }
}
