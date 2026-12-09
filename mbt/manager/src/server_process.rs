use std::{path::PathBuf, process::Stdio};

use tokio::{
  process::{ Command },
};

use protocol::types::{self, Server, StdIo};

pub fn start_subprocess(server: Server) -> types::Result<StdIo> {
  let config = &server.config;
  let java_path = match &config.java_path {
      Some(v) => v,
      None => &PathBuf::from("java")
    };
	let mut child = Command::new(java_path)
    .arg(config.max_memory_mb.to_string())
    .arg(config.min_memory_mb.to_string())
		.args(&config.jvm_args)
    .arg("-jar")
    .arg(server.path)
    .args(&config.program_args)
		.stdin(Stdio::piped())
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.spawn();

  match child {
    Ok(c) => {
        if let (
          Some(stin), 
          Some(out), 
          Some(err)
        ) = (
          c.stdin,
          c.stdout,
          c.stderr
        ) {
          return Ok(StdIo { stdin: stin, stdout: out, stderr: err });
        } else {
          return Err(types::MmsError::Except)
        }
    },
    Err(_e) => return Err(types::MmsError::Except)
  }
}