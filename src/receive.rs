//! `lanbeam receive`: a tiny drag-and-drop upload server.
//!
//! Serves a dark, mobile-friendly web page to the LAN. A visitor drops files
//! onto the page; the browser streams each one to `/upload/<name>` and shows
//! the progress. Files land in the configured directory.

use std::fs;
use std::io::{BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::thread;

use colored::Colorize;

use crate::error::{Error, Result};

const PAGE: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>lanbeam — drop &amp; receive</title>
<style>
  :root { color-scheme: dark; }
  * { box-sizing: border-box; }
  body {
    margin: 0; min-height: 100vh;
    display: grid; place-items: center;
    background: radial-gradient(1200px 800px at 50% -10%, #1b2a41 0%, #0b1220 55%, #070b13 100%);
    font: 15px/1.5 system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;
    color: #e6edf7;
  }
  main { width: min(92vw, 520px); padding: 28px; }
  header { margin-bottom: 22px; }
  header h1 { margin: 0 0 4px; font-size: 24px; letter-spacing: .3px; }
  header p { margin: 0; color: #93a7c4; }
  .drop {
    border: 2px dashed #3b5170;
    border-radius: 16px;
    background: rgba(255,255,255,.035);
    padding: 46px 20px;
    text-align: center;
    cursor: pointer;
    transition: border-color .15s, background .15s;
  }
  .drop.dragover { border-color: #5ec2ff; background: rgba(94,194,255,.08); }
  .drop svg { width: 46px; height: 46px; stroke: #5ec2ff; margin-bottom: 14px; }
  .drop strong { display: block; font-size: 16px; margin-bottom: 4px; }
  .drop span { color: #93a7c4; font-size: 13px; }
  #status { margin-top: 16px; min-height: 22px; font-size: 13px; color: #b9c9e0; }
  #status.ok { color: #6fdc8c; }
  #status.err { color: #ff8f8f; }
  #progress { margin-top: 12px; height: 8px; border-radius: 99px; background: #1c2940; overflow: hidden; }
  #progress > i { display: block; height: 100%; width: 0; background: linear-gradient(90deg,#5ec2ff,#6fdc8c); transition: width .15s; }
</style>
</head>
<body>
<main>
  <header>
    <h1>lanbeam ✦</h1>
    <p>Drop files here — they are sent straight over your LAN.</p>
  </header>
  <div class="drop" id="drop">
    <svg viewBox="0 0 24 24" fill="none" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
      <path d="M12 16V4M6 9l-2 2a4 4 0 0 0 6 6"/><path d="M18 9l2 2a4 4 0 0 1-6 6"/><path d="M4 18v2a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-2"/>
    </svg>
    <strong>Drop files anywhere</strong>
    <span>or click to browse · multiple files allowed</span>
  </div>
  <input id="file" type="file" multiple hidden>
  <div id="status"></div>
  <div id="progress"><i></i></div>
</main>
<script>
  const drop = document.getElementById('drop');
  const input = document.getElementById('file');
  const status = document.getElementById('status');
  const bar = document.querySelector('#progress i');

  function upload(file) {
    const xhr = new XMLHttpRequest();
    xhr.open('POST', '/upload/' + encodeURIComponent(file.name));
    xhr.upload.onprogress = e => {
      if (e.lengthComputable) bar.style.width = (e.loaded / e.total * 100) + '%';
    };
    xhr.onload = () => {
      bar.style.width = '100%';
      status.className = 'ok';
      status.textContent = '✓ ' + file.name + ' received' + (xhr.status === 200 ? '' : ' (HTTP ' + xhr.status + ')');
      setTimeout(() => bar.style.width = '0%', 600);
    };
    xhr.onerror = () => {
      status.className = 'err';
      status.textContent = '✗ failed to upload ' + file.name;
    };
    xhr.send(file);
  }

  drop.onclick = () => input.click();
  input.onchange = () => [...input.files].forEach(upload);
  drop.ondragover = e => { e.preventDefault(); drop.classList.add('dragover'); };
  drop.ondragleave = () => drop.classList.remove('dragover');
  drop.ondrop = e => {
    e.preventDefault();
    drop.classList.remove('dragover');
    [...e.dataTransfer.files].forEach(upload);
  };
</script>
</body>
</html>
"#;

/// Run the receive server until `--timeout` expires (or forever if omitted).
pub fn run(out_dir: &Path, timeout_secs: u64) -> Result<()> {
    fs::create_dir_all(out_dir)?;

    let listener = TcpListener::bind("0.0.0.0:0")
        .map_err(|e| Error::msg(format!("cannot bind listener: {e}")))?;
    let port = listener.local_addr()?.port();
    let url = match crate::client::local_ipv4() {
        Some(ip) => format!("http://{ip}:{port}"),
        None => format!("http://localhost:{port}"),
    };

    println!(
        "{} {}",
        "lanbeam".bright_green().bold(),
        format!("v{}", env!("CARGO_PKG_VERSION")).dimmed()
    );
    println!(
        "{} {}",
        "saving uploads to:".bold(),
        out_dir.display().to_string().cyan()
    );
    println!("{} {}", "open this in a browser:".bold(), url);

    let out_dir = out_dir.to_path_buf();
    let deadline = if timeout_secs == 0 {
        None
    } else {
        Some(std::time::Instant::now() + std::time::Duration::from_secs(timeout_secs))
    };

    for incoming in listener.incoming() {
        if let Some(deadline) = deadline {
            if std::time::Instant::now() >= deadline {
                break;
            }
        }
        let stream = match incoming {
            Ok(s) => s,
            Err(_) => continue,
        };
        let out_dir = out_dir.clone();
        thread::spawn(move || handle_connection(stream, &out_dir));
    }
    Ok(())
}

fn handle_connection(mut stream: TcpStream, out_dir: &Path) {
    let result = serve_connection(&mut stream, out_dir);
    match result {
        Ok(_) => {}
        Err(err) => eprintln!("{} request failed: {err}", "!".yellow()),
    }
}

fn serve_connection(stream: &mut TcpStream, out_dir: &Path) -> Result<()> {
    let mut reader = std::io::BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line)? == 0 {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/").to_string();

    // Read headers.
    let mut content_length = 0usize;
    let mut is_upload = false;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        let lower = trimmed.to_ascii_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            content_length = v.trim().parse().unwrap_or(0);
        }
    }

    if method == "GET" && target == "/" {
        stream.write_all(&format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            PAGE.len(),
            PAGE
        ).into_bytes())?;
        return Ok(());
    }

    if method == "POST" && target.starts_with("/upload/") {
        is_upload = true;
    }

    if !is_upload {
        stream.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        )?;
        return Ok(());
    }

    let name = target
        .strip_prefix("/upload/")
        .unwrap_or("")
        .replace('%', "");
    let safe_name = sanitize(name);

    let mut file = fs::File::create(out_dir.join(&safe_name))
        .map_err(|e| Error::msg(format!("cannot create {}: {e}", safe_name)))?;
    let mut remaining = content_length;
    let mut buffer = vec![0u8; 64 * 1024];
    while remaining > 0 {
        let to_read = remaining.min(buffer.len());
        let read = reader.read(&mut buffer[..to_read])?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        remaining -= read;
    }
    file.flush()?;

    stream.write_all(b"HTTP/1.1 201 Created\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")?;
    println!(
        "{} received {} ({} bytes)",
        "✓".bright_green(),
        safe_name.cyan(),
        content_length
    );
    Ok(())
}

/// Strip path separators and control chars from a filename.
fn sanitize(name: String) -> String {
    name.chars()
        .map(|c| {
            if c == '/' || c == '\\' || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_removes_paths() {
        assert_eq!(
            sanitize("../evil/../../etc/passwd".to_string()),
            ".._evil_.._.._etc_passwd"
        );
        assert_eq!(sanitize("plain file.txt".to_string()), "plain file.txt");
    }

    #[test]
    fn page_contains_key_elements() {
        assert!(PAGE.contains("drop"));
        assert!(PAGE.contains("/upload/"));
    }
}
