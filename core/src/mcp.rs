//! Server MCP (JSON-RPC lewat HTTP) di 127.0.0.1.
use crate::scene::Scene;
use serde_json::{json, Map, Value};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TYPES: [&str; 10] = ["cube", "sphere", "cylinder", "cone", "torus", "plane", "sun", "camera", "lamp", "particles"];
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
            "serverInfo": {"name": "rublend", "title": "RuBlend", "version": "0.41", "icons": [{
                "src": format!("data:image/png;base64,{}", crate::material::base64(include_bytes!("../../res/drawable/icon.png"))),
                "mimeType": "image/png"
            }]}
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
            "list" => json!({"type":"array","items":{"type":"object"}}),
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
        tool("add_object", "Tambah bentuk dasar: cube, sphere, cylinder, cone, torus, plane, sun (lampu; rotasi = arah), camera, lamp (point light; posisi = location, terang = scale x, warna = set_material; tampak di screenshot/render), particles (air mancur partikel; scale x = sebaran, y = tinggi, z = ukuran; bergerak menurut frame).", "type:string:!"),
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
        tool("set_keyframe", "Simpan keyframe di frame tertentu (24 fps). Transform yang diisi dipakai untuk frame itu. curve = gerak menuju keyframe berikutnya: smooth, linear, step, ease_in, ease_out, anticipate (ancang-ancang), overshoot (sentakan lewat lalu kembali), bounce.", "index:integer:! frame:integer:! location:vec rotation:vec scale:vec curve:string"),
        tool("delete_keyframe", "Hapus keyframe.", "index:integer:! frame:integer:!"),
        tool("duplicate_object", "Duplikat objek.", "index:integer:!"),
        tool("delete_object", "Hapus objek. Indeks setelahnya bergeser.", "index:integer:!"),
        tool("screenshot", "Gambar preview scene dengan tekstur. frame = pose animasi; yaw/pitch (derajat) dan distance mengatur sudut pandang.", "frame:integer yaw:number pitch:number distance:number wireframe:boolean uv_checker:boolean ggx:boolean shadows:boolean dof:number sky:boolean glow:boolean bounce:boolean noise:number bump:number roughness_variation:boolean softbox:boolean cinematic:boolean camera:boolean fog:number motion_blur:boolean"),
        tool("set_group", "Masukkan objek ke grup bernama name. name kosong = keluar grup.", "index:integer:! name:string:!"),
        tool("move_group", "Geser (by) dan perbesar (factor) seluruh grup milik objek index, termasuk keyframe.", "index:integer:! by:vec factor:number"),
        tool("set_modifier", "Array (1..10 salinan sepanjang X, jarak gap) dan mirror X.", "index:integer:! array:integer gap:number mirror:boolean"),
        tool("list_faces", "Edit mode: daftar sisi objek (indeks, pusat, normal). Objek otomatis dijadikan mesh.", "index:integer:!"),
        tool("edit_face", "Edit mode: op = extrude (value jarak), inset (0..0.95), move (jarak), scale (faktor), subdivide, delete.", "index:integer:! face:integer:! op:string:! value:number"),
        tool("move_vertex", "Edit mode: geser satu titik mesh (indeks dari list_faces) sejauh by.", "index:integer:! vertex:integer:! by:vec:!"),
        tool("loop_cut", "Edit mode: potongan melingkar mulai dari garis antara titik a dan b.", "index:integer:! a:integer:! b:integer:!"),
        tool("add_bones", "Buat banyak tulang sekaligus (sampai 2000). Tiap item: {name, head:[x,y,z], tail:[x,y,z], parent (nama, kosong = akar)}. y ke atas.", "bones:list:!"),
        tool("add_humanoid", "Buat kerangka manusia 17 tulang (pinggul, perut, dada, leher, kepala, lengan_atas/lengan_bawah/tangan/paha/betis/kaki _kiri/_kanan). fingers=true menambah 30 tulang jari: jari_{jempol,telunjuk,tengah,manis,kelingking}{1,2,3}_{kiri,kanan}.", "height:number fingers:boolean"),
        tool("set_particles", "Ganti jenis objek particles: fountain, fire, smoke, rain, snow, explosion, sparks, studio (sprite = kanvas Studio Efek, buat dulu dengan fx_draw), trail (ekor mengikuti gerak emitter; gabungkan dengan follow_bone). amount = pengali jumlah, speed = pengali kecepatan, start/end = frame aktif, fade = lama memudar (frame). Untuk trail: speed = panjang ekor, scale z = lebar, set_material = warna. Scale x = sebaran, y = tinggi, z = ukuran. Cek dengan screenshot di beberapa frame.", "index:integer:! preset:string:! amount:number speed:number start:integer end:integer fade:integer"),
        tool("subdivide", "Subdivision surface Catmull-Clark: haluskan objek. levels 1..3.", "index:integer:! levels:integer"),
        tool("find_object", "Cari indeks objek dari namanya (nama tetap, indeks bisa bergeser). Panggil sebelum mengubah objek lama.", "name:string:!"),
        tool("check_scene", "Cek objek yang saling menimpa serta yang terlalu kecil atau besar. Panggil setelah menyusun scene. Untuk tes animasi, screenshot beberapa frame dengan camera=true.", ""),
        tool("contact_sheet", "Cek GERAKAN: beberapa frame (maks 8) dalam satu gambar, urut kiri ke kanan lalu bawah. camera=true memakai kamera scene.", "frames:vec:! camera:boolean yaw:number pitch:number distance:number"),
        tool("follow_bone", "Constraint (dipanggang jadi keyframe): objek menempel di ujung tulang selama frame start..end. Mis. emitter trail di tangan.", "index:integer:! bone:string:! start:integer:! end:integer:!"),
        tool("snap_to_ground", "Turunkan/naikkan objek supaya bagian terbawahnya menempel lantai y=0.", "index:integer:!"),
        tool("fx_keep", "Simpan kanvas Studio Efek saat ini sebagai sprite milik emitter particles (preset studio atau trail). Tersimpan di project; tiap emitter bisa beda gambar.", "index:integer:!"),
        tool("set_material_key", "Keyframe opacity (0..1) dan emissive (0..2, menyala) objek. Tampak di screenshot dan video.", "index:integer:! frame:integer:! opacity:number emissive:number"),
        tool("roughen", "Buat permukaan kasar/penyok.", "index:integer:! amount:number:!"),
        tool("simplify", "Kurangi polygon (low poly). cell = jarak titik yang digabung, mis. 0.3.", "index:integer:! cell:number:!"),
        tool("set_mirror", "Jadikan permukaan datar (plane lantai, air) memantulkan scene. strength 0..1. Lihat lewat screenshot atau video.", "index:integer:! strength:number"),
        tool("set_smooth", "Smooth shading: bola, silinder, karakter tidak terlihat kotak-kotak. Untuk siluet lebih bulat, subdivide dulu. on=false mematikan.", "index:integer:! on:boolean"),
        tool("run_script", "Jalankan skrip Rhai untuk membangun scene dengan bebas (loop, rumus, fungsi). Panggil tool lain dengan tool(nama, #{argumen}), hasilnya teks; print() untuk keluaran. Contoh: for x in 0..10 { tool(\"add_object\", #{type: \"cube\"}); tool(\"set_transform\", #{index: x, location: [x * 1.5, 0.0, 0.0]}); } Indeks objek baru ada di hasil tool. Bentuk bebas: susun teks OBJ lalu import_obj. Gagal = semua dibatalkan.", "script:string:!"),
        tool("set_water", "Jadikan objek (mis. plane) permukaan air yang membiaskan benda di belakangnya; bergerak menurut frame. Lihat lewat screenshot.", "index:integer:!"),
        tool("scatter", "Instance scattering: sebar count salinan objek secara acak dalam radius (x,z), dengan putaran dan ukuran acak.", "index:integer:! count:integer:! radius:number:! seed:integer"),
        tool("add_blendshape", "Buat blendshape (ekspresi): vertex dalam radius dari center digeser sebesar offset, koordinat lokal objek. Nama sama bisa dipanggil berkali-kali (mis. dua sudut bibir). Objek butuh vertex cukup rapat; cek list_faces.", "index:integer:! name:string:! center:vec:! radius:number:! offset:vec:!"),
        tool("set_blendshape", "Keyframe bobot blendshape (0 = netral, 1 = penuh) di frame tertentu.", "index:integer:! name:string:! frame:integer:! weight:number:!"),
        tool("two_bone_ik", "IK dua tulang: putar upper dan lower supaya ujung lower sampai ke target (koordinat dunia), lalu simpan keyframe.", "upper:string:! lower:string:! target:vec:! frame:integer:!"),
        tool("three_point_lighting", "Tambah 3 point light (key, fill, back) mengelilingi titik asal. size = radius; lihat hasil dengan screenshot.", "size:number"),
        tool("list_bones", "Daftar tulang: nama, induk, pangkal, ujung.", ""),
        tool("auto_bind", "Ikat kaku tiap objek bentuk ke tulang terdekat (cocok untuk karakter berbagian seperti Roblox).", ""),
        tool("bind", "Ikat objek ke tulang. mode rigid (satu tulang di bone) atau skin (kulit halus, otomatis; bone boleh daftar dipisah koma atau kosong = semua). mode none = lepas.", "index:integer:! mode:string:! bone:string"),
        tool("pose_bones", "Animasi: pasang keyframe banyak tulang sekaligus. Tiap item: {bone, frame, rotation:[x,y,z] derajat, location:[x,y,z] geser}. 24 fps; gerak antar keyframe otomatis halus (ease). Cek dengan screenshot frame.", "poses:list:!"),
        tool("import_obj", "Impor teks file OBJ. Bagian o/g jadi objek terpisah dalam satu grup. Ukuran terbesar dijadikan 3, berdiri di lantai. Maks 5000 sisi.", "name:string:! text:string:!"),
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
            let on = |k: &str| a.get(k).and_then(Value::as_bool) == Some(true);
            crate::render::FX.with(|f| f.set(crate::render::Fx { wireframe: on("wireframe"), uv_checker: on("uv_checker"), ggx: on("ggx"), shadows: on("shadows"), sky: on("sky"), glow: on("glow"), bounce: on("bounce"), noise: real(a, "noise", 0.0).clamp(0.0, 1.5), bump: real(a, "bump", 0.0).clamp(0.0, 2.0), rough_var: on("roughness_variation"), softbox: on("softbox"), cinematic: on("cinematic"), fog: real(a, "fog", 0.0).clamp(0.0, 3.0), motion_blur: on("motion_blur"), dof: real(a, "dof", 0.0).clamp(0.0, 5.0) }));
            let data = s.save();
            // relay membatasi besar balasan: kecilkan gambar bila PNG terlalu besar
            let mut png = Vec::new();
            for (w, h) in [(640, 360), (480, 270), (320, 180), (240, 135)] {
                png = if on("camera") {
                    crate::render::render(&data, frame, w, h)
                } else {
                    crate::render::png(&data, frame, real(a, "yaw", 40.0), real(a, "pitch", 28.0), real(a, "distance", 0.0), w, h)
                };
                if png.len() <= 140_000 {
                    break;
                }
            }
            crate::render::FX.with(|f| f.set(Default::default()));
            Ok(json!({"type":"image","data":crate::material::base64(&png),"mimeType":"image/png"}))
        }
        "batch" => batch(s, a).map(|t| json!({"type":"text","text":t})),
        "find_object" => {
            let wanted = a.get("name").and_then(Value::as_str).unwrap_or("");
            let found: Vec<String> = s.save().lines().skip(1).enumerate()
                .filter_map(|(i, l)| l.split(';').nth(1).filter(|n| n.contains(wanted)).map(|n| format!("{i} {n}")))
                .take(50).collect();
            Ok(json!({"type":"text","text":found.join("\n")}))
        }
        "contact_sheet" => {
            let frames: Vec<i64> = a.get("frames").and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_f64().map(|x| x as i64)).take(8).collect()).unwrap_or_default();
            if frames.is_empty() {
                return Err("frames wajib, mis. [1,6,12,18]".into());
            }
            let view = (a.get("camera").and_then(Value::as_bool) != Some(true))
                .then(|| (real(a, "yaw", 40.0), real(a, "pitch", 28.0), real(a, "distance", 0.0)));
            let data = s.save();
            let mut png = Vec::new();
            for (w, h) in [(240, 135), (160, 90)] {
                png = crate::render::sheet(&data, &frames, view, w, h);
                if png.len() <= 140_000 {
                    break;
                }
            }
            Ok(json!({"type":"image","data":crate::material::base64(&png),"mimeType":"image/png"}))
        }
        "check_scene" => Ok(json!({"type":"text","text":crate::render::check(&s.save())})),
        "run_script" => crate::script::run(s, a.get("script").and_then(Value::as_str).unwrap_or("")).map(|t| json!({"type":"text","text":t})),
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

