<p align="center"><img src="assets/brand/rv-mark.png" width="96" alt="Rakvor RV logo"></p>

# RV PDFAuth

**English** · [Español](README.es.md) · [Français](README.fr.md)

<!-- forge:description -->
**Finds the signals of modification in PDF documents.** RV PDFAuth extracts every saved revision of a PDF, compares them visually, checks metadata, producer fingerprints, fonts, signatures and hidden content, and reports what each signal shows and what it does not prove.
<!-- /forge:description -->

[![CI](https://github.com/Panacota96/rv-pdfauth/actions/workflows/ci.yml/badge.svg)](https://github.com/Panacota96/rv-pdfauth/actions/workflows/ci.yml)
![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-6B00FF)
![Windows 10/11](https://img.shields.io/badge/Windows-10%20%7C%2011-0078D6)

![Revision viewer: revision 1 vs 2 of a synthetic invoice, the changed amount highlighted](docs/images/gui-revision-viewer.png)

```mermaid
flowchart LR
    A[/"File, folder<br/>or list"/] --> B["Hash<br/>1–2 algorithms, one read"]
    B --> W["Isolated worker<br/>per PDF"]
    W --> C["Revisions<br/>byte-exact prefixes"]
    C --> V["Visual diff<br/>PDFium, boxes"]
    W --> M["Metadata · fingerprints<br/>fonts · signatures · content"]
    V & M --> D["Findings<br/>shows / does not prove"]
    D --> E[["Reports<br/>statistics + per item"]]
    B -.-> L[("Audit log<br/>hash-chained, timestamped")]
    D -.-> L
    E -.-> L
```

## Contents

- [What you get](#what-you-get)
- [Install](#install)
- [Quick start](#quick-start)
- [Outputs](#outputs)
- [Documentation](#documentation)
- [Project layout](#project-layout)
- [Contributing, security, licence](#contributing-security-licence)
- [Licence](#licence)

## What you get

| | |
| --- | --- |
| **Two ways to use it** | `rv-pdfauth` (command line) and `rv-pdfauth-gui` (Windows 10/11 desktop app). Same engine, same results. |
| **PDF analysis** | Every saved revision extracted byte-exact, pages of consecutive revisions compared visually (PDFium), Info vs XMP metadata and dates, producer/editor fingerprints, fonts, signatures and DocMDP, JavaScript, attachments, invisible text — each PDF in an isolated worker process. How it works: [docs/theory.md](docs/theory.md). |
| **Single or bulk** | One file, many files, whole folders (`--recursive`) or a list file (`--input-list`). |
| **Hashing** | Choose 1 or 2 of md5, sha1, sha256, sha512, sha3-256, blake3. Both are computed in the same read. |
| **Progress** | Progress bar, elapsed time, throughput and estimated time remaining (CLI and GUI). Cancel at any time. |
| **Auditable** | Every action goes to `logs/<RUN-ID>/audit.jsonl`, where each entry carries the hash of the previous one. `verify-log` detects an edited, deleted or reordered entry (truncation or a full rewrite only with the case log or a timestamp). |
| **Reports** | A statistics report per run, and for **each file** a technical review and a customer summary — HTML, PDF and JSON, in English, Spanish or French. |
| **Case folder** | `--case-dir` links the Rakvor tools of one case: each PDF is re-hashed and verified against the evidence registry written at intake by rv-hashinv (`E0001`, …) before it is analysed; see [docs/case-folder.md](docs/case-folder.md). |

## Install

**Windows 10/11** — download from the [Releases](https://github.com/Panacota96/rv-pdfauth/releases) page:

- `rv-pdfauth-<version>-windows-x64-setup.exe` — installer (Start-menu shortcut, adds the CLI to PATH), or
- `rv-pdfauth-<version>-windows-x64.zip` — portable: unzip and run, nothing is installed.

Check the download before use: SHA-256, provenance attestation, Authenticode and the PDFium library, step by
step in [docs/installation.md](docs/installation.md) (summary in [SECURITY.md](SECURITY.md#verifying-a-release)).

**From source** (any OS, Rust 1.88+ for the CLI, 1.95+ for the GUI; the pinned build compiler is in `rust-toolchain.toml`; auditors: [docs/installation.md](docs/installation.md#9-build-from-source-for-auditors)):

```bash
cargo build --release
# binaries: target/release/rv-pdfauth and target/release/rv-pdfauth-gui
```

## Quick start

```powershell
# Check the build first: every algorithm against published test vectors
rv-pdfauth self-test

# Review a folder with SHA-256 + MD5, reports in Spanish, for case CASE-2026-014
rv-pdfauth analyze -i D:\evidence -r --hash sha256,md5 --lang es --case CASE-2026-014 --actor "Ana Ruiz"

# French case: custody form in French + English, every PDF signed with your certificate
$env:RV_SIGN_PASSWORD = Read-Host -AsSecureString | ConvertFrom-SecureString -AsPlainText
rv-pdfauth analyze -i D:\evidence -r --jurisdiction fr --sign-cert C:\certs\examiner.p12 --lang fr

# Large batch: no visual comparison, item reports only for flagged files
rv-pdfauth analyze -i E:\mailbox-export -r --visual-diff off --item-reports flagged

# Teach the tool an editor from files you made with it (local DB, nothing is sent anywhere)
rv-pdfauth fingerprints learn made-with-editor.pdf --label "Editor X" --category online_editor

# Later, check whether the run log was changed after it was written (also checks the RFC 3161 timestamp)
rv-pdfauth verify-log rakvor-out\logs\<RUN-ID>

# The run was offline? Add the trusted timestamp once the network is back
rv-pdfauth timestamp rakvor-out\logs\<RUN-ID>
```

The common tasks, step by step: [docs/quick-guide.md](docs/quick-guide.md).
Every option, example and exit code: [docs/usage-cli.md](docs/usage-cli.md) (generated from `--help`).
The desktop app: [docs/usage-gui.md](docs/usage-gui.md). A ready-made sample: [examples/](examples/README.md).

## Outputs

```mermaid
flowchart TB
    OUT["&lt;OUT&gt;/"] --> LOGS["logs/&lt;RUN-ID&gt;/"]
    OUT --> REP["reports/&lt;RUN-ID&gt;/"]
    LOGS --> L1["audit.jsonl — chained actions"]
    LOGS --> L2["audit.log — same, readable"]
    LOGS --> L3["hashes.csv — hash register"]
    LOGS --> L4["environment.json — versions, OS, host"]
    REP --> R1["statistics.json / .LANG.html / .LANG.pdf"]
    REP --> IT["items/NNNNN-name/"]
    IT --> T["technical.json / .LANG.html / .LANG.pdf"]
    IT --> S["summary.json / .LANG.html / .LANG.pdf"]
    IT --> K["custody.json / custody.es|fr + .en .html/.pdf"]
    IT --> RV["revisions/rev-NN.pdf — byte-exact prefixes"]
    IT --> VI["visual/rev-AA-vs-BB-page-NNN.png"]
    IT --> OB["objects.json, embedded/"]
    LOGS --> L5["timestamp-N.tsr — RFC 3161 token"]
```

| Exit code | Meaning |
| :-: | --- |
| 0 | Completed, no high-severity finding |
| 1 | Runtime error |
| 2 | Usage error (e.g. three hash algorithms) |
| 3 | Completed with high-severity findings / broken audit chain |
| 130 | Cancelled (partial reports written) |

## Documentation

| Page | For |
| --- | --- |
| [docs/quick-guide.md](docs/quick-guide.md) | The six common tasks (analyze, case folder, verify-log, verify-case, timestamp, fingerprints), every GUI button, exit codes |
| [docs/theory.md](docs/theory.md) | Why each process works: plain-language part for clients, lawyers and judges; algorithms, thresholds and references for examiners and opposing experts |
| [docs/admissibility.md](docs/admissibility.md) | Reliability argument and requirements of Colombia, France/EU, ISO and US/UK mapped to tool features, gap list, examiner checklist (for counsel review) |
| [docs/installation.md](docs/installation.md) | Installing on Windows 10/11, verifying the release (SHA-256, provenance, Authenticode, PDFium), offline use, building from source |
| [docs/usage.md](docs/usage.md) | End-to-end case walkthrough, reading the outputs, interpreting each finding, timestamps, signing, verifying a run, troubleshooting |
| [docs/usage-cli.md](docs/usage-cli.md) | Every command and option (generated from `--help`) |
| [docs/usage-gui.md](docs/usage-gui.md) | Using the desktop app |
| [docs/architecture.md](docs/architecture.md) | How the engine, CLI and GUI fit together |
| [docs/contracts.md](docs/contracts.md) | The formats shared by all Rakvor tools: who writes each file, who reads it, rules for both |
| [docs/case-folder.md](docs/case-folder.md) | Shared case folder: verifying each PDF against the rv-hashinv evidence registry (`--case-dir`, `verify-case`) |
| [docs/forensic-audit.md](docs/forensic-audit.md) | Audit trail, hash chain, evidence handling, ISO/IEC 27037 mapping |
| [docs/reports.md](docs/reports.md) | Report kinds, fields, JSON schemas, languages |
| [docs/development.md](docs/development.md) | Building, testing, CI/CD and releasing |
| [docs/release-process.md](docs/release-process.md) | Windows packages, code signing and GitHub releases, step by step |
| [docs/adr/](docs/adr/) | Architecture decisions (e.g. why Rust) |

The README, the quick guide, the usage guide, the desktop-app guide and the installation guide also exist in Spanish
(`.es.md`) and French (`.fr.md`); the English pages are the reference.

## Project layout

```text
rv-pdfauth/
├── src/
│   ├── pdf/       PDF parser and findings (no unsafe code, never writes files)
│   ├── render/    PDFium rendering and pixel diff
│   ├── core/      engine library: input, hashing, worker, analysis, audit log, reports (never prints)
│   ├── cli/       rv-pdfauth command line (clap)
│   └── gui/       rv-pdfauth-gui desktop app (egui); state.rs holds all testable rules
├── templates/     HTML report templates + CSS (Jinja2/minijinja compatible)
├── i18n/          report wording: en.json, es.json, fr.json
├── schemas/       JSON Schemas of the three report kinds
├── docs/          documentation (Mermaid diagrams render on GitHub)
├── tests/         cross-language checks (Python verifier of the audit chain)
├── scripts/       docs checks (translations keep the shape of the English pages)
├── examples/      sample evidence + run scripts + expected hashes
├── packaging/     Windows installer (Inno Setup)
└── .github/       CI and release workflows
```

## Contributing, security, licence

- How to contribute: [CONTRIBUTING.md](CONTRIBUTING.md) · Changes: [CHANGELOG.md](CHANGELOG.md)
- Report a vulnerability privately: [SECURITY.md](SECURITY.md)
- Licence: see [Licence](#licence). Third-party notices: [NOTICE](NOTICE).

## Licence

Source-available, non-commercial: [PolyForm Noncommercial 1.0.0](LICENSE). Anyone may use, study, change and share
RV PDFAuth for non-commercial purposes. Credit is required in every use: "RV PDFAuth by Rakvor", and keep the
`Required Notice:` line of [LICENSE](LICENSE). Commercial use (selling it, paid services, use in a for-profit
business's paid work) needs a written licence from Rakvor: see [COMMERCIAL.md](COMMERCIAL.md). Rakvor keeps all
commercial rights as the copyright owner. Rakvor's licensing texts ([COMMERCIAL.md](COMMERCIAL.md),
[NOTICE](NOTICE), this section) are drafts, to be verified by counsel (Colombia, France), and are not legal advice.
Third-party components keep their own licences: [NOTICE](NOTICE).
