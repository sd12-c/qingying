fn main() {
    // tauri-build 默认只跟踪 tauri.conf.json / capabilities，不跟踪图标；
    // 图标更新后必须让构建脚本重跑，否则 resource.lib 里还是旧图标。
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
