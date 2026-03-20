#![cfg(windows)]

use shared::{PIPE_NAME, RpcRequest, RpcResponse, decode_from, encode, to_wide};
use std::io::{BufReader, Write};
use std::os::windows::io::FromRawHandle;
use windows_sys::Win32::Storage::FileSystem::{FlushFileBuffers, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::{
    Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE},
    System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    },
};

fn handle_request(req: RpcRequest) -> RpcResponse {
    match req {
        RpcRequest::Factorial { n } => {
            let result = factorial(n);

            match result {
                Some(v) => RpcResponse::ok_number(v),
                None => RpcResponse::err(format!("overflow computing {}!", n)),
            }
        }

        RpcRequest::Reverse { text } => {
            let reversed: String = text.chars().rev().collect();
            RpcResponse::ok_text(reversed)
        }

        RpcRequest::Echo { payload } => RpcResponse::ok_json(payload),
    }
}

fn factorial(n: u64) -> Option<u64> {
    if n == 0 {
        return Some(1);
    }

    let mut acc: u64 = 1;

    for i in 1..=n {
        acc = acc.checked_mul(i)?;
    }

    Some(acc)
}

fn serve(pipe: HANDLE) -> anyhow::Result<()> {
    let file = unsafe { std::fs::File::from_raw_handle(pipe as *mut _) };
    let mut reader = BufReader::new(file.try_clone()?);
    let mut writer = file;

    loop {
        let req: RpcRequest = match decode_from(&mut reader) {
            Ok(r) => r,
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                println!("[server] client disconnected");
                break;
            }
            Err(e) => {
                eprintln!("[server] read error: {e}");
                break;
            }
        };

        println!("[server] received: {req:?}");

        let resp = handle_request(req);
        let frame = encode(&resp)?;

        let _ = writer.write_all(&frame);
        writer.flush()?;

        unsafe { FlushFileBuffers(pipe) };
    }

    Ok(())
}

fn main() {
    println!("[server] starting on {PIPE_NAME}");

    let pipe_name = to_wide(shared::PIPE_NAME);

    loop {
        let pipe = unsafe {
            CreateNamedPipeW(
                pipe_name.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                4096,
                4096,
                0,
                std::ptr::null(),
            )
        };

        if pipe == INVALID_HANDLE_VALUE {
            let err = std::io::Error::last_os_error();
            eprintln!("[server] CreateNmaedPipeW failed: {err}");
            std::process::exit(1);
        }

        println!("[server] waiting for client..");

        let connected = unsafe { ConnectNamedPipe(pipe, std::ptr::null_mut()) };
        let last_err = std::io::Error::last_os_error();
        let ok =
            connected != 0 || last_err.raw_os_error() == Some(535 /* ERROR_PIPE_CONNECTED */);

        if !ok {
            eprintln!("[server] ConnectNamedPipe failed: {last_err}");
            unsafe { CloseHandle(pipe) };
            continue;
        }

        println!("[server] client connected");

        if let Err(e) = serve(pipe) {
            eprintln!("[server] serve error: {e}");
        }

        unsafe {
            DisconnectNamedPipe(pipe);
            CloseHandle(pipe);
        }

        println!("[server] client session ended, listening again…\n");
    }
}
