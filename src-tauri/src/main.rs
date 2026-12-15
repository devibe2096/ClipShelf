// 本番ビルドでは黒い画面（コンソール）を出さない
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--selftest") {
        // 画面を出さずに動作確認して終わる
        std::process::exit(clipshelf_lib::selftest::run(&args));
    }
    clipshelf_lib::run();
}
