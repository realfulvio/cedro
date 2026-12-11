// segnala.cedrolabs.app: riceve le segnalazioni di Cedro («Segnala un problema») e le fa leggere a chi lo fa.
//
//   POST /api/segnala            da Cedro, senza chiave (limiti: per installazione, per rete, al giorno)
//   GET  /                       la pagina per leggerle (chiede la chiave)
//   GET  /api/elenco?stato=…     elenco                         chiave di lettura o completa
//   GET  /api/s/:codice          una segnalazione intera        chiave di lettura o completa
//   GET  /api/foto/:codice       la foto della finestra (JPEG)  chiave di lettura o completa
//   POST /api/stato/:codice      {stato, nota}                  chiave completa
//
// Segreti (wrangler secret put): CHIAVE (completa), CHIAVE_LETTURA (sola lettura, per i thread di Claude),
// SALE (per l'impronta dell'indirizzo). Facoltativi: EMAIL (binding send_email) con EMAIL_DA ed EMAIL_A,
// NTFY (indirizzo di un argomento ntfy per la notifica sul telefono).

const LIMITE_ORA_INSTALLAZIONE = 5;
const LIMITE_ORA_RETE = 10;
const LIMITE_GIORNO = 300;
const MAX_CORPO = 4 * 1024 * 1024;
const MAX_FOTO = 2 * 1024 * 1024 - 1024;
const MAX_REGISTRO = 300 * 1024;
const TIPI = ["problema", "idea", "domanda", "crash"];
const STATI = ["nuova", "letta", "risolta"];

export default {
  async fetch(req, env, ctx) {
    const url = new URL(req.url);
    try {
      if (url.pathname === "/api/segnala" && req.method === "POST") return await ricevi(req, env, ctx);
      if (url.pathname === "/" && req.method === "GET") return new Response(PAGINA, { headers: { "content-type": "text/html; charset=utf-8", "cache-control": "no-store", "x-frame-options": "DENY", "referrer-policy": "no-referrer", "content-security-policy": "default-src 'self'; img-src 'self' blob:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'" } });
      if (url.pathname === "/salute") return json({ ok: true });
      if (url.pathname.startsWith("/api/")) {
        const chi = autorizza(req, env);
        if (!chi) return json({ errore: "chiave mancante o sbagliata" }, 401);
        if (url.pathname === "/api/elenco" && req.method === "GET") return await elenco(url, env);
        let m = url.pathname.match(/^\/api\/s\/(R-[A-Z0-9]{6})$/);
        if (m && req.method === "GET") return await una(m[1], env);
        m = url.pathname.match(/^\/api\/foto\/(R-[A-Z0-9]{6})$/);
        if (m && req.method === "GET") return await foto(m[1], env);
        m = url.pathname.match(/^\/api\/stato\/(R-[A-Z0-9]{6})$/);
        if (m && req.method === "POST") {
          if (chi !== "completa") return json({ errore: "serve la chiave completa" }, 403);
          return await cambiaStato(m[1], req, env);
        }
      }
      return json({ errore: "non trovato" }, 404);
    } catch (e) {
      console.error(e);
      return json({ errore: "errore del servizio" }, 500);
    }
  },
};

function json(o, status = 200) {
  return new Response(JSON.stringify(o), { status, headers: { "content-type": "application/json; charset=utf-8", "cache-control": "no-store" } });
}

// ------------------------------------------------------------------------------------------------
// Da Cedro

