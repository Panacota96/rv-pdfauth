# Using the desktop app (Windows 10/11)

Start **RV PDFAuth** from the Start menu (installer) or double-click `rv-pdfauth-gui.exe` (portable zip).
No installation of other software is required; the app also runs on virtual machines without a graphics
driver (software rendering, no GPU code of its own).

![Main window after reviewing the sample evidence](images/gui-main.png)

## How to use (help in the app)

The **How to use** button (top bar, right) opens a panel over the window: what the window is for, the steps in
order, a table of every field and button (its label as shown, what it means, whether it is required, and the default
when it is optional, what to enter, what makes it invalid), what the run writes and where, and the path of the full
guide in the install folder (`docs\quick-guide.md`, in the interface language). **Close** or Escape closes it. In the
form, required fields end with ` *`, and hovering over a field shows the same meaning. Opening and closing the panel
are recorded with your other choices (`ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed`). The same text,
generated from the same data, is in [quick-guide.md](quick-guide.md) ("In-app help").

```mermaid
flowchart LR
    B["How to use<br/>(top bar)"] --> P["Help panel"]
    P --> S["purpose · steps"]
    P --> F["fields table<br/>label · meaning · required/default · input · invalid when"]
    P --> O["outputs<br/>logs + reports or runs/rv-pdfauth/RUN-ID"]
    P --> G["docs\quick-guide*.md<br/>in the install folder"]
    D[("i18n/LANG.json<br/>section help")] --> P
    D --> Q["quick guide tables<br/>(generated, tested)"]
    D --> T["hover text and * on<br/>required fields"]
```

Folder scans skip symbolic links, junctions and special files. The warning and the statistics report show the count. The app lists up to three examples and `audit.jsonl` records every skipped entry. While a run is in progress the window ignores dropped files and folders and displays a notice. If the worker stops unexpectedly, the app marks the run as failed. Its folder is incomplete.

The panel starts on the current screen. You can switch between review and viewer help without leaving your work.

## Workflow

```mermaid
flowchart TD
    A["1 · Evidence<br/>Add files… / Add folder… / drag & drop / type a path"] --> B
    B["2 · Hash algorithms<br/>tick 1 or 2 (a third box is disabled)"] --> O
    O["3 · Options<br/>revisions · visual diff (DPI, page cap) · objects · embedded<br/>worker limits · extra fingerprint DB · item reports"] --> C
    C["4 · Reports + 5 · Trust<br/>language · output folder · examiner · case ID · timestamp · certificate"] --> D
    D["Start review"] --> E{"Running"}
    E -->|progress bar, elapsed, remaining| E
    E -->|Cancel| F["Stop requested"]
    E -->|done| G["Results table · Open report · Open log folder"]
    G -->|Review revisions| V["Revision viewer<br/>timeline · previous | current · findings"]
    V -->|Back to results| G
```

## The window

| Area | What it does |
| --- | --- |
| **1. Evidence** | *Add files…* and *Add folder…* open the Windows pickers. You can also drag files or folders onto the window (or onto the `rv-pdfauth-gui.exe` icon before it starts), or paste a path and press Enter. *Include subfolders* is on by default. Remove an entry with **x**. *Case folder* links the run to a shared case ([case-folder.md](case-folder.md)); once it is set, *Register the evidence with RV HashInv first* runs rv-hashinv on the same evidence before the analysis — the window shows the rv-hashinv version it found (hover: path and SHA-256) or, in red, why none can be used. During the intake a line shows *Intake (RV HashInv): n/N files*; afterwards **Open hash report** opens rv-hashinv's report. |
| **2. Hash algorithms** | Tick one or two. When two are ticked, the others are disabled; you cannot untick the last one. |
| **3. Options** | How deep the PDF analysis goes (see the table below). Defaults suit almost every case. |
| **4. Reports** | Language (English, Español, Français, or all three), output folder, examiner name (defaults to your Windows user), optional case ID. |
| **5. Trust** | *Trusted timestamp* (on by default; TSA address editable), *Certificate…* to pick your `.p12`/`.pfx` and its password (kept in memory only, never logged) so every PDF is signed, and *Custody form* (Colombia / France). |
| **Interface language** | Top-right selector: English, Español, Français. Changes every label immediately; independent of the report language. |
| **Start review / Cancel** | Add evidence or choose a case. Without inputs the case registry supplies paths unless intake is on. Outside a case, fill in the output folder. The destination must allow writing. Requests a stop. Intake may be terminated. PDFAuth checks between files and during hashing. Closing the window during a run also cancels it: the window stays until the partial reports and the audit log are complete (a pending timestamp request can take up to 15 seconds, and a file on a storage device that does not answer, longer). If the run itself fails or the case log cannot be completed, the error is shown and you close the window again. |
| **Progress** | Bar by bytes processed, `files done / total`, elapsed time (always moving) and estimated time remaining. The file being read is shown below. |
| **Result** | Counts by severity, **Open report** (statistics page in your language), **Open log folder**, and the **Results** table: one row per file with its status, number of findings (and the highest severity) and number of revisions. **Review revisions** is enabled for files with two or more revisions. |

### 3. Options

Every option maps 1:1 onto the engine's analysis settings (the same ones the command line uses).

