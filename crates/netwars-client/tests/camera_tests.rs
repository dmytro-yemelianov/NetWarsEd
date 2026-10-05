use netwars_client::camera::Camera;
use netwars_client::draw::{Point3D, Viewport};
use std::f32::consts::PI;

#[test]
fn chase_camera_places_eye_behind_ship_and_aims_forward() {
    // Ship at origin facing East (0 radians, along +X)
    let cam = Camera::new_chase(0.0, 0.0, 0.0, 200.0, 50.0);

    // Eye should be at (-200, 0, 50)
    assert!((cam.eye.x - (-200.0)).abs() < 1e-3);
    assert!(cam.eye.y.abs() < 1e-3);
    assert!((cam.eye.z - 50.0).abs() < 1e-3);

    // Target should be ahead (+X)
    assert!(cam.target.x > 0.0);
}

#[test]
fn object_directly_ahead_projects_near_viewport_center() {
    let vp = Viewport::new(800.0, 600.0);
    let cam = Camera::new_chase(0.0, 0.0, 0.0, 200.0, 50.0);

    // Look at target is ahead of ship
    let p = cam.target;
    let screen_pt = cam.camera_to_screen(cam.world_to_camera(p), &vp);

    // Should project horizontally centered (x ≈ 400)
    assert!((screen_pt.x - 400.0).abs() < 2.0);
    // And vertically on-screen
    assert!(screen_pt.y >= 0.0 && screen_pt.y <= 600.0);
}

#[test]
fn line_crossing_near_plane_is_clipped_safely() {
    let vp = Viewport::new(800.0, 600.0);
    let cam = Camera::new(
        Point3D::new(0.0, 0.0, 0.0),
        Point3D::new(100.0, 0.0, 0.0),
        Point3D::new(0.0, 0.0, 1.0),
        PI / 3.0,
        10.0,
        1000.0,
    );

    // Line from behind camera (-50) to ahead of camera (+50)
    let p1 = Point3D::new(-50.0, 0.0, 0.0);
    let p2 = Point3D::new(50.0, 0.0, 0.0);

    let projected = cam.project_line(p1, p2, &vp);
    assert!(projected.is_some());

    let (s1, s2) = projected.unwrap();
    assert!(!s1.x.is_nan() && !s1.y.is_nan());
    assert!(!s2.x.is_nan() && !s2.y.is_nan());
}

#[test]
fn line_completely_behind_camera_is_rejected() {
    let vp = Viewport::new(800.0, 600.0);
    let cam = Camera::new(
        Point3D::new(0.0, 0.0, 0.0),
        Point3D::new(100.0, 0.0, 0.0),
        Point3D::new(0.0, 0.0, 1.0),
        PI / 3.0,
        10.0,
        1000.0,
    );

    // Both endpoints behind near plane (x <= 5)
    let p1 = Point3D::new(-100.0, 0.0, 0.0);
    let p2 = Point3D::new(-20.0, 0.0, 0.0);

    let projected = cam.project_line(p1, p2, &vp);
    assert!(projected.is_none());
}
