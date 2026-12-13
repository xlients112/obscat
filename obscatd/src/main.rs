pub mod internal_proto {
    tonic::include_proto!("obscat");
}

pub mod build;
pub mod container;
pub mod deployment;
pub mod grpcutils;
pub mod runtime;
pub mod supervisor;
pub mod utils;
// pub mod mod;

use std::fs;
use std::os::fd::FromRawFd;
use std::path::Path;

use crate::build::build::image_build;
use crate::container::create::{container_create, container_delete};
use crate::deployment::deployment::{deploy, undeploy};
use crate::internal_proto::{
    BuildRequest, BuildResponse, CreateRequest, CreateResponse, DeleteRequest, DeleteResponse,
    DeployRequest, DeployResponse, KillRequest, KillResponse, ListRequest, ListResponse,
    RestartRequest, RestartResponse, RunRequest, RunResponse, SneakRequest, SneakResponse,
    StateRequest, StateResponse, StreamLogsRequest, StreamLogsResponse, UndeployRequest,
    UndeployResponse,
};
use crate::runtime::container_internal::{ContainerCli, run_worker_container};
use crate::runtime::db::update_container_state;
use crate::runtime::internal::container_exec;
use crate::runtime::logging::{init_global_capture, subscribe_logs};
use crate::runtime::{db, init, internal, network};
use crate::supervisor::reconciliation::init_reconcile;
use crate::supervisor::restart::restart;
use crate::utils::RUN_ROOT;
use clap::{Parser, Subcommand};
use internal_proto::container_service_server::{ContainerService, ContainerServiceServer};
use passfd::FdPassingExt;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixListener;
use tokio::sync::mpsc;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::{BroadcastStream, ReceiverStream, UnixListenerStream};
use tonic::Streaming;
use tonic::{Request, Response, Status, transport::Server};

type LogStream = std::pin::Pin<
    Box<dyn tokio_stream::Stream<Item = Result<StreamLogsResponse, Status>> + Send + 'static>,
>;

#[derive(Debug, Default)]
pub struct ObscatService {}

// worker
#[derive(Parser, Debug)]
struct AppCli {
    #[clap(subcommand)]
    command: Option<AppSubcommand>,
}
#[derive(Subcommand, Debug)]
enum AppSubcommand {
    #[clap(name = "__worker", hide = true)]
    Worker(ContainerCli),
}

#[tonic::async_trait]
impl ContainerService for ObscatService {
    type StreamLogsStream = LogStream;
    type SneakStream = ReceiverStream<Result<SneakResponse, Status>>;

    async fn stream_logs(
        &self,
        _request: Request<StreamLogsRequest>,
    ) -> Result<Response<Self::StreamLogsStream>, Status> {
        let rx = subscribe_logs();

        let stream = BroadcastStream::new(rx).filter_map(|res| match res {
            Ok(line) => Some(Ok(StreamLogsResponse { content: line })),
            Err(_) => None,
        });

        Ok(Response::new(Box::pin(stream)))
    }

