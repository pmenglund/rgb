//! Small relocatable entry point for the same generator used by cargo xtask.
#[path = "../crates/xtask/src/starter.rs"]
mod starter;

fn main() -> std::io::Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [name, template, dest] = args.as_slice() else {
        return Err(std::io::Error::other(
            "usage: rgb new [--template TEMPLATE] DIRECTORY",
        ));
    };
    let dest = std::path::Path::new(dest);
    starter::create(
        &std::env::current_dir()?,
        dest,
        Some(name.to_str().unwrap_or_default()),
        template.to_str().unwrap_or_default(),
    )?;
    println!("Created {}. Run rgb dev inside the game.", dest.display());
    Ok(())
}
