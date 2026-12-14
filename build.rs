fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/quordle-bot.ico");
        println!("cargo:rerun-if-changed=assets/windows.rc");
        embed_resource::compile("assets/windows.rc", embed_resource::NONE)
            .manifest_optional()
            .unwrap();
    }
}
