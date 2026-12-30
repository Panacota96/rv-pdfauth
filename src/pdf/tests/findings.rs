//! One test per finding code (built in memory), plus structure checks.

mod common;
use common::{Builder, codes, sample, simple};
use rv_pdfauth_pdf::{PdfOptions, analyze, revision_bytes};

const INFO_RL: &str = "<< /Producer (ReportLab PDF Library - www.reportlab.com) /CreationDate (D:20260101100000Z) /ModDate (D:20260101100000Z) >>";

fn has(bytes: &[u8], code: &str) -> bool {
    codes(bytes).iter().any(|c| c == code)
}

#[test]
fn not_a_pdf() {
    assert_eq!(codes(b"hello world"), vec!["NOT_A_PDF"]);
    assert_eq!(codes(b""), vec!["NOT_A_PDF"]);
    assert!(!analyze(b"GIF89a", &PdfOptions::default()).is_pdf);
}

#[test]
fn clean_single_revision_has_no_findings() {
    let b = simple(
        "BT /F1 12 Tf 72 700 Td (Hello) Tj ET",
        "<< /Producer (pypdf) >>",
    )
    .bytes();
    let r = analyze(&b, &PdfOptions::default());
    assert!(r.is_pdf);
    assert_eq!(r.version.as_deref(), Some("1.7"));
    assert_eq!(r.revisions.len(), 1);
    assert_eq!(r.page_count, Some(1));
    assert!(r.revisions[0].xref_consistent);
    assert!(r.findings.is_empty(), "{:?}", r.findings);
    assert_eq!(revision_bytes(&b, &r, 1).map(|s| s.len()), Some(b.len()));
    assert!(revision_bytes(&b, &r, 2).is_none());
    assert!(revision_bytes(&b, &r, 0).is_none());
}

#[test]
fn encrypted_partial_analysis() {
    let mut b = Builder::new();
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R >>")
        .obj(2, "<< /Type /Pages /Kids [] /Count 0 >>")
        .obj(3, "<< /Filter /Standard /V 2 /R 3 /O <00> /U <00> /P -4 >>")
        .revision("/Root 1 0 R /Encrypt 3 0 R");
    let r = analyze(&b.bytes(), &PdfOptions::default());
    assert!(r.encrypted);
    assert!(has(&b.bytes(), "ENCRYPTED_PARTIAL_ANALYSIS"));
}

fn two_revisions(info1: &str, info2: &str) -> Vec<u8> {
    let mut b = simple("BT /F1 12 Tf 72 700 Td (Hello) Tj ET", info1);
    b.obj(6, info2).revision("/Root 1 0 R /Info 6 0 R");
    b.bytes()
}

#[test]
fn incremental_updates_and_metadata_revision() {
    let b = two_revisions(
        INFO_RL,
        INFO_RL
            .replace("D:20260101100000Z) >>", "D:20260101100500Z) >>")
            .as_str(),
    );
    let r = analyze(&b, &PdfOptions::default());
    assert_eq!(r.revisions.len(), 2);
    assert_eq!(r.revisions[1].objects_changed, vec!["6 0"]);
    assert_eq!(r.revisions[1].change_kind, vec!["metadata"]);
    assert!(r.revisions[1].pages_changed.is_empty());
    assert!(has(&b, "INCREMENTAL_UPDATES"));
    assert!(
        !has(&b, "REVISION_TIME_GAP"),
        "5 minutes is below the threshold"
    );
}

#[test]
fn revision_time_gap() {
    let b = two_revisions(
        INFO_RL,
        INFO_RL
            .replace("D:20260101100000Z) >>", "D:20260111100000Z) >>")
            .as_str(),
    );
    let r = analyze(&b, &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "REVISION_TIME_GAP")
        .expect("gap");
    assert_eq!(f.params["gap"], "10 d 0 h 0 min");
    assert_eq!(f.params["from_rev"], "1");
}

#[test]
fn revision_date_not_monotonic() {
    // Revision 2 (appended later in the file) claims a save 3 days before revision 1.
    let b = two_revisions(
        "<< /Producer (pypdf) /CreationDate (D:20260101100000Z) /ModDate (D:20260110100000Z) >>",
        "<< /Producer (pypdf) /CreationDate (D:20260101100000Z) /ModDate (D:20260107100000Z) >>",
    );
    let r = analyze(&b, &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "REVISION_DATE_NOT_MONOTONIC")
        .expect("non-monotonic revision dates");
    assert_eq!(f.severity, rv_pdfauth_pdf::Severity::Medium);
    assert_eq!(f.params["from_rev"], "1");
    assert_eq!(f.params["to_rev"], "2");
    assert_eq!(f.params["from_date"], "2026-01-10T10:00:00Z");
    assert_eq!(f.params["to_date"], "2026-01-07T10:00:00Z");
    assert_eq!(f.params["gap"], "3 d 0 h 0 min");
    assert!(!has(&b, "REVISION_TIME_GAP"));
    // Equal or later dates give no finding.
    for later in ["D:20260110100000Z", "D:20260111100000Z"] {
        let ok = two_revisions(
            "<< /Producer (pypdf) /ModDate (D:20260110100000Z) >>",
            &format!("<< /Producer (pypdf) /ModDate ({}) >>", later),
        );
        assert!(!has(&ok, "REVISION_DATE_NOT_MONOTONIC"), "{}", later);
    }
}

#[test]
fn moddate_before_creationdate() {
    let b = simple(
        "",
        "<< /Producer (pypdf) /CreationDate (D:20260310120000+01'00') /ModDate (D:20260301120000+01'00') >>",
    )
    .bytes();
    assert!(has(&b, "MODDATE_BEFORE_CREATIONDATE"));
}

#[test]
fn producer_changed_between_revisions() {
    let b = two_revisions("<< /Producer (pypdf) >>", "<< /Producer (Nitro Pro 14) >>");
    let c = codes(&b);
    assert!(c.contains(&"PRODUCER_CHANGED_BETWEEN_REVISIONS".to_string()));
    assert!(c.contains(&"EDITOR_FINGERPRINT".to_string()));
}

#[test]
fn online_editor_or_unlocker() {
    let b = simple("", "<< /Producer (Smallpdf.com) >>").bytes();
    assert!(has(&b, "ONLINE_EDITOR_OR_UNLOCKER"));
    let b = simple("", "<< /Producer (PDF Password Remover v3) >>").bytes();
    assert!(has(&b, "ONLINE_EDITOR_OR_UNLOCKER"));
}

#[test]
fn producer_structure_mismatch() {
    // ReportLab writes its own header comment; this file claims ReportLab without it.
    let b = simple("", INFO_RL).bytes();
    let r = analyze(&b, &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "PRODUCER_STRUCTURE_MISMATCH")
        .expect("mismatch");
    assert!(f.params["traits"].contains("header_comment_contains"));
}

#[test]
fn unknown_producer() {
    let b = simple("", "<< /Producer (Acme Writer 1.0) >>").bytes();
    assert_eq!(codes(&b), vec!["UNKNOWN_PRODUCER"]);
}

#[test]
fn metadata_info_xmp_mismatch() {
    let xmp = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"><rdf:Description rdf:about="" xmlns:pdf="http://ns.adobe.com/pdf/1.3/" xmlns:xmp="http://ns.adobe.com/xap/1.0/" pdf:Producer="pypdf"><xmp:CreateDate>2026-01-01T10:00:00Z</xmp:CreateDate></rdf:Description></rdf:RDF></x:xmpmeta>"#;
    let mut b = Builder::new();
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R /Metadata 7 0 R >>")
        .obj(2, "<< /Type /Pages /Kids [] /Count 0 >>")
        .stream(7, "/Type /Metadata /Subtype /XML", xmp.as_bytes())
        .obj(
            6,
            "<< /Producer (pdf-lib) /CreationDate (D:20260105100000Z) >>",
        )
        .revision("/Root 1 0 R /Info 6 0 R");
    let r = analyze(&b.bytes(), &PdfOptions::default());
    let x = r.revisions[0].xmp.as_ref().expect("xmp");
    assert_eq!(x.producer.as_deref(), Some("pypdf"));
    let fields: Vec<&str> = r
        .findings
        .iter()
        .filter(|f| f.code == "METADATA_INFO_XMP_MISMATCH")
        .map(|f| f.params["field"].as_str())
        .collect();
    assert_eq!(fields, vec!["Producer", "CreationDate"]);
}

