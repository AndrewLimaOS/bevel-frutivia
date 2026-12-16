//! A small hand-rolled D-Bus client: the wire protocol subset the tray
//! needs (auth, hello, method calls, replies, signals, properties), over a
//! unix socket, no crate. The full protocol is large; this covers the types
//! StatusNotifier uses (`y b n q i u x t d s o g a v ( ) { }`) and refuses
//! the rest loudly in the log instead of guessing.
//!
//! Messages are marshalled little-endian. Incoming bytes accumulate in a
//! buffer and complete messages are handed out by `poll`, so the X11 event
//! loop never blocks on the bus.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// One D-Bus value. Arrays and structs carry their elements; a dict entry
/// is its key and value; a variant boxes the value it wraps (its signature
/// is re-derived when marshalling).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Byte(u8),
    Bool(bool),
    Int16(i16),
    UInt16(u16),
    Int32(i32),
    UInt32(u32),
    Int64(i64),
    UInt64(u64),
    Double(f64),
    Str(String),
    ObjectPath(String),
    Signature(String),
    Array(Vec<Value>),
    Variant(Box<Value>),
    /// A variant whose signature cannot be derived from the value alone
    /// (an empty array): the signature is stated.
    TypedVariant(String, Box<Value>),
    Struct(Vec<Value>),
    DictEntry(Box<Value>, Box<Value>),
}

impl Value {
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) | Value::ObjectPath(s) | Value::Signature(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn as_i32(&self) -> Option<i32> {
        match self {
            Value::Int32(v) => Some(*v),
            Value::Int16(v) => Some(i32::from(*v)),
            Value::Byte(v) => Some(i32::from(*v)),
            _ => None,
        }
    }
    pub fn as_u32(&self) -> Option<u32> {
        match self {
            Value::UInt32(v) => Some(*v),
            Value::UInt16(v) => Some(u32::from(*v)),
            Value::Byte(v) => Some(u32::from(*v)),
            _ => None,
        }
    }
    /// The signature of this value alone (a variant's inner signature, an
    /// array's element signature is the first element's — empty arrays are
    /// the caller's problem and never marshalled here without a type).
    fn signature(&self) -> String {
        match self {
            Value::Byte(_) => "y".into(),
            Value::Bool(_) => "b".into(),
            Value::Int16(_) => "n".into(),
            Value::UInt16(_) => "q".into(),
            Value::Int32(_) => "i".into(),
            Value::UInt32(_) => "u".into(),
            Value::Int64(_) => "x".into(),
            Value::UInt64(_) => "t".into(),
            Value::Double(_) => "d".into(),
            Value::Str(_) => "s".into(),
            Value::ObjectPath(_) => "o".into(),
            Value::Signature(_) => "g".into(),
            Value::Array(items) => format!("a{}", items.first().map_or("y".into(), |v| v.signature())),
            Value::Variant(_) | Value::TypedVariant(_, _) => "v".into(),
            Value::Struct(fields) => format!("({})", fields.iter().map(|v| v.signature()).collect::<String>()),
            Value::DictEntry(k, v) => format!("{{{}{}}}", k.signature(), v.signature()),
        }
    }
}

/// A parsed signature type.
#[derive(Clone, Debug, PartialEq)]
enum Type {
    Basic(u8),
    Array(Box<Type>),
    Struct(Vec<Type>),
    DictEntry(Box<Type>, Box<Type>),
    Variant,
}

impl Type {
    fn alignment(&self) -> usize {
        match self {
            Type::Basic(b'y' | b'g' | b'v') => 1,
            Type::Basic(b'n' | b'q') => 2,
            Type::Basic(b'b' | b'i' | b'u' | b'h' | b's' | b'o') => 4,
            Type::Basic(b'x' | b't' | b'd') => 8,
            Type::Basic(_) => 1,
            Type::Array(_) => 4,
            Type::Struct(_) | Type::DictEntry(_, _) => 8,
            Type::Variant => 1,
        }
    }
}

/// Parses a whole signature into its top-level types.
fn parse_signature(sig: &str) -> Result<Vec<Type>, String> {
    let bytes = sig.as_bytes();
    let mut at = 0;
    let mut out = Vec::new();
    while at < bytes.len() {
        out.push(parse_type(bytes, &mut at)?);
    }
    Ok(out)
}

