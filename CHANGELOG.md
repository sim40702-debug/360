# Changelog

Tutte le modifiche rilevanti di DJI Sphere Studio. Formato basato su [Keep a Changelog](https://keepachangelog.com/it/1.1.0/), versioni secondo [SemVer](https://semver.org/lang/it/).

## [0.1.0] - 2026-12-24

Prima versione pubblica, open source con licenza MIT.

### Aggiunto
- Importazione di panorami JPG, JPEG, TIFF e PNG (equirettangolari, anche ritagliati con GPano) e di cartelle con gli scatti originali DJI Sphere; lettura EXIF/XMP DJI, raggruppamento degli scatti e verifica della completezza del set. Gli originali non vengono mai modificati.
- Motore di assemblaggio in Rust: geometria dal gimbal DJI, ottimizzazione dell'allineamento sulle sovrapposizioni, compensazione di esposizione e colore, fusione delle giunzioni, ricostruzione del cielo e uscita equirettangolare 360°×180°; i risultati non validi vengono rifiutati con un messaggio chiaro.
- Editor 360° (WebGL): rotazione, zoom, trackpad, schermo intero, rotazione automatica con velocità regolabile, vista iniziale, correzione dell'orizzonte e regolazioni di esposizione, contrasto e saturazione non distruttive.
- Esportazione JPG 360° con EXIF e XMP GPano, TIFF e PNG con metadati panoramici, video MP4 360° H.264/H.265 con metadati sferici, pacchetto HTML offline con archivio ZIP.
- Libreria locale SQLite con anteprime, ricerca, filtri, ordinamento, rinomina ed eliminazione (nel Cestino).
- Interfaccia in italiano e inglese, tema scuro.
- Aggiornamenti firmati da GitHub Releases: ricerca automatica all'avvio (disattivabile) o manuale, installazione e riavvio con un clic, link alla pagina delle release.
- Script `npm run build:mac` per compilare l'app e i .dmg sul Mac con un solo comando.
- Disinstallazione completa dall'app (Impostazioni → Disinstallazione). La versione portabile per Windows non si auto-elimina (comportamento che gli antivirus scambiano per malware): rimuove i dati e apre la cartella da cancellare.