#[test]
fn xref_offsets_inconsistent() {
    let mut b = simple("", "<< /Producer (pypdf) >>").bytes();
    // Corrupt the offset of object 2 in the xref table.
    let t = String::from_utf8_lossy(&b).into_owned();
    let x = t.rfind("2 1\n").unwrap() + 4;
    b[x + 9] = if b[x + 9] == b'9' { b'0' } else { b[x + 9] + 1 };
    let r = analyze(&b, &PdfOptions::default());
    assert!(!r.revisions[0].xref_consistent);
    assert!(has(&b, "XREF_OFFSETS_INCONSISTENT"));
    assert!(!r.warnings.is_empty());
    // The object is still resolved (from the scan, with a warning), so the page is found.
    assert_eq!(r.page_count, Some(1));
}

#[test]
fn xref_stream_types_determine_whether_an_earlier_object_is_live() {
    for kind in [0, 1, 3, 255] {
        let mut b = simple("q", INFO_RL);
        let prev = b.buf.windows(5).position(|w| w == b"xref\n").unwrap();
        let off = b.buf.len();
        b.stream(4, "", b"Q");
        let at = b.buf.len();
        b.stream(
            9,
            &format!("/Type /XRef /Size 10 /Root 1 0 R /Prev {prev} /W [1 2 1] /Index [4 1 9 1]"),
            &[
                kind,
                (off >> 8) as u8,
                off as u8,
                0,
                1,
                (at >> 8) as u8,
                at as u8,
                0,
            ],
        )
        .raw(format!("startxref\n{at}\n%%EOF\n").as_bytes());
        let doc = rv_pdfauth_pdf::doc::Doc::open(&b.buf);
        assert!(doc.is_live(1, 4));
        assert_eq!(doc.is_live(2, 4), kind == 1);
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(r.revisions[0].xref_consistent);
        assert_eq!(r.revisions[1].xref_consistent, kind <= 1);
        assert_eq!(
            r.warnings.iter().any(|w| w.offset == at as u64
                && w.message
                    .contains(&format!("object 4 with unknown type {kind}"))),
            kind > 2
        );
        assert_eq!(has(&b.buf, "XREF_OFFSETS_INCONSISTENT"), kind > 2);
    }
}

#[test]
fn trailer_size_covers_listed_and_inherited_objects() {
    for (size, valid) in [
        ("", false),
        ("/Size 0", false),
        ("/Size -1", false),
        ("/Size 7.0", false),
        ("/Size (7)", false),
        ("/Size 4", false),
        ("/Size 6", false),
        ("/Size 7", true),
        ("/Size 20", true),
    ] {
        let mut b = simple("q", INFO_RL);
        b.stream(4, "", b"Q").revision("/Root 1 0 R /Info 6 0 R");
        let pos = b.buf.windows(7).rposition(|w| w == b"/Size 7").unwrap();
        b.buf.splice(pos..pos + 7, size.bytes());
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(r.revisions[0].xref_consistent);
        assert_eq!(r.revisions[1].xref_consistent, valid, "{size}");
        assert_eq!(
            r.warnings
                .iter()
                .filter(|w| w.message.contains("/Size"))
                .count(),
            usize::from(!valid)
        );
        assert_eq!(
            r.findings
                .iter()
                .find(|f| f.code == "XREF_OFFSETS_INCONSISTENT")
                .map(|f| f.params["revisions"].as_str()),
            (!valid).then_some("2")
        );
    }
}

#[test]
fn trailer_size_excludes_freed_objects() {
    let mut b = simple("q", INFO_RL);
    b.revision("/Root 1 0 R");
    let pos = b.buf.windows(8).rposition(|w| w == b"trailer\n").unwrap();
    b.buf.splice(
        pos..pos + "trailer\n<< /Size 7".len(),
        b"6 1\n0000000000 00001 f\r\ntrailer\n<< /Size 6"
            .iter()
            .copied(),
    );
    let r = analyze(&b.buf, &PdfOptions::default());
    assert!(r.revisions.iter().all(|rev| rev.xref_consistent));
}

#[test]
fn repeated_entries_use_the_location_in_each_revision() {
    let mut b = simple("q", INFO_RL);
    let later = b.buf.len();
    b.stream(4, "", b"Q")
        .obj(6, "<< /Title (Second) >>")
        .revision("/Root 1 0 R /Info 6 0 R");

    let entries = |num| {
        let header = format!("\n{num} 1\n");
        let starts: Vec<_> = b
            .buf
            .windows(header.len())
            .enumerate()
            .filter(|(_, w)| *w == header.as_bytes())
            .map(|(i, _)| i + header.len())
            .collect();
        assert_eq!(starts.len(), 2);
        [starts[0], starts[1]]
    };
    let page = entries(4);
    let info = entries(6);
    let mut bytes = b.bytes();
    for at in [page, info] {
        for pos in at {
            bytes[pos..pos + 10].copy_from_slice(b"0000000001");
        }
    }
    let r = analyze(&bytes, &PdfOptions::default());
    assert_eq!(r.revisions[1].objects_changed, ["4 0", "6 0"]);
    assert_eq!(r.revisions[1].pages_changed, [1]);

    // Both entries point into the second revision.
    let mut bytes = b.bytes();
    bytes[page[0]..page[0] + 10].copy_from_slice(format!("{later:010}").as_bytes());
    let r = analyze(&bytes, &PdfOptions::default());
    assert!(!r.revisions[0].xref_consistent);
    assert_eq!(r.revisions[1].objects_changed, ["4 0", "6 0"]);
    assert_eq!(r.revisions[1].pages_changed, [1]);

    // Both tables point to the first copies.
    for [first, second] in [page, info] {
        b.buf.copy_within(first..first + 10, second);
    }
    let r = analyze(&b.buf, &PdfOptions::default());
    assert!(r.revisions[1].objects_changed.is_empty());
    assert!(r.revisions[1].pages_changed.is_empty());
}

#[test]
fn repeated_entry_with_no_initial_object() {
    let mut b = Builder::new();
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R >>")
        .obj(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    // Keep the entry for object 8 in the first table.
    let start = b.buf.len();
    b.obj(8, "42");
    b.buf.truncate(start);
    append_signature(&mut b, 7, "Custom", CMS);
    let later = b.buf.len();
    b.obj(8, "42").revision("/Root 1 0 R");
    let entry = b.buf[..later]
        .windows(5)
        .position(|w| w == b"\n8 1\n")
        .unwrap()
        + 5;
    b.buf[entry..entry + 10].copy_from_slice(format!("{later:010}").as_bytes());

    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.revisions[1].objects_changed, ["8 0"]);
    assert!(has(&b.buf, "CONTENT_CHANGED_AFTER_SIGNATURE"));

    b.buf[later..later + b"8 0 obj\n42\nendobj\n".len()].fill(b' ');
    let r = analyze(&b.buf, &PdfOptions::default());
    assert!(r.revisions[1].objects_changed.is_empty());
    assert!(!has(&b.buf, "CONTENT_CHANGED_AFTER_SIGNATURE"));
}

