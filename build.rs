// Embute o icone (se existir) e o commit do proprio launcher no executavel.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=RXL_ICONE");
    println!("cargo:rerun-if-changed=recursos/icone.ico");
    println!("cargo:rerun-if-changed=.git/HEAD");
    // HEAD so muda de conteudo ao trocar de ramo; o log muda a cada commit/checkout.
    println!("cargo:rerun-if-changed=.git/logs/HEAD");

    let commit = Command::new("git")
        .args(["rev-parse", "--short=9", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "local".into());
    println!("cargo:rustc-env=RXL_COMMIT={commit}");

    // O icone (logo de terceiros) fica fora do repositorio: recursos\icone.ico ou RXL_ICONE.
    let icone = std::env::var_os("RXL_ICONE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("recursos").join("icone.ico"));
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        if icone.is_file() {
            res.set_icon(&icone.to_string_lossy());
        } else {
            println!("cargo:warning=sem icone ({}); veja o README para gerar", icone.display());
        }
        res.set("ProductName", "Runtime Xbox");
        res.set("FileDescription", "Runtime Xbox - launcher dos ports de GTA VI");
        if let Err(e) = res.compile() {
            println!("cargo:warning=recurso do Windows nao embutido: {e}");
        }
    }
}
