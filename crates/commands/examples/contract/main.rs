//! Compile the same declarations the real adapters use. Offline and
//! deterministic. The fast check only reads the checked-in result.
mod schema;

fn main() {
    let manifest = schema::render();
    if std::env::args().nth(1).as_deref() == Some("--write") {
        std::fs::write(
            concat!(env!("CARGO_MANIFEST_DIR"), "/contract.json"),
            manifest,
        )
        .unwrap();
    } else {
        print!("{manifest}");
    }
}
