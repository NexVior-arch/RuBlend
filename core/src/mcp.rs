//! Server MCP (JSON-RPC lewat HTTP) di 127.0.0.1.
use crate::scene::Scene;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TYPES: [&str; 8] = ["cube", "sphere", "cylinder", "cone", "torus", "plane", "sun", "camera"];
const BATCH_LIMIT: usize = 200;

static SERVER: Mutex<Option<(u16, Arc<AtomicBool>)>> = Mutex::new(None);
static LOG: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

type Args = Map<String, Value>;
type Res = Result<String, String>;

pub(crate) fn command(verb: &str, args: Vec<&str>, body: &str) -> String {
    let result: Res = match verb {
        "start" => {
            let port = args.first().and_then(|p| p.parse().ok()).unwrap_or(8742);
            start(port, args.get(1).copied().unwrap_or("")).map(|p| p.to_string())
        }
        "stop" => {
            stop();
            Ok(String::new())
        }
        "port" => Ok(SERVER.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map_or(0, |s| s.0).to_string()),
        "log" => Ok(LOG.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect::<Vec<_>>().join("\n")),
        "handle" => Ok(handle(body).unwrap_or_default()),
        _ => Err("perintah mcp tidak dikenal".into()),
    };
    match result {
        Ok(d) => format!("ok\n{d}"),
        Err(e) => format!("err\n{e}"),
    }
}

fn start(port: u16, token: &str) -> Result<u16, String> {
    if token.is_empty() {
        return Err("token kosong".into());
    }
    let mut server = SERVER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((p, _)) = server.as_ref() {
        return Ok(*p);
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let stopped = Arc::new(AtomicBool::new(false));
    let flag = stopped.clone();
    let path = format!("/mcp/{token}");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            if flag.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = stream else { continue };
            let path = path.clone();
            std::thread::spawn(move || serve(stream, &path));
        }
    });
    *server = Some((port, stopped));
    Ok(port)
}

fn stop() {
    if let Some((port, flag)) = SERVER.lock().unwrap_or_else(|e| e.into_inner()).take() {
        flag.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", port)); // bangunkan accept()
    }
}

fn serve(stream: TcpStream, path: &str) -> Option<()> {
    stream.set_read_timeout(Some(Duration::from_secs(15))).ok()?;
    let mut input = BufReader::new(stream);
    let mut line = || -> Option<String> {
        let mut s = String::new();
        (&mut input).take(8000).read_line(&mut s).ok()?;
        s.ends_with('\n').then(|| s.trim_end().to_string())
    };
    let first = line()?;
    let mut length = 0usize;
    for _ in 0..100 {
        let header = line()?;
        if header.is_empty() {
            break;
        }
        let header = header.to_ascii_lowercase();
        if let Some(v) = header.strip_prefix("content-length:") {
            length = v.trim().parse().ok()?;
        }
    }
    let mut words = first.split(' ');
    let (method, target) = (words.next()?, words.next()?);
    let (status, body) = if target != path {
        ("404 Not Found", String::new())
    } else if method != "POST" {
        ("405 Method Not Allowed", String::new())
    } else if length == 0 || length > 200_000 {
        ("413 Too Large", String::new())
    } else {
        let mut data = vec![0; length];
        input.read_exact(&mut data).ok()?;
        match handle(&String::from_utf8_lossy(&data)) {
            Some(out) => ("200 OK", out),
            None => ("202 Accepted", String::new()),
        }
    };
    let mut out = input.into_inner();
    write!(out, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).ok()
}