#[test]
fn newer_section_wins_for_a_repeated_object() {
    let mut b = simple("q", INFO_RL);
    b.stream(4, "", b"q").revision("");
    let footer = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
    b.buf.truncate(footer);
    b.stream(4, "", b"Q").revision("/Root 1 0 R /Info 6 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.revisions.len(), 2);
    let rev = &r.revisions[1];
    assert!(!rev.xref_consistent);
    assert_eq!(rev.objects_changed, ["4 0"]);
    assert_eq!(rev.pages_changed, [1]);
}

#[test]
fn revision_includes_all_its_linked_sections() {
    let mut b = simple("q", INFO_RL);
    b.stream(4, "", b"Q").revision("");
    let footer = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
    b.buf.truncate(footer);
    b.obj(7, "42").revision("/Root 1 0 R /Info 6 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.revisions.len(), 2);
    let rev = &r.revisions[1];
    assert!(rev.xref_consistent);
    assert_eq!(rev.objects_changed, ["4 0"]);
    assert_eq!(rev.objects_added, ["7 0"]);
    assert_eq!(rev.pages_changed, [1]);
}

#[test]
fn xref_requires_unique_entries_and_one_startxref() {
    for (before, extra, warning) in [
        ("trailer", "0 1\n0000000000 65535 f\r\n", "listed twice"),
        ("trailer", "4 1\n0000000000 65535 f\r\n", "listed twice"),
        ("%%EOF", "startxref\n0\n", "second startxref"),
        ("%%EOF", "% startxref 0\n", "second startxref"),
    ] {
        let mut b = simple("", INFO_RL);
        let pos = b
            .buf
            .windows(before.len())
            .rposition(|w| w == before.as_bytes())
            .unwrap();
        b.buf.splice(pos..pos, extra.bytes());
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(!r.revisions[0].xref_consistent);
        assert!(r.warnings.iter().any(|w| w.message.contains(warning)));
        assert!(
            r.findings
                .iter()
                .any(|f| f.code == "XREF_OFFSETS_INCONSISTENT")
        );
    }
}

#[test]
fn data_after_final_eof() {
    let mut b = simple("", "<< /Producer (pypdf) >>").bytes();
    assert!(!has(&b, "DATA_AFTER_FINAL_EOF"));
    b.extend_from_slice(b"\r\n\n");
    assert!(!has(&b, "DATA_AFTER_FINAL_EOF"), "whitespace only");
    b.extend_from_slice(b"PK\x03\x04 hidden zip");
    let r = analyze(&b, &PdfOptions::default());
    assert_eq!(r.trailing_bytes, 18);
    assert!(has(&b, "DATA_AFTER_FINAL_EOF"));
    b.extend_from_slice(&[b' '; 600]);
    let r = analyze(&b, &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "DATA_AFTER_FINAL_EOF")
        .unwrap();
    assert_eq!(f.params["bytes"], "618");
}

#[test]
fn whitespace_after_a_signed_final_revision() {
    for byte in [b' ', b'\n', 0] {
        let mut b = signature_revision(false);
        let start = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
        let end = b.buf.len();
        b.buf.resize(start + 576, byte);
        assert!(!has(&b.buf, "DATA_AFTER_FINAL_EOF"));

        b.buf.push(byte);
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(r.signatures[0].covers_revision);
        assert_eq!(r.trailing_bytes, (b.buf.len() - end) as u64);
        let f = r
            .findings
            .iter()
            .find(|f| f.code == "DATA_AFTER_FINAL_EOF")
            .unwrap();
        assert!(matches!(f.severity, rv_pdfauth_pdf::Severity::Medium));
        assert_eq!(f.params["bytes"], "577");
    }
}

#[test]
fn padding_in_the_final_revision() {
    let mut later = signature_revision(false);
    later.obj(8, "42").revision("/Root 1 0 R");
    for b in [simple("q", INFO_RL), later] {
        let start = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
        let eof = b.buf.len() - b"%%EOF\n".len();
        for (at, padding) in [
            (start + 9, " ".repeat(600)),
            (eof, " ".repeat(600)),
            (eof, format!("%{}\n", "a".repeat(600))),
            (eof + 5, " ".repeat(600)),
            (eof + 5, "\t".repeat(600)),
            (b.buf.len(), " ".repeat(600)),
        ] {
            let mut bytes = b.bytes();
            bytes.splice(at..at, padding.bytes());
            let r = analyze(&bytes, &PdfOptions::default());
            assert_eq!(r.trailing_bytes, if at == b.buf.len() { 600 } else { 0 });
            let f = r
                .findings
                .iter()
                .find(|f| f.code == "DATA_AFTER_FINAL_EOF")
                .unwrap();
            assert_eq!(f.params["bytes"], (bytes.len() - start).to_string());
        }
    }
}

#[test]
fn padding_after_crlf() {
    let mut b = simple("q", INFO_RL);
    let start = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
    let footer = std::str::from_utf8(&b.buf[start..])
        .unwrap()
        .replace('\n', "\r\n");
    b.buf.truncate(start);
    b.raw(footer.as_bytes()).raw(&[b' '; 500]);
    assert!(!has(&b.buf, "DATA_AFTER_FINAL_EOF"));
}

#[test]
fn final_revision_without_a_readable_startxref() {
    let mut b = simple("q", INFO_RL);
    b.raw(b"startxref\n?\n%%EOF\n").raw(&[b' '; 570]);
    assert!(!has(&b.buf, "DATA_AFTER_FINAL_EOF"));
    b.buf.push(b' ');
    let r = analyze(&b.buf, &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "DATA_AFTER_FINAL_EOF")
        .unwrap();
    assert_eq!(f.params["bytes"], "577");
}

#[test]
fn signature_through_cr_before_lf() {
    let mut b = signature_revision(false).buf;
    let marker = b"] /Contents ";
    let end = b.windows(marker.len()).rposition(|w| w == marker).unwrap();
    let len = std::str::from_utf8(&b[end - 4..end])
        .unwrap()
        .parse::<usize>()
        .unwrap();
    b[end - 4..end].copy_from_slice(format!("{:04}", len + 1).as_bytes());
    b.pop();
    b.extend_from_slice(b"\r\n");
    let r = analyze(&b, &PdfOptions::default());
    assert_eq!(r.signatures[0].revision, Some(2));
    assert!(r.signatures[0].covers_revision);
    assert!(!has(&b, "SIGNATURE_INTEGRITY_FAILED"));
}

fn hybrid_xref(conflict: bool, duplicate: bool) -> Vec<u8> {
    // Revision with a classic table whose trailer points to an xref stream (/XRefStm).
    let mut b = Builder::new();
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R >>")
        .obj(2, "<< /Type /Pages /Kids [] /Count 0 >>");
    let off = b.buf.len() + usize::from(conflict);
    b.obj(3, "<< /Producer (pypdf) >>");
    let xs = b.buf.len();
    let row = [1, (off >> 8) as u8, off as u8, 0];
    let index = if duplicate { "3 1 3 1" } else { "3 1" };
    b.stream(
        9,
        &format!("/Type /XRef /W [1 2 1] /Index [{index}] /Size 10"),
        &row.repeat(if duplicate { 2 } else { 1 }),
    );
    b.revision(&format!("/Root 1 0 R /Info 3 0 R /XRefStm {}", xs));
    b.buf
}

#[test]
fn hybrid_overlap_and_stream_duplicates() {
    for (conflict, duplicate, warning) in [
        (false, false, "listed twice"),
        (true, false, "listed differently"),
        (false, true, "listed twice in one xref stream"),
    ] {
        let bytes = hybrid_xref(conflict, duplicate);
        let r = analyze(&bytes, &PdfOptions::default());
        assert_eq!(r.revisions[0].xref_kind, "hybrid");
        assert_eq!(r.revisions[0].xref_consistent, !conflict && !duplicate);
        assert!(r.warnings.iter().any(|w| w.message.contains(warning)));
        assert!(has(&bytes, "HYBRID_XREF"));
        assert_eq!(
            has(&bytes, "XREF_OFFSETS_INCONSISTENT"),
            conflict || duplicate
        );
    }
}

#[test]
fn linked_tables_share_an_xref_stream() {
    let mut b = simple("q", INFO_RL);
    let off = b.buf.len();
    b.raw(b"7 0 obj\n42\nendobj\n");
    let trailer = format!("/XRefStm {}", b.buf.len());
    b.stream(
        9,
        "/Type /XRef /W [1 2 1] /Index [7 1] /Size 10",
        &[1, (off >> 8) as u8, off as u8, 0],
    )
    .revision(&trailer);
    let footer = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
    b.buf.truncate(footer);
    b.obj(8, "43").revision(&trailer);
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.revisions[1].objects_added, ["7 0", "8 0", "9 0"]);
    assert!(!r.revisions[1].xref_consistent);
    assert!(r.warnings.iter().any(|w| {
        w.message
            .contains("object 7 is listed in multiple xref sections")
    }));
}

#[test]
fn hybrid_stream_size_covers_its_entries() {
    let mut bytes = hybrid_xref(false, false);
    let pos = bytes.windows(8).position(|w| w == b"/Size 10").unwrap();
    bytes[pos + 6..pos + 8].copy_from_slice(b" 2");
    let r = analyze(&bytes, &PdfOptions::default());
    assert!(!r.revisions[0].xref_consistent);
    assert_eq!(
        r.warnings
            .iter()
            .filter(|w| w.message.contains("/Size"))
            .count(),
        1
    );
    assert!(has(&bytes, "XREF_OFFSETS_INCONSISTENT"));
}

#[test]
fn javascript_and_launch() {
    let mut b = Builder::new();
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /OpenAction << /S /JavaScript /JS (app.alert\\(1\\)) >> >>",
    )
    .obj(2, "<< /Type /Pages /Kids [] /Count 0 >>")
    .obj(3, "<< /S /Launch /F (cmd.exe) >>")
    .revision("/Root 1 0 R");
    let c = codes(&b.bytes());
    assert!(c.contains(&"JAVASCRIPT_PRESENT".to_string()));
    assert!(c.contains(&"LAUNCH_ACTION".to_string()));
}

