# Changelog

Tutte le modifiche rilevanti di Sphere Studio. Formato basato su [Keep a Changelog](https://keepachangelog.com/it/1.1.0/), versioni secondo [SemVer](https://semver.org/lang/it/).

## [0.1.2] - 2026-12-27

### Aggiunto
- Cartelle nella libreria: si creano, rinominano ed eliminano, si scelgono durante l'importazione e si possono spostare più panorami insieme. Eliminare una cartella non elimina i panorami.
- Istruzioni per aprire l'app su Mac, in italiano e inglese, dentro il `.dmg`.

## [0.1.1] - 2026-12-27

### Aggiunto
- Notifica quando esce una nuova versione, solo se la accetti al primo avvio o nelle Impostazioni.
- Testi delle licenze dei componenti inclusi, nella cartella `licenses` dell'app.

### Modificato
- L'app si chiama ora **Sphere Studio**. La libreria creata con la 0.1.0 viene spostata automaticamente.
- Senza il tuo consenso l'app non si collega a Internet. Chi ha già salvato le impostazioni mantiene la propria scelta sugli aggiornamenti.
- I JPG esportati non contengono più la posizione GPS, a meno di attivare l'opzione in Esporta.
- Video MP4 su macOS: codifica H.264/H.265 di sistema.

### Corretto
- ffmpeg sostituito con build ridistribuibili: quella per Mac Apple Silicon della 0.1.0 conteneva parti non ridistribuibili. Ora funziona da macOS 11 ed è molto più leggera.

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
