# forbidden-lands-server

Cloud-Server für **Verbotene Lande**: synchronisiert Charaktere zwischen den
Geräten eines Spielers. Später kommen der WSS-Relay der Owlbear-Bridge und die
teilbare **Burg** dazu.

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
Apache-Reverse-Proxy (TLS, `/relay` später über `mod_proxy_wss`).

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
