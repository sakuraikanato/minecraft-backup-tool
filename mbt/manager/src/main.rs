// use std::process::{ 
// 	ChildStdin, 
// 	ChildStdout, 
// 	ChildStderr, 
// 	Command, 
// 	Stdio 
// };

// 非同期用
use tokio::{
	io::{self, AsyncBufReadExt, AsyncWriteExt, BufReader}, 
	process::{
		ChildStdout
	}
};

use protocol::types::{ self, MmsError, Request, ResServer, Response, Server };

mod managers;
mod server_process;

use managers::Manager;


use std::{collections::HashMap};
use tokio_util::codec::{FramedRead, LinesCodec};
use futures_util::stream::StreamExt;
use std::sync::atomic::{AtomicI32};
use std::path::PathBuf;

use interprocess::local_socket::{
    tokio::{prelude::*, Stream},
    GenericNamespaced, GenericFilePath, ListenerOptions,
};

use crate::server_process::start_subprocess;



static CURRENT_NUM: AtomicI32 = AtomicI32::new(-1);


async fn read_line(stdout: ChildStdout) {
	let mut reader = FramedRead::new(stdout, LinesCodec::new());
	while let Some(line) = reader.next().await {
		println!("{:?}", line);
	}
}

async fn response(mut sender: &Stream, res: &Response) -> types::Result<()> {
	let json = match serde_json::to_string(res) {
		Ok(s) => s,
		Err(_e) => return Err(MmsError::Except)
	};
	println!("{json}");
	let message = format!("{json}\n");
	let _ = sender.write_all(message.as_bytes()).await;
	Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), tokio::io::Error> {
	let mut server_list = Manager {servers: HashMap::<i32, Server>::new()};

	let name = if GenericNamespaced::is_supported() {
        "mms.sock".to_ns_name::<GenericNamespaced>()?
    } else {
        "/tmp/mms.sock".to_fs_name::<GenericFilePath>()?
    };

	let listener = match ListenerOptions::new().name(name).create_tokio() {
		Err(e) if e.kind() == io::ErrorKind::AddrInUse => {
			eprintln!("他プロセスが使用中です");
			return Err(e.into());
		}
		x => x?
	};

	loop {
		let conn = match listener.accept().await {
			Ok(c) => c,
			Err(e) => {
				eprintln!("接続の確立に失敗しました: {e}");
				return Err(e.into());
			}
		};

		let mut buff = String::new();

		let mut recver = BufReader::new(&conn);
		let mut sender = &conn;

		let _ = recver.read_line(&mut buff).await;
		let request = match serde_json::from_str::<Request>(&buff) {
			Ok(j) => j,
			Err(e) => {
				let message = format!("リクエスト形式が不正です: {e}\n");
				let _ = sender.write_all(&message.as_bytes()).await;
				continue
			}
		};
		let _ = match request {
			Request::List {} => {
				let servers = server_list.list_res();
				let res = Response::Servers { data: servers };
				let _ = response(&mut sender, &res).await;
			}

			Request::Info { server_id } => { 
				let res_server: ResServer = match server_list.info(server_id) {
					Some(v) => ResServer::from(v),
					None => {
						let _ = response(sender, &Response::gen_error("NOT_FOUND", "サーバーが存在しません"));
						continue;
					}
				};
				let res = Response::ServerInfo { data: res_server };
				let _ = response(sender, &res);
			},

			Request::Create { name, description, path } => {
				let _ = match server_list.create(&name, &description, &path) {
					Ok(_) => {response(sender, &Response::NonItem)},
					Err(e) => {
						match e {
							MmsError::Found => {
								let _ = response(sender, 
									&Response::gen_error("ALREADY_EXISTS", "すでに存在するIDが指定されました。（内部ファイルが破損している可能性があります。）")
								);
								continue;
							},
							_ => {
								let _ = response(sender, 
									&Response::gen_error("INTERNAL_ERROR", "想定外のエラーが発生しました。")
								);
								continue;
							}
						};
					}
				};
			},
			Request::Update { server_id, name, description, path, config } => {
				let res = server_list.update(
					server_id, 
					types::ServerUpdate::<PathBuf> {
						name, 
						description, 
						path, 
						config,
						..Default::default()}
				);
				match res {
					Ok(_) => {
						let _ = response(sender, &Response::NonItem).await;
					},
					Err(e) => {
						match e {
							MmsError::NotFound => {
								let _ = response(sender, &Response::gen_error("NOT_FOUND", "存在しないIDが指定されました。")).await;
							},
							_ => {
								let _ = response(sender, &Response::gen_error("INTERNAL_ERROR", "想定外のエラーが発生しました。")).await;
							}
						};
					}
				};
				continue;
			},
			Request::Delete { server_id } => {
				match server_list.delete(server_id) {
					Ok(_) => {
						let _ = response(sender, &Response::NonItem ); 
					},
					Err(_) => {
						let _ = response(sender, &Response::gen_error("NOT_FOUND", "存在しないIDが指定されました。")).await;
					}
				};
			},
			Request::Start { server_id } => {
				let server = server_list.info(server_id).ok_or(MmsError::Except);
				match server {
					Ok(s) => {
						let stdio = start_subprocess(s);
						match stdio {
							Ok(io) => {
								let res = server_list.update(server_id, types::ServerUpdate::<PathBuf> { io: Some(io), ..Default::default()});
								if res.is_ok() {
									let _ = response(sender, &Response::NonItem).await;
								} else {
									let _ = response(sender, &Response::gen_error("INTERNAL_ERROR", "サーバーの起動に失敗しました。")).await;
									
								}
							},
							Err(_) => {
								let _ = response(sender, &Response::gen_error("INTERNAL_ERROR", "サーバーの起動に失敗しました。")).await;
							}
						}
					},
					Err(_) => {
						let _ = response(sender, &Response::gen_error("INTERNAL_ERROR", "サーバーの起動に失敗しました。")).await;
					}
				}
			}
			_ => {
				println!("不正、または未実装のコマンドです");
			}
		};


		println!("get message: {buff}");
	}
}
