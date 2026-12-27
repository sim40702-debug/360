# Architettura tecnica

## Scelte principali

| Scelta | Motivo |
|---|---|
| **Tauri 2 + Rust** (al posto di Electron) | Installer compatti (≈30 MB con ffmpeg incluso, contro >150 MB di un equivalente Electron), uso di RAM ridotto, elaborazione nativa multi-thread delle immagini molto grandi, nessun Chromium incluso. WebView di sistema: WebKit su macOS, WebView2 su Windows, WebKitGTK su Linux. |
| **React 19 + TypeScript + Vite** | Interfaccia a pagine, tipizzata, build veloce. |
| **Three.js (WebGL2), visualizzatore proprio** | Controllo completo su tassellatura delle texture (panorami 16K oltre il limite GPU), caricamento progressivo, regolazioni in shader identiche all'esportazione. |
| **Stitching in Rust puro** (niente OpenCV) | OpenCV renderebbe complessi build e distribuzione multipiattaforma. Il Mini 4 Pro registra un orientamento del gimbal preciso al grado, quindi un modello geometrico guidato dai metadati con raffinamento fotometrico è più robusto del feature matching su cieli e prati uniformi. |
| **ffmpeg statico come sidecar** | Su macOS build LGPL minima con i codificatori di sistema (VideoToolbox), su Windows e Linux build GPL con x264/x265; mai build `nonfree`, che non sono ridistribuibili; i metadati sferici sono iniettati poi in Rust. |
| **SQLite (rusqlite, bundled)** | Libreria locale, nessun servizio esterno. |

## Struttura

```
src/
  renderer/                 interfaccia React
    App.tsx, store.tsx      shell, navigazione, stato globale, job e notifiche
    api.ts, types.ts        comandi Tauri tipizzati, URL dss://
    i18n.ts                 traduzioni it/en
    pages/                  Home, Import, Library, Editor, Stitch, Export, Settings
    components/             UI di base, mappa di copertura, schede
    viewer/                 PanoViewer.ts + shader.ts (WebGL2)
  viewer-standalone/        visualizzatore per i pacchetti HTML (bundle IIFE unico)
src-tauri/
  src/
    lib.rs, main.rs         avvio, plugin, protocollo dss://
    app.rs                  comandi, job in background, impostazioni
    types.rs                strutture condivise (serde camelCase)
    metadata.rs, scan.rs    EXIF/XMP/GPano, classificazione, raggruppamento set Sphere
    stitch/                 camera.rs, coverage.rs, refine.rs, render.rs, mod.rs
    equirect.rs             rotazioni, colore, ritaglio/padding
    imageio.rs, jpegmeta.rs decodifica/codifica, segmenti APP1, EXIF
    gpano.rs                XMP GPano (scrittura/lettura)
    export.rs, mp4meta.rs   esportazioni, iniezione Spherical Video V1/V2
    library.rs              SQLite + cartelle dei progetti
    uninstall.rs            disinstallazione completa
    testdata.rs             generatore di mondi e set Sphere sintetici
  tests/                    test di integrazione (stitching, formati)
  assets/viewer-standalone.js   generato da `npm run build:viewer`
tests/ui/                   banco di prova dell'interfaccia con backend simulato
scripts/                    fetch-ffmpeg, build-ffmpeg-mac, licenses, release, make-dmg
.github/workflows/          ci.yml, release.yml
```

## Flusso dei dati

- **Comandi** (`invoke`) brevi e sincroni: libreria, impostazioni, verifica della copertura.
- **Job**: scansione, importazione, assemblaggio ed esportazione girano in thread separati (stack 16 MB, `rayon` per il parallelismo). Emettono eventi `job` con avanzamento, fase e risultato, e si possono annullare (`AtomicBool`). L'interfaccia non si blocca mai.
- **Immagini**: servite al WebView dal protocollo `dss://localhost/library/<id>/<file>` e `/cache/<file>` (`http://dss.localhost/...` su Windows), con validazione dei percorsi. Non c'è accesso diretto al file system dal frontend.
- **Miniature** di file non importati: generate solo per i percorsi appena analizzati (allowlist).

## Libreria

`<app data>/library/library.db` più una cartella per progetto:
`master.<ext>` (copia dell'originale o risultato dell'assemblaggio), `display.jpg` (solo se serve: TIFF/PNG o larghezza > 16K), `preview.jpg` (2048 px), `thumb.jpg` (512 px).
Le modifiche (orientamento, colore, vista iniziale) sono salvate come parametri e applicate solo in esportazione, quindi sono non distruttive. L'eliminazione sposta la cartella nel Cestino.

## Motore di assemblaggio