async function ricevi(req, env, ctx) {
  if (!req.headers.get("x-cedro")) return json({ errore: "non viene da Cedro" }, 400);
  const lung = Number(req.headers.get("content-length") || 0);
  if (lung > MAX_CORPO) return json({ errore: "segnalazione troppo grande" }, 413);
  const testoCorpo = await req.text();
  if (testoCorpo.length > MAX_CORPO) return json({ errore: "segnalazione troppo grande" }, 413);
  let s;
  try { s = JSON.parse(testoCorpo); } catch { return json({ errore: "segnalazione illeggibile" }, 400); }

  const str = (k, max) => (typeof s[k] === "string" ? s[k] : "").slice(0, max);
  const codice = str("codice", 8);
  if (!/^R-[2-9A-HJKMNP-Z]{6}$/.test(codice)) return json({ errore: "codice non valido" }, 400);
  const tipo = TIPI.includes(s.tipo) ? s.tipo : "problema";
  const oggetto = str("oggetto", 200).trim();
  const testo = str("testo", 20000).trim();
  if (!oggetto && !testo) return json({ errore: "manca l'oggetto" }, 400);
  let email = str("email", 200).trim();
  if (email && !/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) email = "";
  const registro = typeof s.registro === "string" ? s.registro.slice(-MAX_REGISTRO) : null;
  const pc = typeof s.pc === "string" ? s.pc.slice(0, 10000) : null;
  let jpeg = null;
  if (typeof s.foto === "string" && s.foto.length) {
    try { jpeg = Uint8Array.from(atob(s.foto), (c) => c.charCodeAt(0)); } catch { return json({ errore: "foto illeggibile" }, 400); }
    if (jpeg.length > MAX_FOTO) return json({ errore: "foto troppo grande" }, 413);
    if (jpeg[0] !== 0xff || jpeg[1] !== 0xd8) return json({ errore: "la foto non è un JPEG" }, 400);
  }
  const installazione = /^[0-9a-f]{16}$/.test(s.installazione) ? s.installazione : "";
  const ora = Math.floor(Date.now() / 1000);
  const rete = await impronta((req.headers.get("cf-connecting-ip") || "") + (env.SALE || ""));

  // Già arrivata (la coda di Cedro la rimanda se la risposta si è persa): va bene così.
  const c = await env.DB.prepare("SELECT 1 FROM segnalazioni WHERE codice = ?").bind(codice).first();
  if (c) return json({ ok: true, codice, gia: true });

  const conta = await env.DB.prepare(
    "SELECT (SELECT COUNT(*) FROM segnalazioni WHERE installazione = ?1 AND ?1 != '' AND ricevuta > ?3) AS inst, (SELECT COUNT(*) FROM segnalazioni WHERE rete = ?2 AND ricevuta > ?3) AS rete, (SELECT COUNT(*) FROM segnalazioni WHERE ricevuta > ?4) AS giorno"
  ).bind(installazione, rete, ora - 3600, ora - 86400).first();
  if (conta.inst >= LIMITE_ORA_INSTALLAZIONE || conta.rete >= LIMITE_ORA_RETE || conta.giorno >= LIMITE_GIORNO) {
    return json({ errore: "troppe segnalazioni in poco tempo: riprovo più tardi" }, 429);
  }

  const passi = [
    env.DB.prepare(
      "INSERT OR IGNORE INTO segnalazioni (codice, tipo, oggetto, testo, email, versione, sistema, tema, lingua, pc, registro, ha_foto, creata, ricevuta, installazione, rete) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)"
    ).bind(codice, tipo, oggetto || testo.slice(0, 80), testo, email, str("versione", 40), str("sistema", 200), str("tema", 40), str("lingua", 8), pc, registro, jpeg ? 1 : 0, Number.isFinite(s.creata) ? Math.floor(s.creata) : ora, ora, installazione, rete),
  ];
  if (jpeg) passi.push(env.DB.prepare("INSERT OR REPLACE INTO foto (codice, jpeg) VALUES (?, ?)").bind(codice, jpeg));
  await env.DB.batch(passi);
  ctx.waitUntil(notifica(env, { codice, tipo, oggetto: oggetto || testo.slice(0, 80), testo, email, versione: str("versione", 40), sistema: str("sistema", 200), tema: str("tema", 40), foto: !!jpeg }));
  return json({ ok: true, codice });
}

async function impronta(t) {
  const h = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(t));
  return [...new Uint8Array(h)].slice(0, 12).map((b) => b.toString(16).padStart(2, "0")).join("");
}

const NOMI_TIPO = { problema: "Non va", idea: "Idea", domanda: "Domanda", crash: "Chiusura improvvisa" };

