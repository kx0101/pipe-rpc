#![cfg(windows)]

use shared::{PIPE_NAME, RpcRequest, RpcResponse, RpcResult, decode_from, encode, to_wide};
use std::io::{BufReader, Write};
use std::os::windows::io::FromRawHandle;
use windows_sys::Win32::{
    Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_NONE, OPEN_EXISTING},
    System::Pipes::WaitNamedPipeW,
};

pub struct RpcClient {
    reader: BufReader<std::fs::File>,
    writer: std::fs::File,
    _handle: HANDLE,
}

impl RpcClient {
    pub fn connect(retries: u32) -> std::io::Result<Self> {
        let pipe_name = to_wide(shared::PIPE_NAME);

        let handle = 'connect: {
            for attempt in 0..=retries {
                let h = unsafe {
                    CreateFileW(
                        pipe_name.as_ptr(),
                        GENERIC_READ | GENERIC_WRITE,
                        FILE_SHARE_NONE,
                        std::ptr::null(),
                        OPEN_EXISTING,
                        FILE_ATTRIBUTE_NORMAL,
                        std::ptr::null_mut(),
                    )
                };

                if h != INVALID_HANDLE_VALUE {
                    break 'connect h;
                }

                let e = std::io::Error::last_os_error();

                // ERROR_PIPE_BUSY = 231
                if e.raw_os_error() != Some(231) || attempt == retries {
                    return Err(e);
                }

                println!("[client] pipe busy, waiting…");
                unsafe { WaitNamedPipeW(pipe_name.as_ptr(), 2000) };
            }

            return Err(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "pipe busy after retries",
            ));
        };

        let file = unsafe { std::fs::File::from_raw_handle(handle as *mut _) };
        let writer = file.try_clone()?;
        let reader = BufReader::new(file);

        Ok(Self {
            reader,
            writer,
            _handle: handle,
        })
    }

    fn call(&mut self, req: &RpcRequest) -> std::io::Result<RpcResponse> {
        let frame = encode(req)?;

        self.writer.write_all(&frame)?;
        let _ = self.writer.flush();

        decode_from(&mut self.reader)
    }

    pub fn factorial(&mut self, n: u64) -> anyhow::Result<u64> {
        match self.call(&RpcRequest::Factorial { n })? {
            RpcResponse::Ok(RpcResult::Number(v)) => Ok(v),
            RpcResponse::Err(e) => Err(anyhow::anyhow!("server error: {e}")),
            other => Err(anyhow::anyhow!("unexpected response: {other:?}")),
        }
    }

    pub fn reverse(&mut self, text: impl Into<String>) -> anyhow::Result<String> {
        match self.call(&RpcRequest::Reverse { text: text.into() })? {
            RpcResponse::Ok(RpcResult::Text(s)) => Ok(s),
            RpcResponse::Err(e) => Err(anyhow::anyhow!("server error: {e}")),
            other => Err(anyhow::anyhow!("unexpected response: {other:?}")),
        }
    }

    pub fn echo(&mut self, payload: serde_json::Value) -> anyhow::Result<serde_json::Value> {
        match self.call(&RpcRequest::Echo { payload })? {
            RpcResponse::Ok(RpcResult::Json(v)) => Ok(v),
            RpcResponse::Err(e) => Err(anyhow::anyhow!("server error: {e}")),
            other => Err(anyhow::anyhow!("unexpected response: {other:?}")),
        }
    }
}

fn main() -> anyhow::Result<()> {
    println!("[client] connecting to {PIPE_NAME}");

    let mut client = RpcClient::connect(5)?;
    println!("[client] connected!\n");

    for n in [0, 1, 5, 10, 20] {
        let result = client.factorial(n)?;
        println!("factorial({n}) = {result}");
    }

    println!();

    for s in ["RPA is cool", "i love johnP", "jesus"] {
        let result = client.reverse(s)?;
        println!("reverse({s:?}) = {result:?}");
    }

    println!();

    let payload = serde_json::json!({
        "service": "runtime",
        "action": "test",
        "values": [1, 2, 3]
    });

    let echoed = client.echo(payload.clone())?;
    println!("echo({payload}) =\n  {echoed}");

    println!("\n[client] all calls completed successfully");

    Ok(())
}
