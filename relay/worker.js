// Relay MCP: Claude -> Worker -> aplikasi RuBlend di HP. Butuh binding D1 "DB" dan secret "TOKEN".
const TUNGGU = 25000, JEDA = 500;
const tidur = ms => new Promise(r => setTimeout(r, ms));
const json = (s, status = 200) => new Response(s, { status, headers: { "content-type": "application/json" } });

export default {
  async fetch(req, env) {
    const [, jenis, token, aksi, id] = new URL(req.url).pathname.split("/");
    if (!env.TOKEN || token !== env.TOKEN) return new Response("", { status: 404 });
    const db = env.DB;
    const tunggu = +env.TUNGGU_MS || TUNGGU;

    if (jenis === "mcp") {
      if (req.method !== "POST") return new Response("", { status: 405 });
      const body = await req.text();
      if (body.length > 200000) return new Response("", { status: 413 });
      let pesan;
      try { pesan = JSON.parse(body); } catch { return new Response("", { status: 400 }); }
      if (pesan.id === undefined || pesan.id === null) return new Response(null, { status: 202 });
      const key = crypto.randomUUID();
      await db.prepare("DELETE FROM q WHERE t < ?").bind(Date.now() - 120000).run();
      await db.prepare("INSERT INTO q (id, body, t, diambil) VALUES (?, ?, ?, 0)").bind(key, body, Date.now()).run();
      for (const akhir = Date.now() + tunggu; Date.now() < akhir; await tidur(JEDA)) {
        const row = await db.prepare("SELECT res FROM q WHERE id = ?").bind(key).first();
        if (row && row.res !== null) {
          await db.prepare("DELETE FROM q WHERE id = ?").bind(key).run();
          return json(row.res);
        }
      }
      await db.prepare("DELETE FROM q WHERE id = ?").bind(key).run();
      return json(JSON.stringify({ jsonrpc: "2.0", id: pesan.id, error: { code: -32000, message: "Aplikasi RuBlend di HP tidak menjawab. Buka aplikasi dan nyalakan server." } }));
    }

    if (jenis === "app" && aksi === "next" && req.method === "GET") {
      for (const akhir = Date.now() + tunggu; Date.now() < akhir; await tidur(JEDA)) {
        const row = await db.prepare("UPDATE q SET diambil = 1 WHERE id = (SELECT id FROM q WHERE diambil = 0 ORDER BY t LIMIT 1) RETURNING id, body").first();
        if (row) return new Response(row.body, { headers: { "x-id": row.id } });
      }
      return new Response(null, { status: 204 });
    }

    if (jenis === "app" && aksi === "reply" && req.method === "POST") {
      await db.prepare("UPDATE q SET res = ? WHERE id = ?").bind(await req.text(), id || "").run();
      return new Response(null, { status: 204 });
    }
    return new Response("", { status: 404 });
  }
};