#[test]
fn embedded_files() {
    let mut b = Builder::new();
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R /Names << /EmbeddedFiles << /Names [(a.txt) 3 0 R] >> >> >>")
        .obj(2, "<< /Type /Pages /Kids [] /Count 0 >>")
        .obj(3, "<< /Type /Filespec /F (a.txt) /UF (a.txt) /EF << /F 4 0 R >> >>")
        .stream(4, "/Type /EmbeddedFile", b"secret")
        .revision("/Root 1 0 R");
    let bytes = b.bytes();
    let r = analyze(
        &bytes,
        &PdfOptions {
            embedded: true,
            ..Default::default()
        },
    );
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "EMBEDDED_FILES")
        .expect("embedded");
    assert_eq!(f.params["count"], "1");
    assert_eq!(r.embedded.len(), 1);
    let e = &r.embedded[0];
    assert_eq!(
        (e.kind.as_str(), e.name.as_str(), e.object.as_str()),
        ("attachment", "a.txt", "4 0")
    );
    assert_eq!(
        &bytes[e.offset as usize..(e.offset + e.length) as usize],
        b"secret"
    );
    // Without the option the list stays empty but the finding remains.
    let r = analyze(&bytes, &PdfOptions::default());
    assert!(r.embedded.is_empty());
}

#[test]
fn invisible_text_render_mode_and_white_fill() {
    let b = simple(
        "BT /F1 12 Tf 3 Tr 72 700 Td (hidden) Tj ET",
        "<< /Producer (pypdf) >>",
    )
    .bytes();
    assert!(has(&b, "INVISIBLE_TEXT"));
    let b = simple(
        "1 g BT /F1 12 Tf 72 700 Td (white) Tj ET",
        "<< /Producer (pypdf) >>",
    )
    .bytes();
    assert!(has(&b, "INVISIBLE_TEXT"));
    let b = simple(
        "q 1 g Q BT /F1 12 Tf 72 700 Td (black) Tj ET",
        "<< /Producer (pypdf) >>",
    )
    .bytes();
    assert!(!has(&b, "INVISIBLE_TEXT"), "q/Q restores the fill colour");
    let b = simple(
        "BT /F1 12 Tf 3 Tr 72 700 Td (   ) Tj ET",
        "<< /Producer (pypdf) >>",
    )
    .bytes();
    assert!(!has(&b, "INVISIBLE_TEXT"), "spaces only");
}

fn scan_page(content: &str) -> Builder {
    let mut b = Builder::new();
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R >>")
        .obj(2, "<< /Type /Pages /Kids [3 0 R] /Count 1 >>")
        .obj(
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Im0 5 0 R >> /Font << /F1 6 0 R >> >> /Contents 4 0 R >>",
        )
        .stream(4, "", content.as_bytes())
        .stream(5, "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceGray /BitsPerComponent 8", b"\x80")
        .obj(6, "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
        .obj(7, "<< /Producer (pypdf) >>")
        .revision("/Root 1 0 R /Info 7 0 R");
    b
}

#[test]
fn scanned_pages_and_text_over_image() {
    let b = scan_page("q 612 0 0 792 0 0 cm /Im0 Do Q").bytes();
    assert_eq!(codes(&b), vec!["SCANNED_PAGES_STRUCTURE_ONLY"]);
    let b = scan_page("q 100 0 0 100 0 0 cm /Im0 Do Q").bytes();
    assert!(codes(&b).is_empty(), "small image is not a scan");
    // Text layer added in a later revision.
    let mut b = scan_page("q 612 0 0 792 0 0 cm /Im0 Do Q");
    b.stream(8, "", b"BT /F1 12 Tf 72 700 Td (USD 9,999) Tj ET")
        .obj(
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /XObject << /Im0 5 0 R >> /Font << /F1 6 0 R >> >> /Contents [4 0 R 8 0 R] >>",
        )
        .revision("/Root 1 0 R /Info 7 0 R");
    let r = analyze(&b.bytes(), &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "TEXT_OVER_SCANNED_IMAGE")
        .expect("overlay");
    assert_eq!(f.params["page"], "1");
    assert_eq!(f.params["text_revision"], "2");
    assert_eq!(r.revisions[1].pages_changed, vec![1]);
    assert_eq!(r.revisions[1].change_kind, vec!["other"]);
}

#[test]
fn font_added_in_later_revision() {
    let mut b = simple(
        "BT /F1 12 Tf 72 700 Td (a) Tj ET",
        "<< /Producer (pypdf) >>",
    );
    b.obj(7, "<< /Type /Font /Subtype /TrueType /BaseFont /ABCDEF+Arial-BoldMT /FontDescriptor 8 0 R >>")
        .obj(8, "<< /Type /FontDescriptor /FontName /ABCDEF+Arial-BoldMT /FontFile2 9 0 R >>")
        .stream(9, "", b"\x00\x01\x00\x00")
        .stream(10, "", b"BT /F2 12 Tf 72 680 Td (b) Tj ET")
        .obj(
            3,
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 5 0 R /F2 7 0 R >> >> /Contents [4 0 R 10 0 R] >>",
        )
        .revision("/Root 1 0 R /Info 6 0 R");
    let r = analyze(&b.bytes(), &PdfOptions::default());
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "FONT_ADDED_IN_LATER_REVISION")
        .expect("font");
    assert_eq!(f.params["font"], "ABCDEF+Arial-BoldMT");
    assert_eq!(f.params["revision"], "2");
    let font = r
        .fonts
        .iter()
        .find(|f| f.name == "ABCDEF+Arial-BoldMT")
        .unwrap();
    assert_eq!(font.subset_prefix.as_deref(), Some("ABCDEF"));
    assert!(font.embedded);
    assert_eq!(font.first_revision, 2);
}

const CMS: &str = "302306092a864886f70d010702a01630140201013100300b06092a864886f70d0107013100";

fn signature_revision(certified: bool) -> Builder {
    let mut b = simple("q", INFO_RL);
    if certified {
        b.obj(
            1,
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 7 0 R >> >>",
        );
    }
    append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
    b
}

fn append_signature(b: &mut Builder, num: u32, filter: &str, hex: &str) {
    let prefix = format!("<< /Type /Sig /SubFilter /{filter} /ByteRange [0 ");
    append_signed_value(b, num, &prefix, hex, " >>");
}

fn append_signed_value(b: &mut Builder, num: u32, prefix: &str, hex: &str, suffix: &str) {
    let pos = b.buf.len() + format!("{num} 0 obj\n").len() + prefix.len();
    let gap = format!("<{hex}>");
    let placeholder = "0000 0000 0000";
    let a = pos + placeholder.len() + "] /Contents ".len();
    let c = a + gap.len();
    b.obj(
        num,
        &format!("{prefix}{placeholder}] /Contents {gap}{suffix}"),
    )
    .revision("/Root 1 0 R");
    // End the signed range immediately after %%EOF, before the writer's LF.
    let range = format!("{a:04} {c:04} {:04}", b.buf.len() - c - 1);
    b.buf[pos..pos + placeholder.len()].copy_from_slice(range.as_bytes());
}

fn check_gap(filter: &str, hex: &str, covered: bool) {
    let mut b = simple("q", INFO_RL);
    append_signature(&mut b, 7, filter, hex);
    let r = analyze(&b.buf, &PdfOptions::default());
    let s = &r.signatures[0];
    assert_eq!(s.covers_revision, covered, "{filter} {hex:?}");
    assert_eq!((s.digest_ok, s.signature_ok), (None, None));
    assert_eq!(r.revisions[1].signed_by.len(), usize::from(covered));
    let failure = r
        .findings
        .iter()
        .find(|f| f.code == "SIGNATURE_INTEGRITY_FAILED");
    assert_eq!(
        failure.map(|f| f.params["reason"].as_str()),
        (!covered).then_some("byterange_gap_not_contents")
    );
    // One notice per signature: the integrity finding already says that it cannot be trusted.
    assert_eq!(
        r.findings.iter().any(|f| f.code == "SIGNATURE_NOT_CHECKED"),
        covered
    );
}