fn parse_type(bytes: &[u8], at: &mut usize) -> Result<Type, String> {
    let Some(&c) = bytes.get(*at) else { return Err("signature ends early".into()) };
    *at += 1;
    match c {
        b'y' | b'b' | b'n' | b'q' | b'i' | b'u' | b'x' | b't' | b'd' | b's' | b'o' | b'g' | b'h' => Ok(Type::Basic(c)),
        b'v' => Ok(Type::Variant),
        b'a' => Ok(Type::Array(Box::new(parse_type(bytes, at)?))),
        b'(' => {
            let mut fields = Vec::new();
            while bytes.get(*at) != Some(&b')') {
                fields.push(parse_type(bytes, at)?);
            }
            *at += 1;
            Ok(Type::Struct(fields))
        }
        b'{' => {
            let key = parse_type(bytes, at)?;
            let value = parse_type(bytes, at)?;
            if bytes.get(*at) != Some(&b'}') {
                return Err("dict entry without }".into());
            }
            *at += 1;
            Ok(Type::DictEntry(Box::new(key), Box::new(value)))
        }
        other => Err(format!("unknown signature code {:?}", other as char)),
    }
}

fn pad(buf: &mut Vec<u8>, alignment: usize) {
    while buf.len() % alignment != 0 {
        buf.push(0);
    }
}

/// Marshals one value as `ty` at the end of `buf` (which starts at a
/// message boundary, so buffer offsets are the protocol's offsets).
fn marshal(buf: &mut Vec<u8>, ty: &Type, value: &Value) -> Result<(), String> {
    pad(buf, ty.alignment());
    match (ty, value) {
        (Type::Basic(b'y'), Value::Byte(v)) => buf.push(*v),
        (Type::Basic(b'b'), Value::Bool(v)) => buf.extend_from_slice(&u32::from(*v).to_le_bytes()),
        (Type::Basic(b'n'), Value::Int16(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b'q'), Value::UInt16(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b'i'), Value::Int32(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b'u' | b'h'), Value::UInt32(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b'x'), Value::Int64(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b't'), Value::UInt64(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b'd'), Value::Double(v)) => buf.extend_from_slice(&v.to_le_bytes()),
        (Type::Basic(b's' | b'o'), Value::Str(v) | Value::ObjectPath(v)) => {
            buf.extend_from_slice(&(v.len() as u32).to_le_bytes());
            buf.extend_from_slice(v.as_bytes());
            buf.push(0);
        }
        (Type::Basic(b'g'), Value::Signature(v)) => {
            buf.push(v.len() as u8);
            buf.extend_from_slice(v.as_bytes());
            buf.push(0);
        }
        (Type::Variant, Value::Variant(inner)) | (Type::Variant, Value::TypedVariant(_, inner)) => {
            let sig = match value {
                Value::TypedVariant(sig, _) => sig.clone(),
                _ => inner.signature(),
            };
            marshal(buf, &Type::Basic(b'g'), &Value::Signature(sig.clone()))?;
            let inner_ty = parse_signature(&sig)?.into_iter().next().ok_or("empty variant")?;
            marshal(buf, &inner_ty, inner)?;
        }
        (Type::Array(elem), Value::Array(items)) => {
            // Length first, then padding to the element alignment, then the
            // elements; the length counts only the elements' bytes.
            let len_at = buf.len();
            buf.extend_from_slice(&[0; 4]);
            pad(buf, elem.alignment());
            let start = buf.len();
            for item in items {
                marshal(buf, elem, item)?;
            }
            let len = (buf.len() - start) as u32;
            buf[len_at..len_at + 4].copy_from_slice(&len.to_le_bytes());
        }
        (Type::Struct(_), Value::Struct(values)) | (Type::DictEntry(_, _), Value::Struct(values)) if fields_or_pair(ty).len() == values.len() => {
            for (field_ty, field) in fields_or_pair(ty).iter().zip(values) {
                marshal(buf, field_ty, field)?;
            }
        }
        (Type::DictEntry(k, v), Value::DictEntry(key, value)) => {
            marshal(buf, k, key)?;
            marshal(buf, v, value)?;
        }
        _ => return Err(format!("value {value:?} does not fit type {ty:?}")),
    }
    Ok(())
}

