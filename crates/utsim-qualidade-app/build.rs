//! On Windows, embeds the icon and the product name in the executable.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icone/familia/qualidade.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/icone/familia/qualidade.ico");
        res.set("ProductName", "UTSim Qualidade");
        res.set(
            "FileDescription",
            "UTSim Qualidade: engenharia da qualidade sobre a simulação, da família UTSim",
        );
        res.set("LegalCopyright", "© 2026 Jandrei");
        if let Err(e) = res.compile() {
            println!("cargo:warning=não foi possível embutir o ícone: {e}");
        }
    }
}
