//! PDF signatures: ByteRange coverage, CMS message digest and RSA PKCS#1 v1.5 signature maths for
//! adbe.pkcs7.detached / ETSI.CAdES.detached, signer subject, signing time, DocMDP.
//! Trust chain and revocation are NOT validated (v1 scope, see ADR 0001).
//!
//! CMS is walked with a minimal DER reader (no SET-ordering strictness); certificates are parsed
//! with `x509-cert` and keys with `rsa`.

use crate::doc::{Doc, Loc};
use crate::meta::iso_utc;
use crate::obj::{Dict, Lexer, Obj, Ref, Tok, is_ws, text_string};
use der::Decode;
use sha2_legacy::Digest;
use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::rc::Rc;

const OID_SIGNED_DATA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x07, 0x02];
const OID_SHA256: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
const OID_SHA384: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02];
const OID_SHA512: &[u8] = &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03];
const OID_RSA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01];
const OID_RSA_SHA256: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B];
const OID_RSA_SHA384: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0C];
const OID_RSA_SHA512: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0D];
const OID_MESSAGE_DIGEST: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x04];
const OID_SIGNING_TIME: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x09, 0x05];

#[derive(Clone, Copy, Debug)]
pub struct Tlv<'a> {
    pub tag: u8,
    pub content: &'a [u8],
    pub raw: &'a [u8],
}

/// Reads one DER TLV (definite lengths only, ≤ 4 length bytes). Returns it and the rest.
pub fn tlv(d: &[u8]) -> Option<(Tlv<'_>, &[u8])> {
    let tag = *d.first()?;
    if tag & 0x1F == 0x1F {
        return None; // high tag numbers are not used in CMS
    }
    let l0 = *d.get(1)?;
    let (len, hdr) = if l0 < 0x80 {
        (usize::from(l0), 2)
    } else {
        let n = usize::from(l0 & 0x7F);
        if n == 0 || n > 4 {
            return None;
        }
        let mut v = 0usize;
        for i in 0..n {
            v = (v << 8) | usize::from(*d.get(2 + i)?);
        }
        (v, 2 + n)
    };
    let end = hdr.checked_add(len)?;
    let raw = d.get(..end)?;
    Some((
        Tlv {
            tag,
            content: raw.get(hdr..)?,
            raw,
        },
        d.get(end..)?,
    ))
}

fn children(content: &[u8]) -> Vec<Tlv<'_>> {
    let mut out = Vec::new();
    let mut rest = content;
    while !rest.is_empty() && out.len() < 10_000 {
        match tlv(rest) {
            Some((t, r)) => {
                out.push(t);
                rest = r;
            }
            None => break,
        }
    }
    out
}

#[derive(Debug, Default, Clone)]
pub struct CmsCheck {
    pub digest_ok: Option<bool>,
    pub signature_ok: Option<bool>,
    pub signer_subject: Option<String>,
    pub signing_time: Option<String>,
    /// Why the signature value was not checked, as a code for the findings.
    pub unchecked: Option<&'static str>,
    pub note: Option<String>,
}

impl CmsCheck {
    fn not_checked(&mut self, code: &'static str, note: &str) {
        self.unchecked = Some(code);
        self.note = Some(note.into());
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Hash {
    S256,
    S384,
    S512,
}

fn hash_of(oid: &[u8]) -> Option<Hash> {
    match oid {
        OID_SHA256 => Some(Hash::S256),
        OID_SHA384 => Some(Hash::S384),
        OID_SHA512 => Some(Hash::S512),
        _ => None,
    }
}

fn digest(h: Hash, parts: &[&[u8]]) -> Vec<u8> {
    match h {
        Hash::S256 => {
            let mut d = sha2_legacy::Sha256::new();
            for p in parts {
                d.update(p);
            }
            d.finalize().to_vec()
        }
        Hash::S384 => {
            let mut d = sha2_legacy::Sha384::new();
            for p in parts {
                d.update(p);
            }
            d.finalize().to_vec()
        }
        Hash::S512 => {
            let mut d = sha2_legacy::Sha512::new();
            for p in parts {
                d.update(p);
            }
            d.finalize().to_vec()
        }
    }
}

fn alg_oid<'a>(t: &Tlv<'a>) -> Option<&'a [u8]> {
    let c = children(t.content);
    let o = c.first()?;
    (o.tag == 0x06).then_some(o.content)
}

