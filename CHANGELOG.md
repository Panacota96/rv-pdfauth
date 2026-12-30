# Changelog

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Entries are generated from
[Conventional Commits](https://www.conventionalcommits.org/) by release-please and reviewed by a human.

## [0.6.2](https://github.com/Panacota96/rv-pdfauth/compare/v0.6.1...v0.6.2) (2026-12-30)


### Bug Fixes

* **pdf:** improve revision reading and signature reporting ([#56](https://github.com/Panacota96/rv-pdfauth/issues/56)) ([ec38726](https://github.com/Panacota96/rv-pdfauth/commit/ec38726fcd202fac9bff11aa60739d93fc929ed6))

## [0.6.1](https://github.com/Panacota96/rv-pdfauth/compare/v0.6.0...v0.6.1) (2026-12-28)


### Bug Fixes

* check a case the same way in every tool ([#47](https://github.com/Panacota96/rv-pdfauth/issues/47)) ([a255140](https://github.com/Panacota96/rv-pdfauth/commit/a255140905b3f88b59132b412cf3bc73382bf404))
* **gui:** end the audit log when the window closes during a run ([#44](https://github.com/Panacota96/rv-pdfauth/issues/44)) ([9d3f28a](https://github.com/Panacota96/rv-pdfauth/commit/9d3f28a89c575b0d647031a981df3499b626807b))
* keep the review log and registered paths on the named folder ([#54](https://github.com/Panacota96/rv-pdfauth/issues/54)) ([332d1c0](https://github.com/Panacota96/rv-pdfauth/commit/332d1c07637fe4de1f8e35804e558ce4f339777a))

## [0.6.0](https://github.com/Panacota96/rv-pdfauth/compare/v0.5.4...v0.6.0) (2026-12-23)


### Features

* **gui:** add in-app "How to use" help (R-045) ([#39](https://github.com/Panacota96/rv-pdfauth/issues/39)) ([09a479e](https://github.com/Panacota96/rv-pdfauth/commit/09a479ebe783f75ca25c121474813e7dbf606168))


### Bug Fixes

* **gui:** never show a run under another case ([#43](https://github.com/Panacota96/rv-pdfauth/issues/43)) ([d25f33c](https://github.com/Panacota96/rv-pdfauth/commit/d25f33c0990d546ced493ef1986348311e68b05a))
* report dead workers, skipped links and files dropped during a run ([#42](https://github.com/Panacota96/rv-pdfauth/issues/42)) ([eeed4bf](https://github.com/Panacota96/rv-pdfauth/commit/eeed4bf5a38c720d7192a72c7c57ef58a0e89b32))

## [0.5.4](https://github.com/Panacota96/rv-pdfauth/compare/v0.5.3...v0.5.4) (2026-12-15)


### Bug Fixes

* **core:** compare log paths case-insensitively on Windows (R-047) ([#38](https://github.com/Panacota96/rv-pdfauth/issues/38)) ([6d2ec36](https://github.com/Panacota96/rv-pdfauth/commit/6d2ec3672763e038fc8d170b1dbbdd71ca70fe83))
* **gui:** open links in the browser ([#36](https://github.com/Panacota96/rv-pdfauth/issues/36)) ([5bbc368](https://github.com/Panacota96/rv-pdfauth/commit/5bbc3686aa76970c27634196a5b9cbeba8a82bf6))

## [0.5.3](https://github.com/Panacota96/rv-pdfauth/compare/v0.5.2...v0.5.3) (2026-12-08)


### Bug Fixes

* **deps:** bump serde_json to 1.0.157 for RUSTSEC-2026-0649/0650 (R-036) ([#34](https://github.com/Panacota96/rv-pdfauth/issues/34)) ([6260576](https://github.com/Panacota96/rv-pdfauth/commit/6260576a950ccb32e5e1a9e6e545b55642e12bd2))
* **deps:** bump yanked pin-project-lite 0.2.17 to 0.2.19 (R-034) ([#32](https://github.com/Panacota96/rv-pdfauth/issues/32)) ([6fd5c39](https://github.com/Panacota96/rv-pdfauth/commit/6fd5c3958affcf72db40fb2f423842d92554fadc))

## [0.5.2](https://github.com/Panacota96/rv-pdfauth/compare/v0.5.1...v0.5.2) (2026-11-25)


### Bug Fixes

* **trust:** accept leap seconds only at 23:59:60; test imprint and nonce bounds ([#29](https://github.com/Panacota96/rv-pdfauth/issues/29)) ([19b7cf3](https://github.com/Panacota96/rv-pdfauth/commit/19b7cf3eb255b4bf29ba3a74f3900a1f2bbaa06f))
* **trust:** reject malformed timestamp times instead of panicking; require the nonce ([#27](https://github.com/Panacota96/rv-pdfauth/issues/27)) ([72c4f1a](https://github.com/Panacota96/rv-pdfauth/commit/72c4f1aa62f92c4b94bbcf435cfdc1a20e3bc50c))

## [0.5.1](https://github.com/Panacota96/rv-pdfauth/compare/v0.5.0...v0.5.1) (2026-11-24)


### Performance Improvements

* **verify:** stream the audit log instead of holding every entry ([#24](https://github.com/Panacota96/rv-pdfauth/issues/24)) ([16f1f9d](https://github.com/Panacota96/rv-pdfauth/commit/16f1f9d1ce63ae8764718d5de2f690c3f9b13f65))

## [0.5.0](https://github.com/Panacota96/rv-pdfauth/compare/v0.4.3...v0.5.0) (2026-11-21)


### Features

* **update:** check for a newer release (update-check, start-up banner) ([#22](https://github.com/Panacota96/rv-pdfauth/issues/22)) ([64a99fb](https://github.com/Panacota96/rv-pdfauth/commit/64a99fb705604c517007820a22d4869da17f7069))

## [0.4.3](https://github.com/Panacota96/rv-pdfauth/compare/v0.4.2...v0.4.3) (2026-11-19)


### Bug Fixes

* **report:** accept the U+2212 minus in PDF/XMP date offsets again; chrono removed from this tool's own code (RUSTSEC-2026-0543, still used inside pdfium-render) ([e26420a](https://github.com/Panacota96/rv-pdfauth/commit/e26420a3c477c6aacabda002783d607716ed8a94))

## [0.4.2](https://github.com/Panacota96/rv-pdfauth/compare/v0.4.1...v0.4.2) (2026-11-14)


### Bug Fixes

* **cli:** verify-log re-hashes the outputs the log records ([d7b61ae](https://github.com/Panacota96/rv-pdfauth/commit/d7b61ae1d8d0c04927cf6056776bdbb2196de8fc))
* **core:** late audit entries and redirected run folders cannot hide an edited output ([0fab54a](https://github.com/Panacota96/rv-pdfauth/commit/0fab54a572aef7ff830bffb760f69f859278c496))
* **core:** re-hash recorded outputs in verify-case ([6076a57](https://github.com/Panacota96/rv-pdfauth/commit/6076a576c24d9060143ebcf5e7feeee99dd812a8))
* verify-log and verify-case re-hash the outputs the audit log records ([6ab9807](https://github.com/Panacota96/rv-pdfauth/commit/6ab9807fdb7e40750fca4778b068e1ef5c1d4dbd))

## [0.4.1](https://github.com/Panacota96/rv-pdfauth/compare/v0.4.0...v0.4.1) (2026-11-10)


### Bug Fixes

* **security:** patch dependency advisories, blind RSA signing, check advisories in CI ([53113bb](https://github.com/Panacota96/rv-pdfauth/commit/53113bbabb74a8b579e71d08178ad947f3a407cc))
* **security:** patch dependency advisories, blind RSA signing, check advisories in CI ([65b15e4](https://github.com/Panacota96/rv-pdfauth/commit/65b15e43177c4b71efd289566db38a1ede6c7b64))

## [0.4.0](https://github.com/Panacota96/rv-pdfauth/compare/v0.3.0...v0.4.0) (2026-11-10)


### Features

* **cli:** describe --json prints the tool's self-description for RV Hub ([77a052a](https://github.com/Panacota96/rv-pdfauth/commit/77a052aa17ba69300ed280a322b34fcd86ea5f78))
* **gui:** --case-dir DIR presets the case folder when RV Hub launches the app ([a78bc40](https://github.com/Panacota96/rv-pdfauth/commit/a78bc405bf8b3fa8e3bd26aec107b088f96366e8))


### Bug Fixes

* **trust:** drive timestamp checks from the audit log; RFC 3161/5280 TSA path rules ([c0c9f6a](https://github.com/Panacota96/rv-pdfauth/commit/c0c9f6ad328d234147175b7cd6106636d195b590))
* **trust:** drive timestamp checks from the audit log; RFC 3161/5280 TSA path rules ([8047176](https://github.com/Panacota96/rv-pdfauth/commit/804717688fea23b776fb038aec42328b2c16ac53))

## [0.3.0](https://github.com/Panacota96/rv-pdfauth/compare/v0.2.1...v0.3.0) (2026-10-27)


### Features

* **case:** one-step intake with RV HashInv (--intake hashinv) ([e18140e](https://github.com/Panacota96/rv-pdfauth/commit/e18140e35484fdebb1602aa2805a8528b4c406c8))

## [0.2.1](https://github.com/Panacota96/rv-pdfauth/compare/v0.2.0...v0.2.1) (2026-10-27)


### Bug Fixes

* **windows:** Rakvor icon on the executables, shortcuts and window title bar ([e7f7667](https://github.com/Panacota96/rv-pdfauth/commit/e7f76679c90e7ca4594f1a6c401b59439636e8f1))

## [0.2.0](https://github.com/Panacota96/rv-pdfauth/compare/v0.1.0...v0.2.0) (2026-10-22)


### Features

* **case:** shared case folder, analysis role (--case-dir, --evidence, verify-case) ([83a4443](https://github.com/Panacota96/rv-pdfauth/commit/83a4443f9c9368de5869d4d132ba914a72697086))
* **cli:** analyze command, PDF domain options, fingerprints DB and PDF report sections ([2db243e](https://github.com/Panacota96/rv-pdfauth/commit/2db243e7f9ae3c0ff886f68702ed6bd894617fde))
* **core:** re-hash the parsed evidence in the worker (EVIDENCE_CHANGED_DURING_ANALYSIS) ([444ba8c](https://github.com/Panacota96/rv-pdfauth/commit/444ba8c54378f748ec634102b51bab227b59b355))
* **core:** return per-item results in RunSummary ([a0c2143](https://github.com/Panacota96/rv-pdfauth/commit/a0c21439dc07f818b6df96ea59023bcbcf9fb622))
* **custody:** position, ID type/number, witnesses and assistants in the custody form ([e47b26d](https://github.com/Panacota96/rv-pdfauth/commit/e47b26d02cfba7de94e6d12e2a24fad45121ff93))
* freeze PDF data model and domain analysis interfaces ([39bf143](https://github.com/Panacota96/rv-pdfauth/commit/39bf14374a8c8864b581b06ff00df6a5e38fe195))
* **gui:** analysis options section and revision viewer ([2e842fc](https://github.com/Panacota96/rv-pdfauth/commit/2e842fca7d5f8ae2c7b2013f5976b5fdb64f1392))
* PDF analysis with worker isolation, PDFium rendering and visual diff ([3ec850c](https://github.com/Panacota96/rv-pdfauth/commit/3ec850c757d71c8aebab5b2ceaeed568b90f037c))
* **pdf:** per-revision page count and pikepdf/pyHanko oracle script ([90f5f4b](https://github.com/Panacota96/rv-pdfauth/commit/90f5f4bb55e80428fe1811440f86551f7416eab4))
* **pdf:** raw PDF analyzer with revisions, xref, metadata, signatures and fingerprints ([0c6f48d](https://github.com/Panacota96/rv-pdfauth/commit/0c6f48d6d5022ee363e49a636b3978d352d1b626))
* **pdf:** REVISION_DATE_NOT_MONOTONIC finding; worded VISUAL_DIFF_UNAVAILABLE limitation ([7f7e83d](https://github.com/Panacota96/rv-pdfauth/commit/7f7e83dbdf60dda5f0ca851561b37d34cc096d88))
* **report:** persist parser warnings and per-page visual-diff data ([e09f543](https://github.com/Panacota96/rv-pdfauth/commit/e09f543a49ec9f6a70af0c5c5119daef92f00b8f))
* **trust:** verify the TSA's CMS signature and, with --tsa-ca, its certificate chain ([3c40045](https://github.com/Panacota96/rv-pdfauth/commit/3c400456e2a4f494dc3e1f9388ed179f34b9007f))
* wire the PDF layer into the core after merging main ([1fead1f](https://github.com/Panacota96/rv-pdfauth/commit/1fead1f08df3bb3f525a2c47cbf93e1f6798355a))
* **worker:** network namespace on Linux; record the worker's network isolation ([756114e](https://github.com/Panacota96/rv-pdfauth/commit/756114e5d09489bc16e42541218e0edb8be2ba47))


### Bug Fixes

* **cli:** read the certificate password without echo (rpassword) ([54847ed](https://github.com/Panacota96/rv-pdfauth/commit/54847edbfbade8ae79e24e650b8fb78652ae06a6))
* **installer:** remove the user PATH entry on uninstall ([b834e6b](https://github.com/Panacota96/rv-pdfauth/commit/b834e6b4c5c7aeadd03642b94a21f25e54cc0a2a))
* **release:** keep the product version out of the lockfile ([10135cc](https://github.com/Panacota96/rv-pdfauth/commit/10135cc6bd85e0d83b16f1da0a231a71fd35ef6a))
* **report:** cap the font table at 100 rows (full list in objects.json) ([f7efa07](https://github.com/Panacota96/rv-pdfauth/commit/f7efa07ab9741f4463ddc3c4b79822b935b17510))

## [Unreleased]

### Fixed
- Timestamp verification (`verify-log`, `verify-case`) is driven by the audit log's `timestamp_obtained`
  entries: deleting a token's `timestamp-<SEQ>.json` no longer skips its signature and chain checks (with `--tsa-ca`
  an untrusted TSA passed that way). A recorded token whose `.tsr` or `.json` is missing, or whose metadata disagrees
  with the entry, is a problem (exit 3); a token file that nothing records is checked too, or is a problem when it
  cannot be.
- The TSA certificate's extended key usage must be critical and contain only `id-kp-timeStamping` (RFC 3161 §2.3),
  as in rv-certcheck.
- `--tsa-ca` path validation enforces `pathLenConstraint` (anchor included, self-issued certificates not counted),
  `keyCertSign` for issuers with keyUsage, directoryName name constraints, and rejects unsupported critical
  extensions on any certificate of the path (policy processing and other name forms are not implemented: such
  chains fail closed). Path building tries every candidate issuer and anchor (cross-signed intermediates, renewed
  anchors, self-issued key-rollover intermediates), at most 8 certificates deep, without loops. Tested against 34
  fixture chains cross-checked with `openssl verify -purpose timestampsign` (`tests/fixtures/tsa-chains`).
- Without `--tsa-ca` the token line says "chain not checked" (as the other Rakvor tools), instead of "chain not
  validated".
- Docs: the `openssl ts -verify` cross-check is labelled a signature/chain check; revocation of the TSA certificate
  is never checked by the tool and must be established from CRL/OCSP evidence covering genTime.

### Added
- Project scaffolded with rakvor-tool-forge (rust profile) on 2026-10-21.
- Shared case folder (`--case-dir DIR`, `--evidence E0001,…`), analysis role: every item is re-hashed and verified
  against the evidence registry written by the intake tool (rv-hashinv) before the PDF analysis
  (`EVIDENCE_HASH_MISMATCH_WITH_CASE` high, `EVIDENCE_NOT_IN_CASE_REGISTRY` medium, `case_algorithm_added`);
  outputs go to `<CASE>/runs/rv-pdfauth/<RUN-ID>/`; `run_started` / `run_finished` are recorded in the hash-chained
  `case-log.jsonl`. Registry paths are matched case-insensitively on Windows.
- `rv-pdfauth verify-case <CASE>`: case log, registry digest, every run's audit chain and the cross-links (exit 0/3).
- Evidence ids in every report (technical, summary, statistics with a "Case folder" section, JSON), custody forms
  with the case id, evidence id and intake date; GUI case-folder field, evidence ids in the results table and the
  revision viewer header.

### Documentation
- New `docs/theory.md`: the theory behind every process in two levels (clients, lawyers and judges; examiners and
  opposing experts), with byte-layout diagrams of incremental updates and ByteRange, worked hash and hash-chain
  examples, exact thresholds of the pixel diff, and references; figures generated by
  `tests/make_theory_figures.py`.
- New `docs/admissibility.md`: reliability argument and Colombian, French/EU, ISO and US/UK requirements mapped to
  tool features, with verification marks, a consolidated gap list (G1–G26) and an examiner checklist; for counsel
  review.
- New `docs/installation.md`: Windows 10/11 installation (portable zip, per-user installer), release verification
  (SHA256SUMS, provenance attestation, Authenticode, PDFium SHA-256 and version), offline use, building from
  source, uninstalling.
- New `docs/usage.md`: end-to-end case walkthrough (case folder: rv-hashinv intake, then `rv-pdfauth analyze --case-dir`),
  outputs, finding-by-finding interpretation, timestamps, report signing, run verification, fingerprint database,
  troubleshooting.
- README, architecture, forensic-audit, reports and GUI pages aligned with the code (PDF findings catalogue,
  timestamp imprint, audit actions, visual-diff thresholds, ISO/IEC 27037 clause numbers); ADR 0001 implementation
  status notes.
