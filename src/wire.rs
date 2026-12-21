//! The words and sentences of the RouterOS binary API, taken over from mt-overseer.
//! https://help.mikrotik.com/docs/spaces/ROS/pages/47579160/API
use crate::client::latin1;
use crate::http::bad;
use std::io::{self, BufRead, Read, Write};

/// Both directions over one buffered connection.
pub trait Link: BufRead {
    fn out(&mut self) -> &mut dyn Write;
}
impl<S: Read + Write> Link for io::BufReader<S> {
    fn out(&mut self) -> &mut dyn Write {
        self.get_mut()
    }
}

pub type Attrs = Vec<(String, String)>;

pub struct Reply {
    /// One entry per `!re` sentence.
    pub items: Vec<Attrs>,
    /// The attributes of `!done`, or the message of `!trap`.
    pub result: Result<Attrs, String>,
    /// All words as they came, because files may contain any byte.
    pub raw: Vec<Vec<u8>>,
}

/// Sends one command and reads its whole reply. Names starting with `?` are sent as query words.
pub fn command(conn: &mut impl Link, name: &str, words: &[(String, String)], max: u64) -> io::Result<Reply> {
    let mut sentence = vec![name.to_string()];
    sentence.extend(words.iter().map(|(k, v)| if k.starts_with('?') { format!("{k}={v}") } else { format!("={k}={v}") }));
    write_sentence(conn, &sentence)?;
    let (mut items, mut trap, mut raw) = (Vec::new(), None, Vec::new());
    let mut left = max;
    loop {
        let words = read_sentence(conn, &mut left)?;
        let Some(kind) = words.first() else { continue };
        let attrs = attributes(&words[1..]);
        match kind.as_slice() {
            b"!re" => items.push(attrs),
            b"!trap" if trap.is_none() => {
                let text = attrs.into_iter().find(|(k, _)| k == "message").map(|(_, v)| v);
                trap = Some(text.unwrap_or_else(|| "The router refused the command".into()));
            }
            b"!fatal" => return Err(bad(format!("the router closed the session: {}", words[1..].iter().map(|w| text(w)).collect::<String>()))),
            b"!done" => return Ok(Reply { items, result: trap.map_or(Ok(attrs), Err), raw }),
            _ => {} // For example !empty since 7.18.
        }
        raw.extend(words);
    }
}

/// `=name=value` words. The value may contain more equal signs.
pub fn attributes(words: &[Vec<u8>]) -> Attrs {
    let split = |w: &Vec<u8>| {
        let w = w.strip_prefix(b"=")?;
        let at = w.iter().position(|b| *b == b'=')?;
        Some((text(&w[..at]), text(&w[at + 1..])))
    };
    words.iter().filter_map(split).collect()
}

/// Texts typed in WinBox may not be UTF-8.
pub fn text(b: &[u8]) -> String {
    std::str::from_utf8(b).map_or_else(|_| latin1(b), String::from)
}

pub fn write_sentence<W: AsRef<[u8]>>(conn: &mut impl Link, words: &[W]) -> io::Result<()> {
    let mut buf = Vec::new();
    for w in words {
        let w = w.as_ref();
        buf.extend(length(w.len())?);
        buf.extend_from_slice(w);
    }
    buf.push(0);
    conn.out().write_all(&buf)?;
    conn.out().flush()
}

/// `left` is how many more bytes are accepted.
pub fn read_sentence(conn: &mut impl Link, left: &mut u64) -> io::Result<Vec<Vec<u8>>> {
    let mut words = Vec::new();
    loop {
        let n = read_length(conn)?;
        if n == 0 {
            return Ok(words);
        }
        *left = left.checked_sub(n).ok_or_else(|| bad("answer too large"))?;
        let mut w = Vec::new();
        if conn.by_ref().take(n).read_to_end(&mut w)? as u64 != n {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        words.push(w);
    }
}

fn length(n: usize) -> io::Result<Vec<u8>> {
    let l = u32::try_from(n).map_err(|_| bad("word too long"))?;
    Ok(match l {
        0..=0x7F => vec![l as u8],
        0x80..=0x3FFF => (l as u16 | 0x8000).to_be_bytes().to_vec(),
        0x4000..=0x1F_FFFF => (l | 0xC0_0000).to_be_bytes()[1..].to_vec(),
        0x20_0000..=0x0FFF_FFFF => (l | 0xE000_0000).to_be_bytes().to_vec(),
        _ => [&[0xF0][..], &l.to_be_bytes()].concat(),
    })
}

fn read_length(conn: &mut impl Link) -> io::Result<u64> {
    let mut byte = || -> io::Result<u64> {
        let mut b = [0];
        conn.read_exact(&mut b)?;
        Ok(b[0].into())
    };
    let b = byte()?;
    let (mut n, more) = match b {
        0..=0x7F => (b, 0),
        0x80..=0xBF => (b & 0x3F, 1),
        0xC0..=0xDF => (b & 0x1F, 2),
        0xE0..=0xEF => (b & 0x0F, 3),
        0xF0 => (0, 4),
        _ => return Err(bad("not an API answer")),
    };
    for _ in 0..more {
        n = n << 8 | byte()?;
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_go_both_ways() {
        for n in [0, 5, 0x7F, 0x80, 0x3FFF, 0x4000, 0x1F_FFFF, 0x20_0000, 0x0FFF_FFFF, 0x1000_0000] {
            let mut c = io::BufReader::new(io::Cursor::new(length(n).unwrap()));
            assert_eq!(read_length(&mut c).unwrap(), n as u64);
        }
        assert_eq!(length(0x4000).unwrap(), [0xC0, 0x40, 0x00]);
    }

    #[test]
    fn values_keep_equal_signs_and_odd_bytes() {
        let a = attributes(&[b"=comment=a=b".to_vec(), b"=.id=*1".to_vec(), b"=name=caf\xe9".to_vec(), b"nonsense".to_vec()]);
        assert_eq!(a, [("comment", "a=b"), (".id", "*1"), ("name", "caf\u{e9}")].map(|(k, v)| (k.to_string(), v.to_string())));
    }
}
