use sf_game::Brains;
use std::error::Error;
use std::path::Path;

fn main() -> Result<(), Box<dyn Error>> {
    let data = Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
    let brains = Brains::parse(&std::fs::read_to_string(data.join("bots.json"))?)?;
    std::fs::write(data.join("bots.bin"), brains.packed())?;
    Ok(())
}