#[test]
fn a_signature_is_seen_whatever_holds_its_value() {
    let value = |start: usize, end: Option<usize>| {
        let head = "/Type /Sig /SubFilter /adbe.pkcs7.detached /ByteRange [0 ";
        let a = start + head.len() + "0000 0000 0000] /Contents ".len();
        let c = a + CMS.len() + 2;
        let tail = end.map_or(0, |e| e - c);
        format!("{head}{a:04} {c:04} {tail:04}] /Contents <{CMS}>")
    };
    let catalog = "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R] >> >>";
    let direct = "<< /FT /Sig /T (s) /V << ";
    let field = "<< /FT /Sig /T (s) /V 7 0 R >>";
    for form in ["direct", "stream", "reference"] {
        let build = |end| {
            let mut b = simple("q", INFO_RL);
            b.obj(1, catalog);
            let at = |b: &Builder, num: u32, head: &str| {
                b.buf.len() + format!("{num} 0 obj\n").len() + head.len()
            };
            match form {
                "direct" => {
                    let v = value(at(&b, 8, direct), end);
                    b.obj(8, &format!("{direct}{v} >> >>"));
                }
                "stream" => {
                    let v = value(at(&b, 7, "<< "), end);
                    b.obj(7, &format!("<< {v} /Length 1 >>\nstream\nq\nendstream"));
                    b.obj(8, field);
                }
                _ => {
                    let v = value(at(&b, 9, "<< "), end);
                    b.obj(9, &format!("<< {v} >>"))
                        .obj(7, "9 0 R")
                        .obj(8, field);
                }
            }
            b.revision("/Root 1 0 R");
            b.buf
        };
        let end = build(None).len() - 1;
        let r = analyze(&build(Some(end)), &PdfOptions::default());
        assert_eq!(r.signatures.len(), 1, "{form}");
        assert_eq!(r.signatures[0].field, "s", "{form}");
        assert!(r.signatures[0].covers_revision, "{form}");
        let codes: Vec<_> = r.findings.iter().map(|f| f.code.as_str()).collect();
        assert!(codes.contains(&"SIGNATURE_NOT_CHECKED"), "{form} {codes:?}");
        assert!(!codes.contains(&"SIGNATURE_INTEGRITY_FAILED"), "{form}");
    }
}

#[test]
fn a_field_path_may_use_other_generations_and_an_indirect_type() {
    for (fields, v) in [
        ("8 0", "7 0"),
        ("8 5", "7 0"),
        ("8 0", "7 5"),
        ("8 5", "7 5"),
    ] {
        let mut b = simple("q", INFO_RL);
        let catalog =
            format!("<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [{fields} R] >> >>");
        b.obj(1, &catalog)
            .obj(7, "<< /Type /Sox /Contents <3000> >>")
            .obj(8, &format!("<< /FT 9 0 R /T (s) /V {v} R >>"))
            .obj(9, "/Sig")
            .revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(r.signatures.len(), 1, "{fields} {v}");
        assert_eq!(r.signatures[0].field, "s", "{fields} {v}");
    }
}

#[test]
fn the_signature_counts_and_not_what_its_number_held_before() {
    let catalog = |v: &str| {
        format!(
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [<< /FT /Sig /T (s) {v} >>] >> >>"
        )
    };
    let stream = "<< /Length 1 >>\nstream\nq\nendstream";
    let annotation = "<< /Type /Annot /Subtype /Text /Contents (note) >>";
    for (before, early) in [
        ("<< /Kind /Other >>", false),
        (stream, false),
        (annotation, false),
        ("<< /Type /Sig >>", false),
        // The field already refers to its prepared value.
        ("<< /Type /Sig >>", true),
        ("<< /Type /Sig /Contents <> >>", true),
        ("<< /ByteRange [0 0 0 0] /Contents <> >>", true),
        ("<< /ByteRange [0 0 0 0] /Contents <000000> >>", true),
    ] {
        let mut b = simple("q", INFO_RL);
        b.obj(7, before)
            .obj(1, &catalog(if early { "/V 7 0 R" } else { "" }))
            .revision("/Root 1 0 R");
        b.obj(1, &catalog("/V 7 0 R"));
        append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(r.signatures.len(), 1, "{before} {early}");
        assert!(r.signatures[0].covers_revision, "{before} {early}");
        assert_eq!(r.signatures[0].field, "s", "{before} {early}");
        assert!(
            !r.findings
                .iter()
                .any(|f| f.params.get("reason").map(String::as_str) == Some("no_signature_data")),
            "{before} {early}"
        );
    }
    // A prepared value in the field itself or in another object, replaced by the signature.
    for before in [
        "/V << /Type /Sig >>",
        "/V << /ByteRange [0 0 0 0] /Contents <> >>",
        "/V << /ByteRange [0 0 0 0] /Contents <000000> >>",
        "/V 9 0 R",
    ] {
        let mut b = simple("q", INFO_RL);
        b.obj(9, "<< /Type /Sig >>")
            .obj(1, &catalog(before))
            .revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(r.signatures.len(), 1, "{before}");
        if before.contains("/ByteRange") {
            assert!(
                r.findings
                    .iter()
                    .any(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
            );
        }
        b.obj(1, &catalog("/V 7 0 R"));
        append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(r.signatures.len(), 1, "{before}");
        assert!(r.signatures[0].covers_revision, "{before}");
    }
    // Renaming /Contents does not turn a signature into a prepared value.
    let mut b = simple("q", INFO_RL);
    b.obj(1, &catalog("/V 7 0 R"))
        .obj(7, "<< /ByteRange [0 1 2 3] /Other <3000> >>")
        .revision("/Root 1 0 R");
    append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 2);
    assert_eq!(r.signatures[0].byte_range, [0, 1, 2, 3]);
    assert!(r.signatures[1].covers_revision);
}

#[test]
fn a_signature_object_can_hold_two_signatures() {
    let mut b = simple("q", INFO_RL);
    for _ in 0..2 {
        append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
    }
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 2);
    assert_eq!(r.signatures[0].revision, Some(2));
    assert_eq!(r.signatures[1].revision, Some(3));
    assert!(r.signatures.iter().all(|s| s.covers_revision));
}

#[test]
fn a_direct_signature_value_can_change_between_revisions() {
    let mut b = simple("q", INFO_RL);
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R] >> >>",
    );
    for hex in ["", "0000", "0001", "0002"] {
        let value = format!("<< /ByteRange [0 1 2 3] /Contents <{hex}> >>");
        b.obj(8, &format!("<< /FT /Sig /T (s) /V {value} >>"))
            .revision("/Root 1 0 R");
    }
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 2);
    assert_eq!(r.signatures[0].later_revisions, [5]);
    assert!(r.signatures[1].later_revisions.is_empty());
}

#[test]
fn two_inline_signature_fields_can_have_the_same_name() {
    let mut b = simple("q", INFO_RL);
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [
        << /FT /Sig /T (s) /V << /ByteRange [0 1 2 3] /Contents <3000> >> >>
        << /FT /Sig /T (s) /V << /ByteRange [0 4 5 6] /Contents <3000> >> >>
    ] >> >>",
    )
    .revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 2);
    assert_eq!(r.signatures[0].byte_range, [0, 1, 2, 3]);
    assert_eq!(r.signatures[1].byte_range, [0, 4, 5, 6]);
}

#[test]
fn a_large_direct_signature_keeps_its_first_position() {
    let mut b = simple("q", INFO_RL);
    let hex = "ab".repeat(64 * 1024);
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R] >> >>",
    )
    .obj(
        8,
        &format!("<< /FT /Sig /T (s) /V << /Contents <{hex}> >> >>"),
    )
    .revision("/Root 1 0 R");
    for i in 0..32 {
        b.obj(9, &i.to_string()).revision("/Root 1 0 R");
    }
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 1);
    assert_eq!(r.signatures[0].field, "s");
    assert_eq!(
        r.signatures[0].later_revisions,
        (3..=34).collect::<Vec<_>>()
    );
}

#[test]
fn an_unchanged_signature_keeps_its_first_position() {
    let mut b = simple("q", INFO_RL);
    let start = b.buf.len();
    append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
    let body = std::str::from_utf8(&b.buf[start..])
        .unwrap()
        .lines()
        .nth(1)
        .unwrap()
        .to_owned();
    b.obj(7, &body).revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 1);
    assert_eq!(r.signatures[0].revision, Some(2));
    assert!(r.signatures[0].covers_revision);
}

#[test]
fn a_signature_rewritten_without_padding_keeps_its_coverage() {
    let mut b = simple("q", INFO_RL);
    let start = b.buf.len();
    let padded = format!("{CMS}000000");
    append_signature(&mut b, 7, "adbe.pkcs7.detached", &padded);
    let body = std::str::from_utf8(&b.buf[start..])
        .unwrap()
        .lines()
        .nth(1)
        .unwrap()
        .replace(&padded, CMS);
    b.obj(7, &body).revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 1);
    assert_eq!(r.signatures[0].revision, Some(2));
    assert!(r.signatures[0].covers_revision);
    assert!(
        !r.findings
            .iter()
            .any(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
    );
}

