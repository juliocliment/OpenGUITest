//! `aqFile.OpenBinaryFile`, and what a file says of its version and of who has signed it, as TestComplete gives them.

use crate::host::{arg, io, readable, text, writable};
use crate::runtime::Runtime;
use crate::value::{Flow, Object, Res, Value, fail};
use std::cell::RefCell;
use std::ffi::c_void;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, FILETIME};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerLanguageNameW, VerQueryValueW};
use windows::core::HSTRING;

/// A file by its bytes. Numbers go with the lowest byte first; money and dates, as numbers with decimals; and texts, in two bytes for each letter, without saying how long they are.
struct Binary(RefCell<Option<std::fs::File>>);

/// `access`: 10 to write, 11 to read and 12 for both. One that is open to be written can be read too.
pub fn open(rt: &Runtime, path: &str, access: i64, over: bool) -> Res<Value> {
    let lost = |_| Flow::Error("Unable to open the file.".into());
    let file = match access {
        11 => std::fs::File::open(readable(rt, path)).map_err(lost)?,
        10 | 12 => {
            let own = writable(rt, path)?;
            // Of those that are written in another folder, what there was goes first.
            let from = readable(rt, path);
            if !over && from != own && from.is_file() {
                io(std::fs::copy(&from, &own), path)?;
            }
            std::fs::OpenOptions::new().read(true).write(true).create(over).truncate(over).open(own).map_err(lost)?
        }
        _ => return fail("The file access parameter contains an unknown value."),
    };
    Ok(Value::obj(Binary(RefCell::new(Some(file)))))
}

