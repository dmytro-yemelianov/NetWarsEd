//! Text protocol shared with the Lean interpreter and the optional DOS CPU oracle.
#[allow(dead_code)]
#[path = "../tests/support/missile_wire.rs"]
mod missile_wire;
#[allow(dead_code)]
#[path = "../tests/support/wire.rs"]
mod wire;
use std::io::{self, BufRead, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let line = line?;
        let response = if line.starts_with("flight ") {
            let (s, input) = wire::parse(&line).map_err(io::Error::other)?;
            wire::response(netwars_spatial::step(&s, input))
        } else {
            missile_wire::process(&line).map_err(io::Error::other)?
        };
        writeln!(out, "{response}")?;
    }
    Ok(())
}