#[test]
fn many_kids_inherit_a_long_field_name() {
    let mut b = simple("q", INFO_RL);
    let parent = "p".repeat(8192);
    let kids = "<< /T (other) /FT /Tx /V (text) >> ".repeat(1000);
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R] >> >>",
    )
    .obj(
        8,
        &format!("<< /FT /Sig /T ({parent}) /Kids [{kids} << /T (s) /V 7 0 R >>] >>"),
    )
    .obj(7, "<< /Contents <3000> >>")
    .revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 1);
    assert_eq!(r.signatures[0].field, format!("{parent}.s"));
}

#[test]
fn a_field_value_without_signature_data_is_reported_once() {
    for value in [
        "<< /Type /Sig >>",
        "<< /Contents <> >>",
        "<< /Other <3000> >>",
    ] {
        let mut b = simple("q", INFO_RL);
        b.obj(
            1,
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [8 0 R] >> >>",
        )
        .obj(7, value)
        .obj(8, "<< /FT /Sig /T (s) /V 7 0 R >>")
        .revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        let f: Vec<_> = r
            .findings
            .iter()
            .filter(|f| {
                matches!(
                    f.code.as_str(),
                    "SIGNATURE_NOT_CHECKED" | "SIGNATURE_INTEGRITY_FAILED"
                )
            })
            .collect();
        assert_eq!(f.len(), 1, "{value}");
        assert_eq!(f[0].code, "SIGNATURE_NOT_CHECKED");
        assert_eq!(f[0].params["reason"], "no_signature_data");
    }
}

#[test]
fn a_field_value_with_another_type_is_still_a_signature() {
    let mut bytes =
        include_bytes!("../../../examples/sample/evidence/signed-then-modified.pdf").to_vec();
    let before = analyze(&bytes, &PdfOptions::default());
    assert!(!has(&bytes, "SIGNATURE_NOT_CHECKED"));
    let at: Vec<usize> = (0..bytes.len() - 11)
        .filter(|&i| bytes[i..].starts_with(b"/Type /Sig") && !bytes[i + 10].is_ascii_alphabetic())
        .collect();
    assert!(!at.is_empty());
    for i in at {
        bytes[i + 7..i + 10].copy_from_slice(b"Sox");
    }
    let after = analyze(&bytes, &PdfOptions::default());
    assert_eq!(after.signatures.len(), before.signatures.len());
    assert!(has(&bytes, "SIGNATURE_INTEGRITY_FAILED"));
}

#[test]
fn a_size_equal_to_the_highest_number_is_only_a_warning() {
    let mut b = simple("q", INFO_RL);
    let pos = b.buf.windows(7).rposition(|w| w == b"/Size 7").unwrap();
    b.buf[pos..pos + 7].copy_from_slice(b"/Size 6");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert!(r.revisions[0].xref_consistent);
    assert!(
        r.warnings
            .iter()
            .any(|w| w.message.contains("one too small"))
    );
}

#[test]
fn a_length_that_was_already_wrong_matters_only_for_page_content() {
    for (kind, unchanged) in [("/Type /Metadata /Subtype /XML", true), ("", false)] {
        let mut b = simple("q", INFO_RL);
        b.obj(8, &format!("<< {kind} /Length 99 >>\nstream\nQ\nendstream"))
            .revision("/Root 1 0 R");
        b.stream(8, kind, b"Q").revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(
            r.revisions[2].objects_changed.is_empty(),
            unchanged,
            "{kind}"
        );
        b.stream(8, kind, b"q").revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(r.revisions[3].objects_changed, ["8 0"]);
    }
}

#[test]
fn duplicate_contents_does_not_match_the_gap() {
    for (prefix, suffix) in [
        ("<< /Type /Sig /ByteRange [0 ", " >>"),
        (
            "<< /FT /Sig /T (s) /V << /Type /Sig /ByteRange [0 ",
            " >> >>",
        ),
    ] {
        let mut b = simple("q", INFO_RL);
        b.obj(
            1,
            "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [7 0 R] >> >>",
        );
        append_signed_value(
            &mut b,
            7,
            prefix,
            CMS,
            &format!(" /Contents <{CMS}>{suffix}"),
        );
        let r = analyze(&b.buf, &PdfOptions::default());
        let failure = r
            .findings
            .iter()
            .find(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
            .unwrap();
        assert_eq!(failure.params["reason"], "byterange_gap_not_contents");
    }
}

#[test]
fn unchecked_signature_reasons() {
    for (filter, hex, reason) in [
        ("Custom", CMS, "unsupported_format"),
        (
            "adbe.pkcs7.detached",
            "300d06092a864886f70d010702a000",
            "unreadable_cms",
        ),
    ] {
        let mut b = simple("q", INFO_RL);
        append_signature(&mut b, 7, filter, hex);
        let r = analyze(&b.buf, &PdfOptions::default());
        let notice = r
            .findings
            .iter()
            .find(|f| f.code == "SIGNATURE_NOT_CHECKED")
            .unwrap();
        assert_eq!(notice.params["reason"], reason);
    }
}

#[test]
fn coverage_requires_one_value_for_the_subfilter() {
    for filter in ["adbe.x509.rsa_sha1", "Custom"] {
        check_gap(filter, "0402aabb0000", true);
        check_gap(filter, "048101ff", true);
        for hex in ["0402aabb0001", "0402aabb0500", "0402aa", "0000", "048102ff"] {
            check_gap(filter, hex, false);
        }
    }
    for filter in [
        "adbe.pkcs7.detached",
        "ETSI.CAdES.detached",
        "adbe.pkcs7.sha1",
        "ETSI.RFC3161",
    ] {
        check_gap(filter, CMS, true);
        check_gap(filter, "0402aabb0000", false);
        check_gap(filter, &format!("{CMS}0001"), false);
    }
}

#[test]
fn coverage_accepts_one_complete_ber_envelope() {
    let nested = format!("3080{}a0803080{}000000000000", &CMS[4..26], &CMS[34..]);
    for filter in [
        "adbe.pkcs7.detached",
        "ETSI.CAdES.detached",
        "adbe.pkcs7.sha1",
        "ETSI.RFC3161",
    ] {
        check_gap(filter, &format!("3080{}0000", &CMS[4..]), true);
        check_gap(filter, &format!("{nested}000000"), true);
        check_gap(filter, &nested[..nested.len() - 2], false);
        check_gap(filter, &format!("{nested}0001"), false);
        check_gap(filter, &nested.replace("010702", "010701"), false);
    }
    check_gap("Custom", "3080040200000000", true);
    check_gap("Custom", "300430800000", true);
    for hex in [
        "04800000",
        "308004020000",
        "30020000",
        "300330800000",
        "30800001ff0000",
        "04ff00",
        "0489ffffffffffffffffff",
    ] {
        check_gap("Custom", hex, false);
    }
    for n in [64, 65] {
        check_gap(
            "Custom",
            &format!("{}{}", "3080".repeat(n), "0000".repeat(n)),
            n == 64,
        );
    }
}

#[test]
fn hex_contents_accept_pdf_whitespace_only() {
    for (separator, covered) in [("\0\t\n\x0c\r ", true), ("\x0b", false), ("!", false)] {
        check_gap(
            "adbe.pkcs7.detached",
            &format!("3{separator}{}", &CMS[1..]),
            covered,
        );
    }
}

#[test]
fn structural_stream_relocation_requires_identical_content_and_usable_lengths() {
    let original = "<< /Type /ObjStm /N 1 /First 4 /Length 5 >>\nstream\n9 0 1\nendstream";
    let repaired = original.replace("/Length 5", "/Length 99");
    let xref = "<< /Type /XRef /Size 10 /W [1 2 1] /Length 4 >>\nstream\n1234\nendstream";
    for (old, new, changed) in [
        (original, original.to_owned(), false),
        (original, original.replace("9 0 1", "9 0 2"), true),
        (original, original.replace("/N 1", "/N 0"), true),
        (repaired.as_str(), repaired.clone(), true),
        (xref, xref.to_owned(), false),
        (xref, xref.replace("1234", "1235"), true),
    ] {
        let mut b = simple("q", INFO_RL);
        b.obj(8, old).obj(
            1,
            "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 7 0 R >> >>",
        );
        append_signature(&mut b, 7, "adbe.pkcs7.detached", CMS);
        b.obj(8, &new).revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(r.signatures[0].covers_revision);
        assert_eq!(r.signatures[0].docmdp, Some(2));
        assert_eq!(r.revisions[2].objects_changed.len(), usize::from(changed));
        assert_eq!(r.revisions[2].change_kind == ["other"], changed);
        for code in ["CONTENT_CHANGED_AFTER_SIGNATURE", "DOCMDP_VIOLATION"] {
            assert_eq!(
                r.findings.iter().any(|f| f.code == code),
                changed,
                "{code} {new}"
            );
        }
    }
}

#[test]
fn structural_stream_lengths_must_resolve_in_both_revisions() {
    let stream = "<< /Type /ObjStm /N 1 /First 4 /Length 10 0 R >>\nstream\n9 0 1\nendstream";
    for (before, after) in [("5", "5"), ("99", "5"), ("5", "99")] {
        let mut b = simple("q", INFO_RL);
        b.obj(8, stream).obj(10, before).revision("/Root 1 0 R");
        b.obj(8, stream).obj(10, after).revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert_eq!(
            r.revisions[2].objects_changed.iter().any(|id| id == "8 0"),
            before != after
        );
    }
}

/// `listed` free numbers in the first index make every later reference scan that much larger.
fn successive_index_revisions(count: usize, listed: usize) -> rv_pdfauth_pdf::PdfReport {
    let mut b = signature_revision(true);
    let mut prev = analyze(&b.buf, &PdfOptions::default()).revisions[1]
        .startxref
        .unwrap();
    for i in 0..count {
        let at = b.buf.len();
        let free = if i == 0 { listed } else { 0 };
        let mut row = vec![1, (at >> 16) as u8, (at >> 8) as u8, at as u8, 0];
        row.resize(5 + 5 * free, 0);
        b.stream(
            9,
            &format!(
                "/Type /XRef /Size 10 /Root 1 0 R /Prev {prev} /W [1 3 1] /Index [9 1 100 {free}]"
            ),
            &row,
        )
        .raw(format!("startxref\n{at}\n%%EOF\n").as_bytes());
        prev = at as u64;
    }
    analyze(&b.buf, &PdfOptions::default())
}

#[test]
fn successive_startxref_streams_can_reuse_the_index_object() {
    let r = successive_index_revisions(2, 0);
    assert!(r.revisions.iter().all(|rev| rev.xref_consistent));
    assert_eq!(r.revisions[3].objects_changed, ["9 0"]);
    assert!(r.revisions[3].change_kind.is_empty());
    assert!(
        r.findings
            .iter()
            .all(|f| f.severity != rv_pdfauth_pdf::Severity::High)
    );
}

#[test]
fn index_reference_scans_share_a_file_limit() {
    // Later revisions only read what changed, so long and large files stay within the limit.
    for (count, listed) in [(67, 0), (10, 100_000)] {
        let r = successive_index_revisions(count, listed);
        assert!(r.revisions.iter().all(|rev| rev.xref_consistent));
        assert!(
            r.revisions[2..]
                .iter()
                .all(|rev| rev.change_kind.is_empty())
        );
        assert!(
            r.findings
                .iter()
                .all(|f| f.severity != rv_pdfauth_pdf::Severity::High)
        );
    }
    // Beyond the limit the use is unknown, which counts as a change.
    let r = successive_index_revisions(3, 400_000);
    assert_eq!(
        r.warnings
            .iter()
            .filter(|w| w.message
                == "Index scan limit reached. Further index streams count as changed.")
            .count(),
        1
    );
    assert_eq!(r.revisions[3].change_kind, ["other"]);
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == "CONTENT_CHANGED_AFTER_SIGNATURE")
    );
}