fn fields_or_pair(ty: &Type) -> Vec<Type> {
    match ty {
        Type::Struct(fields) => fields.clone(),
        Type::DictEntry(k, v) => vec![(**k).clone(), (**v).clone()],
        _ => Vec::new(),
    }
}

/// A cursor over a message body for unmarshalling.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The offset of `bytes[0]` in the whole message (alignment is counted
    /// from the message start).
    base: usize,
}

impl Reader<'_> {
    fn align(&mut self, alignment: usize) {
        let offset = self.base + self.at;
        self.at += (alignment - offset % alignment) % alignment;
    }
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let slice = self.bytes.get(self.at..self.at + n).ok_or("message body ends early")?;
        self.at += n;
        Ok(slice)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<String, String> {
        let len = self.u32()? as usize;
        let bytes = self.take(len)?.to_vec();
        if self.u8()? != 0 {
            return Err("string without its NUL".into());
        }
        String::from_utf8(bytes).map_err(|_| "string is not UTF-8".to_string())
    }
    fn value(&mut self, ty: &Type) -> Result<Value, String> {
        self.align(ty.alignment());
        Ok(match ty {
            Type::Basic(b'y') => Value::Byte(self.u8()?),
            Type::Basic(b'b') => Value::Bool(self.u32()? != 0),
            Type::Basic(b'n') => Value::Int16(self.u16()? as i16),
            Type::Basic(b'q') => Value::UInt16(self.u16()?),
            Type::Basic(b'i') => Value::Int32(self.u32()? as i32),
            Type::Basic(b'u' | b'h') => Value::UInt32(self.u32()?),
            Type::Basic(b'x') => Value::Int64(self.u64()? as i64),
            Type::Basic(b't') => Value::UInt64(self.u64()?),
            Type::Basic(b'd') => Value::Double(f64::from_bits(self.u64()?)),
            Type::Basic(b's') => Value::Str(self.string()?),
            Type::Basic(b'o') => Value::ObjectPath(self.string()?),
            Type::Basic(b'g') => {
                let len = self.u8()? as usize;
                let bytes = self.take(len)?.to_vec();
                if self.u8()? != 0 {
                    return Err("signature without its NUL".into());
                }
                Value::Signature(String::from_utf8(bytes).map_err(|_| "signature is not UTF-8".to_string())?)
            }
            Type::Variant => {
                let sig = match self.value(&Type::Basic(b'g'))? {
                    Value::Signature(s) => s,
                    _ => unreachable!(),
                };
                let inner = parse_signature(&sig)?.into_iter().next().ok_or("empty variant")?;
                Value::Variant(Box::new(self.value(&inner)?))
            }
            Type::Array(elem) => {
                let len = self.u32()? as usize;
                self.align(elem.alignment());
                let end = self.at + len;
                let mut items = Vec::new();
                while self.at < end {
                    items.push(self.value(elem)?);
                }
                if self.at != end {
                    return Err("array length does not fit its elements".into());
                }
                Value::Array(items)
            }
            Type::Struct(fields) => {
                let mut values = Vec::new();
                for field in fields {
                    values.push(self.value(field)?);
                }
                Value::Struct(values)
            }
            Type::DictEntry(k, v) => {
                let key = self.value(k)?;
                let value = self.value(v)?;
                Value::DictEntry(Box::new(key), Box::new(value))
            }
            Type::Basic(other) => return Err(format!("unknown basic type {:?}", *other as char)),
        })
    }
}

pub const MSG_CALL: u8 = 1;
pub const MSG_RETURN: u8 = 2;
pub const MSG_ERROR: u8 = 3;
pub const MSG_SIGNAL: u8 = 4;

/// One whole D-Bus message, header fields lifted out.
#[derive(Clone, Debug)]
pub struct Message {
    pub kind: u8,
    pub serial: u32,
    pub reply_serial: Option<u32>,
    pub path: Option<String>,
    pub interface: Option<String>,
    pub member: Option<String>,
    pub error_name: Option<String>,
    pub destination: Option<String>,
    pub sender: Option<String>,
    pub signature: String,
    pub body: Vec<Value>,
}