fn parse_time(t: &Tlv) -> Option<String> {
    let s = std::str::from_utf8(t.content).ok()?;
    let s = s.strip_suffix('Z')?;
    let (y, rest) = match t.tag {
        0x17 => {
            let yy: i64 = s.get(0..2)?.parse().ok()?;
            (if yy >= 50 { 1900 + yy } else { 2000 + yy }, s.get(2..)?)
        }
        0x18 => (s.get(0..4)?.parse().ok()?, s.get(4..)?),
        _ => return None,
    };
    let f = |a: usize| -> Option<i64> { rest.get(a..a + 2)?.parse().ok() };
    let iso = format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        f(0)?,
        f(2)?,
        f(4)?,
        f(6)?,
        f(8).unwrap_or(0)
    );
    // Normalise through the XMP parser (validates ranges).
    crate::meta::parse_xmp_instant(&iso).map(|i| iso_utc(i.secs))
}

/// Verifies a detached CMS SignedData over `signed` (the ByteRange bytes).
pub fn check_cms(cms: &[u8], signed: &[&[u8]]) -> CmsCheck {
    let mut out = CmsCheck::default();
    let r = check_cms_inner(cms, signed, &mut out);
    if r.is_none() && out.note.is_none() {
        out.not_checked("unreadable_cms", "CMS structure could not be parsed");
    }
    out
}

fn check_cms_inner(cms: &[u8], signed: &[&[u8]], out: &mut CmsCheck) -> Option<()> {
    let (ci, _) = tlv(cms)?;
    let ci_c = children(ci.content);
    if ci_c.first()?.content != OID_SIGNED_DATA {
        out.not_checked("unreadable_cms", "CMS content is not SignedData");
        return None;
    }
    let explicit = ci_c.get(1)?;
    let (sd, _) = tlv(explicit.content)?;
    let sdc = children(sd.content);
    // version, digestAlgorithms, encapContentInfo, [0] certs?, [1] crls?, signerInfos
    let mut certs: Vec<x509_cert::Certificate> = Vec::new();
    let mut signer_infos: Option<Tlv> = None;
    for t in sdc.iter().skip(3) {
        match t.tag {
            0xA0 => {
                for c in children(t.content) {
                    if let Ok(cert) = x509_cert::Certificate::from_der(c.raw) {
                        certs.push(cert);
                    }
                }
            }
            0x31 if signer_infos.is_none() => signer_infos = Some(*t),
            0x31 => {
                out.not_checked(
                    "several_signers",
                    "expected one signerInfos set (not checked)",
                );
                return None;
            }
            _ => {}
        }
    }
    let si_set = signer_infos?;
    match children(si_set.content).as_slice() {
        [si] if si.raw.len() == si_set.content.len() => check_signer(si, &certs, signed, out),
        infos => {
            // PDF allows one signer. Still report any of them that fails.
            for si in infos.iter().take(MAX_SIGNERS) {
                let mut one = CmsCheck::default();
                let _ = check_signer(si, &certs, signed, &mut one);
                if one.digest_ok == Some(false) {
                    out.digest_ok = Some(false);
                }
                if one.signature_ok == Some(false) {
                    out.signature_ok = Some(false);
                }
            }
            out.not_checked(
                "several_signers",
                "expected exactly one SignerInfo (not checked)",
            );
            Some(())
        }
    }
}

/// SignerInfos examined when a CMS holds more than the one PDF allows.
const MAX_SIGNERS: usize = 16;