#[test]
fn changed_xref_requires_two_unreferenced_section_streams_to_be_neutral() {
    for (sections, references, neutral) in [
        ([true, true], [false, false], true),
        ([false, true], [false, false], false),
        ([true, false], [false, false], false),
        ([true, true], [true, false], false),
        ([true, true], [false, true], false),
    ] {
        let mut b = signature_revision(true);
        for (used, referenced) in sections.into_iter().zip(references) {
            let extra = if referenced { "/IndexRef [9 0 R]" } else { "" };
            b.obj(6, &format!("<< /Producer (pypdf) {extra} >>"));
            let at = b.buf.len();
            let row = [1, (at >> 8) as u8, at as u8, 0];
            b.stream(9, "/Type /XRef /Size 10 /W [1 2 1] /Index [9 1]", &row);
            let link = if used {
                format!("/XRefStm {at}")
            } else {
                String::new()
            };
            b.revision(&format!("/Root 1 0 R /Info 6 0 R {link}"));
        }
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(r.revisions.iter().all(|rev| rev.xref_consistent));
        assert!(r.revisions[3].objects_changed.iter().any(|id| id == "9 0"));
        for code in ["CONTENT_CHANGED_AFTER_SIGNATURE", "DOCMDP_VIOLATION"] {
            assert_eq!(
                r.findings.iter().any(|f| f.code == code),
                !neutral,
                "{sections:?} {references:?}"
            );
        }
    }
}

#[test]
fn successive_signatures_and_dss_preserve_coverage() {
    let mut b = signature_revision(true);
    append_signature(&mut b, 8, "ETSI.CAdES.detached", CMS);
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 7 0 R >> /DSS 9 0 R >>",
    )
    .obj(9, "<< /Certs [10 0 R] >>")
    .stream(10, "", b"certificate")
    .revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 2);
    assert!(r.signatures.iter().all(|s| s.covers_revision));
    assert_eq!(r.signatures[0].later_revisions, [3, 4]);
    assert_eq!(r.signatures[1].later_revisions, [4]);
    assert_eq!(r.revisions[2].change_kind, ["signature"]);
    assert_eq!(r.revisions[3].change_kind, ["signature"]);
    assert!(
        r.findings
            .iter()
            .all(|f| f.severity != rv_pdfauth_pdf::Severity::High),
        "{:?}",
        r.findings
    );
}

#[test]
fn linearized_first_page_and_main_sections_form_one_revision() {
    let mut b = Builder::new();
    let first = b.buf.len();
    b.raw(b"3 0 obj\n<< /Linearized 1 >>\nendobj\n");
    let front = b.buf.len();
    b.raw(
        format!("xref\n3 1\n{first:010} 00000 n\r\ntrailer\n<< /Size 5 /Root 1 0 R /Prev ")
            .as_bytes(),
    );
    let prev = b.buf.len();
    b.raw(b"0000000000 >>\nstartxref\n0\n%%EOF\n");
    b.obj(1, "<< /Type /Catalog /Pages 2 0 R >>")
        .obj(2, "<< /Type /Pages /Kids [4 0 R] /Count 1 >>")
        .obj(4, "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] >>");
    let main = b.buf.len();
    b.revision("/Root 1 0 R");
    b.buf[prev..prev + 10].copy_from_slice(format!("{main:010}").as_bytes());
    let footer = b.buf.windows(9).rposition(|w| w == b"startxref").unwrap();
    b.buf.truncate(footer);
    b.raw(format!("startxref\n{front}\n%%EOF\n").as_bytes());
    let main_size = b.buf.windows(7).rposition(|w| w == b"/Size 5").unwrap();
    b.buf[main_size + 6] = b'4';
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.revisions.len(), 1);
    assert!(r.revisions[0].xref_consistent);
    assert_eq!(r.page_count, Some(1));
    assert!(
        r.findings
            .iter()
            .all(|f| f.severity != rv_pdfauth_pdf::Severity::High)
    );
    let front_size = b.buf.windows(7).position(|w| w == b"/Size 5").unwrap();
    b.buf[front_size + 6] = b'3';
    assert!(has(&b.buf, "XREF_OFFSETS_INCONSISTENT"));
}

#[test]
fn replacements_require_readable_objects_and_usable_stream_lengths() {
    for replacement in [
        "<< /Incomplete",
        "<< /Length 99 >>\nstream\nq\nendstream",
        "<< /Type /XRef /Length 1 >>\nstream\nq\nendstream",
        "<< /Type /ObjStm /Length 1 >>\nstream\nq\nendstream",
    ] {
        let mut b = signature_revision(true);
        b.obj(4, replacement).revision("/Root 1 0 R");
        let r = analyze(&b.buf, &PdfOptions::default());
        assert!(r.signatures[0].covers_revision);
        assert_eq!(r.signatures[0].docmdp, Some(2));
        assert!(r.findings.iter().any(|f| f.code == "DOCMDP_VIOLATION"));
        assert_eq!(r.revisions[2].objects_changed, ["4 0"], "{replacement}");
        assert_eq!(r.revisions[2].change_kind, ["other"], "{replacement}");
        assert!(
            r.findings
                .iter()
                .any(|f| f.code == "CONTENT_CHANGED_AFTER_SIGNATURE")
        );
    }
}