impl Object for Binary {
    fn describe(&self) -> String {
        "binary file".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn assign(&self, _rt: &Runtime, name: &str, _a: &[Value], value: Value) -> Res<()> {
        if !name.eq_ignore_ascii_case("cursor") {
            return fail(format!("{}: '{name}' cannot be assigned", self.describe()));
        }
        let mut file = self.0.borrow_mut();
        let file = file.as_mut().ok_or_else(|| Flow::Error(CLOSED.into()))?;
        let to = u64::try_from(value.to_int()?).map_err(|_| Flow::Error("Invalid negative parameters.".into()))?;
        if to > file.metadata().map_or(0, |m| m.len()) {
            return fail("One or more arguments are out of range.");
        }
        file.seek(SeekFrom::Start(to)).map(drop).map_err(|e| Flow::Error(e.to_string()))
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        let mut file = self.0.borrow_mut();
        if low == "close" {
            file.take();
            return Ok(Value::Bool(true));
        }
        let file = file.as_mut().ok_or_else(|| Flow::Error(CLOSED.into()))?;
        let at = file.stream_position().unwrap_or(0);
        let left = file.metadata().map_or(0, |m| m.len()).saturating_sub(at);
        let mut take = |n: u64| -> Res<Vec<u8>> {
            let mut out = vec![0; n.min(left) as usize];
            if n > left || file.read_exact(&mut out).is_err() {
                return fail("Failed to read data from the file.");
            }
            Ok(out)
        };
        fn sized<const N: usize>(b: Vec<u8>) -> [u8; N] {
            b.try_into().unwrap_or([0; N])
        }
        let data: Vec<u8> = match low.as_str() {
            "cursor" => return Ok(Value::Int(at as i64)),
            "isendoffile" => return Ok(Value::Bool(left == 0)),
            "readbool" => return Ok(Value::Bool(take(2)?.iter().any(|b| *b != 0))),
            "readbyte" => return Ok(Value::Int(take(1)?[0].into())),
            "readshort" => return Ok(Value::Int(i16::from_le_bytes(sized(take(2)?)).into())),
            "readint" => return Ok(Value::Int(i32::from_le_bytes(sized(take(4)?)).into())),
            "readint64" => return Ok(Value::Int(i64::from_le_bytes(sized(take(8)?)))),
            "readfloat" | "readcurrency" => return Ok(Value::Float(f64::from_le_bytes(sized(take(8)?)))),
            "readdate" => return Ok(Value::Date(f64::from_le_bytes(sized(take(8)?)))),
            // Up to the end, without complaining.
            "readstring" => {
                let n = (arg(a, 0).to_int()?.max(0) as u64 * 2).min(left / 2 * 2);
                let units: Vec<u16> = take(n)?.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
                return Ok(Value::str(String::from_utf16_lossy(&units)));
            }
            "readbytes" => return Ok(Value::List(Rc::new(take(arg(a, 0).to_int()?.max(0) as u64)?.into_iter().map(|b| Value::Int(b.into())).collect()))),
            "writebool" => vec![if arg(a, 0).truthy()? { 0xff } else { 0 }; 2],
            "writebyte" => vec![arg(a, 0).to_int()? as u8],
            "writeshort" => (arg(a, 0).to_int()? as i16).to_le_bytes().into(),
            "writeint" => (arg(a, 0).to_int()? as i32).to_le_bytes().into(),
            "writeint64" => arg(a, 0).to_int()?.to_le_bytes().into(),
            "writefloat" | "writecurrency" => arg(a, 0).to_float()?.to_le_bytes().into(),
            "writedate" => crate::host::date_of(&arg(a, 0))?.to_le_bytes().into(),
            "writestring" => text(a, 0).encode_utf16().flat_map(u16::to_le_bytes).collect(),
            "writebytes" => match arg(a, 0) {
                Value::List(l) => l.iter().map(|v| v.to_int().map(|n| n as u8)).collect::<Res<_>>()?,
                _ => return fail("WriteBytes needs a list of bytes"),
            },
            _ => return fail(format!("a binary file has no '{name}'")),
        };
        file.write_all(&data).map(|()| Value::Bool(true)).map_err(|e| Flow::Error(match e.raw_os_error() {
            Some(n) if n as u32 == ERROR_ACCESS_DENIED.0 => windows::core::HRESULT::from_win32(ERROR_ACCESS_DENIED.0).message().trim_end_matches(['.', '\r', '\n', ' ']).to_string(),
            _ => e.to_string(),
        }))
    }
}

const CLOSED: &str = "No file is assigned to the object.";

/// `FileInfo.VersionInfo`: what the resources of a file say. One without them has nothing.
pub struct Version {
    data: Vec<u8>,
    /// Its numbers, read from the file itself: Windows says older ones of its own files to a program that does not say for which Windows it is.
    numbers: Option<VS_FIXEDFILEINFO>,
}

fn numbers(name: &HSTRING) -> Option<VS_FIXEDFILEINFO> {
    use windows::Win32::System::LibraryLoader::*;
    // SAFETY: it is opened only as data, and what is read is copied before it is closed.
    unsafe {
        let module = LoadLibraryExW(name, None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE).ok()?;
        let read = || {
            // The first resource of the kind 16, that is the version.
            let found = FindResourceW(Some(module), windows::core::PCWSTR(1 as _), windows::core::PCWSTR(16 as _));
            let at = LockResource(LoadResource(Some(module), found).ok()?);
            // Three numbers and its name go before.
            (!at.is_null() && SizeofResource(Some(module), found) as usize >= 40 + size_of::<VS_FIXEDFILEINFO>()).then(|| at.byte_add(40).cast::<VS_FIXEDFILEINFO>().read_unaligned())
        };
        let out = read().filter(|f| f.dwSignature == 0xFEEF_04BD);
        let _ = windows::Win32::Foundation::FreeLibrary(module);
        out
    }
}

pub fn version(path: &Path) -> Value {
    let name = HSTRING::from(path);
    let size = unsafe { GetFileVersionInfoSizeW(&name, None) };
    let mut data = vec![0u8; size as usize];
    if size > 0 && unsafe { GetFileVersionInfoW(&name, None, size, data.as_mut_ptr().cast()) }.is_err() {
        data.clear();
    }
    Value::obj(Version { data, numbers: numbers(&name) })
}

impl Version {
    /// A part of it, as Windows gives it: where it is, and how long.
    fn part(&self, name: &str) -> Option<(*const c_void, u32)> {
        let (mut at, mut size) = (std::ptr::null_mut(), 0);
        (!self.data.is_empty() && unsafe { VerQueryValueW(self.data.as_ptr().cast(), &HSTRING::from(name), &mut at, &mut size) }.as_bool() && !at.is_null() && size > 0).then_some((at.cast_const(), size))
    }

