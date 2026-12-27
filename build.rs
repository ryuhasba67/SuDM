fn main() {
    println!("cargo:rerun-if-changed=assets/Su.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    embed_resource::compile("assets/app.rc", embed_resource::NONE);
}