fn check_signer(
    si: &Tlv,
    certs: &[x509_cert::Certificate],
    signed: &[&[u8]],
    out: &mut CmsCheck,
) -> Option<()> {
    if si.tag != 0x30 {
        return None;
    }
    let sic = children(si.content);
    // version, sid, digestAlgorithm, [0] signedAttrs?, signatureAlgorithm, signature
    let sid = *sic.get(1)?;
    let dig_alg = alg_oid(sic.get(2)?)?;
    let mut idx = 3;
    let signed_attrs = match sic.get(3) {
        Some(t) if t.tag == 0xA0 => {
            idx = 4;
            Some(*t)
        }
        _ => None,
    };
    let sig_alg = alg_oid(sic.get(idx)?)?;
    let sig_val = sic.get(idx + 1)?;
    if sig_val.tag != 0x04 {
        return None;
    }
    // Signer certificate.
    let cert = find_signer(certs, &sid);
    if let Some(c) = cert {
        out.signer_subject = Some(c.tbs_certificate.subject.to_string());
    }
    let Some(h) = hash_of(dig_alg) else {
        out.not_checked(
            "unsupported_digest",
            "digest algorithm not supported (not checked)",
        );
        return Some(());
    };
    let content_digest = digest(h, signed);
    let to_verify: Vec<u8> = match signed_attrs {
        Some(sa) => {
            let mut md: Option<&[u8]> = None;
            for attr in children(sa.content) {
                let ac = children(attr.content);
                let (Some(oid), Some(vals)) = (ac.first(), ac.get(1)) else {
                    continue;
                };
                let first_val = children(vals.content).first().copied();
                if oid.content == OID_MESSAGE_DIGEST {
                    md = first_val.filter(|v| v.tag == 0x04).map(|v| v.content);
                } else if oid.content == OID_SIGNING_TIME {
                    out.signing_time = first_val.and_then(|v| parse_time(&v));
                }
            }
            out.digest_ok = Some(md.is_some_and(|m| m == content_digest.as_slice()));
            // Signed attributes are signed as an explicit SET OF (tag 0x31).
            let mut v = sa.raw.to_vec();
            if let Some(first) = v.first_mut() {
                *first = 0x31;
            }
            v
        }
        None => {
            // No signed attributes: the signature is directly over the content digest.
            out.digest_ok = None;
            Vec::new()
        }
    };
    let rsa_hash = match sig_alg {
        OID_RSA => Some(h),
        OID_RSA_SHA256 => Some(Hash::S256),
        OID_RSA_SHA384 => Some(Hash::S384),
        OID_RSA_SHA512 => Some(Hash::S512),
        _ => None,
    };
    let (Some(sh), Some(cert)) = (rsa_hash, cert) else {
        if cert.is_none() {
            out.not_checked(
                "signer_certificate_not_found",
                "signer certificate not found in CMS (signature not checked)",
            );
        } else {
            out.not_checked(
                "unsupported_signature_algorithm",
                "signature algorithm not supported (not checked)",
            );
        }
        return Some(());
    };
    use der::Encode;
    use rsa::pkcs8::DecodePublicKey;
    let spki = cert.tbs_certificate.subject_public_key_info.to_der().ok()?;
    let Ok(key) = rsa::RsaPublicKey::from_public_key_der(&spki) else {
        out.not_checked(
            "unsupported_signature_algorithm",
            "signer key is not RSA (signature not checked)",
        );
        return Some(());
    };
    let hashed = if signed_attrs.is_some() {
        digest(sh, &[&to_verify])
    } else {
        if sh != h {
            out.not_checked(
                "unsupported_signature_algorithm",
                "digest and signature algorithms differ (not checked)",
            );
            return Some(());
        }
        content_digest
    };
    let scheme = match sh {
        Hash::S256 => rsa::Pkcs1v15Sign::new::<sha2_legacy::Sha256>(),
        Hash::S384 => rsa::Pkcs1v15Sign::new::<sha2_legacy::Sha384>(),
        Hash::S512 => rsa::Pkcs1v15Sign::new::<sha2_legacy::Sha512>(),
    };
    out.signature_ok = Some(key.verify(scheme, &hashed, sig_val.content).is_ok());
    Some(())
}

/// RFC 5280 section 7.1, in part: the string type, letter case and extra spaces do not matter.
fn same_name(a: &x509_cert::name::Name, b: &x509_cert::name::Name) -> bool {
    use der::Tagged;
    let text = |v: &der::Any| {
        let s = matches!(u8::from(v.tag()), 0x0c | 0x13 | 0x16)
            .then(|| std::str::from_utf8(v.value()).ok())??;
        let words: Vec<_> = s.split_whitespace().map(str::to_lowercase).collect();
        Some(words.join(" "))
    };
    a == b
        || a.0.len() == b.0.len()
            && a.0.iter().zip(&b.0).all(|(x, y)| {
                x.0.len() == y.0.len()
                    && x.0.iter().zip(y.0.iter()).all(|(x, y)| {
                        x.oid == y.oid
                            && (x.value == y.value
                                || text(&x.value).is_some_and(|t| text(&y.value) == Some(t)))
                    })
            })
}

fn find_signer<'c>(
    certs: &'c [x509_cert::Certificate],
    sid: &Tlv,
) -> Option<&'c x509_cert::Certificate> {
    if sid.tag == 0x30 {
        let (issuer, rest) = tlv(sid.content)?;
        let (serial, []) = tlv(rest)? else {
            return None;
        };
        let name = x509_cert::name::Name::from_der(issuer.raw).ok()?;
        let number =
            x509_cert::serial_number::SerialNumber::<x509_cert::certificate::Rfc5280>::from_der(
                serial.raw,
            )
            .ok()?;
        return certs.iter().find(|cert| {
            number == cert.tbs_certificate.serial_number
                && same_name(&name, &cert.tbs_certificate.issuer)
        });
    } else if sid.tag == 0x80 && !sid.content.is_empty() {
        let ski_oid = const_oid::ObjectIdentifier::new_unwrap("2.5.29.14");
        return certs.iter().find(|cert| {
            cert.tbs_certificate
                .extensions
                .as_ref()
                .is_some_and(|exts| {
                    exts.iter().any(|e| {
                        e.extn_id == ski_oid
                            && tlv(e.extn_value.as_bytes()).is_some_and(|(t, rest)| {
                                rest.is_empty() && t.tag == 0x04 && t.content == sid.content
                            })
                    })
                })
        });
    }
    None
}