pub(crate) fn call(s: &mut Scene, name: &str, a: &Args) -> Res {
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
        "add_humanoid" => {
            let height = real(a, "height", 3.0).clamp(0.1, 100.0);
            let mut list = crate::rig::humanoid(height);
            if a.get("fingers").and_then(Value::as_bool) == Some(true) {
                list.extend(crate::rig::fingers(height));
            }
            s.add_bones(&list)?;
            return Ok("Kerangka dibuat. Cek list_bones.".into());
        }
        "add_blendshape" | "set_blendshape" => {
            let i = num(a, "index")? as usize;
            let label: String = a.get("name").and_then(Value::as_str).unwrap_or("").chars().filter(|c| c.is_alphanumeric() || *c == '_').take(40).collect();
            if label.is_empty() { return Err("name wajib".into()); }
            let mut shapes = s.shapes(i)?;
            if name == "add_blendshape" {
                let vec = |k: &str| -> Result<Vec<f32>, String> {
                    let v: Vec<f32> = a.get(k).and_then(Value::as_array).map(|v| v.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect()).unwrap_or_default();
                    if v.len() == 3 { Ok(v) } else { Err(format!("{k} wajib [x,y,z]")) }
                };
                let (c, d) = (vec("center")?, vec("offset")?);
                let keys = shapes.iter().find(|x| x.name == label).map_or(Vec::new(), |x| x.keys.clone());
                shapes.push(crate::shape::Shape { name: label, area: [c[0], c[1], c[2], real(a, "radius", 0.5), d[0], d[1], d[2]], keys });
            } else {
                let (frame, weight) = (num(a, "frame")? as u32, real(a, "weight", 1.0));
                let mut found = false;
                for x in shapes.iter_mut().filter(|x| x.name == label) {
                    x.keys.retain(|k| k.0 != frame);
                    x.keys.push((frame, weight));
                    x.keys.sort_by_key(|k| k.0);
                    found = true;
                }
                if !found { return Err(format!("blendshape {label} tidak ada")); }
            }
            s.set_shapes(i, &shapes);
            return Ok("Blendshape disimpan".into());
        }
        "set_particles" => {
            let i = num(a, "index")? as usize;
            let preset = a.get("preset").and_then(Value::as_str).unwrap_or("");
            let spec = format!("{preset}:{},{},{},{},{}", real(a, "amount", 1.0), real(a, "speed", 1.0), real(a, "start", 0.0), real(a, "end", 0.0), real(a, "fade", 0.0));
            s.set_preset(i, &spec)?;
            return Ok("Preset partikel dipasang".into());
        }
        "set_water" => {
            let i = num(a, "index")? as usize;
            s.set_water(i)?;
            return Ok("Objek jadi air".into());
        }
        "scatter" => {
            let i = num(a, "index")? as usize;
            let count = (num(a, "count")? as usize).clamp(1, 200);
            let radius = real(a, "radius", 3.0).clamp(0.1, 500.0);
            let mut seed = a.get("seed").and_then(Value::as_u64).unwrap_or(1) as u32 | 1;
            let mut rnd = move || {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as f32 / u32::MAX as f32
            };
            let base = s.transform_of(i)?;
            for _ in 0..count {
                let new: usize = run(s, &format!("duplicate {i}"))?.split_whitespace().last().and_then(|x| x.parse().ok()).ok_or("gagal duplikat")?;
                let (angle, reach, size) = (rnd() * std::f32::consts::TAU, rnd().sqrt() * radius, 0.7 + rnd() * 0.6);
                run(s, &format!("set {new} {} {} {} {} {} {} {} {} {}", base[0] + angle.cos() * reach, base[1], base[2] + angle.sin() * reach,
                    base[3], base[4] + rnd() * 360.0, base[5], base[6] * size, base[7] * size, base[8] * size))?;
            }
            return Ok(format!("{count} salinan disebar"));
        }
        "two_bone_ik" => {
            let frame = (num(a, "frame")? as u32).max(1); // frame 0 = pose diam
            let name = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let goal: Vec<f32> = a.get("target").and_then(Value::as_array).ok_or("target wajib [x,y,z]")?.iter().filter_map(|v| v.as_f64().map(|x| x as f32)).collect();
            if goal.len() != 3 { return Err("target wajib [x,y,z]".into()); }
            let mut bones = s.bones();
            let find = |n: &str| bones.iter().position(|b| b.name == n).ok_or(format!("tulang {n} tidak ada"));
            let (up, low) = (find(&name("upper"))?, find(&name("lower"))?);
            if bones[low].parent != bones[up].name { return Err("lower harus anak dari upper".into()); }
            let error = |b: &[crate::rig::Bone]| {
                let tip = crate::rig::deform(&format!("b:{}", b[low].name), b, &crate::rig::matrices(b), b[low].tail);
                (0..3).map(|k| (tip[k] - goal[k]).powi(2)).sum::<f32>().sqrt()
            };
            // pencarian numerik 6 sudut, langkah makin kecil
            let (mut best, mut step) = (error(&bones), 45.0f32);
            while step > 0.1 {
                let mut better = false;
                for (bone, axis) in [up, low].into_iter().flat_map(|b| (3..6).map(move |x| (b, x))) {
                    for delta in [step, -step] {
                        bones[bone].pose[axis] += delta;
                        let e = error(&bones);
                        if e < best - 1e-5 { best = e; better = true; break; }
                        bones[bone].pose[axis] -= delta;
                    }
                }
                if !better { step *= 0.5; }
            }
            let poses: Vec<_> = [up, low].iter().map(|&i| (frame, bones[i].name.clone(), None, Some([bones[i].pose[3], bones[i].pose[4], bones[i].pose[5]]))).collect();
            s.pose_bones(&poses)?;
            return Ok(format!("IK selesai, sisa jarak {best:.3}"));
        }
        "three_point_lighting" => {
            let r = real(a, "size", 4.0).clamp(0.5, 100.0);
            // posisi (x, y, z) dan terang: key, fill, back
            for (x, y, z, power) in [(0.8, 0.9, 0.8, 1.0), (-1.0, 0.4, 0.6, 0.4), (-0.2, 0.9, -1.0, 0.7)] {
                let i = s.add(10)?;
                let power = power * (1.0 + 0.15 * r * r * 2.0) * 0.4;
                run(s, &format!("set {i} {} {} {} 0 0 0 {power} 1 1", x * r, y * r, z * r))?;
            }
            return Ok("3 lampu ditambahkan (key, fill, back)".into());
        }
        "add_bones" => {
            let list = a.get("bones").and_then(Value::as_array).ok_or("bones wajib array")?;
            let mut bones = Vec::new();
            for item in list {
                let item = item.as_object().ok_or("tiap tulang harus objek")?;
                let (mut head, mut tail) = ([0.0; 3], [0.0; 3]);
                if !item.contains_key("head") || !item.contains_key("tail") {
                    return Err("head dan tail wajib".into());
                }
                vec3(item, "head", &mut head)?;
                vec3(item, "tail", &mut tail)?;
                bones.push((text(item, "name")?.to_string(), item.get("parent").and_then(Value::as_str).unwrap_or("").to_string(), head, tail));
            }
            s.add_bones(&bones)?;
            return Ok(format!("{} tulang dibuat", bones.len()));
        }
        "list_bones" => {
            return Ok(s.bones().iter().map(|b| format!("{} | induk {} | {:?} -> {:?}", b.name, if b.parent.is_empty() { "-" } else { &b.parent }, b.head, b.tail)).collect::<Vec<_>>().join("\n"));
        }
        "auto_bind" => return s.auto_bind().map(|n| format!("{n} objek diikat")),
        "pose_bones" => {
            let list = a.get("poses").and_then(Value::as_array).ok_or("poses wajib array")?;
            let mut poses = Vec::new();
            for item in list {
                let item = item.as_object().ok_or("tiap pose harus objek")?;
                let part = |key: &str| -> Result<Option<[f32; 3]>, String> {
                    let mut v = [0.0; 3];
                    vec3(item, key, &mut v)?;
                    Ok(item.contains_key(key).then_some(v))
                };
                poses.push((num(item, "frame")? as u32, text(item, "bone")?.to_string(), part("location")?, part("rotation")?));
            }
            s.pose_bones(&poses)?;
            return Ok(format!("{} pose disimpan", poses.len()));
        }
        "import_obj" => {
            let name: String = text(a, "name")?.split_whitespace().collect::<Vec<_>>().join(" ");
            let first = s.import_obj(&name, text(a, "text")?)?;
            return Ok(format!("Diimpor, indeks {first} sampai {}", s.objects.len() - 1));
        }
        "add_object" => {
            let kind = text(a, "type")?.to_lowercase();
            let t = TYPES.iter().position(|x| *x == kind).ok_or(format!("type: {}", TYPES.join(", ")))?;
            return s.add(if t >= 8 { t + 2 } else { t }).map(|i| format!("Objek dibuat, indeks {i}"));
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
        | "move_vertex" | "loop_cut" | "list_faces" | "edit_face" | "set_modifier" | "set_group" | "move_group" | "bind" | "set_keyframe" | "delete_keyframe" | "duplicate_object" | "delete_object" | "subdivide" | "follow_bone" | "snap_to_ground" | "fx_keep" | "set_material_key" | "roughen" | "simplify" | "set_mirror" | "set_smooth" => {}
        _ => return Err("tool tidak dikenal".into()),
    }
    let i = num(a, "index")?;
    exists(s, i)?;
    match name {
        "fx_keep" => {
            s.set_field(i as usize, 13, crate::particles::keep_sprite())?;
            return Ok("Sprite disimpan di emitter".into());
        }
        "set_material_key" => {
            let frame = num(a, "frame")? as u32;
            let old = s.field(i as usize, 14)?;
            let mut parts = old.split('|').map(String::from);
            let mut out = [parts.next().unwrap_or_default(), parts.next().unwrap_or_default()];
            for (n, key) in ["opacity", "emissive"].iter().enumerate() {
                let Some(value) = a.get(*key).and_then(Value::as_f64) else { continue };
                let mut keys: std::collections::BTreeMap<u32, String> = out[n].split(',').filter_map(|k| k.split_once(':')).filter_map(|(f, v)| Some((f.parse().ok()?, v.to_string()))).collect();
                keys.insert(frame, value.to_string());
                out[n] = keys.iter().map(|(f, v)| format!("{f}:{v}")).collect::<Vec<_>>().join(",");
            }
            s.set_field(i as usize, 14, out.join("|"))?;
            return Ok("Keyframe material disimpan".into());
        }
        "roughen" => {
            s.to_mesh(i as usize)?;
            s.roughen(i as usize, real(a, "amount", 0.2).clamp(0.0, 10.0))?;
            return Ok("Permukaan dikasarkan".into());
        }
        "simplify" => {
            s.to_mesh(i as usize)?;
            s.simplify(i as usize, real(a, "cell", 0.3).clamp(0.01, 100.0))?;
            return Ok("Polygon dikurangi".into());
        }
        "set_mirror" => {
            s.set_field(i as usize, 12, format!("mirror:{}", real(a, "strength", 0.5).clamp(0.05, 1.0)))?;
            return Ok("Permukaan memantulkan".into());
        }
        "set_smooth" => {
            let on = a.get("on").and_then(Value::as_bool) != Some(false);
            s.set_field(i as usize, 15, if on { "1".into() } else { String::new() })?;
            return Ok("Smooth shading diatur".into());
        }
        "follow_bone" => {
            let i = i as usize;
            let bone = a.get("bone").and_then(Value::as_str).unwrap_or("");
            let (start, end) = (num(a, "start")? as u32, num(a, "end")? as u32);
            let data = s.save();
            for frame in start..=end.min(start + 600) {
                let mut bones = s.bones();
                for b in &mut bones {
                    let keys = data.lines().filter_map(|l| {
                        let f: Vec<&str> = l.split(';').collect();
                        (f.first() == Some(&"9") && f.get(1) == Some(&b.name.as_str())).then(|| crate::rig::parse_keys(f.get(6).unwrap_or(&"")))
                    }).next().unwrap_or_default();
                    if let Some(pose) = crate::rig::sample(&keys, frame as f32) {
                        b.pose = pose;
                    }
                }
                let b = bones.iter().find(|b| b.name == bone).ok_or(format!("tulang {bone} tidak ada"))?;
                let p = crate::rig::deform(&format!("b:{bone}"), &bones, &crate::rig::matrices(&bones), b.tail);
                let mut t = s.transform_of(i)?;
                t[..3].copy_from_slice(&p);
                let text: Vec<String> = t.iter().map(f32::to_string).collect();
                run(s, &format!("set {i} {}", text.join(" ")))?;
                run(s, &format!("key {i} {frame}"))?;
            }
            return Ok("Keyframe mengikuti tulang dibuat".into());
        }
        "snap_to_ground" => {
            let i = i as usize;
            let low = crate::render::lowest(&s.save(), i).ok_or("objek tidak punya bentuk")?;
            let mut t = s.transform_of(i)?;
            t[1] -= low;
            let text: Vec<String> = t.iter().map(f32::to_string).collect();
            run(s, &format!("set {i} {}", text.join(" ")))?;
            return Ok(format!("Digeser {:.3}", -low));
        }
        "subdivide" => {
            s.to_mesh(i as usize)?;
            s.subdivide(i as usize, a.get("levels").and_then(Value::as_u64).unwrap_or(1) as usize)?;
            return Ok("Mesh dihaluskan".into());
        }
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
        "bind" => {
            let bone = a.get("bone").and_then(Value::as_str).unwrap_or("").replace(", ", ",");
            let spec = match text(a, "mode")? {
                "rigid" => format!("b:{bone}"),
                "skin" => format!("s:{bone}"),
                "none" => String::new(),
                _ => return Err("mode: rigid, skin, atau none".into()),
            };
            s.bind(&[(i, spec)])?;
        }
        "set_keyframe" => {
            let frame = num(a, "frame")?;
            transform(s, i, a)?;
            let curve = match a.get("curve").and_then(Value::as_str) {
                Some(c) => Some(crate::rig::CURVES.iter().position(|x| *x == c).ok_or("curve tidak dikenal")?),
                None => None,
            };
            run(s, &format!("key {i} {frame}"))?;
            if let Some(c) = curve {
                s.set_curve(i, frame as u32, c);
            }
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

#[cfg(test)]
mod extra_tool_tests {
    #[test]
    fn fingers_and_three_point() {
        let mut s = crate::scene::Scene::new();
        let mut a = super::Args::new();
        a.insert("fingers".into(), true.into());
        super::call(&mut s, "add_humanoid", &a).unwrap();
        assert_eq!(s.bones().len(), 47);
        super::call(&mut s, "three_point_lighting", &Default::default()).unwrap();
        assert_eq!(s.save().matches("Lamp.").count(), 3);
    }
}

#[cfg(test)]
mod fx_tests {
    #[test]
    fn ik_and_effects() {
        let mut s = crate::scene::Scene::new();
        super::call(&mut s, "add_humanoid", &Default::default()).unwrap();
        let args = serde_json::json!({"upper":"lengan_atas_kiri","lower":"lengan_bawah_kiri","target":[0.6,2.0,0.4],"frame":1});
        let out = super::call(&mut s, "two_bone_ik", args.as_object().unwrap()).unwrap();
        let left: f32 = out.rsplit(' ').next().unwrap().parse().unwrap();
        assert!(left < 0.25, "{out}");
        s.add(0).unwrap();
        let shot = || crate::render::png(&s.save(), 0, 30.0, 30.0, 8.0, 160, 90);
        let plain = shot();
        for fx in [(true, false, false, false, 0.0), (false, true, false, false, 0.0), (false, false, false, false, 2.0)] {
            crate::render::FX.with(|f| f.set(crate::render::Fx { wireframe: fx.0, uv_checker: fx.1, ggx: fx.2, shadows: fx.3, dof: fx.4, ..Default::default() }));
            assert_ne!(plain, shot());
        }
        crate::render::FX.with(|f| f.set(crate::render::Fx { shadows: true, ggx: true, ..Default::default() }));
        shot();
    }
}

#[cfg(test)]
mod shape_tests {
    #[test]
    fn blendshape_moves_vertices() {
        let mut s = crate::scene::Scene::new();
        s.add(1).unwrap();
        let mut call = |n: &str, v: serde_json::Value| super::call(&mut s, n, v.as_object().unwrap()).unwrap();
        call("add_blendshape", serde_json::json!({"index":0,"name":"senyum","center":[0,0,1],"radius":1.5,"offset":[0,0,1]}));
        call("set_blendshape", serde_json::json!({"index":0,"name":"senyum","frame":1,"weight":0}));
        call("set_blendshape", serde_json::json!({"index":0,"name":"senyum","frame":12,"weight":1}));
        let shot = |f| crate::render::png(&s.save(), f, 90.0, 0.0, 6.0, 128, 72);
        assert_ne!(shot(1), shot(12));
    }
}

#[cfg(test)]
mod sky_tests {
    #[test]
    fn sky_glow_bounce_change_picture() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        let shot = || crate::render::png(&s.save(), 0, 30.0, 25.0, 7.0, 160, 90);
        let plain = shot();
        for (sky, bounce) in [(true, false), (false, true)] {
            crate::render::FX.with(|f| f.set(crate::render::Fx { sky, bounce, ..Default::default() }));
            assert_ne!(plain, shot());
        }
        crate::render::FX.with(|f| f.set(crate::render::Fx { sky: true, glow: true, ..Default::default() }));
        shot();
    }
}

#[cfg(test)]
mod detail_tests {
    #[test]
    fn detail_effects_and_scatter() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        let args = serde_json::json!({"index":0,"count":5,"radius":4});
        super::call(&mut s, "scatter", args.as_object().unwrap()).unwrap();
        assert_eq!(s.save().lines().count(), 7);
        let shot = |s: &crate::scene::Scene| crate::render::png(&s.save(), 1, 30.0, 35.0, 12.0, 160, 90);
        let plain = shot(&s);
        for (noise, bump) in [(1.0, 0.0), (0.0, 1.0)] {
            crate::render::FX.with(|f| f.set(crate::render::Fx { noise, bump, rough_var: true, softbox: true, shadows: true, ggx: true, ..Default::default() }));
            assert_ne!(plain, shot(&s));
        }
        crate::render::FX.with(|f| f.set(Default::default()));
        s.set_water(0).unwrap();
        assert_ne!(plain, shot(&s));
    }
}

#[cfg(test)]
mod check_tests {
    #[test]
    fn overlap_is_reported() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        s.add(0).unwrap();
        assert!(crate::render::check(&s.save()).contains("menimpa: 0"));
    }
}

