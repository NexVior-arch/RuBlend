//! Blendshape: geser vertex di sekitar titik pusat, dengan bobot yang bisa di-keyframe.
//! Kolom 13 (.m3d): "nama=cx,cy,cz,r,dx,dy,dz=frame:bobot,...^nama=..."

#[derive(Clone)]
pub struct Shape {
    pub name: String,
    /// pusat (x,y,z), radius, geseran (x,y,z); semua di koordinat lokal objek
    pub area: [f32; 7],
    pub keys: Vec<(u32, f32)>,
}

pub fn parse(text: &str) -> Vec<Shape> {
    text.split('^').filter_map(|part| {
        let mut x = part.split('=');
        let name = x.next()?.to_string();
        let area: Vec<f32> = x.next()?.split(',').filter_map(|v| v.parse().ok()).collect();
        let keys = x.next()?.split(',').filter_map(|k| k.split_once(':')).filter_map(|(f, w)| Some((f.parse().ok()?, w.parse().ok()?))).collect();
        Some(Shape { name, area: area.try_into().ok()?, keys })
    }).collect()
}

pub fn write(shapes: &[Shape]) -> String {
    shapes.iter().map(|s| {
        let area: Vec<String> = s.area.iter().map(f32::to_string).collect();
        let keys: Vec<String> = s.keys.iter().map(|(f, w)| format!("{f}:{w}")).collect();
        format!("{}={}={}", s.name, area.join(","), keys.join(","))
    }).collect::<Vec<_>>().join("^")
}

/// Bobot di sebuah frame; linear antar keyframe.
pub fn weight(keys: &[(u32, f32)], frame: f32) -> f32 {
    let Some(next) = keys.iter().position(|k| k.0 as f32 >= frame) else { return keys.last().map_or(0.0, |k| k.1) };
    if next == 0 {
        return keys[0].1;
    }
    let (a, b) = (keys[next - 1], keys[next]);
    a.1 + (b.1 - a.1) * (frame - a.0 as f32) / (b.0 - a.0) as f32
}

pub fn apply(shapes: &[Shape], frame: f32, p: [f32; 3]) -> [f32; 3] {
    let mut out = p;
    for s in shapes {
        let [cx, cy, cz, r, dx, dy, dz] = s.area;
        let d = ((p[0] - cx).powi(2) + (p[1] - cy).powi(2) + (p[2] - cz).powi(2)).sqrt() / r.max(1e-4);
        if d >= 1.0 {
            continue;
        }
        // halus ke tepi radius
        let w = weight(&s.keys, frame) * (1.0 - d * d).powi(2);
        out = [out[0] + dx * w, out[1] + dy * w, out[2] + dz * w];
    }
    out
}