/// Read one BER envelope. Only an indefinite constructed value can consume an
/// end-of-contents marker. Primitive contents are opaque, including any zeroes.
fn ber_value(bytes: &[u8], depth: usize) -> Option<(Tlv<'_>, &[u8])> {
    let (&tag, mut rest) = bytes.split_first()?;
    if depth >= 64 || matches!(tag, 0 | 0x20) {
        return None;
    }
    if tag & 0x1f == 0x1f {
        // High tag numbers use base 128, without leading zero groups.
        if *rest.first()? < 31 || rest[0] == 0x80 {
            return None;
        }
        while rest.split_off_first()? & 0x80 != 0 {}
    }
    let length = *rest.split_off_first()?;
    let constructed = tag & 0x20 != 0;
    let content = if length == 0x80 {
        if !constructed {
            return None;
        }
        let start = rest;
        while !rest.starts_with(&[0, 0]) {
            rest = ber_value(rest, depth + 1)?.1;
        }
        let content = &start[..start.len() - rest.len()];
        rest = &rest[2..];
        content
    } else {
        let len = match length {
            0xff => return None,
            0..=0x7f => usize::from(length),
            _ => rest
                .split_off(..usize::from(length & 0x7f))?
                .iter()
                .try_fold(0usize, |n, &b| {
                    n.checked_mul(256)?.checked_add(usize::from(b))
                })?,
        };
        let content = rest.split_off(..len)?;
        if constructed {
            let mut children = content;
            while !children.is_empty() {
                children = ber_value(children, depth + 1)?.1;
            }
        }
        content
    };
    Some((
        Tlv {
            tag,
            content,
            raw: &bytes[..bytes.len() - rest.len()],
        },
        rest,
    ))
}

/// Check the payload envelope independently of support for signature verification.
fn valid_payload(bytes: &[u8], sub_filter: Option<&[u8]>) -> bool {
    let Some((value, padding)) = ber_value(bytes, 0) else {
        return false;
    };
    if padding.iter().any(|&b| b != 0) {
        return false;
    }
    if !matches!(
        sub_filter,
        Some(
            b"adbe.pkcs7.detached" | b"ETSI.CAdES.detached" | b"adbe.pkcs7.sha1" | b"ETSI.RFC3161"
        )
    ) {
        return true;
    }
    let Some((oid, content)) = ber_value(value.content, 1) else {
        return false;
    };
    value.tag == 0x30
        && oid.tag == 0x06
        && oid.content == OID_SIGNED_DATA
        && matches!(ber_value(content, 1), Some((Tlv { tag: 0xa0, .. }, [])))
}

/// For a value held inside its field: the gap left by the /ByteRange holds exactly its /Contents.
pub fn gap_is_contents(gap: &[u8], dict: &Dict) -> bool {
    let mut lx = Lexer::new(gap, 0);
    dict.keys().filter(|&k| k == b"Contents").count() == 1
        && matches!(lx.next_tok(), Some((0, Tok::Str(b)))
            if lx.pos == gap.len()
                && dict.get(b"Contents").and_then(Obj::as_str) == Some(&b[..])
                && is_hex_value(gap, &b, dict))
}

fn is_hex_value(raw: &[u8], bytes: &[u8], dict: &Dict) -> bool {
    let Some(hex) = raw.strip_prefix(b"<").and_then(|h| h.strip_suffix(b">")) else {
        return false;
    };
    let mut digits = hex.iter().filter(|&&b| !is_ws(b));
    digits.clone().count() == bytes.len() * 2
        && digits.all(u8::is_ascii_hexdigit)
        && valid_payload(bytes, dict.name(b"SubFilter"))
}

/// Byte span of a single hexadecimal /Contents with a complete payload.
pub fn contents_span(data: &[u8], off: usize, dict: &Dict) -> Option<(usize, usize)> {
    if dict.keys().filter(|&k| k == b"Contents").count() != 1 {
        return None;
    }
    let (_, _, after) = crate::obj::read_obj_header(data, off)?;
    let mut lx = Lexer::new(data, after);
    let mut depth = 0i32;
    let mut pending_contents = false;
    for _ in 0..100_000 {
        let (start, t) = lx.next_tok()?;
        match t {
            Tok::DictOpen | Tok::ArrOpen => {
                depth += 1;
                pending_contents = false;
            }
            Tok::DictClose | Tok::ArrClose => {
                depth -= 1;
                if depth <= 0 {
                    return None;
                }
            }
            Tok::Name(n) if depth == 1 => pending_contents = n == b"Contents",
            Tok::Str(bytes) if depth == 1 && pending_contents => {
                return is_hex_value(data.get(start..lx.pos)?, &bytes, dict)
                    .then_some((start, lx.pos));
            }
            Tok::Keyword(k) if k == b"endobj" || k == b"stream" => return None,
            _ => pending_contents = false,
        }
    }
    None
}

