use netwars_client::mesh::*;
use std::f32::consts::PI;

#[test]
fn all_predefined_meshes_have_valid_edge_references() {
    let meshes = vec![interceptor(), scout(), satellite(), projectile()];

    for mesh in meshes {
        assert!(
            !mesh.vertices.is_empty(),
            "Mesh {} has no vertices",
            mesh.name
        );
        assert!(!mesh.edges.is_empty(), "Mesh {} has no edges", mesh.name);

        for &(i, j) in &mesh.edges {
            assert!(
                i < mesh.vertices.len(),
                "Vertex index {} out of range in {}",
                i,
                mesh.name
            );
            assert!(
                j < mesh.vertices.len(),
                "Vertex index {} out of range in {}",
                j,
                mesh.name
            );
            assert_ne!(i, j, "Degenerate edge in {}", mesh.name);
        }
    }
}

#[test]
fn mesh_transform_preserves_edge_lengths_under_rotation() {
    let ship = interceptor();
    let initial_lines = ship.transform_to_world(0.0, 0.0, 0.0, 0.0);
    let rotated_lines = ship.transform_to_world(100.0, 200.0, 50.0, PI / 3.0);

    assert_eq!(initial_lines.len(), rotated_lines.len());

    for (line1, line2) in initial_lines.iter().zip(rotated_lines.iter()) {
        let len1_sq = (line1.0.x - line1.1.x).powi(2)
            + (line1.0.y - line1.1.y).powi(2)
            + (line1.0.z - line1.1.z).powi(2);
        let len2_sq = (line2.0.x - line2.1.x).powi(2)
            + (line2.0.y - line2.1.y).powi(2)
            + (line2.0.z - line2.1.z).powi(2);

        let rel_diff = (len1_sq - len2_sq).abs() / len1_sq;
        assert!(
            rel_diff < 1e-4,
            "Edge length altered by rigid body transformation: {len1_sq} vs {len2_sq}, rel_diff: {rel_diff}"
        );
    }
}

#[test]
fn nose_points_strictly_along_heading_vector() {
    let ship = interceptor();
    // Facing north (heading = PI / 2, along +Y)
    let lines = ship.transform_to_world(0.0, 0.0, 0.0, PI / 2.0);

    // Vertex 0 is the nose tip (local +90, 0, 0)
    // Rotated by PI/2, world position should be (0, +90, 0)
    let nose_point = lines[0].0;
    assert!(nose_point.x.abs() < 1e-4);
    assert!((nose_point.y - 90.0).abs() < 1e-4);
    assert!(nose_point.z.abs() < 1e-4);
}
