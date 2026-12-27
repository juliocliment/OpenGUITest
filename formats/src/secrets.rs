//! The values of the variables of the `Password` type, as TestComplete writes them, so that both can use the same project.
//!
//! It only keeps them from being seen: the length and the text, in UTF-16, are compressed with zlib, and each byte is changed with that of
//! a mask that is always the same. Who has the project can read them, with this program or with TestComplete: it is not a place for a
//! password that has to be safe from them.

use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use std::io::{Read, Write};

/// What TestComplete 15 changes each byte with. It is known up to here, worked out from passwords made up for it: enough for some 250
/// characters.
const MASK: [u8; 310] = [
    0xf1, 0xfd, 0x80, 0xb1, 0x94, 0xb8, 0x83, 0x95, 0xa4, 0xfd, 0xef, 0xf7, 0x12, 0x98, 0xcb, 0x19, 0xbe, 0x79, 0xd2, 0x18,
    0x84, 0x62, 0x1c, 0x6c, 0x6e, 0xbb, 0xd5, 0x20, 0x34, 0xad, 0xa4, 0xc6, 0x33, 0x35, 0x9b, 0x55, 0x04, 0xd8, 0x88, 0xae,
    0xc1, 0x65, 0xfd, 0x86, 0x1f, 0x1b, 0xde, 0x40, 0xf3, 0x5e, 0x3f, 0xdb, 0xe7, 0xa2, 0xab, 0x3e, 0x82, 0x19, 0xdf, 0x37,
    0x44, 0x54, 0x28, 0x03, 0xb7, 0xc7, 0xf8, 0x3a, 0xd7, 0xd0, 0xf9, 0x93, 0xfe, 0xa7, 0x1a, 0xaa, 0x59, 0xe0, 0xa1, 0xfd,
    0x00, 0x23, 0xfa, 0x9a, 0x28, 0xf4, 0xdd, 0x23, 0xfd, 0x0c, 0x15, 0x98, 0x2a, 0x91, 0xa9, 0xaa, 0xec, 0xd4, 0x57, 0x9d,
    0x34, 0xa6, 0x87, 0xff, 0xb6, 0xc7, 0x45, 0xff, 0x62, 0x8c, 0xad, 0x6f, 0x5a, 0xd7, 0xa7, 0xae, 0xc9, 0x98, 0xdc, 0xea,
    0x72, 0x3f, 0xd4, 0x2e, 0x94, 0xde, 0x79, 0x71, 0x51, 0xe2, 0xff, 0x65, 0x9e, 0x19, 0x52, 0x37, 0xa2, 0x73, 0xd7, 0x8e,
    0xf6, 0x78, 0x0e, 0x61, 0x27, 0x3b, 0x1f, 0x36, 0xd6, 0x92, 0x2d, 0xf6, 0x66, 0x8d, 0x81, 0x06, 0xae, 0x57, 0x02, 0xd6,
    0x13, 0x8d, 0xe1, 0xd1, 0xff, 0xdc, 0xb6, 0xda, 0x8e, 0xc8, 0xa2, 0x35, 0x13, 0x5b, 0x2c, 0x33, 0xb9, 0xda, 0x6e, 0x94,
    0x27, 0x0b, 0x8b, 0x6d, 0xad, 0x24, 0x34, 0xba, 0xbd, 0xd1, 0x7c, 0xd1, 0xb5, 0xe9, 0xc0, 0x15, 0x61, 0xa8, 0xc9, 0x17,
    0x99, 0xb3, 0x16, 0x3e, 0xc6, 0x70, 0xda, 0x0c, 0xbf, 0x73, 0x4b, 0x70, 0x00, 0x49, 0x16, 0x34, 0x03, 0xbb, 0x02, 0x1b,
    0x1e, 0xd7, 0x10, 0x7e, 0x3b, 0xf6, 0x1b, 0x46, 0x51, 0xfd, 0x2a, 0xa8, 0xd7, 0x9c, 0x34, 0xd3, 0x46, 0x70, 0xfd, 0xb0,
    0xd8, 0x8e, 0xdf, 0x19, 0x84, 0xb8, 0xfd, 0x58, 0x62, 0x26, 0x6b, 0x75, 0x48, 0xab, 0xbc, 0x7f, 0x12, 0xc2, 0x33, 0x42,
    0xee, 0x2e, 0x52, 0xc2, 0x6d, 0xa2, 0x54, 0xb0, 0x7a, 0x90, 0xb2, 0x54, 0x78, 0xea, 0x08, 0x91, 0xd5, 0x6d, 0x9f, 0x95,
    0xc6, 0x47, 0xcf, 0xa4, 0x37, 0x6c, 0x36, 0xdc, 0x5f, 0x6d, 0x10, 0xf7, 0xb3, 0x31, 0x08, 0x11, 0xa6, 0x80, 0xa8, 0x1f,
    0x5a, 0xbd, 0xa4, 0x82, 0xf8, 0x01, 0x32, 0x6e, 0x59, 0x07,
];

