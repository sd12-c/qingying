// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    qingying_lib::log_startup_error("boot: main() entered");
    qingying_lib::run()
}