#[derive(Debug, Clone)]
pub struct SigFound {
    pub obj: Ref,
    pub first_rev: usize,
    pub dict: Dict,
    /// `None` when the field holds the dictionary itself.
    pub loc: Option<Loc>,
    pub field: Option<String>,
    pub doc_timestamp: bool,
}

/// Whether a dictionary holds any signature data.
pub fn has_signature_data(d: &Dict) -> bool {
    d.has(b"ByteRange") || matches!(d.get(b"Contents"), Some(Obj::Str(c)) if !c.is_empty())
}

// A prepared value can already have a /ByteRange.
fn is_filled(d: &Dict) -> bool {
    match d.get(b"Contents") {
        Some(Obj::Str(c)) => c.iter().any(|&b| b != 0),
        _ => d.has(b"ByteRange"),
    }
}

#[derive(PartialEq)]
struct SignatureData<'a> {
    range: Option<&'a Obj>,
    contents: Option<&'a [u8]>,
    other_contents: Option<&'a Obj>,
}

impl<'a> SignatureData<'a> {
    fn new(d: &'a Dict) -> Self {
        // A later writer may drop the zero padding.
        let (contents, other_contents) = match d.get(b"Contents") {
            Some(Obj::Str(bytes)) => {
                let len = bytes.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
                (Some(&bytes[..len]), None)
            }
            other => (None, other),
        };
        Self {
            range: d.get(b"ByteRange"),
            contents,
            other_contents,
        }
    }
}

// PDF numbers cannot be NaN.
impl Eq for SignatureData<'_> {}

impl std::hash::Hash for SignatureData<'_> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.contents.hash(state);
        self.range.is_some().hash(state);
        let mut hash_obj = |o: &Obj| {
            std::mem::discriminant(o).hash(state);
            match o {
                Obj::Null => {}
                Obj::Bool(b) => b.hash(state),
                Obj::Int(n) => n.hash(state),
                Obj::Real(x) => (if *x == 0.0 { 0.0 } else { *x }).to_bits().hash(state),
                Obj::Name(b) | Obj::Str(b) => b.hash(state),
                Obj::Ref(n, g) => (n, g).hash(state),
                Obj::Array(a) => a.len().hash(state),
                Obj::Dict(d) => d.0.len().hash(state),
                Obj::Stream(s) => s.data_len.hash(state),
            }
        };
        if let Some(range) = self.range {
            hash_obj(range);
        }
        if let Some(range) = self.range.and_then(Obj::as_array) {
            for n in range {
                hash_obj(n);
            }
        }
        if let Some(other) = self.other_contents {
            hash_obj(other);
        }
    }
}

