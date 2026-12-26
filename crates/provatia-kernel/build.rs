//! Compiles the kernel again when a migration is added, removed, or
//! changed. `sqlx::migrate!` embeds the migrations, and the compiler watches
//! only the files they were when it last ran, so on stable Rust a build
//! script must name the directory (sqlx, `migrate!`, "Triggering
//! Recompilation on Migration Changes").

fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