fn handle(text: &str) -> Option<String> {
    let Ok(Value::Object(m)) = serde_json::from_str::<Value>(text) else {
        return Some(json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"permintaan tidak valid"}}).to_string());
    };
    let id = m.get("id").filter(|v| !v.is_null())?.clone();
    let params = m.get("params").and_then(Value::as_object).cloned().unwrap_or_default();
    let result = match m.get("method").and_then(Value::as_str).unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": params.get("protocolVersion").cloned().unwrap_or(json!("2025-03-26")),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "rublend", "version": "0.40"}
        }),
        "ping" => json!({}),
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let name = params.get("name").and_then(Value::as_str).unwrap_or("").to_string();
            let args = params.get("arguments").and_then(Value::as_object).cloned().unwrap_or_default();
            let outcome = {
                let mut scene = crate::app::scene();
                let outcome = call_content(&mut scene, &name, &args);
                crate::app::autosave(&scene);
                outcome
            };
            let (content, error) = match outcome {
                Ok(c) => (c, false),
                Err(e) => (json!({"type":"text","text":e}), true),
            };
            let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
            log.push_front(format!("{}{}", if error { "gagal " } else { "" }, name.replace('\n', " ")));
            log.truncate(20);
            json!({"content": [content], "isError": error})
        }
        _ => return Some(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"method tidak dikenal"}}).to_string()),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}).to_string())
}

fn tool(name: &str, description: &str, params: &str) -> Value {
    let mut props = Map::new();
    let mut required = Vec::new();
    for p in params.split_whitespace() {
        let mut x = p.split(':');
        let (key, kind) = (x.next().unwrap_or(""), x.next().unwrap_or(""));
        let schema = match kind {
            "vec" => json!({"type":"array","items":{"type":"number"}}),
            "calls" => json!({"type":"array","items":{"type":"object","properties":{"name":{"type":"string"},"arguments":{"type":"object"}},"required":["name"]}}),
            k => json!({"type":k}),
        };
        props.insert(key.to_string(), schema);
        if x.next().is_some() {
            required.push(key);
        }
    }
    json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":props,"required":required}})
}

fn tools() -> Vec<Value> {
    vec![
        tool("batch", "Jalankan banyak aksi sekaligus (maks 200), berurutan. Pakai ini kalau aksi lebih dari satu. Satu undo membatalkan semuanya; kalau satu gagal, semua dibatalkan. screenshot dan undo tidak bisa di dalam batch.", "calls:calls:!"),
        tool("list_scene", "Daftar objek: indeks, nama, transform, warna, keyframe. Panggil dulu sebelum mengubah.", ""),
        tool("add_object", "Tambah bentuk dasar: cube, sphere, cylinder, cone, torus, plane, sun (lampu; rotasi = arah), camera.", "type:string:!"),
        tool("list_library", "Daftar model 3D siap pakai per kategori (format Kategori:nama,nama;...).", ""),
        tool("add_asset", "Tambah aset dari library di posisi x,y,z (y ke atas).", "name:string:! location:vec"),
        tool("set_transform", "Ubah posisi, rotasi (derajat), skala. Yang tidak diisi tetap.", "index:integer:! location:vec rotation:vec scale:vec"),
        tool("set_material", "Warna #RRGGBB, roughness dan metallic 0..1.", "index:integer:! color:string:! roughness:number metallic:number"),
        tool("list_materials", "Daftar material siap pakai dan simpanan.", ""),
        tool("apply_material", "Pasang material ke objek.", "index:integer:! name:string:!"),
        tool("create_material", "Racik tekstur baru lalu pasang ke objek. pattern: noise, stripes, checker, bricks, dots, waves. color1/color2 #RRGGBB, scale 1..32, tiling 0.25..6. Isi save_as hanya kalau mau disimpan.", "index:integer:! pattern:string:! color1:string:! color2:string:! scale:integer roughness:number metallic:number tiling:number save_as:string"),
        tool("set_tiling", "Atur ulangan tekstur 0.25..6.", "index:integer:! tiling:number:!"),
        tool("save_material", "Simpan material objek ke daftar.", "index:integer:! name:string:!"),
        tool("delete_material", "Hapus material simpanan.", "name:string:!"),
        tool("set_keyframe", "Simpan keyframe di frame tertentu (24 fps). Transform yang diisi dipakai untuk frame itu.", "index:integer:! frame:integer:! location:vec rotation:vec scale:vec"),
        tool("delete_keyframe", "Hapus keyframe.", "index:integer:! frame:integer:!"),
        tool("duplicate_object", "Duplikat objek.", "index:integer:!"),
        tool("delete_object", "Hapus objek. Indeks setelahnya bergeser.", "index:integer:!"),
        tool("screenshot", "Gambar preview scene dengan tekstur. frame = pose animasi; yaw/pitch (derajat) dan distance mengatur sudut pandang.", "frame:integer yaw:number pitch:number distance:number"),
        tool("set_group", "Masukkan objek ke grup bernama name. name kosong = keluar grup.", "index:integer:! name:string:!"),
        tool("move_group", "Geser (by) dan perbesar (factor) seluruh grup milik objek index, termasuk keyframe.", "index:integer:! by:vec factor:number"),
        tool("set_modifier", "Array (1..10 salinan sepanjang X, jarak gap) dan mirror X.", "index:integer:! array:integer gap:number mirror:boolean"),
        tool("list_faces", "Edit mode: daftar sisi objek (indeks, pusat, normal). Objek otomatis dijadikan mesh.", "index:integer:!"),
        tool("edit_face", "Edit mode: op = extrude (value jarak), inset (0..0.95), move (jarak), scale (faktor), subdivide, delete.", "index:integer:! face:integer:! op:string:! value:number"),
        tool("move_vertex", "Edit mode: geser satu titik mesh (indeks dari list_faces) sejauh by.", "index:integer:! vertex:integer:! by:vec:!"),
        tool("loop_cut", "Edit mode: potongan melingkar mulai dari garis antara titik a dan b.", "index:integer:! a:integer:! b:integer:!"),
        tool("fx_help", "Studio Efek: cara menulis tahap gambar. Baca dulu sebelum fx_draw.", ""),
        tool("fx_draw", "Studio Efek: tambah tahap gambar 2D (satu baris per tahap, lihat fx_help). Gambar bertahap lalu cek dengan fx_view.", "ops:string:!"),
        tool("fx_view", "Studio Efek: lihat gambar. step = hanya sampai tahap ke-n.", "step:integer"),
        tool("fx_undo", "Studio Efek: batalkan tahap terakhir.", ""),
        tool("fx_clear", "Studio Efek: kosongkan kanvas.", ""),
        tool("undo", "Batalkan satu perubahan.", ""),
    ]
}

