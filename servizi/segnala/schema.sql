-- Le segnalazioni mandate da Cedro («Segnala un problema»). Database D1 «cedro-segnala».
CREATE TABLE IF NOT EXISTS segnalazioni (
  codice        TEXT PRIMARY KEY,            -- R-7K4P, scelto da Cedro: la coda può rimandarla, arriva una volta sola
  tipo          TEXT NOT NULL,               -- problema | idea | domanda | crash
  oggetto       TEXT NOT NULL,
  testo         TEXT NOT NULL,
  email         TEXT NOT NULL DEFAULT '',
  versione      TEXT NOT NULL DEFAULT '',
  sistema       TEXT NOT NULL DEFAULT '',
  tema          TEXT NOT NULL DEFAULT '',
  lingua        TEXT NOT NULL DEFAULT '',
  pc            TEXT,
  registro      TEXT,
  ha_foto       INTEGER NOT NULL DEFAULT 0,
  creata        INTEGER NOT NULL,            -- secondi Unix, sul PC di chi la manda
  ricevuta      INTEGER NOT NULL,            -- secondi Unix, qui
  installazione TEXT NOT NULL DEFAULT '',
  rete          TEXT NOT NULL DEFAULT '',    -- impronta (sha-256 con sale) dell'indirizzo, solo per i limiti
  stato         TEXT NOT NULL DEFAULT 'nuova', -- nuova | letta | risolta
  nota          TEXT NOT NULL DEFAULT ''     -- di chi legge: «risolta in 0.73.1»
);
CREATE INDEX IF NOT EXISTS segnalazioni_ricevuta ON segnalazioni (ricevuta DESC);
CREATE INDEX IF NOT EXISTS segnalazioni_stato ON segnalazioni (stato, ricevuta DESC);
CREATE INDEX IF NOT EXISTS segnalazioni_rete ON segnalazioni (rete, ricevuta);
CREATE INDEX IF NOT EXISTS segnalazioni_inst ON segnalazioni (installazione, ricevuta);

-- La foto della finestra, a parte: l'elenco resta leggero.
CREATE TABLE IF NOT EXISTS foto (
  codice TEXT PRIMARY KEY REFERENCES segnalazioni (codice) ON DELETE CASCADE,
  jpeg   BLOB NOT NULL
);