| Option | Default | Effect |
| --- | --- | --- |
| Extract each revision | on | Writes `revisions/rev-NN.pdf` (exact byte prefixes of the evidence, each hashed in the log). |
| Visual diff between revisions | on | Renders the pages of each revision pair with PDFium and writes `visual/rev-NN-vs-MM-page-PPP.png` for changed pages. |
| DPI / Page cap | 110 / 50 | Rendering resolution and how many pages per pair are compared (pages beyond the cap are reported as not compared). |
| Object dump | on | Writes `objects.json` (the object tree of every revision). |
| Extract embedded files and images | on | Writes `embedded/` (attachments and image streams, raw and inflated). |
| Worker limits | 120 s / 2048 MB | Each PDF is analysed in a separate worker process; a crash, hang or memory blow-up becomes a `PARSER_FAILED` finding instead of stopping the review. |
| Extra fingerprint DB | none | A JSON database of producer/editor fingerprints used on top of the bundled one. Must exist when Start is pressed. |
| Item reports | All items | *Flagged items only* skips the per-file reports for files with nothing above informational. |

Numeric options are picked from preset values (the current value is always listed), so each choice is one
recorded change rather than a stream of edits.

## Revision viewer

![Revision viewer: revision 1 vs 2 of edited-incremental.pdf, zoomed on the changed amount](images/gui-revision-viewer.png)

Open it with **Review revisions** on a row of the results table. It reads the run's own outputs: the revision
data and findings the engine returned, and the diff pictures in `reports/<run>/items/<NNNNN-name>/visual/`.

| Part | What it shows |
| --- | --- |
| **Item / Revisions / Page** | Pick the file, the revision pair (`Rev r-1 vs r`, marked *changed* or *no visual change*) and the page (changed pages show the changed share of pixels). Opening an item jumps to its first pair with a change and that pair's first changed page. |
| **Timeline** | One card per revision: date (Info ModDate, else CreationDate, else XMP), producer, time since the previous revision (red when a revision is dated *before* the previous one), signature, and badges for the findings attached to that revision, coloured by severity. The selected pair is outlined; click a card to compare it with the revision before it. |
| **Previous / Current** | The two halves of the diff picture side by side, changed regions outlined in violet by the engine and highlighted in cyan by the viewer. The mouse wheel zooms at the pointer, dragging pans, double-click (or **Fit**) resets; both halves always move together. **–** / **+** zoom in steps (50 % to 1600 % of "fit"). |
| **Digest check** | The viewer compares a loaded picture only if it has a usable recorded digest. A match concerns that picture alone. |
| **Findings for this item** | Every finding of the file, most severe first, with what it **shows** and what it **does not prove**, in the interface language. |

When the visual diff did not run (PDFium missing, option off), the viewer still shows the timeline and the
findings and says why there is no picture.

The viewer shows the run just completed in this window (it uses the results the engine returned, and the digests
recorded for each picture during that run). An older run cannot be reopened in the viewer: open its `visual/`
PNGs and `technical.*` report instead, and check their digests as described in
[usage.md](usage.md#8-verifying-a-run). How to read each finding: [usage.md](usage.md#5-interpreting-each-finding).

### Why viewing is not logged

The audit log of a run is **closed** when the run finishes: its last entry is `run_finished`, its head may be
covered by a trusted timestamp, and `verify-log` checks the chain as it was sealed. Opening the viewer later does
not change any evidence or output — it only reads files whose digests are already in that chain (and re-checks
them on screen). Writing a separate "viewer note" next to the sealed log would put unchained, untimestamped data in
the log folder that a reader could mistake for part of the record, so the viewer deliberately writes nothing. What
the examiner saw is fully reproducible from the run's outputs; conclusions belong in the examiner's own report.

## Opening from RV Hub

RV Hub opens the app with the case folder already filled: `rv-pdfauth-gui.exe --case-dir <CASE> [FILES...]` (or
`--case-dir=<CASE>`). The audit log then starts with `ui_case_dir_from_launcher` (the path and `at_utc`); a
`--case-dir` without a folder is ignored, shown in the window and logged as `ui_launch_argument_ignored`.

## What the GUI records

Your choices are part of the evidence record. Before the run starts, the GUI writes them to the audit log, each
with the time it happened (`at_utc`):

| Action | Logged as |
| --- | --- |
| Add / remove evidence | `ui_input_added`, `ui_input_removed` |
| Change hash selection | `ui_hash_selection_changed` |
| Change language / subfolders | `ui_language_changed`, `ui_recursive_changed` |
| Interface language, custody form, timestamp, certificate | `ui_interface_language_changed`, `ui_jurisdiction_changed`, `ui_timestamp_changed`, `ui_signing_certificate_changed` |
| Options | `ui_extract_revisions_changed`, `ui_visual_diff_changed`, `ui_dpi_changed`, `ui_max_pages_changed`, `ui_objects_dump_changed`, `ui_extract_embedded_changed`, `ui_worker_timeout_changed`, `ui_worker_memory_changed`, `ui_fingerprints_db_changed`, `ui_item_reports_changed` |
| Opened by RV Hub with `--case-dir` | `ui_case_dir_from_launcher`, `ui_case_dir_changed` (or `ui_launch_argument_ignored`) |
| Press Start | `ui_start_clicked` (final settings, including all options) |
| Open help, switch screens, request the guide or close help | `ui_help_opened`, `ui_help_screen_selected`, `ui_help_guide_opened`, `ui_help_closed` |
| Cancellation detected during hashing or between files | `item_cancelled` (during hashing), `run_cancelled` |
| Close the window during a run | `run_cancelled` if files were still being processed, then `run_finished` |

Help events stay in memory until the next run starts. Closing the app first discards them.

Errors during the run appear under **Warnings** and in the log as `item_error`.
Validation messages shown *before* a run (e.g. "Add at least one file or folder", a missing fingerprint database)
are not logged, because no run — and therefore no log — exists yet. Using the revision viewer after the run is not
logged (see above).

## Same results as the command line

The GUI calls the same engine as `rv-pdfauth analyze`. A GUI run with the same evidence, algorithms, options and
language gives identical hashes and findings; `environment.json` records `"frontend": "gui"` and the settings used
(including `options={…}`).
