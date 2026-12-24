//! Print locally loaded sound divisors to a transient comparison process.
use netwars_client::classic_models::ClassicModels;
use std::path::Path;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("expected verified DOS image")?;
    let models = ClassicModels::load(Path::new(&path))?;
    for table in models.speaker_tables() {
        let mut row = vec![table.len().to_string()];
        row.extend(table.iter().map(u16::to_string));
        println!("{}", row.join(" "));
    }
    Ok(())
}
