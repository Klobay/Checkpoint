//! Dev tool: convert the Ludusavi manifest YAML into Checkpoint's bundled slim manifest.
//! Usage: slim-manifest <manifest.yaml> <out.json.gz>

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: slim-manifest <manifest.yaml> <out.json.gz>");
        std::process::exit(2);
    }
    let yaml = std::fs::read_to_string(&args[1]).expect("read manifest");
    let m = checkpoint_core::manifest::Manifest::from_ludusavi_yaml(&yaml).expect("parse manifest");
    m.save_gz(std::path::Path::new(&args[2])).expect("write slim manifest");
    println!("{} games written to {}", m.games.len(), args[2]);
}