fn run(s: &mut Scene, command: &str) -> Res {
    let out = s.command(command);
    let (status, data) = out.split_once('\n').unwrap_or((out.as_str(), ""));
    if status == "ok" { Ok(data.to_string()) } else { Err(data.to_string()) }
}

fn real(a: &Args, k: &str, other: f32) -> f32 {
    a.get(k).and_then(Value::as_f64).map_or(other, |v| v as f32)
}

fn num(a: &Args, k: &str) -> Result<usize, String> {
    let v = a.get(k).and_then(Value::as_f64).filter(|v| *v >= 0.0 && v.fract() == 0.0);
    v.map(|v| v as usize).ok_or(format!("{k} wajib angka bulat"))
}

fn text<'a>(a: &'a Args, k: &str) -> Result<&'a str, String> {
    a.get(k).and_then(Value::as_str).ok_or(format!("{k} wajib diisi"))
}

fn hex(a: &Args, k: &str) -> Result<String, String> {
    let h = a.get(k).and_then(Value::as_str).unwrap_or("").replace('#', "").to_lowercase();
    if h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit()) { Ok(h) } else { Err(format!("{k} harus #RRGGBB")) }
}

fn vec3(a: &Args, k: &str, out: &mut [f32]) -> Result<(), String> {
    let Some(v) = a.get(k).filter(|v| !v.is_null()) else { return Ok(()) };
    let n: Vec<f32> = v.as_array().map(|l| l.iter().filter_map(Value::as_f64).map(|f| f as f32).collect()).unwrap_or_default();
    if n.len() != 3 || v.as_array().map_or(0, Vec::len) != 3 {
        return Err(format!("{k} harus 3 angka"));
    }
    out.copy_from_slice(&n);
    Ok(())
}