impl Message {
    /// The body as a property dictionary (`a{sv}`), when it is one.
    pub fn dict(&self) -> HashMap<String, Value> {
        let mut out = HashMap::new();
        if let Some(Value::Array(entries)) = self.body.first() {
            for entry in entries {
                if let Value::DictEntry(k, v) = entry {
                    if let (Some(key), Value::Variant(value)) = (k.as_str(), &**v) {
                        out.insert(key.to_string(), (**value).clone());
                    }
                }
            }
        }
        out
    }
}

/// Builds a message's bytes. `fields` are (code, value) header fields.
fn build(kind: u8, serial: u32, fields: &[(u8, Value)], signature: &str, body: &[Value]) -> Result<Vec<u8>, String> {
    let mut buf = vec![b'l', kind, 0, 1];
    buf.extend_from_slice(&[0; 4]); // body length, filled below
    buf.extend_from_slice(&serial.to_le_bytes());
    // Header fields: an array of (byte, variant) structs.
    let field_ty = Type::Struct(vec![Type::Basic(b'y'), Type::Variant]);
    let len_at = buf.len();
    buf.extend_from_slice(&[0; 4]);
    pad(&mut buf, 8);
    let start = buf.len();
    for (code, value) in fields {
        marshal(
            &mut buf,
            &field_ty,
            &Value::Struct(vec![Value::Byte(*code), Value::Variant(Box::new(value.clone()))]),
        )?;
    }
    let header_len = (buf.len() - start) as u32;
    buf[len_at..len_at + 4].copy_from_slice(&header_len.to_le_bytes());
    pad(&mut buf, 8);
    let body_start = buf.len();
    for (ty, value) in parse_signature(signature)?.iter().zip(body) {
        marshal(&mut buf, ty, value)?;
    }
    let body_len = (buf.len() - body_start) as u32;
    buf[4..8].copy_from_slice(&body_len.to_le_bytes());
    Ok(buf)
}

/// Parses one message from the front of `bytes`; `Ok(None)` when more bytes
/// must arrive first. Returns the message and how many bytes it took.
fn parse(bytes: &[u8]) -> Result<Option<(Message, usize)>, String> {
    if bytes.len() < 16 {
        return Ok(None);
    }
    if bytes[0] != b'l' {
        return Err("big-endian D-Bus messages are not supported".into());
    }
    let kind = bytes[1];
    let body_len = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
    let serial = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    let header_len = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let header_start = 16;
    let mut body_start = header_start + header_len;
    body_start += (8 - body_start % 8) % 8;
    let total = body_start + body_len;
    if bytes.len() < total {
        return Ok(None);
    }
    // Header fields: array of (byte, variant) from offset 16.
    let mut reader = Reader { bytes: &bytes[..header_start + header_len], at: header_start, base: 0 };
    let field_ty = Type::Struct(vec![Type::Basic(b'y'), Type::Variant]);
    let mut message = Message {
        kind,
        serial,
        reply_serial: None,
        path: None,
        interface: None,
        member: None,
        error_name: None,
        destination: None,
        sender: None,
        signature: String::new(),
        body: Vec::new(),
    };
    while reader.at < header_start + header_len {
        let Value::Struct(parts) = reader.value(&field_ty)? else { return Err("bad header field".into()) };
        let (Some(Value::Byte(code)), Some(Value::Variant(value))) = (parts.first(), parts.get(1)) else {
            return Err("bad header field".into());
        };
        match code {
            1 => message.path = value.as_str().map(str::to_string),
            2 => message.interface = value.as_str().map(str::to_string),
            3 => message.member = value.as_str().map(str::to_string),
            4 => message.error_name = value.as_str().map(str::to_string),
            5 => message.reply_serial = value.as_u32(),
            6 => message.destination = value.as_str().map(str::to_string),
            7 => message.sender = value.as_str().map(str::to_string),
            8 => message.signature = value.as_str().unwrap_or("").to_string(),
            _ => {} // unix fds and future fields: ignored
        }
    }
    let types = parse_signature(&message.signature)?;
    let mut reader = Reader { bytes: &bytes[body_start..total], at: 0, base: body_start };
    for ty in &types {
        message.body.push(reader.value(ty)?);
    }
    Ok(Some((message, total)))
}

