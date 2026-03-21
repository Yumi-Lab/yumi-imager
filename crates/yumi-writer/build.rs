fn main() {
    // Embed the UAC manifest on Windows so yumi-writer auto-elevates
    #[cfg(target_os = "windows")]
    {
        let mut res = winres::WindowsResource::new();
        res.set_manifest_file("manifests/yumi-writer.exe.manifest");
        res.compile().expect("failed to compile Windows resources");
    }
}
