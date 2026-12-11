# Ricezione di «Segnala un problema»

Worker Cloudflare con database D1 su `https://segnala.cedrolabs.app`.

- `POST /api/segnala`: le segnalazioni che arrivano da Cedro (niente chiavi nell'app: limiti per
  installazione, per rete e al giorno; foto JPEG fino a ~2 MB, registro fino a 300 KB).
- `GET /`: la pagina dove si leggono (si entra con la chiave).
- `GET /api/elenco`, `/api/s/<codice>`, `/api/foto/<codice>`: lettura (chiave completa o di sola lettura).
- `POST /api/stato/<codice>`: letta, risolta, nota (solo chiave completa).

## Pubblicare

```sh
cd servizi/segnala
npx wrangler d1 execute cedro-segnala --remote --file schema.sql   # solo la prima volta
npx wrangler secret put CHIAVE           # chiave completa (pagina e stato)
npx wrangler secret put CHIAVE_LETTURA   # chiave di sola lettura (per chi aiuta a leggerle)
npx wrangler secret put SALE             # sale per l'impronta della rete (mai l'IP in chiaro)
npx wrangler deploy
```

Avvisi facoltativi per ogni segnalazione nuova: `NTFY` (argomento di ntfy.sh) e/o `EMAIL`
(indirizzo verificato in Email Routing, con il binding `send_email` in `wrangler.toml`).

Prova in locale: `.dev.vars` con `CHIAVE`, `CHIAVE_LETTURA`, `SALE`, poi
`npx wrangler d1 execute cedro-segnala --local --file schema.sql` e `npx wrangler dev`;
da Cedro `CEDRO_SEGNALA_URL=http://localhost:8787/api/segnala`.