/// Keep each distinct signature at its first position, or the first prepared value.
pub fn find_signatures(doc: &Doc) -> Vec<SigFound> {
    type FieldKey = (Option<Ref>, String);
    // Fields from the AcroForm of every revision (latest name wins), and the versions of their values.
    let mut fields: HashMap<Ref, FieldKey> = HashMap::new();
    let mut versions: HashSet<(Ref, Loc)> = HashSet::new();
    let mut found: Vec<(SigFound, Option<FieldKey>)> = Vec::new();
    let hashes = RandomState::new();
    let mut direct_positions: HashMap<(FieldKey, u64), Vec<usize>> = HashMap::new();
    for rev in 1..=doc.revs.len() {
        let mut values = HashMap::new();
        for f in collect_fields(doc, rev, &mut values) {
            let key = (f.owner, f.name);
            match f.value {
                SigValue::Object(v) => {
                    if let Some(Some(value)) = values.get(&v) {
                        versions.insert((v, value.loc));
                    }
                    fields.insert(v, key);
                }
                SigValue::Direct(dict) => {
                    let data = SignatureData::new(&dict);
                    let positions = direct_positions
                        .entry((key.clone(), hashes.hash_one(&data)))
                        .or_default();
                    // Check hash matches against the dictionaries we already have.
                    if positions
                        .iter()
                        .any(|&i| SignatureData::new(&found[i].0.dict) == data)
                    {
                        continue;
                    }
                    positions.push(found.len());
                    found.push((
                        SigFound {
                            obj: f.owner.unwrap_or((0, 0)),
                            first_rev: rev,
                            doc_timestamp: dict.type_is(b"DocTimeStamp"),
                            dict,
                            loc: None,
                            field: Some(key.1.clone()),
                        },
                        Some(key),
                    ));
                }
            }
        }
    }
    let mut collected = HashSet::new();
    for rev in 1..=doc.revs.len() {
        for (num, _) in doc.section_entries(rev) {
            let Some(g) = doc.gen_of(rev, num) else {
                continue;
            };
            let r = (num, g);
            let Some((o, loc)) = doc.resolve_loc(rev, r) else {
                continue;
            };
            // The value of a signature field counts whatever its form, in the versions the field
            // refers to. Any other dictionary counts when it holds signature data, whatever its /Type.
            let is_value = versions.contains(&(r, loc));
            let d = match o {
                Obj::Dict(d) => d,
                Obj::Stream(s) if is_value => s.dict,
                _ => continue,
            };
            if is_value
                || d.get(b"ByteRange").and_then(Obj::as_array).is_some()
                    && matches!(d.get(b"Contents"), Some(Obj::Str(_)))
            {
                if !collected.insert((r, loc)) {
                    continue;
                }
                let key = fields.get(&r).cloned();
                found.push((
                    SigFound {
                        obj: r,
                        first_rev: rev,
                        doc_timestamp: d.type_is(b"DocTimeStamp"),
                        dict: d,
                        loc: Some(loc),
                        field: key.as_ref().map(|k| k.1.clone()),
                    },
                    key,
                ));
            }
        }
    }
    // Visit filled values first. Borrow the data until we know which versions to keep.
    found.sort_by_cached_key(|(s, _)| (!is_filled(&s.dict), s.first_rev));
    let mut objects = HashMap::new();
    let mut direct = HashMap::new();
    let mut filled: HashMap<&FieldKey, usize> = HashMap::new();
    let mut keep = vec![false; found.len()];
    for (i, (s, key)) in found.iter().enumerate() {
        let seen = match (&s.loc, key) {
            (None, Some(k)) => direct.entry(k).or_insert_with(HashSet::new),
            _ => objects.entry(s.obj).or_insert_with(HashSet::new),
        };
        let data = is_filled(&s.dict).then(|| SignatureData::new(&s.dict));
        let prepared = data.is_none();
        if (prepared && !seen.is_empty()) || !seen.insert(data) {
            continue;
        }
        if let Some(k) = key {
            if !prepared {
                let last = filled.entry(k).or_default();
                *last = s.first_rev.max(*last);
            } else if filled.get(&k).is_some_and(|&last| last > s.first_rev) {
                // A prepared value that the signature replaced.
                continue;
            }
        }
        keep[i] = true;
    }
    let mut out: Vec<_> = found
        .into_iter()
        .zip(keep)
        .filter_map(|((s, _), keep)| keep.then_some(s))
        .collect();
    out.sort_by_key(|s| s.first_rev);
    out
}

pub enum SigValue {
    Object(Ref),
    Direct(Dict),
}

pub struct SigField {
    /// The field's own object, when it has one.
    pub owner: Option<Ref>,
    pub name: String,
    pub value: SigValue,
}

/// Signature fields with a value in revision `rev`.
pub fn sig_fields(doc: &Doc, rev: usize) -> Vec<SigField> {
    collect_fields(doc, rev, &mut HashMap::new())
}

struct ValueLocation {
    next: Option<Ref>,
    loc: Loc,
}

