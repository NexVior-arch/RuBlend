// Relay MCP publik: Claude -> Worker -> aplikasi RuBlend di HP. Cukup binding D1 "DB"; tabel dibuat otomatis.
// Token acak dari tiap aplikasi adalah kuncinya. Database hanya menyimpan hash-nya.
const TUNGGU = 25000, JEDA = 500;
const tidur = ms => new Promise(r => setTimeout(r, ms));
const json = (s, status = 200) => new Response(s, { status, headers: { "content-type": "application/json" } });
let siap = false;
async function buatTabel(db) {
  if (siap) return;
  await db.prepare("CREATE TABLE IF NOT EXISTS antre (id TEXT PRIMARY KEY, tk TEXT NOT NULL, body TEXT NOT NULL, res TEXT, t INTEGER NOT NULL, diambil INTEGER NOT NULL)").run();
  await db.prepare("CREATE INDEX IF NOT EXISTS antre_tk ON antre (tk, diambil, t)").run();
  await db.prepare("CREATE TABLE IF NOT EXISTS hadir (tk TEXT PRIMARY KEY, t INTEGER NOT NULL)").run();
  siap = true;
}
const hash = async s => [...new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s)))].map(b => b.toString(16).padStart(2, "0")).join("");

export default {
  async fetch(req, env) {
    const [, jenis, token, aksi, id] = new URL(req.url).pathname.split("/");
    if (!/^[A-Za-z0-9_-]{20,64}$/.test(token || "") || (jenis !== "mcp" && jenis !== "app")) return new Response("", { status: 404 });
    const db = env.DB;
    const tunggu = +env.TUNGGU_MS || TUNGGU;
    await buatTabel(db);
    const tk = await hash(token);

    if (jenis === "mcp") {
      if (req.method !== "POST") return new Response("", { status: 405 });
      const body = await req.text();
      if (body.length > 200000) return new Response("", { status: 413 });
      let pesan;
      try { pesan = JSON.parse(body); } catch { return new Response("", { status: 400 }); }
      if (pesan.id === undefined || pesan.id === null) return new Response(null, { status: 202 });
      const gagal = () => json(JSON.stringify({ jsonrpc: "2.0", id: pesan.id, error: { code: -32000, message: "Aplikasi RuBlend di HP tidak menjawab. Buka aplikasi dan nyalakan server." } }));
      const ada = await db.prepare("SELECT t FROM hadir WHERE tk = ?").bind(tk).first();
      if (!ada || Date.now() - ada.t > 60000) return gagal();
      const key = crypto.randomUUID();
      await db.prepare("DELETE FROM antre WHERE t < ?").bind(Date.now() - 120000).run();
      await db.prepare("INSERT INTO antre (id, tk, body, t, diambil) VALUES (?, ?, ?, ?, 0)").bind(key, tk, body, Date.now()).run();
      for (const akhir = Date.now() + tunggu; Date.now() < akhir; await tidur(JEDA)) {
        const row = await db.prepare("SELECT res FROM antre WHERE id = ?").bind(key).first();
        if (row && row.res !== null) {
          await db.prepare("DELETE FROM antre WHERE id = ?").bind(key).run();
          return json(row.res);
        }
      }
      await db.prepare("DELETE FROM antre WHERE id = ?").bind(key).run();
      return gagal();
    }

    if (jenis === "app" && aksi === "next" && req.method === "GET") {
      await db.prepare("INSERT INTO hadir (tk, t) VALUES (?, ?) ON CONFLICT(tk) DO UPDATE SET t = excluded.t").bind(tk, Date.now()).run();
      for (const akhir = Date.now() + tunggu; Date.now() < akhir; await tidur(JEDA)) {
        const row = await db.prepare("UPDATE antre SET diambil = 1 WHERE id = (SELECT id FROM antre WHERE tk = ? AND diambil = 0 ORDER BY t LIMIT 1) RETURNING id, body").bind(tk).first();
        if (row) return new Response(row.body, { headers: { "x-id": row.id } });
      }
      return new Response(null, { status: 204 });
    }

    if (jenis === "app" && aksi === "reply" && req.method === "POST") {
      const balas = await req.text();
      if (balas.length > 1900000) return new Response("", { status: 413 });
      await db.prepare("UPDATE antre SET res = ? WHERE id = ? AND tk = ?").bind(balas, id || "", tk).run();
      return new Response(null, { status: 204 });
    }
    return new Response("", { status: 404 });
  }
};
