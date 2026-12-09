use std::{path::PathBuf, process::Stdio};

use tokio::{
  process::{ Command },
};

use protocol::types::{Server, ServerConfig, StdIo};

pub fn start_subprocess(server: Server) -> Result<StdIo, std::io::Error> {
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
		.spawn()
		.expect("failed to execute process");

	let stdin = child.stdin.take().unwrap();
	let stdout = child.stdout.take().unwrap();
	let stderr = child.stderr.take().unwrap();
	let stdio: StdIo = StdIo {stdin, stdout, stderr};
	Ok(stdio)
}