/// The session bus address: `$DBUS_SESSION_BUS_ADDRESS`, else the usual
/// per-user socket. `None` when neither names a unix socket.
fn session_address() -> Option<String> {
    if let Ok(address) = std::env::var("DBUS_SESSION_BUS_ADDRESS") {
        if !address.is_empty() {
            return Some(address);
        }
    }
    // SAFETY: getuid is a plain libc call.
    let uid = unsafe { getuid() };
    let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| format!("/run/user/{uid}"));
    let path = PathBuf::from(runtime).join("bus");
    path.exists().then(|| format!("unix:path={}", path.display()))
}

unsafe extern "C" {
    fn getuid() -> u32;
}

/// Connects to one `unix:path=...` / `unix:abstract=...` address.
fn connect_address(address: &str) -> Result<UnixStream, String> {
    for candidate in address.split(';') {
        let Some(rest) = candidate.strip_prefix("unix:") else { continue };
        let mut path = None;
        let mut abstract_name = None;
        for pair in rest.split(',') {
            if let Some(v) = pair.strip_prefix("path=") {
                path = Some(v.to_string());
            } else if let Some(v) = pair.strip_prefix("abstract=") {
                abstract_name = Some(v.to_string());
            }
        }
        if let Some(path) = path {
            return UnixStream::connect(&path).map_err(|e| format!("cannot connect to the session bus at {path}: {e}"));
        }
        if let Some(name) = abstract_name {
            return connect_abstract(&name);
        }
    }
    Err(format!("no unix socket in the session bus address {address:?}"))
}

/// An abstract-namespace unix socket (std only connects filesystem paths).
fn connect_abstract(name: &str) -> Result<UnixStream, String> {
    use std::os::unix::io::FromRawFd;
    #[repr(C)]
    struct SockaddrUn {
        family: u16,
        path: [u8; 108],
    }
    unsafe extern "C" {
        fn socket(domain: i32, kind: i32, protocol: i32) -> i32;
        fn connect(fd: i32, addr: *const SockaddrUn, len: u32) -> i32;
        fn close(fd: i32) -> i32;
    }
    // SAFETY: plain libc socket calls; the fd is handed to UnixStream on
    // success and closed on failure.
    unsafe {
        let fd = socket(1, 1, 0); // AF_UNIX, SOCK_STREAM
        if fd < 0 {
            return Err("cannot create a unix socket".into());
        }
        let mut addr = SockaddrUn { family: 1, path: [0; 108] };
        let bytes = name.as_bytes();
        if bytes.len() + 1 >= addr.path.len() {
            close(fd);
            return Err("abstract socket name too long".into());
        }
        addr.path[1..1 + bytes.len()].copy_from_slice(bytes);
        let len = (2 + 1 + bytes.len()) as u32;
        if connect(fd, &addr, len) != 0 {
            let error = std::io::Error::last_os_error();
            close(fd);
            return Err(format!("cannot connect to the session bus at abstract {name}: {error}"));
        }
        Ok(UnixStream::from_raw_fd(fd))
    }
}

/// A live session-bus connection. Nonblocking after the handshake; the
/// caller pumps `poll` from its event loop.
pub struct Connection {
    stream: UnixStream,
    incoming: Vec<u8>,
    next_serial: u32,
    pub unique_name: Option<String>,
    dead: bool,
}