async function notifica(env, s) {
  const titolo = `[Cedro ${s.versione}] ${NOMI_TIPO[s.tipo] || s.tipo}: ${s.oggetto}`.replace(/[\r\n]+/g, " ").slice(0, 180);
  const corpo = `${s.testo}\n\n${s.codice} · Cedro ${s.versione} · ${s.sistema} · tema ${s.tema}${s.foto ? " · con foto" : ""}${s.email ? `\nRispondi a: ${s.email}` : ""}\n\nhttps://segnala.cedrolabs.app/#${s.codice}\n`;
  const lavori = [];
  if (env.NTFY) {
    lavori.push(fetch(env.NTFY, { method: "POST", body: corpo.slice(0, 3000), headers: { Title: encodeURIComponent(titolo).length > titolo.length ? "Segnalazione da Cedro" : titolo, Tags: s.tipo === "crash" ? "boom" : "speech_balloon", Click: `https://segnala.cedrolabs.app/#${s.codice}` } }).catch((e) => console.error("ntfy", e)));
  }
  if (env.EMAIL && env.EMAIL_DA && env.EMAIL_A) {
    lavori.push(mandaEmail(env, titolo, corpo, s.email).catch((e) => console.error("email", e)));
  }
  await Promise.all(lavori);
}

async function mandaEmail(env, titolo, corpo, rispondiA) {
  const { EmailMessage } = await import("cloudflare:email");
  const b64 = (t) => btoa(String.fromCharCode(...new TextEncoder().encode(t)));
  const righe = [
    `From: Cedro segnalazioni <${env.EMAIL_DA}>`,
    `To: <${env.EMAIL_A}>`,
    `Subject: =?UTF-8?B?${b64(titolo)}?=`,
    `Message-ID: <${crypto.randomUUID()}@${env.EMAIL_DA.split("@")[1]}>`,
    `Date: ${new Date().toUTCString()}`,
    "MIME-Version: 1.0",
    "Content-Type: text/plain; charset=utf-8",
    "Content-Transfer-Encoding: base64",
  ];
  if (rispondiA) righe.push(`Reply-To: <${rispondiA}>`);
  const raw = righe.join("\r\n") + "\r\n\r\n" + b64(corpo).replace(/.{76}/g, "$&\r\n") + "\r\n";
  await env.EMAIL.send(new EmailMessage(env.EMAIL_DA, env.EMAIL_A, raw));
}

// ------------------------------------------------------------------------------------------------
// Per chi legge

function uguali(a, b) {
  if (!a || !b || a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i++) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}

function autorizza(req, env) {
  const h = req.headers.get("authorization") || "";
  const k = h.startsWith("Bearer ") ? h.slice(7).trim() : "";
  if (uguali(k, env.CHIAVE)) return "completa";
  if (uguali(k, env.CHIAVE_LETTURA)) return "lettura";
  return null;
}

async function elenco(url, env) {
  const stato = url.searchParams.get("stato");
  const prima = Number(url.searchParams.get("prima")) || 9e12;
  let q = "SELECT codice, tipo, oggetto, versione, sistema, tema, stato, nota, ha_foto, ricevuta, email != '' AS con_email FROM segnalazioni WHERE ricevuta < ?";
  const args = [prima];
  if (STATI.includes(stato)) { q += " AND stato = ?"; args.push(stato); }
  else if (stato === "aperte") q += " AND stato != 'risolta'";
  q += " ORDER BY ricevuta DESC LIMIT 200";
  const { results } = await env.DB.prepare(q).bind(...args).all();
  const conti = await env.DB.prepare("SELECT stato, COUNT(*) AS n FROM segnalazioni GROUP BY stato").all();
  const n = { nuova: 0, letta: 0, risolta: 0 };
  for (const r of conti.results) n[r.stato] = r.n;
  return json({ segnalazioni: results, conti: n });
}

