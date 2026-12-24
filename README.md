# DJI Sphere Studio

[![CI](https://github.com/sim40702-debug/360/actions/workflows/ci.yml/badge.svg)](https://github.com/sim40702-debug/360/actions/workflows/ci.yml) [![Licenza: MIT](https://img.shields.io/badge/licenza-MIT-blue.svg)](LICENSE)

**Software libero e open source** (licenza MIT): gratuito per tutti, codice completo in questo repository. **[⬇ Scarica l'ultima versione](https://github.com/sim40702-debug/360/releases/latest)**

Applicazione desktop per **macOS** e **Windows** per importare, assemblare, esplorare ed esportare le fotografie panoramiche sferiche 360° dei droni DJI, ottimizzata per **DJI Mini 4 Pro**.

Tutta l'elaborazione avviene **sul tuo computer**: niente account, niente cloud, nessun caricamento e nessuna raccolta di dati. L'unica connessione è la verifica degli aggiornamenti su GitHub, disattivabile. Gli originali non vengono mai modificati.

> DJI è un marchio di SZ DJI Technology Co., Ltd. Questo progetto è indipendente e non è affiliato a DJI.

---

## Funzioni

| Area | Cosa fa |
|---|---|
| **Importa fotografie** | JPG, JPEG, TIFF, PNG; panorami equirettangolari 2:1 o ritagliati (XMP GPano); cartelle con gli scatti originali Sphere (`DCIM/PANORAMA/100_XXXX`). Riconosce EXIF e i metadati DJI (gimbal, GPS, fotocamera), raggruppa gli scatti per panorama, verifica che il set sia completo e mostra le anteprime. Trascinamento di file e cartelle sulla finestra. |
| **Assemblaggio Sphere** | Unisce gli scatti in un panorama equirettangolare **360°×180°** (da 4K a 16K). Mostra la mappa di copertura della sfera e offre un'anteprima rapida. Report finale con qualità dell'allineamento, avvisi ed eventuali errori. |
| **Editor 360°** | Visualizzatore WebGL: trascinamento con inerzia, rotella, trackpad e pizzico per lo zoom, frecce, schermo intero (F), rotazione automatica (Spazio) con velocità regolabile, ritorno alla vista iniziale (0). Correzione dell'orizzonte (yaw/pitch/roll) e regolazioni di esposizione, contrasto e saturazione, tutte non distruttive. |
| **Libreria** | Database SQLite locale: anteprime, nome, data di scatto e di importazione, risoluzione, dimensione, posizione GPS, fotocamera. Ricerca, filtri, ordinamento, rinomina ed eliminazione nel Cestino. |
| **Esportazione** | **JPG 360°** con EXIF e XMP GPano completi · **TIFF** (Deflate o non compresso) e **PNG** con XMP panoramico · **MP4 360°** H.264/H.265 con metadati sferici (Spherical Video V1 + V2) · **Pacchetto HTML** offline con ZIP condivisibile. |
| **Impostazioni** | Lingua (italiano/inglese), valori predefiniti, visualizzatore, thread di elaborazione, cache, aggiornamenti e **disinstallazione completa**. |

### Aprire i panorami fuori dall'app

Anteprima di macOS e Foto di Windows **non** offrono la navigazione sferica, quindi l'app esporta in due modi:

1. **JPG 360° con metadati GPano** (`ProjectionType=equirectangular`, `UsePanoramaViewer=True`, `FullPanoWidthPixels`, `FullPanoHeightPixels`, `CroppedAreaImageWidthPixels`, `CroppedAreaImageHeightPixels`, `CroppedAreaLeftPixels`, `CroppedAreaTopPixels`, più `PoseHeading` e `InitialView*`). È riconosciuto da Google Foto, Facebook, Kuula e dai visualizzatori 360° compatibili. I panorami ritagliati mantengono il ritaglio corretto; in alternativa si possono completare a 360°×180°.
2. **Pacchetto HTML autonomo**: una cartella con `index.html`, il visualizzatore e il panorama incorporato. Si apre con un **doppio clic** in qualsiasi browser moderno, anche da `file://` e senza Internet. Su richiesta viene creato anche lo **ZIP** da condividere.

---

## Installazione

Scarica gli installer dalla pagina **Releases** del repository.

### macOS (11 Big Sur o successivo)
- `DJI Sphere Studio_<versione>_aarch64.dmg`: Mac Apple Silicon (M1/M2/M3/M4)
- `DJI Sphere Studio_<versione>_x64.dmg`: Mac Intel

Apri il `.dmg` e trascina l'app in **Applicazioni**.
Se la build non è firmata con un certificato *Developer ID* e notarizzata, al primo avvio macOS la blocca. In quel caso: tasto destro sull'app → **Apri** → **Apri**, oppure *Impostazioni di Sistema → Privacy e sicurezza → Apri comunque*.

### Windows 10 / 11 (64 bit)
- `DJI Sphere Studio_<versione>_x64-setup.exe`: installer (italiano/inglese). Installa anche WebView2, se manca.
- `DJI.Sphere.Studio_<versione>_x64_portable.zip`: versione **portabile**, senza installazione. Estrai la cartella e avvia `DJI Sphere Studio.exe`, tenendo `ffmpeg.exe` nella stessa cartella (serve per i video MP4).

#### Windows dice che è un virus o blocca l'app?
È un **falso allarme** dovuto al fatto che l'app è nuova e **non è firmata digitalmente**: un certificato di firma del codice costa centinaia di euro l'anno e il progetto, gratuito, per ora non lo ha.
- **SmartScreen** ("Windows ha protetto il PC"): clic su **Ulteriori informazioni → Esegui comunque**. L'avviso sparisce da solo quando l'app è stata scaricata da abbastanza persone.
- **Microsoft Defender** segnala una minaccia: scarica i file solo dalla [pagina ufficiale delle release](https://github.com/sim40702-debug/360/releases). Puoi verificarli su [VirusTotal](https://www.virustotal.com) e segnalare il falso positivo a Microsoft dalla [pagina di invio file](https://www.microsoft.com/wdsi/filesubmission).
- Il codice è tutto pubblico e gli installer sono compilati automaticamente da GitHub Actions a partire da questo codice: chiunque può controllare cosa fa l'app.

### Aggiornamenti da GitHub
L'app cerca le nuove versioni nelle **Releases** di [github.com/sim40702-debug/360](https://github.com/sim40702-debug/360/releases):
- **all'avvio**, in automatico: se c'è una versione nuova compare un avviso nella barra laterale. Si disattiva in *Impostazioni → Aggiornamenti → Cerca aggiornamenti all'avvio*;
- **quando vuoi**, con *Impostazioni → Aggiornamenti → Verifica aggiornamenti*.

Con **Scarica e installa** l'app scarica l'aggiornamento, lo installa e si riavvia da sola. **Apri le versioni su GitHub** apre la pagina delle release nel browser.
Gli aggiornamenti sono firmati: l'app rifiuta pacchetti con una firma non valida. La verifica legge solo il file `latest.json` della release e non invia fotografie né dati personali.

### Disinstallazione
**Impostazioni → Disinstallazione → Disinstalla DJI Sphere Studio**, con doppia conferma. Rimuove impostazioni, cache e dati dell'app, poi:
- **macOS**: sposta l'app nel Cestino;
- **Windows (installer)**: avvia il programma di disinstallazione in modalità silenziosa;
- **Windows (portabile)**: elimina l'eseguibile alla chiusura.

Puoi scegliere se spostare nel Cestino anche la libreria dei panorami o conservarla. Le foto originali non vengono toccate. In alternativa, su Windows si può disinstallare da *Impostazioni → App*; su macOS basta trascinare l'app nel Cestino.

---

## Usare l'app con un DJI Mini 4 Pro

1. Scatta in modalità **Panorama → Sfera**. Il drone salva il panorama già assemblato (JPG) e, nella cartella `DCIM/PANORAMA/100_XXXX`, i circa 26 scatti originali.
2. In **Importa fotografie** scegli la cartella della scheda (o trascinala sulla finestra). L'app separa i panorami già pronti dai set Sphere.
3. Per un panorama già pronto: **Importa** e aprilo nell'**Editor 360°**.
4. Per un set di scatti: **Apri in Assemblaggio**. Controlla la copertura, usa l'**anteprima rapida**, poi **Assembla panorama**.
5. Raddrizza l'orizzonte, regola l'esposizione, imposta la vista iniziale e **Esporta**.

### Come funziona l'assemblaggio
- La posizione di ogni scatto si ricava dai metadati XMP DJI (`GimbalYawDegree`, `GimbalPitchDegree`, `GimbalRollDegree`) e dalla focale equivalente (24 mm sul Mini 4 Pro, modificabile).
- Si verifica che la sfera, dall'orizzonte fino a −75°, sia coperta. Se mancano scatti il set viene segnalato come **incompleto** e l'assemblaggio non parte (si può forzare consapevolmente).
- L'allineamento viene ottimizzato confrontando i dettagli nelle zone di sovrapposizione (ricerca su più scale), correggendo le piccole imprecisioni del gimbal.
- Esposizione e colore vengono uniformati tra gli scatti (compensazione dei guadagni). Le giunzioni sono fuse con pesi morbidi.
- Il cielo sopra l'ultima fila di scatti, che il drone non fotografa, viene ricostruito con una sfumatura dai colori del cielo vicino. Il report lo indica sempre.
- Se la qualità dell'allineamento è insufficiente il risultato **viene rifiutato** con un messaggio chiaro, invece di salvare un panorama sbagliato.

---

## Sviluppo

### Requisiti
- **Node.js** 20+ e npm
- **Rust** stabile (≥ 1.80) con `cargo`
- macOS: Xcode Command Line Tools · Windows: Visual Studio Build Tools (C++) e WebView2

### Comandi
```bash
npm ci                     # dipendenze
npm run ffmpeg:fetch       # scarica ffmpeg statico (sidecar) per macOS arm64/x64 e Windows x64
npm run testdata           # genera i file di prova in testdata/ (set Sphere sintetici, panorami, casi d'errore)
npm run dev                # avvia l'app in sviluppo (Tauri + Vite)
npm test                   # test frontend (Vitest) + test Rust
npm run typecheck          # controllo dei tipi TypeScript
npm run ui:mock            # interfaccia nel browser con backend simulato (http://localhost:1421)
```

### Compilare l'app sul Mac
Una volta sola, installa gli strumenti:
```bash
xcode-select --install
```
```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```
Installa poi Node.js 20 o successivo da [nodejs.org](https://nodejs.org).

Poi, dalla cartella del progetto:
```bash
npm run build:mac
```
Lo script controlla i requisiti, scarica ffmpeg, compila le versioni **Apple Silicon** e **Intel** e crea i `.dmg` in `release/`:
- `release/DJI Sphere Studio_<versione>_aarch64.dmg`
- `release/DJI Sphere Studio_<versione>_x64.dmg`

Per compilare una sola architettura (più veloce): `npm run build:mac -- arm` oppure `npm run build:mac -- intel`. La prima compilazione richiede alcuni minuti, le successive molto meno.
Apri il `.dmg`, trascina l'app in Applicazioni e al primo avvio usa tasto destro → **Apri**.

### Altre build
```bash
# macOS con il .dmg "grafico" di Tauri (richiede di consentire al Terminale l'automazione del Finder)
npx tauri build --target aarch64-apple-darwin

# Windows (su un PC Windows): installer NSIS .exe
npx tauri build --target x86_64-pc-windows-msvc
```
`createUpdaterArtifacts` è attivo, quindi serve la chiave di firma degli aggiornamenti: `TAURI_SIGNING_PRIVATE_KEY` (contenuto della chiave privata) e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Per generarne una nuova: `npx tauri signer generate -w ~/.tauri/dji-sphere-studio.key`, poi copia la chiave pubblica in `plugins.updater.pubkey` di `src-tauri/tauri.conf.json`.

### Rilascio su GitHub
1. Nel repository GitHub aggiungi in *Settings → Secrets and variables → Actions*:
   - `TAURI_SIGNING_PRIVATE_KEY`: contenuto di `~/.tauri/dji-sphere-studio.key` (**obbligatorio**)
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: password della chiave (vuota se non impostata)
   - facoltativi, per firmare e notarizzare su macOS: `APPLE_CERTIFICATE` (.p12 *Developer ID Application* in base64), `APPLE_CERTIFICATE_PASSWORD`, `KEYCHAIN_PASSWORD`, `APPLE_ID`, `APPLE_PASSWORD` (password specifica per l'app), `APPLE_TEAM_ID`
2. Aggiorna `CHANGELOG.md`, poi:
   ```bash
   npm run release -- 0.1.0
   ```
   ```bash
   git push && git push origin v0.1.0
   ```
3. Il workflow **Release** compila macOS Apple Silicon, macOS Intel e Windows x64 e crea una **release in bozza** con `.dmg`, `.app.tar.gz`, `-setup.exe`, lo ZIP portabile, le firme e `latest.json` per gli aggiornamenti. Controllala e pubblicala.

Il workflow **CI** esegue typecheck, build e tutti i test su macOS e Windows a ogni push e pull request.

Per la struttura del codice e le scelte tecniche vedi [docs/ARCHITETTURA.md](docs/ARCHITETTURA.md).

---

## Limiti noti (v0.1.0)

- **Firma e notarizzazione**: sono configurate nel workflow ma richiedono un certificato Apple *Developer ID* e, per Windows, un certificato di firma del codice, che il progetto non ha. Senza, le build sono firmate *ad-hoc* (macOS) o non firmate (Windows), con gli avvisi descritti sopra. Per i progetti open source esiste la firma gratuita di [SignPath Foundation](https://signpath.org), da richiedere.
- **Assemblaggio**: richiede gli scatti originali con i metadati DJI del gimbal (XMP `drone-dji`). Le foto senza orientamento non possono essere assemblate e vengono segnalate. Il cielo sopra la fila più alta viene ricostruito, non fotografato.
- **Formati RAW (DNG)** non supportati in questa versione.
- **MP4**: H.264 è limitato a 4096 px di larghezza per compatibilità con i lettori; H.265 arriva a 8192 px.
- Le build Windows sono prodotte e testate automaticamente dalla CI di GitHub (Windows Server); l'interfaccia è stata verificata manualmente su macOS.

## Contribuire
Segnalazioni e proposte sono benvenute nelle [Issues](https://github.com/sim40702-debug/360/issues); le modifiche al codice tramite pull request. Prima di inviarle esegui `npm test`.

## Licenza
DJI Sphere Studio è software libero distribuito con licenza **[MIT](LICENSE)**: puoi usarlo, copiarlo, modificarlo e ridistribuirlo liberamente, anche per scopi commerciali, mantenendo l'avviso di copyright.

Componenti di terze parti: Tauri, React, Three.js e i crate Rust (licenze MIT/Apache-2.0); ffmpeg (build statiche *ffmpeg-static*, licenza GPL), incluso come programma separato e non modificato.
