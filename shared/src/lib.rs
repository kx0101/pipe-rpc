use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\rpc_demo";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "method", content = "params")]
pub enum RpcRequest {
    Factorial { n: u64 },

    Reverse { text: String },

    Echo { payload: serde_json::Value },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "status", content = "params")]
pub enum RpcResponse {
    Ok(RpcResult),
    Err(String),
}

#[derive(Debug, Serialize, Deserialize)]
pub enum RpcResult {
    Number(u64),
    Text(String),
    Json(serde_json::Value),
}

impl RpcResponse {
    pub fn ok_number(n: u64) -> Self {
        RpcResponse::Ok(RpcResult::Number(n))
    }

    pub fn ok_text(s: impl Into<String>) -> Self {
        RpcResponse::Ok(RpcResult::Text(s.into()))
    }

    pub fn ok_json(v: serde_json::Value) -> Self {
        RpcResponse::Ok(RpcResult::Json(v))
    }

    pub fn err(msg: impl Into<String>) -> Self {
        RpcResponse::Ok(RpcResult::Text(msg.into()))
    }
}

pub fn encode(msg: &impl Serialize) -> std::io::Result<Vec<u8>> {
    let json = serde_json::to_vec(msg)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

    let len = (json.len() as u32).to_le_bytes();
    let mut buf = Vec::with_capacity(4 + json.len());

    buf.extend_from_slice(&len);
    buf.extend_from_slice(&json);

    Ok(buf)
}

pub fn decode_from<R: std::io::Read, T: for<'a> Deserialize<'a>>(
    reader: &mut R,
) -> std::io::Result<T> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;

    let len = u32::from_le_bytes(len_buf) as usize;

    let mut body = vec![0u8; len];
    reader.read_exact(&mut body)?;

    serde_json::from_slice(&body)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
