fn main() -> std::io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    // Prevent installer detection from prompting for elevation on help or status.
    winresource::WindowsResource::new()
        .set("FileDescription", "Dispatcher Setup")
        .set("ProductName", "Dispatcher")
        .set("OriginalFilename", "Dispatcher-Setup.exe")
        .set_manifest(
            r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
            <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
                <security><requestedPrivileges>
                    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
                </requestedPrivileges></security>
            </trustInfo>
        </assembly>"#,
        )
        .compile()
}