impl Connection {
    /// Connects and authenticates (EXTERNAL, as every session client does).
    /// `Ok(None)`: no session bus address at all — a normal state on a
    /// desktop without D-Bus, said in the log by the caller.
    pub fn connect() -> Result<Option<Connection>, String> {
        let Some(address) = session_address() else { return Ok(None) };
        let mut stream = connect_address(&address)?;
        stream.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
        // SAFETY: getuid is a plain libc call.
        let uid = unsafe { getuid() };
        let hex_uid: String = uid.to_string().bytes().map(|b| format!("{b:02x}")).collect();
        stream
            .write_all(format!("\0AUTH EXTERNAL {hex_uid}\r\n").as_bytes())
            .map_err(|e| format!("session bus auth: {e}"))?;
        let mut reply = Vec::new();
        let mut byte = [0u8; 1];
        while !reply.ends_with(b"\r\n") && reply.len() < 512 {
            match stream.read(&mut byte) {
                Ok(0) => return Err("session bus closed during auth".into()),
                Ok(_) => reply.push(byte[0]),
                Err(e) => return Err(format!("session bus auth: {e}")),
            }
        }
        let reply = String::from_utf8_lossy(&reply);
        if !reply.starts_with("OK ") {
            return Err(format!("session bus refused auth: {}", reply.trim()));
        }
        stream.write_all(b"BEGIN\r\n").map_err(|e| format!("session bus auth: {e}"))?;
        stream.set_nonblocking(true).map_err(|e| format!("session bus: {e}"))?;
        stream.set_read_timeout(None).ok();
        Ok(Some(Connection { stream, incoming: Vec::new(), next_serial: 1, unique_name: None, dead: false }))
    }

    pub fn is_dead(&self) -> bool {
        self.dead
    }

