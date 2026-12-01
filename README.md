# forbidden-lands-server

Cloud-Server für **Verbotene Lande**: synchronisiert Charaktere zwischen den
Geräten eines Spielers. Enthält außerdem den **WSS-Relay** der Owlbear-Bridge
(Leitung `<->` Kopplung von App und Extension). Die teilbare **Burg** kommt
später dazu.

## Überblick

- Rust (axum + SeaORM), Datenbank **MariaDB**.
- **Registrierung nur per CLI am Server**: `player add` erzeugt ein Secret, das
  einmalig ausgegeben wird. Adresse und Secret werden in der App eingetragen.
- **Jeder Spieler sieht nur seine eigenen Charaktere** — der Server scoped jede
  Abfrage auf den angemeldeten Spieler.
- Der Server ist **schema-agnostisch**: Charakterzustand und Bild werden als
  opaker Text gespeichert.

## Starten (Docker Compose)

```bash
cp .env.example .env      # Passwörter anpassen
docker compose up -d --build
```

Server läuft dann auf `http://127.0.0.1:8787`. In Produktion steht davor ein
Apache-Reverse-Proxy (TLS). Der Relay ist unter `/bridge/relay` erreichbar; ein
Apache-vHost-Template liegt unter `deploy/apache-relay.conf`.

## Lokaler Dev-Stack (Test)

Eigenständiger Stack mit festen Dev-Zugängen (kein `.env`), veröffentlichtem
DB-Port und eigenem Volume — zum Testen von Auto-Sync und Konflikten:

```bash
cd forbidden_lands_server
docker compose -f docker-compose.dev.yml -p fl-dev up -d --build
curl http://127.0.0.1:8787/health                 # {"status":"ok",...}

# Spieler anlegen; das Secret wird einmalig ausgegeben (in die App eintragen):
docker compose -f docker-compose.dev.yml -p fl-dev run --rm server player add "Dev"

# Logs / Stopp / Daten zurücksetzen:
docker compose -f docker-compose.dev.yml -p fl-dev logs -f server
docker compose -f docker-compose.dev.yml -p fl-dev down
docker compose -f docker-compose.dev.yml -p fl-dev down -v
```

In der App (Branch `feature/cloud-sync`) als Serveradresse
`http://127.0.0.1:8787` und das Secret aus `player add` eintragen.

### Einen Konflikt gezielt provozieren

So zeigt der neue Vergleichsdialog etwas an: den Serverstand hochsetzen, damit
die App danach mit einem veralteten `baseRev` schiebt (→ 409).

```bash
SECRET='<secret>'; BASE=http://127.0.0.1:8787
curl -s -H "Authorization: Bearer $SECRET" $BASE/v1/characters      # id + rev merken
curl -s -X PUT -H "Authorization: Bearer $SECRET" -H 'Content-Type: application/json' \
  -d '{"name":"Dev","baseRev":<rev>,"deleted":false,"payload":"{\"name\":\"Dev\",\"notes\":\"vom Server\"}"}' \
  $BASE/v1/characters/<id>
```

Danach den Charakter in der App ändern; der nächste Abgleich erhält 409 und
bietet „Vergleichen“ an.

## Relay der Owlbear-Bridge

App (Host) und Extension (Client) verbinden sich **ausgehend** und werden über
den Kopplungscode gepaart — das umgeht Chromes Local-Network-Access-Blockade
gegen `ws://localhost`:

```
GET /bridge/relay?token=<Kopplungscode>&role=host|client   (WebSocket)
```

Das Relay leitet nur Text durch und kennt das Protokoll nicht; es meldet jeder
Seite, ob die Gegenseite da/weg ist (`{"type":"peer","connected":true|false}`).
Die Kopplung ist damit reihenfolge-unabhängig. Verbindungen und Nachrichten
werden geloggt (Rolle + **gehashter** Code), nicht im Klartext.

## Spieler registrieren

```bash
docker compose run --rm server player add "Anna"   # druckt das Secret einmal
docker compose exec server player list
docker compose exec server player remove "Anna"
```

## Entwicklung ohne Docker

```bash
export DATABASE_URL='mysql://forbidden_lands:bitte-aendern@127.0.0.1:3306/forbidden_lands'
cargo run -- player add "Anna"
cargo run -- serve
cargo test
```

## API (v1)

| Route | Zweck |
|---|---|
| `GET /health` | Status/Version, ohne Auth |
| `GET /v1/characters` | Liste der eigenen Charaktere |
| `GET /v1/characters/{id}` | Zustand eines Charakters |
| `PUT /v1/characters/{id}` | Zustand hochladen (`baseRev`/409) |
| `GET /v1/characters/{id}/picture` | Bild |
| `PUT /v1/characters/{id}/picture` | Bild hochladen (`baseRev`/409) |

Alle Routen außer `/health` erwarten `Authorization: Bearer <secret>`.