    // deploy
    async fn deploy(
        &self,
        request: Request<DeployRequest>,
    ) -> Result<Response<DeployResponse>, Status> {
        let req = grpcutils::unpack(request);
        let package_path = req.package_path.clone();
        // let net = req.network.as_ref().cloned().unwrap_or_default();

        tokio::spawn(async move {
            if let Err(e) = deploy(&package_path).await {
                println!("failed to run runtime deploy task\nError: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(DeployResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // undeploy
    async fn undeploy(
        &self,
        request: Request<UndeployRequest>,
    ) -> Result<Response<UndeployResponse>, Status> {
        let req = grpcutils::unpack(request);
        let package_path = req.package_path.clone();

        tokio::spawn(async move {
            if let Err(e) = undeploy(&package_path).await {
                println!("failed to run runtime undeploy task\nError: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(UndeployResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // test create

    // create container
    async fn create(
        &self,
        request: Request<CreateRequest>,
    ) -> Result<Response<CreateResponse>, Status> {
        let req = grpcutils::unpack(request);
        let package_path = req.container_id.clone();

        tokio::spawn(async move {
            if let Err(e) = container_create(&package_path).await {
                println!("failed to run runtime create task\nError: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(CreateResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // delete
    async fn delete(
        &self,
        request: Request<DeleteRequest>,
    ) -> Result<Response<DeleteResponse>, Status> {
        let req = grpcutils::unpack(request);
        let package_path = req.container_id.clone();

        tokio::spawn(async move {
            if let Err(e) = container_delete(&package_path).await {
                eprintln!("Failed to run task delete container\nError: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(DeleteResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // build
    async fn build(
        &self,
        request: Request<BuildRequest>,
    ) -> Result<Response<BuildResponse>, Status> {
        let req = grpcutils::unpack(request);
        let cid = req.container_id.clone();
        let image_name = req.image_name.clone();
        let image_tag = req.image_tag.clone();

        tokio::spawn(async move {
            if let Err(e) = image_build(&cid, image_name, image_tag).await {
                eprintln!("Failed to run task image build\nError: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(BuildResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // restart
    async fn restart(
        &self,
        request: Request<RestartRequest>,
    ) -> Result<Response<RestartResponse>, Status> {
        let req = grpcutils::unpack(request);
        let container_id = req.container_id.clone();

        tokio::spawn(async move {
            if let Err(e) = restart(&container_id).await {
                eprintln!("Failed to run task restart container\nError: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(RestartResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // run container
    async fn run(&self, request: Request<RunRequest>) -> Result<Response<RunResponse>, Status> {
        let req = grpcutils::unpack(request);
        let cid = req.container_id.clone();
        // tokio spawn run
        tokio::spawn(async move {
            if let Err(e) = internal::container_start(&cid).await {
                eprintln!("Gagal menjalankan task kontainer: {}", e);
                return;
            }

            if let Err(e) = update_container_state(&cid, "running") {
                eprintln!("Failed to save state, Error: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(RunResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // Kill container
    async fn kill(&self, request: Request<KillRequest>) -> Result<Response<KillResponse>, Status> {
        let req = grpcutils::unpack(request);
        let cid = req.container_id.clone();
        let sig = req.signal.clone();

        tokio::spawn(async move {
            if let Err(e) = internal::runtime_kill(&cid, &sig).await {
                eprintln!("Failed to kill container\nError: {}", e);
                return;
            }

            if let Err(e) = update_container_state(&cid, "stopped") {
                eprintln!("Failed to save state, Error: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(KillResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    // sneak exec container
    async fn sneak(
        &self,
        request: Request<Streaming<SneakRequest>>,
    ) -> Result<Response<Self::SneakStream>, Status> {
        let mut in_stream = request.into_inner();

        let first_msg = in_stream
            .message()
            .await?
            .ok_or_else(|| Status::invalid_argument("Missing container_id"))?;
        let cid = first_msg.container_id;

        let socket_path = format!("{}/console_{}.sock", RUN_ROOT, cid);
        let _ = std::fs::remove_file(&socket_path);

        let std_listener = UnixListener::bind(&socket_path)
            .map_err(|e| Status::internal(format!("Failed to bind console socket: {}", e)))?;

        let cid_clone = cid.clone();
        let sock_clone = socket_path.clone();
        std::thread::spawn(move || {
            if let Err(e) = container_exec(&cid_clone, &sock_clone) {
                eprintln!("libcontainer exec error: {}", e);
            }
        });

        let (tokio_stream, _) = std_listener
            .accept()
            .await
            .map_err(|e| Status::internal(e.to_string()))?;
        let std_stream = tokio_stream
            .into_std()
            .map_err(|e| Status::internal(e.to_string()))?;
        std_stream
            .set_nonblocking(false)
            .map_err(|e| Status::internal(e.to_string()))?;
        let pty_fd = std_stream
            .recv_fd()
            .map_err(|e| Status::internal(e.to_string()))?;

        let _ = std::fs::remove_file(&socket_path);

        let pty_write_fd = unsafe { libc::dup(pty_fd) };
        if pty_write_fd < 0 {
            return Err(Status::internal("Failed to dup PTY fd"));
        }

        let mut pty_reader = unsafe { File::from_raw_fd(pty_fd) };
        let mut pty_writer = unsafe { File::from_raw_fd(pty_write_fd) };

        let (tx, rx) = mpsc::channel(128);

        tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            while let Ok(n) = pty_reader.read(&mut buf).await {
                if n == 0 {
                    break;
                }
                if tx
                    .send(Ok(SneakResponse {
                        sucess: true,
                        message: String::new(),
                        stdout_data: buf[..n].to_vec(),
                    }))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });

        tokio::spawn(async move {
            while let Ok(Some(msg)) = in_stream.message().await {
                if !msg.stdin_data.is_empty() {
                    if pty_writer.write_all(&msg.stdin_data).await.is_err() {
                        break;
                    }
                    let _ = pty_writer.flush().await;
                }
            }
        });


        Ok(Response::new(ReceiverStream::new(rx)))
    }

    // state container
    async fn state(
        &self,
        request: Request<StateRequest>,
    ) -> Result<Response<StateResponse>, Status> {
        let req = grpcutils::unpack(request);
        let cid = req.container_id.clone();
        // tokio spawn state
        tokio::spawn(async move {
            if let Err(e) = internal::state(&cid).await {
                eprintln!("Failed to run state task\n Error: {}", e);
            }
        })
        .await
        .unwrap_or_default();

        grpcutils::pack(StateResponse {
            sucess: true,
            message: "OK".to_string(),
        })
    }

    async fn list(&self, _request: Request<ListRequest>) -> Result<Response<ListResponse>, Status> {
        let table = match internal::runtime_list().await {
            Ok(output) => output,
            Err(e) => {
                eprintln!("Failed to run task list, Error: {}", e);
                String::new()
            }
        };
        grpcutils::pack(ListResponse { table })
    }
}

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let cli = AppCli::parse();

    // calling singgle thread worker
    if let Some(AppSubcommand::Worker(worker_cli)) = cli.command {
        return run_worker_container(worker_cli);
    }

    // return tokio multi thread
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(tokio_main())
}

async fn tokio_main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {


    // init runtime mounts
    if let Err(e) = init::ensure_runtime_mounts().await {
        eprintln!(
            "Failed to init cgroups and runtime network mounts\nError: {}",
            e
        );
        return Err(e);
    }

    // debug capture
    let _ = init_global_capture();
    // init network
    if let Err(e) = network::init_global_bridge().await {
        eprintln!("Failed to init network global\nError: {}", e);
        return Err(e);
    }

    // init global system
    if let Err(e) = init::init_system().await {
        eprintln!("Failed to init global system\nError: {}", e);
        return Err(e);
    }

    // init database
    db::con::init_db("/var/lib/obscatd/state.db")
        .await
        .expect("Failed to initialized database SQLite");

    if let Err(e) = init_reconcile().await {
        eprintln!("Failed to init reconciliation container, Error: {}", e)
    }

    // grpc server
    let socket_path = "/run/obscatd.sock";
    if Path::new(socket_path).exists() {
        fs::remove_file(socket_path)?;
    };

    let uds = UnixListener::bind(socket_path)?;
    let uds_stream = UnixListenerStream::new(uds);

    let obscat_service = ObscatService::default();

    Server::builder()
        .add_service(ContainerServiceServer::new(obscat_service))
        .serve_with_incoming(uds_stream)
        .await?;
    println!("obscatd daemon server has been started at {}", socket_path);

    Ok(())
}