1. **Verifica**: almeno 3 scatti, metadati del gimbal presenti, dimensioni coerenti, copertura della fascia richiesta (da +15° a −75°) su una griglia di 0,5°. Lacune ≥ 4 deg² ⇒ set incompleto.
2. **Modello camera**: rotazione da yaw/pitch/roll del gimbal (assi mondo x=est, y=su, z=nord); focale in pixel = f35/43,27 · diagonale.
3. **Allineamento** su immagini ridotte di dettaglio (passa-alto):
   - ricerca esaustiva ±3° (passo 0,5°) su griglia 0,5°/px;
   - discesa coordinata [0,5°, 0,25°];
   - raffinamento [0,25°, 0,12°, 0,06°] su griglia 0,2°/px.

   Costo: NCC del dettaglio nelle sovrapposizioni con regolarizzazione verso le pose del gimbal. Le correzioni sono piccole rotazioni negli assi camera, stabili anche al nadir.
4. **Validazione**: punteggio medio < 0,30 ⇒ **fallito** (nessun panorama salvato); singola immagine < 0,20 ⇒ avviso.
5. **Esposizione**: compensazione dei guadagni per canale (minimi quadrati sulle sovrapposizioni, σn=10, σg=0,1).
6. **Fusione**: pesi di feathering elevati a una potenza regolabile (1–8), in parallelo per righe.
7. **Ricostruzione**: poli (gradiente e sfocatura circolare progressiva) e buchi residui (push-pull a mezza risoluzione).
8. **Salvataggio**: JPG con EXIF del primo scatto (orientamento normalizzato, dimensioni corrette, miniatura rimossa) e XMP GPano.

Prestazioni misurate sui test sintetici: 26 scatti → 2048 px in circa 1,5 s su Apple Silicon, con errore medio di posa di circa 0,1°.

## Visualizzatore

- Sfera ricostruita nello shader: per ogni pixel si calcola la direzione di vista e la si converte in coordinate equirettangolari, quindi niente geometria tassellata e niente distorsioni ai poli.
- Immagini oltre il limite della GPU divise in fino a 8 texture (max 8192 px ciascuna) con `textureGrad` per evitare la cucitura di mipmap al meridiano.
- Caricamento progressivo: prima `preview.jpg`, poi l'immagine piena.
- Rendering su richiesta (nessun ciclo continuo da fermo), inerzia, limiti FOV 25°–120°.
- Rotazione `M = Ry(yaw)·Rx(pitch)·Rz(roll)` ed esposizione/contrasto/saturazione identiche a `equirect.rs`, verificate da test in entrambi i linguaggi.

## Esportazione

- **JPG**: APP1 EXIF (originale ripulito o generato) e APP1 XMP GPano. Con ritaglio: `CroppedArea*` corretti o, a scelta, padding a 2:1.
- **TIFF**: tag 700 XMP, compressione Deflate o assente, strip da 64 righe. **PNG**: chunk iTXt `XML:com.adobe.xmp`.
- **MP4**: ffmpeg (`scroll` per la rotazione, `xfade` per le dissolvenze) e iniezione in Rust del box `uuid` Spherical V1 e di `st3d`/`sv3d` V2 nella sample entry, con correzione di `stco`/`co64`. Verificato rileggendo il file con ffmpeg (`spherical: equirectangular`).
- **HTML**: `index.html`, `viewer.js` e `pano-data.js` con l'immagine in data URL (funziona da `file://`, dove i browser bloccano `fetch` e le texture da file), `panorama.jpg`, `LEGGIMI.txt`, ZIP facoltativo. Nessun URL esterno, verificato da test.

## Sicurezza e privacy

- Nessuna richiesta di rete, tranne la verifica degli aggiornamenti: su richiesta o, se l'utente accetta gli avvisi, all'avvio e una volta al giorno, verso `latest.json` delle GitHub Releases. I pacchetti sono firmati minisign.
- CSP restrittiva nel WebView. Il frontend non ha accesso al file system: solo comandi specifici e il protocollo `dss://` con percorsi validati.
- I JPG esportati non contengono la posizione GPS, salvo scelta esplicita (`preserveExif`).
- Gli originali vengono solo letti; le scritture sono atomiche (file temporaneo + rinomina).

## Test

- `cargo test --release`:
  - unit test (camera, rotazioni, colore, GPano);
  - integrazione: set Sphere sintetico completo (errore di posa < 0,5°, differenza fotometrica bassa), set incompleto rifiutato, scatti non correlati rifiutati;
  - libreria CRUD, originali intatti, JPG/TIFF/PNG con GPano riletti, pacchetto HTML + ZIP senza dipendenze, MP4 H.264/H.265 con metadati sferici.
- `vitest`: completezza delle traduzioni e coerenza dei segnaposto, matrice di rotazione del visualizzatore.
- `npm run ui:mock`: interfaccia completa nel browser con backend simulato, per verifiche manuali o automatizzate.
- `npm run testdata`: file di prova senza drone.
  - `DJI_Sphere_completo`: 26 scatti con EXIF/XMP DJI e rumore del gimbal.
  - `DJI_Sphere_incompleto`: mancano 3 scatti.
  - Panorama 2:1 senza GPano e panorama ritagliato con GPano.
  - TIFF, PNG, foto normale e file non valido.