fn exists(s: &Scene, i: usize) -> Result<(), String> {
    if i < s.objects.len() { Ok(()) } else { Err("objek tidak ada".into()) }
}

fn transform(s: &mut Scene, i: usize, a: &Args) -> Result<(), String> {
    exists(s, i)?;
    let old = s.objects[i].transform();
    let mut v = old;
    vec3(a, "location", &mut v[0..3])?;
    vec3(a, "rotation", &mut v[3..6])?;
    vec3(a, "scale", &mut v[6..9])?;
    if v != old {
        let list: Vec<String> = v.iter().map(|f| f.to_string()).collect();
        run(s, &format!("set {i} {}", list.join(" ")))?;
    }
    Ok(())
}

fn need_project(s: &mut Scene) -> Result<(), String> {
    if run(s, "id")?.is_empty() { Err("Buka project dulu di aplikasi.".into()) } else { Ok(()) }
}

fn effects(name: &str, a: &Args) -> Result<Value, String> {
    let text_of = |t: String| json!({"type":"text","text":t});
    Ok(match name {
        "fx_help" => text_of(crate::studio::HELP.into()),
        "fx_draw" => text_of(format!("OK, total {} tahap", crate::app::studio().add(text(a, "ops")?)?)),
        "fx_undo" => text_of(crate::app::studio().undo().map(|_| "OK".to_string())?),
        "fx_clear" => text_of(crate::app::studio().clear().map(|_| "OK".to_string())?),
        "fx_view" => {
            let steps = a.get("step").and_then(Value::as_u64).map_or(usize::MAX, |n| n as usize);
            let px = crate::app::studio().render(steps);
            let png = crate::render::png_rgba(&px, crate::studio::W, crate::studio::H);
            json!({"type":"image","data":crate::material::base64(&png),"mimeType":"image/png"})
        }
        _ => return Err("tool tidak dikenal".into()),
    })
}

fn call_content(s: &mut Scene, name: &str, a: &Args) -> Result<Value, String> {
    // Studio Efek tidak butuh project 3D
    if name.starts_with("fx_") {
        return effects(name, a);
    }
    need_project(s)?;
    match name {
        "screenshot" => {
            let frame = a.get("frame").and_then(Value::as_f64).unwrap_or(0.0) as i64;
            let png = crate::render::png(&s.save(), frame, real(a, "yaw", 40.0), real(a, "pitch", 28.0), real(a, "distance", 0.0), 640, 360);
            Ok(json!({"type":"image","data":crate::material::base64(&png),"mimeType":"image/png"}))
        }
        "batch" => batch(s, a).map(|t| json!({"type":"text","text":t})),
        _ => call(s, name, a).map(|t| json!({"type":"text","text":t})),
    }
}

fn batch(s: &mut Scene, a: &Args) -> Res {
    let calls = a.get("calls").and_then(Value::as_array).ok_or("calls wajib array")?;
    if calls.is_empty() || calls.len() > BATCH_LIMIT {
        return Err(format!("calls harus 1..{BATCH_LIMIT}"));
    }
    let mark = s.checkpoint();
    let saved = s.saved_materials();
    let mut out = Vec::new();
    for (n, item) in calls.iter().enumerate() {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        let args = item.get("arguments").and_then(Value::as_object).cloned().unwrap_or_default();
        let result = if matches!(name, "batch" | "undo" | "screenshot") {
            Err("tidak bisa di dalam batch".to_string())
        } else {
            call(s, name, &args)
        };
        match result {
            Ok(r) => out.push(format!("{}. {name}: {r}", n + 1)),
            Err(e) => {
                s.rollback(mark);
                s.restore_materials(saved);
                return Err(format!("aksi {} ({name}) gagal: {e}. Semua dibatalkan.", n + 1));
            }
        }
    }
    s.commit(mark);
    Ok(out.join("\n"))
}