#[cfg(test)]
mod fog_tests {
    #[test]
    fn fog_and_script_fx() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        let shot = || crate::render::png(&s.save(), 0, 30.0, 25.0, 20.0, 160, 90);
        let plain = shot();
        crate::render::FX.with(|f| f.set(crate::render::Fx { fog: 2.0, ..Default::default() }));
        assert_ne!(plain, shot());
        crate::render::FX.with(|f| f.set(Default::default()));
        crate::script::run(&mut s, r#"tool("fx_clear", #{});"#).unwrap();
    }
}

#[cfg(test)]
mod sheet_tests {
    #[test]
    fn sheet_and_tint() {
        let mut s = crate::scene::Scene::new();
        s.add(0).unwrap();
        let png = crate::render::sheet(&s.save(), &[1, 2, 3, 4, 5], None, 80, 45);
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 320);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 90);
        assert_eq!(crate::particles::tint([200., 100., 0.], 0xff0000ff)[0], 0.0);
        crate::script::run(&mut s, r#"print(tool("check_scene", #{}));"#).unwrap();
    }
}

#[cfg(test)]
mod follow_tests {
    #[test]
    fn follow_ground_trail() {
        let mut s = crate::scene::Scene::new();
        crate::script::run(&mut s, r#"tool("add_object", #{type: "cube"}); tool("snap_to_ground", #{index: 0}); tool("add_object", #{type: "particles"}); tool("add_humanoid", #{}); tool("follow_bone", #{index: 1, bone: "tangan_kiri", start: 1, end: 5}); tool("set_particles", #{index: 1, preset: "trail", start: 2});"#).unwrap();
        assert!(crate::render::lowest(&s.save(), 0).unwrap().abs() < 0.01);
        assert!(crate::particles::dots("trail:1,1,2,0", &[0.0; 9], 1.0, &[]).is_empty());
        assert!(s.save().contains("trail:"));
    }
}

#[cfg(test)]
mod material_key_tests {
    #[test]
    fn opacity_sprite_and_mesh_tools() {
        let mut s = crate::scene::Scene::new();
        s.add(1).unwrap();
        let mut call = |n: &str, v: serde_json::Value| super::call(&mut s, n, v.as_object().unwrap()).unwrap();
        call("set_material_key", serde_json::json!({"index":0,"frame":1,"opacity":1.0}));
        call("set_material_key", serde_json::json!({"index":0,"frame":10,"opacity":0.1,"emissive":1.0}));
        call("roughen", serde_json::json!({"index":0,"amount":0.2}));
        call("simplify", serde_json::json!({"index":0,"cell":0.3}));
        let shot = |f| crate::render::png(&s.save(), f, 30.0, 25.0, 7.0, 160, 90);
        assert_ne!(shot(1), shot(10));
        assert_eq!(crate::particles::read_sprite(&crate::particles::keep_sprite()).unwrap().len(), 4096);
    }
}

#[cfg(test)]
mod mirror_tests {
    #[test]
    fn mirror_reflects() {
        let mut s = crate::scene::Scene::new();
        crate::script::run(&mut s, r#"tool("add_object", #{type: "plane"}); tool("set_transform", #{index: 0, scale: [4, 1, 4]}); tool("add_object", #{type: "cube"}); tool("set_transform", #{index: 1, location: [0, 1, 0]});"#).unwrap();
        let shot = |s: &crate::scene::Scene| crate::render::png(&s.save(), 0, 30.0, 35.0, 10.0, 160, 90);
        let plain = shot(&s);
        s.set_field(0, 12, "mirror:0.8".into()).unwrap();
        assert_ne!(plain, shot(&s));
    }
}

#[cfg(test)]
mod smooth_tests {
    #[test]
    fn smooth_changes_sphere() {
        let mut s = crate::scene::Scene::new();
        s.add(1).unwrap();
        let shot = |s: &crate::scene::Scene| crate::render::png(&s.save(), 0, 30.0, 25.0, 5.0, 160, 90);
        let flat = shot(&s);
        s.set_field(0, 15, "1".into()).unwrap();
        assert_ne!(flat, shot(&s));
    }
}
