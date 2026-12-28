//! Jalankan perintah app di komputer (untuk tes). Satu baris = satu perintah, "\x01" = baris baru.
use std::io::BufRead;

fn main() {
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let out = mesh3d::app::command(&line.replace('\u{1}', "\n"));
        println!("{}", out.replace('\n', "\u{1}"));
    }
}