fn collect_fields(
    doc: &Doc,
    rev: usize,
    values: &mut HashMap<Ref, Option<ValueLocation>>,
) -> Vec<SigField> {
    // Some readers ignore the generation, so follow each reference to the live object.
    let live = |o: &Obj| match o {
        Obj::Ref(n, g) => Obj::Ref(*n, doc.gen_of(rev, *n).unwrap_or(*g)),
        _ => o.clone(),
    };
    let mut out = Vec::new();
    let Some(cat) = doc.catalog(rev) else {
        return out;
    };
    let Some(af) = cat
        .get(b"AcroForm")
        .and_then(|a| doc.get_dict(rev, &live(a)))
    else {
        return out;
    };
    let Some(fields) = af.get(b"Fields").and_then(|f| doc.deref(rev, &live(f))) else {
        return out;
    };
    type Field = (Obj, Rc<str>, Option<Rc<[u8]>>, usize);
    let mut stack: Vec<Field> = fields
        .as_array()
        .unwrap_or(&[])
        .iter()
        .rev()
        .map(|f| (live(f), Rc::from(""), None, 0))
        .collect();
    let mut visited = HashSet::new();
    while let Some((f, parent, ft, depth)) = stack.pop() {
        if depth > 32 || out.len() > 10_000 {
            continue;
        }
        if let Some(r) = f.as_ref()
            && !visited.insert(r)
        {
            continue;
        }
        let Some(d) = doc.get_dict(rev, &f) else {
            continue;
        };
        let ft = d
            .get(b"FT")
            .and_then(|t| doc.deref(rev, &live(t)))
            .and_then(|t| t.as_name().map(Rc::from))
            .or(ft);
        let value = d.get(b"V").filter(|_| ft.as_deref() == Some(b"Sig"));
        if value.is_none() && !d.has(b"Kids") {
            continue;
        }
        let t = d
            .get(b"T")
            .and_then(|t| doc.deref(rev, t))
            .and_then(|t| t.as_str().map(text_string));
        let name = match (parent.is_empty(), t) {
            (_, None) => parent,
            (true, Some(t)) => Rc::from(t),
            (false, Some(t)) => Rc::from(format!("{}.{}", parent, t)),
        };
        if let Some(v) = value {
            let mut v = live(v);
            let mut at = None;
            for _ in 0..8 {
                let Some(r) = v.as_ref() else { break };
                at = Some(r);
                // Keep only the next reference and location for shared values.
                let value = values.entry(r).or_insert_with(|| {
                    let (obj, loc) = doc.resolve_loc(rev, r)?;
                    Some(ValueLocation {
                        next: obj.as_ref(),
                        loc,
                    })
                });
                let Some((n, g)) = value.as_ref().and_then(|v| v.next) else {
                    break;
                };
                v = live(&Obj::Ref(n, g));
            }
            let value = match (at, v) {
                (Some(r), _) => Some(SigValue::Object(r)),
                (None, Obj::Dict(d)) => Some(SigValue::Direct(d)),
                _ => None,
            };
            if let Some(value) = value {
                out.push(SigField {
                    owner: f.as_ref(),
                    name: name.to_string(),
                    value,
                });
            }
        }
        if let Some(Obj::Array(kids)) = d.get(b"Kids").and_then(|k| doc.deref(rev, &live(k))) {
            for k in kids.into_iter().rev() {
                stack.push((live(&k), name.clone(), ft.clone(), depth + 1));
            }
        }
    }
    out
}