    fn fixed(&self) -> Option<VS_FIXEDFILEINFO> {
        // SAFETY: Windows gives a place inside of `data`, and there is one whole.
        self.numbers.or(self.part("\\").filter(|p| p.1 as usize >= size_of::<VS_FIXEDFILEINFO>()).map(|p| unsafe { p.0.cast::<VS_FIXEDFILEINFO>().read_unaligned() }))
    }

    /// Language and code page of each group of texts.
    fn languages(&self) -> Vec<(u16, u16)> {
        let Some((at, size)) = self.part("\\VarFileInfo\\Translation") else { return vec![] };
        // SAFETY: the size is that of what there is.
        unsafe { std::slice::from_raw_parts(at.cast::<u8>(), size as usize) }.chunks_exact(4).map(|b| (u16::from_le_bytes([b[0], b[1]]), u16::from_le_bytes([b[2], b[3]]))).collect()
    }
}

/// The texts, as they are called there and in the file.
const TEXTS: [&str; 10] = ["Comments", "CompanyName", "LegalCopyright", "LegalTrademarks", "OriginalFilename", "ProductName", "InternalName", "FileDescription", "PrivateBuild", "SpecialBuild"];

impl Object for Version {
    fn describe(&self) -> String {
        "version of a file".into()
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, _rt: &Runtime, name: &str, a: &[Value]) -> Res<Value> {
        let low = name.to_ascii_lowercase();
        let Some(f) = self.fixed() else { return fail(format!("Undeclared identifier: {name}")) };
        let (high, lower) = (|n: u32| Value::Int((n >> 16).into()), |n: u32| Value::Int((n & 0xffff).into()));
        Ok(match low.as_str() {
            "filemajorversion" => high(f.dwFileVersionMS),
            "fileminorversion" => lower(f.dwFileVersionMS),
            "filebuildversion" => high(f.dwFileVersionLS),
            "filerevisionversion" => lower(f.dwFileVersionLS),
            "productmajorversion" => high(f.dwProductVersionMS),
            "productminorversion" => lower(f.dwProductVersionMS),
            "productbuildversion" => high(f.dwProductVersionLS),
            "productrevisionversion" => lower(f.dwProductVersionLS),
            "filetype" => Value::Int(f.dwFileType.into()),
            "filesubtype" => Value::Int(f.dwFileSubtype.into()),
            "fileflags" => Value::Int((f.dwFileFlags.0 & f.dwFileFlagsMask).into()),
            "osfile" => Value::Int(f.dwFileOS.0.into()),
            "languages" => Value::Int(self.languages().len() as i64),
            _ => {
                let own = match low.as_str() { "filefullversion" => Some("FileVersion"), "productfullversion" => Some("ProductVersion"), _ => TEXTS.iter().copied().find(|t| t.eq_ignore_ascii_case(name)) };
                if own.is_none() && !["language", "codepage"].contains(&low.as_str()) {
                    return fail(format!("Undeclared identifier: {name}"));
                }
                let of = usize::try_from(arg(a, 0).to_int()?).ok().and_then(|i| self.languages().get(i).copied());
                let Some((language, page)) = of else { return fail("One or more arguments are out of range.") };
                match (own, low.as_str()) {
                    (None, "codepage") => Value::Int(page.into()),
                    (None, _) => {
                        let mut out = [0u16; 256];
                        let n = unsafe { VerLanguageNameW(language.into(), &mut out) } as usize;
                        Value::str(String::from_utf16_lossy(&out[..n.min(out.len())]))
                    }
                    (Some(own), _) => match self.part(&format!("\\StringFileInfo\\{language:04x}{page:04x}\\{own}")) {
                        // SAFETY: in letters, with its zero at the end.
                        Some((at, n)) => Value::str(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(at.cast::<u16>(), n as usize) }).trim_end_matches('\0')),
                        None => Value::str("Information is not available."),
                    },
                }
            }
        })
    }
}

/// `FileInfo.CertificateInfo`: who has signed it. It does not say whether the signature is right, nor does TestComplete.
#[derive(Default)]
struct Certificate {
    issuer: String,
    subject: String,
    from: f64,
    to: f64,
    serial: String,
    version: String,
    key: String,
    algorithm: String,
}

fn bytes_of(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x} ")).collect()
}