async function una(codice, env) {
  const r = await env.DB.prepare("SELECT codice, tipo, oggetto, testo, email, versione, sistema, tema, lingua, pc, registro, ha_foto, creata, ricevuta, installazione, stato, nota FROM segnalazioni WHERE codice = ?").bind(codice).first();
  if (!r) return json({ errore: "non trovata" }, 404);
  const altre = await env.DB.prepare("SELECT COUNT(*) AS n FROM segnalazioni WHERE installazione = ? AND installazione != '' AND codice != ?").bind(r.installazione, codice).first();
  r.altre_dallo_stesso_pc = altre.n;
  return json(r);
}

async function foto(codice, env) {
  const r = await env.DB.prepare("SELECT jpeg FROM foto WHERE codice = ?").bind(codice).first();
  if (!r) return json({ errore: "niente foto" }, 404);
  return new Response(new Uint8Array(r.jpeg), { headers: { "content-type": "image/jpeg", "cache-control": "private, max-age=86400" } });
}

async function cambiaStato(codice, req, env) {
  let b;
  try { b = await req.json(); } catch { return json({ errore: "illeggibile" }, 400); }
  if (!STATI.includes(b.stato)) return json({ errore: "stato non valido" }, 400);
  const nota = typeof b.nota === "string" ? b.nota.slice(0, 500) : null;
  const r = nota === null
    ? await env.DB.prepare("UPDATE segnalazioni SET stato = ? WHERE codice = ?").bind(b.stato, codice).run()
    : await env.DB.prepare("UPDATE segnalazioni SET stato = ?, nota = ? WHERE codice = ?").bind(b.stato, nota, codice).run();
  if (!r.meta.changes) return json({ errore: "non trovata" }, 404);
  return json({ ok: true });
}

// ------------------------------------------------------------------------------------------------
// La pagina