    fn send(&mut self, kind: u8, fields: &[(u8, Value)], signature: &str, body: &[Value]) -> Result<u32, String> {
        let serial = self.next_serial;
        self.next_serial = self.next_serial.wrapping_add(1).max(1);
        let bytes = build(kind, serial, fields, signature, body)?;
        // The socket is nonblocking; a full buffer here would mean the bus
        // is stuck — spin briefly rather than drop a message silently.
        let mut written = 0;
        let started = std::time::Instant::now();
        while written < bytes.len() {
            match self.stream.write(&bytes[written..]) {
                Ok(0) => {
                    self.dead = true;
                    return Err("session bus closed".into());
                }
                Ok(n) => written += n,
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && started.elapsed() < std::time::Duration::from_secs(2) => {
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                Err(e) => {
                    self.dead = true;
                    return Err(format!("session bus write: {e}"));
                }
            }
        }
        Ok(serial)
    }

    /// A method call; returns its serial, which the reply carries back.
    pub fn call(
        &mut self,
        destination: &str,
        path: &str,
        interface: &str,
        member: &str,
        signature: &str,
        body: &[Value],
    ) -> Result<u32, String> {
        self.send(
            MSG_CALL,
            &[
                (1, Value::ObjectPath(path.into())),
                (2, Value::Str(interface.into())),
                (3, Value::Str(member.into())),
                (6, Value::Str(destination.into())),
                (8, Value::Signature(signature.into())),
            ],
            signature,
            body,
        )
    }

    /// A method return to `call`, with `signature`/`body`.
    pub fn reply(&mut self, call: &Message, signature: &str, body: &[Value]) -> Result<(), String> {
        let mut fields = vec![(5, Value::UInt32(call.serial)), (8, Value::Signature(signature.into()))];
        if let Some(sender) = &call.sender {
            fields.push((6, Value::Str(sender.clone())));
        }
        self.send(MSG_RETURN, &fields, signature, body).map(|_| ())
    }

    /// An error return to `call`.
    pub fn reply_error(&mut self, call: &Message, name: &str, text: &str) -> Result<(), String> {
        let mut fields = vec![
            (4, Value::Str(name.into())),
            (5, Value::UInt32(call.serial)),
            (8, Value::Signature("s".into())),
        ];
        if let Some(sender) = &call.sender {
            fields.push((6, Value::Str(sender.clone())));
        }
        self.send(MSG_ERROR, &fields, "s", &[Value::Str(text.into())]).map(|_| ())
    }

    /// A signal from `path` on `interface`.
    pub fn signal(&mut self, path: &str, interface: &str, member: &str, signature: &str, body: &[Value]) -> Result<(), String> {
        self.send(
            MSG_SIGNAL,
            &[
                (1, Value::ObjectPath(path.into())),
                (2, Value::Str(interface.into())),
                (3, Value::Str(member.into())),
                (8, Value::Signature(signature.into())),
            ],
            signature,
            body,
        )
        .map(|_| ())
    }

    /// Every complete message that has arrived since the last poll.
    pub fn poll(&mut self) -> Vec<Message> {
        if self.dead {
            return Vec::new();
        }
        let mut chunk = [0u8; 16384];
        loop {
            match self.stream.read(&mut chunk) {
                Ok(0) => {
                    self.dead = true;
                    break;
                }
                Ok(n) => self.incoming.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => {
                    self.dead = true;
                    break;
                }
            }
        }
        let mut out = Vec::new();
        loop {
            match parse(&self.incoming) {
                Ok(Some((message, used))) => {
                    self.incoming.drain(..used);
                    out.push(message);
                }
                Ok(None) => break,
                Err(e) => {
                    eprintln!("bevel-linux: dropping a malformed D-Bus message: {e}");
                    self.incoming.clear();
                    self.dead = true;
                    break;
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(signature: &str, body: Vec<Value>) {
        let bytes = build(
            MSG_CALL,
            42,
            &[
                (1, Value::ObjectPath("/StatusNotifierItem".into())),
                (2, Value::Str("org.kde.StatusNotifierItem".into())),
                (3, Value::Str("Activate".into())),
                (6, Value::Str(":1.7".into())),
                (8, Value::Signature(signature.into())),
            ],
            signature,
            &body,
        )
        .unwrap();
        let (message, used) = parse(&bytes).unwrap().unwrap();
        assert_eq!(used, bytes.len());
        assert_eq!(message.serial, 42);
        assert_eq!(message.path.as_deref(), Some("/StatusNotifierItem"));
        assert_eq!(message.member.as_deref(), Some("Activate"));
        assert_eq!(message.body, body);
    }

    #[test]
    fn messages_roundtrip() {
        roundtrip("ii", vec![Value::Int32(640), Value::Int32(700)]);
        roundtrip("s", vec![Value::Str("org.kde.StatusNotifierWatcher".into())]);
        roundtrip("su", vec![Value::Str("org.kde.StatusNotifierWatcher".into()), Value::UInt32(4)]);
        // IconPixmap's shape: a(iiay).
        roundtrip(
            "a(iiay)",
            vec![Value::Array(vec![Value::Struct(vec![
                Value::Int32(2),
                Value::Int32(1),
                Value::Array(vec![Value::Byte(255), Value::Byte(0), Value::Byte(128), Value::Byte(0)]),
            ])])],
        );
        // Properties: a{sv} with mixed variant types.
        roundtrip(
            "a{sv}",
            vec![Value::Array(vec![
                Value::DictEntry(
                    Box::new(Value::Str("Title".into())),
                    Box::new(Value::Variant(Box::new(Value::Str("Test".into())))),
                ),
                Value::DictEntry(
                    Box::new(Value::Str("ProtocolVersion".into())),
                    Box::new(Value::Variant(Box::new(Value::Int32(0)))),
                ),
                Value::DictEntry(
                    Box::new(Value::Str("Registered".into())),
                    Box::new(Value::Variant(Box::new(Value::Array(vec![Value::Str(":1.9/StatusNotifierItem".into())])))),
                ),
            ])],
        );
        // ToolTip's shape: (sa(iiay)ss), plus alignment stress: y, x, s.
        roundtrip(
            "(sa(iiay)ss)",
            vec![Value::Struct(vec![
                Value::Str("icon".into()),
                Value::Array(vec![]),
                Value::Str("Title".into()),
                Value::Str("Text".into()),
            ])],
        );
        roundtrip("yxs", vec![Value::Byte(7), Value::Int64(-5), Value::Str("end".into())]);
        roundtrip("", vec![]);
    }

    #[test]
    fn partial_messages_wait_for_more() {
        let bytes = build(MSG_SIGNAL, 1, &[(8, Value::Signature("s".into()))], "s", &[Value::Str("hi".into())]).unwrap();
        assert!(parse(&bytes[..10]).unwrap().is_none());
        assert!(parse(&bytes[..bytes.len() - 1]).unwrap().is_none());
        // Two messages back to back parse as two.
        let mut both = bytes.clone();
        both.extend_from_slice(&bytes);
        let (_, used) = parse(&both).unwrap().unwrap();
        assert!(parse(&both[used..]).unwrap().is_some());
    }
}