/// DocMDP permission of a signature: from the signed revision's catalog /Perms /DocMDP or the
/// signature's own /Reference transform.
pub fn docmdp_level(doc: &Doc, signature: &SigFound, rev: usize) -> Option<u8> {
    let from_refs = |d: &Dict, rev: usize| -> Option<u8> {
        let refs = doc.deref(rev, d.get(b"Reference")?)?;
        for r in refs.as_array()? {
            let rd = doc.get_dict(rev, r)?;
            if rd.name(b"TransformMethod") == Some(b"DocMDP") {
                let p = rd
                    .get(b"TransformParams")
                    .and_then(|t| doc.get_dict(rev, t))
                    .and_then(|t| t.int(b"P"))
                    .unwrap_or(2);
                return Some(p.clamp(1, 3) as u8);
            }
        }
        None
    };
    let lvl = if signature.loc.is_none() {
        from_refs(&signature.dict, rev)
    } else {
        match doc.resolve(rev, signature.obj)? {
            Obj::Dict(d) => match d.get(b"V") {
                Some(Obj::Dict(v)) => from_refs(v, rev),
                _ => from_refs(&d, rev),
            },
            Obj::Stream(s) => from_refs(&s.dict, rev),
            _ => return None,
        }
    };
    let certified = doc
        .catalog(rev)
        .and_then(|cat| cat.get(b"Perms").and_then(|p| doc.get_dict(rev, p)))
        .is_some_and(|perms| perms.get(b"DocMDP").and_then(Obj::as_ref) == Some(signature.obj));
    if certified {
        Some(lvl.unwrap_or(2))
    } else {
        lvl
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_data_hash_includes_other_values() {
        let hashes = RandomState::new();
        let hash = |range, contents| {
            let d = Dict(vec![
                (b"ByteRange".to_vec(), range),
                (b"Contents".to_vec(), contents),
            ]);
            hashes.hash_one(SignatureData::new(&d))
        };
        let first = hash(Obj::Int(1), Obj::Int(2));
        assert_ne!(first, hash(Obj::Int(3), Obj::Int(2)));
        assert_ne!(first, hash(Obj::Int(1), Obj::Int(3)));
        for (a, b) in [
            (Obj::Name(vec![1]), Obj::Name(vec![2])),
            (Obj::Ref(1, 0), Obj::Ref(1, 1)),
            (Obj::Str(vec![1]), Obj::Str(vec![2])),
            (Obj::Real(0.5), Obj::Real(1.5)),
        ] {
            assert_ne!(
                hash(Obj::Array(vec![a.clone()]), Obj::Null),
                hash(Obj::Array(vec![b.clone()]), Obj::Null)
            );
            assert_ne!(hash(Obj::Null, a), hash(Obj::Null, b));
        }
        assert_eq!(
            hash(Obj::Real(-0.0), Obj::Real(0.0)),
            hash(Obj::Real(0.0), Obj::Real(-0.0))
        );
    }

    #[test]
    fn a_single_certificate_must_match_the_signer_identifier() {
        let doc = Doc::open(include_bytes!(
            "../../../examples/sample/evidence/signed-then-modified.pdf"
        ));
        let sigs = find_signatures(&doc);
        let cms = sigs[0].dict.get(b"Contents").unwrap().as_str().unwrap();
        let ci = tlv(cms).unwrap().0;
        let sd = tlv(children(ci.content)[1].content).unwrap().0;
        let fields = children(sd.content);
        let si = tlv(fields.last().unwrap().content).unwrap().0;
        let sid = children(si.content)[1];
        let certs: Vec<_> = children(fields[3].content)
            .iter()
            .map(|c| [x509_cert::Certificate::from_der(c.raw).unwrap()])
            .filter(|cert| find_signer(cert, &sid).is_some())
            .collect();
        assert_eq!(certs.len(), 1);
        let mut other = sid.raw.to_vec();
        *other.last_mut().unwrap() ^= 1;
        assert!(find_signer(&certs[0], &tlv(&other).unwrap().0).is_none());
        assert!(find_signer(&certs[0], &tlv(&[0x80, 1, 1]).unwrap().0).is_none());
    }

    fn der(tag: u8, content: &[u8]) -> Vec<u8> {
        let mut v = vec![tag, 0x82];
        v.extend(u16::try_from(content.len()).unwrap().to_be_bytes());
        v.extend_from_slice(content);
        v
    }

    /// The sample's CMS with the content of its signerInfos replaced.
    fn with_signers(cms: &[u8], edit: impl Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
        let ci = children(tlv(cms).unwrap().0.content);
        let fields = children(tlv(ci[1].content).unwrap().0.content);
        let (infos, head) = fields.split_last().unwrap();
        let mut sd: Vec<u8> = head.iter().flat_map(|t| t.raw.to_vec()).collect();
        sd.extend(der(0x31, &edit(infos.content)));
        let explicit = der(0xa0, &der(0x30, &sd));
        der(0x30, &[ci[0].raw, &explicit].concat())
    }

    #[test]
    fn failures_stay_visible_when_the_signer_data_is_edited() {
        let bytes = include_bytes!("../../../examples/sample/evidence/signed-then-modified.pdf");
        let doc = Doc::open(bytes);
        let sig = &find_signatures(&doc)[0];
        let cms = sig.dict.get(b"Contents").unwrap().as_str().unwrap();
        let br: Vec<usize> = sig
            .dict
            .get(b"ByteRange")
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_int().unwrap() as usize)
            .collect();
        let good = [&bytes[..br[1]], &bytes[br[2]..br[2] + br[3]]];
        let mut altered = good[0].to_vec();
        altered[20] ^= 1;
        let altered = [&altered[..], good[1]];

        let c = check_cms(cms, &good);
        assert_eq!((c.digest_ok, c.signature_ok), (Some(true), Some(true)));
        assert_eq!(c.unchecked, None);

        let twice = with_signers(cms, |si| [si, si].concat());
        assert_eq!(check_cms(&twice, &altered).digest_ok, Some(false));
        let c = check_cms(&twice, &good);
        assert_eq!((c.digest_ok, c.signature_ok), (None, None));
        assert_eq!(c.unchecked, Some("several_signers"));

        let edited = |si: &[u8], index: usize| {
            let info = tlv(si).unwrap().0;
            let fields = children(info.content);
            let mut all: Vec<Vec<u8>> = fields.iter().map(|t| t.raw.to_vec()).collect();
            match index {
                // A different algorithm identifier.
                2 | 4 => all[index] = der(0x30, &der(0x06, &[0x2a, 3])),
                _ => *all[index].last_mut().unwrap() ^= 1,
            }
            der(0x30, &all.concat())
        };
        let pair = with_signers(cms, |si| [si, &edited(si, 5)].concat());
        assert_eq!(check_cms(&pair, &good).signature_ok, Some(false));

        for (index, reason) in [
            (2, "unsupported_digest"),
            (4, "unsupported_signature_algorithm"),
        ] {
            let changed = with_signers(cms, |si| edited(si, index));
            assert_eq!(check_cms(&changed, &good).unchecked, Some(reason));
        }

        // Another serial number in the signer identifier.
        let other = with_signers(cms, |si| edited(si, 1));
        let c = check_cms(&other, &good);
        assert_eq!(
            (c.signature_ok, c.unchecked),
            (None, Some("signer_certificate_not_found"))
        );

        let none = with_signers(cms, |_| Vec::new());
        assert_eq!(check_cms(&none, &good).unchecked, Some("several_signers"));
    }
}