const PAGINA = `<!doctype html>
<html lang="it"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="robots" content="noindex,nofollow"><title>Segnalazioni di Cedro</title>
<style>
:root{--bg:#F5F2F9;--sf:#fff;--ink:#2B1F38;--mut:#6A5E79;--line:#E6DEEE;--brand:#793FCB;--co:#E0444F;--leaf:#14845B;color-scheme:light dark}
@media(prefers-color-scheme:dark){:root{--bg:#130F19;--sf:#1C1724;--ink:#EDE7F4;--mut:#A99EB8;--line:#352B44;--brand:#A982EE;--leaf:#3CC48D}}
*{box-sizing:border-box;min-width:0}body{margin:0;background:var(--bg);color:var(--ink);font:15.5px/1.5 Figtree,"Segoe UI",system-ui,sans-serif}
button,input,textarea{font:inherit}button{cursor:pointer}
.top{display:flex;flex-wrap:wrap;gap:10px 14px;align-items:center;padding:12px 18px;background:linear-gradient(90deg,#2B1D3B,#1B1325);color:#F4EFFA;position:sticky;top:0;z-index:2}
.top h1{font-size:19px;margin:0;font-weight:800}.ico{width:34px;height:34px;border-radius:10px;display:grid;place-items:center;background:linear-gradient(160deg,#FF9A62,#E0444F);box-shadow:0 6px 14px -6px #E0444F}
.ico svg{width:19px;height:19px;stroke:#fff;fill:none;stroke-width:2;stroke-linecap:round;stroke-linejoin:round}
.f{margin-left:auto;display:flex;gap:6px;flex-wrap:wrap}.f button{border:0;font-weight:700;font-size:13.5px;padding:6px 12px;border-radius:14px;background:rgba(255,255,255,.08);color:#D9CFE6;min-height:34px}
.f button[aria-pressed=true]{background:#FFB86B;color:#2B1F38}
.g{display:grid;grid-template-columns:minmax(280px,380px) minmax(0,1fr);min-height:calc(100vh - 58px)}
@media(max-width:820px){.g{grid-template-columns:1fr}.det{border-top:1px solid var(--line)}}
.list{border-right:1px solid var(--line);background:var(--sf)}
.it{display:grid;grid-template-columns:10px minmax(0,1fr) auto;gap:10px;padding:12px 16px;border:0;border-bottom:1px solid var(--line);background:none;color:inherit;text-align:left;width:100%;align-items:start}
.it[aria-current=true]{box-shadow:inset 3px 0 0 var(--co);background:color-mix(in srgb,var(--co) 7%,transparent)}
.it.r{opacity:.62}.nd{width:9px;height:9px;border-radius:50%;margin-top:7px}.it b{display:block;font-size:15px;line-height:1.3}
.it small{color:var(--mut);font-size:13px}.it time{font-size:12.5px;color:var(--mut);white-space:nowrap}
.tag{display:inline-block;font-weight:700;font-size:11.5px;padding:1px 7px;border-radius:7px;margin-right:5px}
.t-problema{background:#FFE3E0;color:#B42F38}.t-idea{background:#E3F6EC;color:#14845B}.t-domanda{background:#E6EEFF;color:#2B5FC9}.t-crash{background:#2B1F38;color:#FFB86B}
.det{padding:20px 24px;display:grid;gap:16px;align-content:start}
.det h2{font-size:22px;margin:0;line-height:1.2}.meta{display:flex;flex-wrap:wrap;gap:6px}
.meta span{font-size:13px;font-weight:600;background:color-mix(in srgb,var(--brand) 10%,var(--sf));border-radius:8px;padding:3px 9px}
.q{white-space:pre-wrap;background:color-mix(in srgb,var(--co) 6%,var(--sf));border:1px solid color-mix(in srgb,var(--co) 22%,var(--line));border-radius:12px;padding:12px 14px}
.shot img{max-width:100%;border-radius:10px;border:1px solid var(--line);display:block}
pre{font:12.5px/1.5 ui-monospace,Consolas,monospace;background:#18121F;color:#DCD3E8;border-radius:10px;padding:10px 12px;overflow:auto;max-height:420px;margin:0;white-space:pre}
pre .e{color:#FF8A8A}pre .w{color:#FFC86B}
.acts{display:flex;gap:8px;flex-wrap:wrap}.btn{min-height:42px;padding:0 16px;border-radius:11px;border:1.5px solid var(--line);background:var(--sf);color:var(--ink);font-weight:700}
.btn.pr{border:0;color:#fff;background:linear-gradient(90deg,#5B6CF0,#7B5CF0)}.btn.ok{border:0;color:#fff;background:linear-gradient(90deg,#1E8A55,#3DCB8A)}
.login{max-width:420px;margin:12vh auto;background:var(--sf);border:1px solid var(--line);border-radius:16px;padding:24px;display:grid;gap:12px}
.login input,.nota{border:1.5px solid var(--line);border-radius:10px;padding:10px 12px;background:var(--bg);color:var(--ink);width:100%}
.vuoto{color:var(--mut);padding:30px}h3{margin:0;font-size:15px}
:focus-visible{outline:3px solid #A982EE;outline-offset:2px}
</style></head><body>
<div id="login" class="login" hidden><h1 style="margin:0;font-size:22px">Segnalazioni di Cedro</h1><p style="margin:0;color:var(--mut)">Scrivi la chiave per leggerle.</p>
<form id="lf"><input id="k" type="password" autocomplete="current-password" aria-label="Chiave"><p></p><button class="btn pr" style="width:100%">Entra</button></form><p id="lerr" style="color:var(--co);margin:0"></p></div>
<div id="app" hidden>
<div class="top"><div class="ico"><svg viewBox="0 0 24 24"><path d="M4 5h16v11H9l-5 4z"/><path d="M12 8v4M12 14.5v.01"/></svg></div><h1>Segnalazioni di Cedro</h1>
<div class="f" id="f"><button data-s="nuova">Nuove</button><button data-s="aperte">Aperte</button><button data-s="">Tutte</button><button data-s="risolta">Risolte</button><button id="esci">Esci</button></div></div>
<div class="g"><div class="list" id="list"></div><div class="det" id="det"><p class="vuoto">Scegli una segnalazione.</p></div></div></div>
<script>
{
const $=(id)=>document.getElementById(id);
const esc=(t)=>String(t??"").replace(/[&<>"']/g,(c)=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const NOMI={problema:"Non va",idea:"Idea",domanda:"Domanda",crash:"Crash"};
const COL={nuova:"#E0444F",letta:"#FFB86B",risolta:"transparent"};
let chiave="";try{chiave=localStorage.getItem("k")||""}catch{}
let filtro="aperte",scelta=location.hash.slice(1),dati=null,fotoUrl=null;
async function api(p,o={}){const r=await fetch(p,{...o,headers:{...(o.headers||{}),authorization:"Bearer "+chiave}});if(r.status===401){esci();throw new Error("chiave")}return r}
function esci(){chiave="";try{localStorage.removeItem("k")}catch{};$("app").hidden=true;$("login").hidden=false}
function quando(s){const d=new Date(s*1000),o=new Date();return d.toDateString()===o.toDateString()?d.toLocaleTimeString("it-IT",{hour:"2-digit",minute:"2-digit"}):d.toLocaleDateString("it-IT",{day:"numeric",month:"short"})}
async function carica(){
  const r=await api("/api/elenco?stato="+encodeURIComponent(filtro));const j=await r.json();
  document.querySelectorAll("#f button[data-s]").forEach(b=>{b.setAttribute("aria-pressed",b.dataset.s===filtro);const n={nuova:j.conti.nuova,aperte:j.conti.nuova+j.conti.letta,"":j.conti.nuova+j.conti.letta+j.conti.risolta,risolta:j.conti.risolta}[b.dataset.s];b.textContent=b.textContent.replace(/ \\d+$/,"")+" "+n});
  document.title=(j.conti.nuova?"("+j.conti.nuova+") ":"")+"Segnalazioni di Cedro";
  $("list").innerHTML=j.segnalazioni.length?j.segnalazioni.map(s=>'<button class="it'+(s.stato==="risolta"?" r":"")+'" data-c="'+esc(s.codice)+'" aria-current="'+(s.codice===scelta)+'"><i class="nd" style="background:'+COL[s.stato]+'"></i><span><b>'+esc(s.oggetto)+'</b><small><span class="tag t-'+esc(s.tipo)+'">'+esc(NOMI[s.tipo]||s.tipo)+'</span>'+esc(s.versione)+' · '+esc((s.sistema||"").split(" ").slice(0,3).join(" "))+' · '+esc(s.tema)+(s.nota?' · '+esc(s.nota):'')+'</small></span><time>'+quando(s.ricevuta)+'</time></button>').join(""):'<p class="vuoto">Nessuna segnalazione qui.</p>';
  if(scelta&&!dati)apri(scelta);
}
async function apri(c){
  scelta=c;history.replaceState(null,"","#"+c);document.querySelectorAll(".it").forEach(b=>b.setAttribute("aria-current",b.dataset.c===c));
  const r=await api("/api/s/"+c);if(!r.ok){$("det").innerHTML='<p class="vuoto">Non trovata.</p>';return}
  const s=dati=await r.json();
  if(fotoUrl){URL.revokeObjectURL(fotoUrl);fotoUrl=null}
  const reg=(s.registro||"").split("\\n").map(l=>{const e=esc(l);return /errore|PANIC|panic/i.test(l)?'<span class="e">'+e+'</span>':/avviso|warn/i.test(l)?'<span class="w">'+e+'</span>':e}).join("\\n");
  $("det").innerHTML='<div><h2>'+esc(s.oggetto)+'</h2><div class="meta" style="margin-top:8px"><span>'+esc(s.codice)+'</span><span class="tag t-'+esc(s.tipo)+'" style="margin:0">'+esc(NOMI[s.tipo])+'</span><span>'+new Date(s.ricevuta*1000).toLocaleString("it-IT")+'</span><span>Cedro '+esc(s.versione)+'</span><span>'+esc(s.sistema)+'</span><span>tema '+esc(s.tema)+'</span><span>'+esc(s.lingua)+'</span>'+(s.email?'<span>risposta a: '+esc(s.email)+'</span>':'')+(s.altre_dallo_stesso_pc?'<span>'+s.altre_dallo_stesso_pc+' altre dallo stesso PC</span>':'')+'<span>stato: '+esc(s.stato)+(s.nota?' · '+esc(s.nota):'')+'</span></div></div>'+
  (s.testo?'<div class="q">'+esc(s.testo)+'</div>':'')+
  (s.ha_foto?'<div class="shot"><h3>Foto della finestra</h3><img id="img" alt="Foto della finestra di Cedro" style="margin-top:6px"></div>':'')+
  (s.registro?'<div><h3>Registro</h3><pre id="reg" style="margin-top:6px">'+reg+'</pre></div>':'')+
  (s.pc?'<div><h3>Dati del PC</h3><pre style="margin-top:6px">'+esc(s.pc)+'</pre></div>':'')+
  '<div class="acts"><button class="btn pr" data-a="letta">Segna come letta</button><input class="nota" id="nota" placeholder="Nota, es. risolta in 0.73.1" style="max-width:260px" value="'+esc(s.nota)+'"><button class="btn ok" data-a="risolta">Risolta</button><button class="btn" data-a="nuova">Riapri</button>'+(s.email?'<a class="btn" style="display:inline-grid;place-items:center;text-decoration:none" href="mailto:'+esc(s.email)+'?subject='+encodeURIComponent("Re: "+s.oggetto+" ("+s.codice+")")+'">Rispondi per email</a>':'')+'<button class="btn" data-a="copia">Copia per Claude</button></div>';
  if(s.ha_foto){const f=await api("/api/foto/"+c);if(f.ok){fotoUrl=URL.createObjectURL(await f.blob());$("img").src=fotoUrl}}
  const pre=$("reg");if(pre)pre.scrollTop=pre.scrollHeight;
  if(s.stato==="nuova")stato("letta",true);
}
async function stato(st,quieto){const nota=$("nota")?$("nota").value:"";const r=await api("/api/stato/"+scelta,{method:"POST",headers:{"content-type":"application/json"},body:JSON.stringify(st==="risolta"?{stato:st,nota}:{stato:st})});if(r.ok){if(dati)dati.stato=st;carica();if(!quieto)apri(scelta)}}
function copia(){const s=dati;const t="Segnalazione "+s.codice+" ("+NOMI[s.tipo]+") da Cedro "+s.versione+", "+s.sistema+", tema "+s.tema+"\\n\\n## "+s.oggetto+"\\n\\n"+s.testo+"\\n\\n## Registro (ultime righe)\\n\\n"+String.fromCharCode(96,96,96)+"\\n"+(s.registro||"").split("\\n").slice(-120).join("\\n")+"\\n"+String.fromCharCode(96,96,96)+"\\n\\n## PC\\n\\n"+(s.pc||"");navigator.clipboard.writeText(t).then(()=>{const b=document.querySelector('[data-a=copia]');b.textContent="Copiata"})}
$("list").addEventListener("click",e=>{const b=e.target.closest(".it");if(b)apri(b.dataset.c)});
$("det").addEventListener("click",e=>{const b=e.target.closest("[data-a]");if(!b)return;if(b.dataset.a==="copia")copia();else stato(b.dataset.a)});
$("f").addEventListener("click",e=>{const b=e.target.closest("button");if(!b)return;if(b.id==="esci")return esci();filtro=b.dataset.s;carica()});
$("lf").addEventListener("submit",async e=>{e.preventDefault();chiave=$("k").value.trim();const r=await fetch("/api/elenco?stato=nuova",{headers:{authorization:"Bearer "+chiave}});if(r.ok){try{localStorage.setItem("k",chiave)}catch{};parti()}else $("lerr").textContent="Chiave sbagliata."});
function parti(){$("login").hidden=true;$("app").hidden=false;carica()}
if(chiave)parti();else $("login").hidden=false;
setInterval(()=>{if(chiave&&!document.hidden)carica().catch(()=>{})},60000);
}
</script></body></html>`;