#[test]
fn an_inline_signature_uses_the_docmdp_level_at_signing() {
    let mut b = simple("q", INFO_RL);
    b.obj(7, "<< /P 1 >>");
    let prefix = "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [
        << /FT /Sig /T (s) /V << /Type /Sig /SubFilter /adbe.pkcs7.detached
        /Reference [<< /TransformMethod /DocMDP /TransformParams 7 0 R >>]
        /ByteRange [0 ";
    append_signed_value(&mut b, 1, prefix, CMS, " >> >>] >> >>");
    b.obj(7, "<< /P 3 >>").revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 1);
    assert_eq!(r.signatures[0].revision, Some(2));
    assert!(r.signatures[0].covers_revision);
    assert_eq!(r.signatures[0].docmdp, Some(1));
}

#[test]
fn docmdp_uses_the_catalog_at_signing() {
    let mut b = signature_revision(false);
    b.obj(
        1,
        "<< /Type /Catalog /Pages 2 0 R /Perms << /DocMDP 7 0 R >> >>",
    )
    .revision("/Root 1 0 R");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert_eq!(r.signatures[0].revision, Some(2));
    assert_eq!(r.signatures[0].docmdp, None);
}

#[test]
fn coverage_allows_pdf_whitespace_after_the_signed_eof() {
    let mut b = signature_revision(false);
    b.buf.pop();
    for tail in [b"\n\n".as_slice(), b"\0\0\0", b" \t\n\x0c\r\0 "] {
        let r = analyze(&[b.buf.as_slice(), tail].concat(), &PdfOptions::default());
        assert!(r.signatures[0].covers_revision);
        assert!(
            !r.findings
                .iter()
                .any(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
        );
    }
    b.raw(b"\n\0\x0b ");
    let r = analyze(&b.buf, &PdfOptions::default());
    assert!(!r.signatures[0].covers_revision);
    assert!(
        r.findings
            .iter()
            .any(|f| f.code == "SIGNATURE_INTEGRITY_FAILED"
                && f.params["reason"] == "byterange_not_at_revision_end")
    );
}

#[test]
fn coverage_requires_hex_cms_zero_padding_and_a_signed_end() {
    let full = sample("signed-then-modified.pdf");
    let report = analyze(&full, &PdfOptions::default());
    let signed = revision_bytes(&full, &report, 2).unwrap();
    let br = &report.signatures[0].byte_range;
    let (a, b) = (br[1] as usize, br[2] as usize);
    let check = |bytes: &[u8], reason: &str| {
        let r = analyze(bytes, &PdfOptions::default());
        let s = &r.signatures[0];
        assert_eq!(s.revision, Some(2));
        assert!(!s.covers_revision);
        assert!(r.revisions[1].signed_by.is_empty());
        let f = r
            .findings
            .iter()
            .find(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
            .unwrap();
        assert_eq!(f.params["reason"], reason);
    };
    for &digit in b"1!" {
        let mut gap = signed.to_vec();
        gap[b - 2] = digit;
        check(&gap, "byterange_gap_not_contents");
    }
    let mut literal = signed.to_vec();
    literal[a] = b'(';
    literal[b - 1] = b')';
    check(&literal, "byterange_gap_not_contents");
    check(
        &[signed, b"\r\nx"].concat(),
        "byterange_not_at_revision_end",
    );
    for tail in [b"\r".as_slice(), b"\n", b"\r\n", b"\n\n", b" ", b"\0\0"] {
        let r = analyze(&[signed, tail].concat(), &PdfOptions::default());
        assert!(r.signatures[0].covers_revision);
    }
}

#[test]
fn signature_checks_on_the_signed_sample() {
    let full = sample("signed-then-modified.pdf");
    let r = analyze(&full, &PdfOptions::default());
    assert_eq!(r.signatures.len(), 1);
    let s = &r.signatures[0];
    assert_eq!(s.sub_filter.as_deref(), Some("adbe.pkcs7.detached"));
    assert_eq!(s.revision, Some(2));
    assert!(s.covers_revision);
    assert_eq!((s.digest_ok, s.signature_ok), (Some(true), Some(true)));
    assert_eq!(s.docmdp, Some(2));
    assert_eq!(s.later_revisions, vec![3]);
    assert!(
        s.signer_subject
            .as_deref()
            .unwrap_or("")
            .contains("Ana Ruiz")
    );
    assert_eq!(r.revisions[1].signed_by, vec!["Signature1"]);
    assert_eq!(r.revisions[1].change_kind, vec!["signature"]);
    let c = codes(&full);
    for code in [
        "CONTENT_CHANGED_AFTER_SIGNATURE",
        "DOCMDP_VIOLATION",
        "SIGNATURE_PRESENT_TRUST_NOT_VERIFIED",
    ] {
        assert!(c.contains(&code.to_string()), "{}", code);
    }
    assert!(!c.contains(&"SIGNATURE_INTEGRITY_FAILED".to_string()));

    // The signed revision alone: no change after signing.
    let rev2 = revision_bytes(&full, &r, 2).unwrap().to_vec();
    let c2 = codes(&rev2);
    assert!(!c2.contains(&"CONTENT_CHANGED_AFTER_SIGNATURE".to_string()));
    assert!(!c2.contains(&"DOCMDP_VIOLATION".to_string()));

    // One byte changed inside the signed range: the message digest no longer matches.
    let mut bad = rev2.clone();
    let pos = String::from_utf8_lossy(&bad)
        .find("SAMPLE - signed")
        .unwrap();
    bad[pos] = b'a';
    let r = analyze(&bad, &PdfOptions::default());
    assert_eq!(r.signatures[0].digest_ok, Some(false));
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
        .expect("integrity");
    assert!(f.params["reason"].contains("digest_mismatch"));

    // A byte changed inside the CMS signature value: signature maths fail.
    let mut bad = rev2.clone();
    let br = &r.signatures[0].byte_range;
    let sig_hex_end = br[2] as usize - 2;
    let p = (br[1] as usize..sig_hex_end)
        .rev()
        .find(|&i| bad[i] != b'0')
        .unwrap()
        - 40;
    bad[p] = if bad[p] == b'a' { b'b' } else { b'a' };
    let r = analyze(&bad, &PdfOptions::default());
    assert_eq!(r.signatures[0].digest_ok, Some(true));
    assert_eq!(r.signatures[0].signature_ok, Some(false));
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "SIGNATURE_INTEGRITY_FAILED")
        .expect("integrity");
    assert_eq!(f.params["reason"], "signature_invalid");
}

#[test]
fn object_tree_and_xref_stream_sample() {
    let b = sample("online-editor.pdf");
    let r = analyze(
        &b,
        &PdfOptions {
            object_tree: true,
            ..Default::default()
        },
    );
    assert_eq!(r.revisions[0].xref_kind, "stream");
    let objs = r.object_tree["revisions"][0]["objects"].as_array().unwrap();
    assert!(objs.iter().any(|o| o["type"] == "Catalog"));
    assert!(
        objs.iter()
            .any(|o| o["in_object_stream"].as_u64().is_some())
    );
}

#[test]
fn starter_db_is_exposed() {
    let db = rv_pdfauth_pdf::starter_db();
    assert!(db.entries.len() >= 25);
    // Extra databases from the core are used too.
    let extra = rv_pdfauth_pdf::FingerprintDb {
        name: "case-learned".into(),
        version: "1".into(),
        entries: vec![rv_pdfauth_pdf::FingerprintEntry {
            id: "acme".into(),
            label: "Acme Writer".into(),
            category: "pdf_editor".into(),
            producer_contains: vec!["acme writer".into()],
            source: "learned from case TEST".into(),
            ..Default::default()
        }],
    };
    let b = simple("", "<< /Producer (Acme Writer 1.0) >>").bytes();
    let r = analyze(
        &b,
        &PdfOptions {
            fingerprints: vec![extra],
            ..Default::default()
        },
    );
    assert!(r.findings.iter().any(|f| f.code == "EDITOR_FINGERPRINT"));
    assert!(!r.findings.iter().any(|f| f.code == "UNKNOWN_PRODUCER"));
}
