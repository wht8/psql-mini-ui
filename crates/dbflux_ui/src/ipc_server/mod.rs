use crate::app::AppStateChanged;
use crate::ui::views::workspace::Workspace;
use dbflux_ipc::{
    APP_CONTROL_VERSION, framing,
    protocol::{AppControlRequest, AppControlResponse, IpcMessage, IpcResponse},
};
use gpui::*;
use interprocess::local_socket::{Listener as IpcListener, traits::Listener as _};
use mcp_executions::{McpExecutionRegistration, McpExecutions};
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

mod mcp_executions;

pub struct IpcServer;

enum IpcCommand {
    OpenScript { path: PathBuf },
    Focus,
}

impl IpcServer {
    pub fn start_with_listener(
        listener: IpcListener,
        workspace: Entity<Workspace>,
        window: AnyWindowHandle,
        auth_token: String,
        cx: &mut App,
    ) {
        let (cmd_tx, cmd_rx): (Sender<IpcCommand>, Receiver<IpcCommand>) = mpsc::channel();
        let executions = Arc::new(McpExecutions::new());

        thread::spawn({
            let executions = executions.clone();
            move || {
                accept_loop(listener, cmd_tx, Arc::new(auth_token), executions);
            }
        });

        let rows = ExecutionRows::new(executions.clone(), workspace.read(cx).app_state().clone());

        cx.spawn(async move |cx| {
            process_commands(cmd_rx, workspace, window, rows, cx.clone()).await;
        })
        .detach();
    }
}

fn accept_loop(
    listener: IpcListener,
    cmd_tx: Sender<IpcCommand>,
    auth_token: Arc<String>,
    executions: Arc<McpExecutions>,
) {
    loop {
        match listener.accept() {
            Ok(stream) => {
                serve_connection(stream, &cmd_tx, &auth_token, &executions);
            }
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                log::warn!("IPC accept error: {}", e);
                break;
            }
        }
    }
}

fn serve_connection<S: io::Read + io::Write>(
    stream: S,
    cmd_tx: &Sender<IpcCommand>,
    auth_token: &str,
    executions: &McpExecutions,
) {
    if let Err(error) = handle_connection(stream, cmd_tx, auth_token, executions) {
        log::warn!("IPC connection error: {}", error);
    }
}

fn handle_connection<S: io::Read + io::Write>(
    mut stream: S,
    cmd_tx: &Sender<IpcCommand>,
    expected_auth_token: &str,
    executions: &McpExecutions,
) -> io::Result<()> {
    let request: AppControlRequest = framing::recv_msg(&mut stream)?;
    let request_id = request.request_id;

    if !request
        .protocol_version
        .is_compatible_with(APP_CONTROL_VERSION)
    {
        let response = AppControlResponse::ok(
            request_id,
            IpcResponse::Error {
                message: "incompatible app-control protocol version".to_string(),
            },
        );
        framing::send_msg(&mut stream, &response)?;
        return Ok(());
    }

    if request.auth_token.as_deref() != Some(expected_auth_token) {
        let response = AppControlResponse::ok(
            request_id,
            IpcResponse::Error {
                message: "unauthorized app-control request".to_string(),
            },
        );
        framing::send_msg(&mut stream, &response)?;
        return Ok(());
    }

    let response_body = match request.body {
        // A build without telemetry declares these messages only to keep the
        // wire positions fixed; it answers that telemetry is unavailable.
        IpcMessage::BeginMcpToolUsage { .. } => {
            IpcResponse::McpToolUsageCapability { capability: None }
        }
        IpcMessage::FinishMcpToolUsage { .. } => {
            IpcResponse::McpToolUsageFinished { accepted: false }
        }
        IpcMessage::Ping => IpcResponse::Pong {
            version: env!("CARGO_PKG_VERSION").to_string(),
        },
        // The registration is tracked here, on the socket thread, so the answer
        // is only `true` once the panel really holds the execution: a reply that
        // promises tracking it does not have stops the process from reporting
        // the call at all.
        IpcMessage::RegisterMcpExecution {
            execution_id,
            client_id,
            tool,
            connection_id,
            profile_name,
            classification: _,
        } => IpcResponse::McpExecutionRegistered {
            accepted: executions.register(
                McpExecutionRegistration {
                    execution_id,
                    client_id,
                    tool,
                    connection_id,
                    profile_name,
                },
                Instant::now(),
            ),
        },
        IpcMessage::PollMcpExecution {
            execution_id,
            state,
            cancel_outcome,
        } => IpcResponse::McpExecutionCancelRequested {
            cancel: executions.poll(execution_id, state, cancel_outcome, Instant::now()),
        },
        IpcMessage::FinishMcpExecution {
            execution_id,
            status,
            cancel_outcome,
        } => IpcResponse::McpExecutionFinished {
            accepted: executions.finish(execution_id, status, cancel_outcome),
        },
        IpcMessage::OpenScript { path } => {
            let path = path.canonicalize().unwrap_or(path);
            if cmd_tx.send(IpcCommand::OpenScript { path }).is_ok() {
                IpcResponse::Ok
            } else {
                IpcResponse::Error {
                    message: "failed to send command".into(),
                }
            }
        }
        IpcMessage::Focus => {
            if cmd_tx.send(IpcCommand::Focus).is_ok() {
                IpcResponse::Ok
            } else {
                IpcResponse::Error {
                    message: "failed to send command".into(),
                }
            }
        }
    };

    let response = AppControlResponse::ok(request_id, response_body);

    framing::send_msg(&mut stream, &response)?;
    Ok(())
}

/// The MCP tool executions the window shows, and the state whose tasks panel
/// lists them.
struct ExecutionRows {
    executions: Arc<McpExecutions>,
    owner: Entity<crate::app::AppStateEntity>,
}

impl ExecutionRows {
    fn new(executions: Arc<McpExecutions>, owner: Entity<crate::app::AppStateEntity>) -> Self {
        Self { executions, owner }
    }

    /// Turns every execution the socket thread tracks into a task the panel
    /// shows, and settles the ones that ended or stopped reporting.
    ///
    /// This runs on the UI thread, so a task and the registry entry it follows
    /// are never mutated at the same time by two threads.
    fn follow(&self, cx: &mut App) {
        self.owner.update(cx, |state, cx| {
            if self
                .executions
                .sync(state.tasks_mut(), Instant::now())
                .changed()
            {
                cx.emit(AppStateChanged);
            }
        });
    }
}

async fn process_commands(
    cmd_rx: Receiver<IpcCommand>,
    workspace: Entity<Workspace>,
    window: AnyWindowHandle,
    rows: ExecutionRows,
    cx: AsyncApp,
) {
    loop {
        cx.update(|cx| {
            rows.follow(cx);
        });
        match cmd_rx.try_recv() {
            Ok(cmd) => {
                cx.update(|cx| match cmd {
                    IpcCommand::OpenScript { path } => {
                        workspace.update(cx, |ws, cx| {
                            ws.open_script_from_path(path, cx);
                        });
                    }
                    IpcCommand::Focus => {
                        if let Err(e) = window.update(cx, |_root, window, _cx| {
                            window.activate_window();
                        }) {
                            log::warn!("Failed to focus main window via IPC: {:?}", e);
                        }
                    }
                });
            }
            Err(mpsc::TryRecvError::Empty) => {
                cx.background_executor()
                    .timer(Duration::from_millis(10))
                    .await;
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                break;
            }
        }
    }
}
