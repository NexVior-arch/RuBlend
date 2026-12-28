//! Jalankan perintah scene di komputer (untuk tes UI). Satu baris = satu perintah, "\n" sebagai pemisah isi.
use std::io::BufRead;

fn main() {
    let mut scene = mesh3d::scene::Scene::new();
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let out = scene.command(&line.replace('\u{1}', "\n"));
        println!("{}", out.replace('\n', "\u{1}"));
    }
}
