fn main() {
    // Re-embed the frontend when web/ changes even if no Rust file did — Tauri's
    // own change-tracking for frontendDist has been unreliable here.
    println!("cargo:rerun-if-changed=../web");
    tauri_build::build();
}