/// The text of one, from what is written in the project. Nothing when it is not written in this way.
pub fn read(written: &str) -> Option<String> {
    if written.is_empty() {
        return Some(String::new());
    }
    let digits = String::from_utf16(&pairs(&bytes(written)?)?).ok()?;
    let mut hidden = bytes(&digits)?;
    if hidden.len() > MASK.len() {
        return None;
    }
    mask(&mut hidden);
    let mut plain = vec![];
    ZlibDecoder::new(&hidden[..]).read_to_end(&mut plain).ok()?;
    let (size, text) = plain.split_at_checked(4)?;
    if u32::from_le_bytes(size.try_into().ok()?) as usize != text.len() {
        return None;
    }
    String::from_utf16(&pairs(text)?).ok()
}

/// How a text is written in the project.
pub fn hide(text: &str) -> Result<String, String> {
    if text.is_empty() {
        return Ok(String::new());
    }
    let text: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = ZlibEncoder::new(vec![], Compression::new(6));
    let done = out.write_all(&(text.len() as u32).to_le_bytes()).and_then(|()| out.write_all(&text)).and_then(|()| out.finish());
    let mut hidden = done.map_err(|e| e.to_string())?;
    if hidden.len() > MASK.len() {
        return Err(t!("it is too long").into());
    }
    mask(&mut hidden);
    let digits: String = hidden.iter().map(|b| format!("{b:02X}")).collect();
    Ok(digits.encode_utf16().flat_map(u16::to_le_bytes).map(|b| format!("{b:02X}")).collect())
}

fn mask(all: &mut [u8]) {
    all.iter_mut().zip(MASK).for_each(|(b, m)| *b ^= m);
}

fn bytes(digits: &str) -> Option<Vec<u8>> {
    let half = |c: u8| char::from(c).to_digit(16).map(|d| d as u8);
    let all = digits.as_bytes().chunks(2).map(|c| Some(half(c[0])? << 4 | half(*c.get(1)?)?));
    all.collect()
}

fn pairs(bytes: &[u8]) -> Option<Vec<u16>> {
    bytes.chunks(2).map(|c| Some(u16::from_le_bytes(c.try_into().ok()?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Made up, and written by TestComplete 15.86.
    const WRITTEN: [(&str, &str); 4] = [
        ("a", "3800390036003100450033004400330046003400440038004300420046003100410034004600440045004600320033003100320046004300"),
        ("aa", "3800390036003100450033004400300046003400440038004300420039003100450036004600440045004400390039003100320035004600"),
        ("aaa", "3800390036003100450033004400320046003400440038004300420039003100450037004600440045004200320035003100330042003200"),
        ("kPT2XZhBtZHPzengy434M67Y9cMD0A51TCa3A7OK", "380039003600310038004400370041003200390042003200300030003900350042004300420045003300450030003400350041004300320033003400360039004500410034003200430036003500430046003000380041003700430044003700450037003300330039003700380031004100370045003600440039003300430034004400370036004400330045004400340044004600450046003400450032003500460030004200390042004500390039003800430044004300370042004500460042003200380045003600410037003000410044004300440039003600370045004100340039003700350038004200390030003800320045003000370034003300450038003100440039004200370042003800420037003700300044003600450044003400410042003200350044003500450043004200430037004600310037003000"),
    ];

    #[test]
    fn they_are_read_and_written_as_testcomplete_does() {
        for (text, written) in WRITTEN {
            assert_eq!(read(written).as_deref(), Some(text));
            let own = hide(text).unwrap();
            assert_eq!(read(&own).as_deref(), Some(text));
            // The same text can be compressed in several ways: a long one is not written with the same bytes.
            assert!(own == written || text.len() > 3, "{text}");
        }
    }

    #[test]
    fn any_text_that_fits_comes_back() {
        for text in ["", " ", "clave = ñ€ 1", "\"<&>'", "😀", &"x".repeat(5000)] {
            assert_eq!(read(&hide(text).unwrap()).as_deref(), Some(text));
        }
        let long: String = (0..400u32).map(|i| char::from(33 + (i * i * 7919 % 9973 % 90) as u8)).collect();
        assert!(hide(&long).is_err());
    }

    #[test]
    fn what_is_not_one_is_not_read() {
        let (_, good) = WRITTEN[1];
        for bad in ["3", "zz", "é", "3800", "3800390041003100", &good[..good.len() - 8], &good.replacen("33", "34", 1), &"3800".repeat(1000)] {
            assert_eq!(read(bad), None, "{bad}");
        }
    }
}