fn call(s: &mut Scene, name: &str, a: &Args) -> Res {
    let ok = || Ok("OK".to_string());
    match name {
        "list_scene" => {
            let mut b = String::from("indeks | nama | pos,rot,skala | warna | keyframe\n");
            for (i, line) in s.save().lines().skip(1).enumerate() {
                let f: Vec<&str> = line.split(';').collect();
                let color = f[2].parse::<i32>().unwrap_or(0) as u32 & 0xff_ffff;
                b.push_str(&format!("{i} | {} | {} | #{color:06x} | {}\n", f[1], f[5], f[6]));
            }
            return Ok(b);
        }
        "add_object" => {
            let kind = text(a, "type")?.to_lowercase();
            let t = TYPES.iter().position(|x| *x == kind).ok_or(format!("type: {}", TYPES.join(", ")))?;
            return s.add(t).map(|i| format!("Objek dibuat, indeks {i}"));
        }
        "list_library" => return Ok(crate::library::catalog()),
        "add_asset" => {
            let mut at = [0.0; 3];
            vec3(a, "location", &mut at)?;
            let key: String = text(a, "name")?.split_whitespace().collect();
            let ids = s.add_asset(&key, at)?;
            return Ok(format!("{key} dibuat, indeks {}", ids.iter().map(usize::to_string).collect::<Vec<_>>().join(",")));
        }
        "list_materials" => {
            let all = run(s, "materials")?;
            return Ok(all.split(',').filter_map(|m| m.split(':').next()).collect::<Vec<_>>().join(", "));
        }
        "delete_material" => {
            let key: String = text(a, "name")?.split_whitespace().collect();
            run(s, &format!("delmat {key}"))?;
            return ok();
        }
        "undo" => return run(s, "undo").map(|r| format!("undo: {r}")),
        "set_transform" | "set_material" | "apply_material" | "create_material" | "set_tiling" | "save_material"
        | "move_vertex" | "loop_cut" | "list_faces" | "edit_face" | "set_modifier" | "set_group" | "move_group" | "set_keyframe" | "delete_keyframe" | "duplicate_object" | "delete_object" => {}
        _ => return Err("tool tidak dikenal".into()),
    }
    let i = num(a, "index")?;
    exists(s, i)?;
    match name {
        "set_transform" => transform(s, i, a)?,
        "apply_material" => s.apply_preset(i, text(a, "name")?)?,
        "set_tiling" => s.set_tiling(i, real(a, "tiling", 1.0))?,
        "save_material" => {
            s.save_material(i, text(a, "name")?)?;
            return Ok("Tersimpan".into());
        }
        "create_material" => {
            let pattern = text(a, "pattern")?.to_lowercase();
            let id = format!("p-{pattern}-{}-{}-{}", hex(a, "color1")?, hex(a, "color2")?, real(a, "scale", 4.0) as i64);
            s.create_texture(i, &id, real(a, "roughness", 0.6), real(a, "metallic", 0.0))?;
            if a.contains_key("tiling") {
                s.set_tiling(i, real(a, "tiling", 1.0))?;
            }
            if let Some(n) = a.get("save_as").and_then(Value::as_str) {
                s.save_material(i, n)?;
            }
            return Ok(format!("OK, tekstur {id}"));
        }
        "set_material" => {
            let rgb = u32::from_str_radix(&hex(a, "color")?, 16).map_err(|e| e.to_string())?;
            s.set_material(i, (0xff00_0000 | rgb) as i32, real(a, "roughness", 0.5), real(a, "metallic", 0.0))?;
        }
        "set_modifier" => s.set_modifier(i, real(a, "array", 1.0) as u32, real(a, "gap", 2.5), a.get("mirror").and_then(Value::as_bool).unwrap_or(false))?,
        "list_faces" => {
            s.to_mesh(i)?;
            let data = s.objects[i].mesh_data().ok_or("data mesh rusak")?;
            let m = crate::edit::Mesh::parse(data).ok_or("data mesh rusak")?;
            let mut out = String::from("sisi | titik | pusat | normal (koordinat lokal)\n");
            for (n, face) in m.faces.iter().enumerate().take(400) {
                let p: Vec<[f32; 3]> = face.iter().map(|&k| m.points[k]).collect();
                let c = [0, 1, 2].map(|k| p.iter().map(|q| q[k]).sum::<f32>() / p.len() as f32);
                let d = crate::edit::normal(&p);
                out.push_str(&format!("{n} | {face:?} | {:.2},{:.2},{:.2} | {:.2},{:.2},{:.2}\n", c[0], c[1], c[2], d[0], d[1], d[2]));
            }
            return Ok(out);
        }
        "move_vertex" => {
            s.to_mesh(i)?;
            let mut by = [0.0; 3];
            vec3(a, "by", &mut by)?;
            let v = num(a, "vertex")?;
            s.move_points(i, &[v], by)?;
        }
        "loop_cut" => {
            s.to_mesh(i)?;
            let (from, to) = (num(a, "a")?, num(a, "b")?);
            s.loop_cut(i, from, to)?;
        }
        "edit_face" => {
            s.to_mesh(i)?;
            let face = num(a, "face")?;
            s.edit_face(i, &text(a, "op")?.to_lowercase(), face, real(a, "value", 0.0))?;
        }
        "set_group" => s.set_group(i, text(a, "name")?)?,
        "move_group" => {
            let mut by = [0.0; 3];
            vec3(a, "by", &mut by)?;
            s.move_group(i, by, real(a, "factor", 1.0))?;
        }
        "set_keyframe" => {
            let frame = num(a, "frame")?;
            transform(s, i, a)?;
            run(s, &format!("key {i} {frame}"))?;
            return Ok(format!("Keyframe frame {frame}"));
        }
        "delete_keyframe" => {
            let frame = num(a, "frame")?;
            run(s, &format!("unkey {i} {frame}"))?;
        }
        "duplicate_object" => return run(s, &format!("duplicate {i}")).map(|r| format!("indeks {r}")),
        "delete_object" => {
            run(s, &format!("delete {i}"))?;
        }
        _ => return Err("tool tidak dikenal".into()),
    }
    ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(v: Value) -> Args {
        v.as_object().cloned().unwrap()
    }

    fn open() -> Scene {
        let mut s = Scene::new();
        s.command("open t");
        s
    }

    #[test]
    fn batch_is_one_undo_and_rolls_back() {
        let mut s = open();
        let before = s.save();
        let good = obj(json!({"calls":[
            {"name":"add_object","arguments":{"type":"cube"}},
            {"name":"set_keyframe","arguments":{"index":0,"frame":10,"location":[1,2,3]}},
            {"name":"add_asset","arguments":{"name":"tree_oak"}}]}));
        assert!(batch(&mut s, &good).is_ok());
        assert!(s.objects.len() >= 3);
        assert!(s.undo());
        assert!(s.objects.is_empty());
        let bad = obj(json!({"calls":[
            {"name":"add_object","arguments":{"type":"cube"}},
            {"name":"delete_object","arguments":{"index":9}}]}));
        assert!(batch(&mut s, &bad).unwrap_err().contains("aksi 2"));
        assert!(s.objects.is_empty());
        assert_eq!(s.save().lines().count(), before.lines().count());
    }

    #[test]
    fn screenshot_draws_texture() {
        let mut s = open();
        call(&mut s, "add_object", &obj(json!({"type":"cube"}))).unwrap();
        let plain = crate::render::png(&s.save(), 0, 30.0, 20.0, 0.0, 64, 36);
        call(&mut s, "apply_material", &obj(json!({"index":0,"name":"Bata 1"}))).unwrap();
        let brick = crate::render::png(&s.save(), 0, 30.0, 20.0, 0.0, 64, 36);
        assert_eq!(&plain[1..4], b"PNG");
        assert_ne!(plain, brick);
    }

    #[test]
    fn rpc() {
        assert!(handle(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        assert!(handle("rusak").unwrap().contains("-32700"));
        assert!(handle(r#"{"id":1,"method":"tools/list"}"#).unwrap().contains("batch"));
    }
}