fn read_certificate(path: &Path) -> Option<Certificate> {
    let wide = HSTRING::from(path);
    // SAFETY: everything that Windows gives is copied before it is let go of.
    unsafe {
        let (mut store, mut message) = (HCERTSTORE::default(), std::ptr::null_mut());
        CryptQueryObject(CERT_QUERY_OBJECT_FILE, wide.as_ptr().cast(), CERT_QUERY_CONTENT_FLAG_PKCS7_SIGNED_EMBED, CERT_QUERY_FORMAT_FLAG_BINARY, 0, None, None, None, Some(&mut store), Some(&mut message), None).ok()?;
        let read = || {
            let mut size = 0;
            CryptMsgGetParam(message, CMSG_SIGNER_INFO_PARAM, 0, None, &mut size).ok()?;
            let mut signer = vec![0u64; (size as usize).div_ceil(8)];
            CryptMsgGetParam(message, CMSG_SIGNER_INFO_PARAM, 0, Some(signer.as_mut_ptr().cast()), &mut size).ok()?;
            let signer = &*signer.as_ptr().cast::<CMSG_SIGNER_INFO>();
            let wanted = CERT_INFO { Issuer: signer.Issuer, SerialNumber: signer.SerialNumber, ..Default::default() };
            let found = CertFindCertificateInStore(store, X509_ASN_ENCODING | PKCS_7_ASN_ENCODING, 0, CERT_FIND_SUBJECT_CERT, Some((&raw const wanted).cast()), None);
            if found.is_null() {
                return None;
            }
            let info = &*(*found).pCertInfo;
            let name = |b: &CRYPT_INTEGER_BLOB| {
                let kind = CERT_STRING_TYPE(CERT_X500_NAME_STR.0 | CERT_NAME_STR_CRLF_FLAG | CERT_NAME_STR_NO_QUOTING_FLAG);
                let n = CertNameToStrW(X509_ASN_ENCODING, b, kind, None) as usize;
                let mut out = vec![0u16; n];
                CertNameToStrW(X509_ASN_ENCODING, b, kind, Some(&mut out));
                String::from_utf16_lossy(&out).trim_end_matches('\0').to_string()
            };
            let slice = |p: *const u8, n: u32| if p.is_null() { &[][..] } else { std::slice::from_raw_parts(p, n as usize) };
            let date = |t: FILETIME| crate::aq::local_date(t);
            // It comes with the lowest byte first.
            let serial: Vec<u8> = slice(info.SerialNumber.pbData, info.SerialNumber.cbData).iter().rev().copied().collect();
            let out = Certificate {
                issuer: name(&info.Issuer), subject: name(&info.Subject), from: date(info.NotBefore), to: date(info.NotAfter), serial: bytes_of(&serial), version: format!("V{}", info.dwVersion + 1),
                key: bytes_of(slice(info.SubjectPublicKeyInfo.PublicKey.pbData, info.SubjectPublicKeyInfo.PublicKey.cbData)),
                algorithm: info.SubjectPublicKeyInfo.Algorithm.pszObjId.to_string().unwrap_or_default(),
            };
            let _ = CertFreeCertificateContext(Some(found));
            Some(out)
        };
        let out = read();
        let _ = CryptMsgClose(Some(message));
        let _ = CertCloseStore(Some(store), 0);
        out
    }
}

pub fn certificate(path: &Path) -> Value {
    Value::obj(Signed(read_certificate(path), PathBuf::from(path)))
}

struct Signed(Option<Certificate>, PathBuf);

impl Object for Signed {
    fn describe(&self) -> String {
        format!("certificate of {}", self.1.display())
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn invoke(&self, rt: &Runtime, name: &str, _a: &[Value]) -> Res<Value> {
        let nothing = Certificate::default();
        let c = self.0.as_ref().unwrap_or(&nothing);
        let out = match name.to_ascii_lowercase().as_str() {
            "issuer" => Value::str(&c.issuer),
            "subject" => Value::str(&c.subject),
            "notbefore" => Value::Date(c.from),
            "notafter" => Value::Date(c.to),
            "serialnumber" => Value::str(&c.serial),
            "version" => Value::str(&c.version),
            "publickey" => Value::str(&c.key),
            "algorithm" => Value::str(&c.algorithm),
            _ => return fail(format!("Undeclared identifier: {name}")),
        };
        // As there: the test goes on, with an error.
        if self.0.is_none() {
            rt.note(crate::report::Level::Error, "No information about the certificate is available.", "");
        }
        Ok(out)
    }
}
