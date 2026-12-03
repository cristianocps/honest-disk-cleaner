// Previne janela extra de console no Windows em release.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    hdc_app_lib::run()
}
