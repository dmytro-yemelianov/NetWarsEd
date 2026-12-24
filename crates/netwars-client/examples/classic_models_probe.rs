//! Ephemeral numeric dump for comparing a user-owned DOS image with the loader.
use netwars_client::classic_models::{ClassicModels, ModelKind};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("expected verified unpacked image path")?;
    let models = ClassicModels::load(Path::new(&path))?;
    for kind in [
        ModelKind::TypeOne,
        ModelKind::TypeTwo,
        ModelKind::TypeThree,
        ModelKind::TypeFour,
        ModelKind::TypeFourAttack,
        ModelKind::Linked,
        ModelKind::PlayerMissile,
        ModelKind::HostileMissileOne,
        ModelKind::HostileMissileTwo,
        ModelKind::Shield,
        ModelKind::Ammo,
        ModelKind::Boost,
        ModelKind::Gun,
    ] {
        let model = models.model(kind);
        let mut values = vec![model.vertices.len() as i64, model.faces.len() as i64];
        for v in &model.vertices {
            values.extend(v.map(i64::from));
        }
        for face in &model.faces {
            values.extend([i64::from(face.color), face.vertices.len() as i64]);
            values.extend(face.vertices.iter().map(|i| *i as i64));
        }
        println!(
            "{}",
            values
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        );
    }
    Ok(())
}
