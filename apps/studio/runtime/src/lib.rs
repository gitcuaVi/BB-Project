//! Native Studio composition of the local Engine, SQLite, and loopback API.

pub mod browser_source;
mod cloud_http;
pub mod device_activation;
mod mode;
pub mod obs_link;
pub mod pack_selection;
pub mod package_cache;
pub mod package_download;
pub mod package_verification;
pub mod platform_readiness;
pub mod preflight;
pub mod public_settings;
mod question_images;
pub mod redaction;
pub mod round_control;
pub mod secret;
pub mod simulator_session;
/// Health of the platform sources, as the state stream reports it.
pub mod sources {
    pub use live_quiz_local_api::sync::ConnectorStatus;
}
pub mod support_bundle;
mod voice_provider;
pub mod youtube_connection;
pub mod youtube_live;

use live_quiz_game_engine::SessionEngine;
use live_quiz_local_api::auth::{LocalAuth, LocalAuthError, LocalSessionToken};
use live_quiz_local_api::commands::{
    CommandApi, CommandRuntime, CommandRuntimeConfig, EventIngressApi, NativeEventIngress,
    NativeRoundControl, NativeSessionControl, RuntimeClock, StoreFailure, SystemClock,
};
use live_quiz_local_api::sync::{
    ConnectorStatus, OverlayConnectionGeneration, OverlayConnectionMonitor, StateStream,
    StateSyncApi,
};
use live_quiz_local_api::voice::OverlayClientId;
use live_quiz_local_api::{
    BootstrapConfig, BoundServer, OverlayAssets, Readiness, RuntimeServices,
};
use live_quiz_persistence_sqlite::{LocalDatabase, PersistenceError};
pub use mode::StudioMode;
use preflight::PreflightReport;
use std::error::Error;
use std::fmt;
use std::fs::OpenOptions;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::oneshot;
use tokio::task::{JoinHandle, spawn_blocking};
pub use voice_provider::VoiceSelection;

#[derive(Debug)]
pub struct RuntimeConfig {
    pub data_dir: PathBuf,
    pub overlay_dist: PathBuf,
    pub preferred_port: Option<u16>,
    pub voice: VoiceSelection,
}

#[derive(Debug)]
pub enum RuntimeError {
    AlreadyRunning,
    Operation {
        name: &'static str,
        source: Box<dyn Error + Send + Sync>,
    },
    Cleanup {
        primary: Box<RuntimeError>,
        cleanup: Box<RuntimeError>,
    },
    StoppedBeforeBinding,
}

impl fmt::Display for RuntimeError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyRunning => {
                out.write_str("the Studio runtime already owns this data directory")
            }
            Self::Operation { name, source } => write!(out, "{name}: {source}"),
            Self::Cleanup { primary, cleanup } => {
                write!(out, "{primary}; cleanup failed: {cleanup}")
            }
            Self::StoppedBeforeBinding => {
                out.write_str("the Studio runtime stopped before binding")
            }
        }
    }
}

impl Error for RuntimeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Operation { source, .. } => Some(source.as_ref()),
            Self::Cleanup { primary, .. } => Some(primary.as_ref()),
            Self::AlreadyRunning | Self::StoppedBeforeBinding => None,
        }
    }
}

#[derive(Debug)]
pub struct StudioRuntime {
    address: SocketAddr,
    database_path: PathBuf,
    preflight: PreflightReport,
    platforms: platform_readiness::PlatformReadiness,
    readiness: Readiness,
    auth: LocalAuth,
    control_token: LocalSessionToken,
    obs_browser_source: Option<browser_source::BrowserSourceUrl>,
    overlay_preview: Option<browser_source::BrowserSourceUrl>,
    obs_browser_monitor: OverlayConnectionMonitor,
    obs_playback_confirmation: Option<OverlayConnectionGeneration>,
    simulator_control: Option<NativeSessionControl>,
    youtube_live: Option<youtube_live::LiveParts>,
    round_control: NativeRoundControl,
    voice_announcing: tokio::sync::watch::Receiver<bool>,
    state_stream: StateStream,
    simulator_round_slot: std::sync::Arc<tokio::sync::Semaphore>,
    // Dropping the sender also requests shutdown if the native app drops the handle.
    stop: oneshot::Sender<()>,
    serving: JoinHandle<Result<(), RuntimeError>>,
}

impl StudioRuntime {
    pub async fn start(config: RuntimeConfig) -> Result<Self, RuntimeError> {
        Self::start_in_mode(config, StudioMode::Live).await
    }

    /// Simulator uses its own SQLite, logs and discovery beneath the supplied profile root.
    pub async fn start_in_mode(
        mut config: RuntimeConfig,
        mode: StudioMode,
    ) -> Result<Self, RuntimeError> {
        config.data_dir = mode.data_dir(&config.data_dir);
        let (auth, control_token) = LocalAuth::generate().map_err(at("generate local grants"))?;
        let (stop, stopped) = oneshot::channel();
        let (started, address) = oneshot::channel();
        let database_path = config.data_dir.join("local.sqlite");
        let readiness = Readiness::default();
        let obs_browser_monitor = browser_source::monitor()?;
        let serving = tokio::spawn(serve_runtime(
            config,
            RuntimeNetwork {
                auth: auth.clone(),
                readiness: readiness.clone(),
                obs_browser_monitor: obs_browser_monitor.clone(),
                mode,
            },
            started,
            stopped,
        ));
        match address.await {
            Ok(RuntimeStarted {
                address,
                preflight,
                simulator_control,
                youtube_live,
                round_control,
                voice_announcing,
                state_stream,
            }) => Ok(Self {
                address,
                database_path,
                preflight,
                platforms: platform_readiness::PlatformReadiness::default(),
                readiness,
                auth,
                control_token,
                obs_browser_source: None,
                overlay_preview: None,
                obs_browser_monitor,
                obs_playback_confirmation: None,
                simulator_control,
                youtube_live,
                round_control,
                voice_announcing,
                state_stream,
                simulator_round_slot: std::sync::Arc::new(tokio::sync::Semaphore::new(1)),
                stop,
                serving,
            }),
            Err(_) => {
                serving.await.map_err(at("join Studio runtime"))??;
                Err(RuntimeError::StoppedBeforeBinding)
            }
        }
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// `true` while a round result is being announced (voice preparing or playing).
    pub fn voice_announcing(&self) -> tokio::sync::watch::Receiver<bool> {
        self.voice_announcing.clone()
    }

    /// Health of each platform source that has reported, as the Overlay sees it. Empty until a
    /// source starts reading.
    pub fn sources(&self) -> Vec<ConnectorStatus> {
        self.state_stream.connectors()
    }

    /// Directory that holds this profile's database and small state files.
    pub fn data_dir(&self) -> Option<&std::path::Path> {
        self.database_path.parent()
    }

    /// Current checks from the Studio onboarding flow.
    pub fn preflight(&self) -> PreflightReport {
        let mut report = self.preflight;
        if self.obs_playback_confirmation.is_some()
            && report.obs_playback != preflight::CheckStatus::Blocker
        {
            report.obs_playback = match self.browser_source_status() {
                browser_source::BrowserSourceStatus::PlaybackConfirmed => {
                    preflight::CheckStatus::Passed
                }
                _ => preflight::CheckStatus::Warning,
            };
        }
        report
    }

    /// Publish a report from trusted native onboarding and update admission for new sessions.
    pub fn update_preflight(&mut self, report: PreflightReport) {
        self.preflight = report;
        self.readiness.set_ready(report.can_start());
    }

    pub fn control_token(&self) -> &LocalSessionToken {
        &self.control_token
    }

    pub fn issue_overlay(
        &self,
        client: OverlayClientId,
    ) -> Result<LocalSessionToken, LocalAuthError> {
        self.auth.issue_overlay(client)
    }

    pub async fn shutdown(self) -> Result<(), RuntimeError> {
        drop(self.stop);
        self.serving.await.map_err(at("join Studio runtime"))?
    }
}

struct RuntimeNetwork {
    auth: LocalAuth,
    readiness: Readiness,
    obs_browser_monitor: OverlayConnectionMonitor,
    mode: StudioMode,
}

struct RuntimeStarted {
    address: SocketAddr,
    preflight: PreflightReport,
    simulator_control: Option<NativeSessionControl>,
    youtube_live: Option<youtube_live::LiveParts>,
    round_control: NativeRoundControl,
    voice_announcing: tokio::sync::watch::Receiver<bool>,
    state_stream: StateStream,
}

async fn serve_runtime(
    config: RuntimeConfig,
    network: RuntimeNetwork,
    started: oneshot::Sender<RuntimeStarted>,
    stopped: oneshot::Receiver<()>,
) -> Result<(), RuntimeError> {
    let RuntimeNetwork {
        auth,
        readiness,
        obs_browser_monitor,
        mode,
    } = network;
    let RuntimeConfig {
        data_dir,
        overlay_dist,
        preferred_port,
        voice: voice_selection,
    } = config;
    let discovery = data_dir.join("local-api.lock");
    let database_path = data_dir.join("local.sqlite");
    let (_lease, overlay, worker, has_selected_pack, voice_availability) =
        spawn_blocking(move || {
            std::fs::create_dir_all(&data_dir).map_err(at("create Studio data directory"))?;
            let lease = OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(data_dir.join("runtime.guard"))
                .map_err(at("open Studio runtime lease"))?;
            if let Err(error) = fs2::FileExt::try_lock_exclusive(&lease) {
                if error.raw_os_error() == fs2::lock_contended_error().raw_os_error() {
                    return Err(RuntimeError::AlreadyRunning);
                }
                return Err(at("lock Studio runtime lease")(error));
            }
            let overlay = OverlayAssets::load(&overlay_dist).map_err(at("load Overlay bundle"))?;
            let store = LocalDatabase::open(data_dir.join("local.sqlite"))
                .map_err(at("open local database"))?;
            let has_selected_pack = store
                .selected_pack()
                .map_err(at("read selected package"))?
                .is_some();
            let (engine, _recovery) =
                SessionEngine::restore(store).map_err(at("restore local Engine"))?;
            let clock = Arc::new(SystemClock::default());
            let fallback_clock = clock.clone();
            let voice = voice_provider::compose(
                &voice_selection,
                Arc::new(move || fallback_clock.monotonic_ms()),
            );
            let worker = CommandRuntime::spawn_with_voice(
                engine,
                classify_store,
                clock,
                CommandRuntimeConfig::standard().map_err(at("configure local Engine"))?,
                Arc::new(voice.synthesizer),
            )
            .map_err(at("start local Engine worker"))?;
            Ok((
                lease,
                overlay,
                worker,
                has_selected_pack,
                voice.availability,
            ))
        })
        .await
        .map_err(at("join Studio startup"))??;

    let preflight = PreflightReport::evaluate(
        mode.is_simulator(),
        has_selected_pack,
        voice_availability,
        false,
    );
    readiness.set_ready(preflight.can_start());
    let events = mode
        .is_simulator()
        .then(|| EventIngressApi::simulator_only(auth.clone(), worker.handle()));
    let simulator_control = mode
        .is_simulator()
        .then(|| NativeSessionControl::new(worker.handle(), readiness.clone()));
    let youtube_live = (!mode.is_simulator()).then(|| youtube_live::LiveParts {
        control: NativeSessionControl::new(worker.handle(), readiness.clone()),
        ingress: NativeEventIngress::new(
            worker.handle(),
            live_quiz_domain::Platform::Youtube,
            live_quiz_connector_youtube::youtube_capabilities(),
        ),
        database_path: database_path.clone(),
        state: worker.state_stream(),
    });
    let round_control = NativeRoundControl::new(worker.handle());
    let services = RuntimeServices {
        commands: Some(
            CommandApi::new(auth.clone(), worker.handle()).with_start_readiness(readiness),
        ),
        state: Some(
            StateSyncApi::new(auth.clone(), worker.state_stream())
                .with_overlay_monitor(obs_browser_monitor),
        ),
        voice: worker.voice_playback(auth),
        events,
        question_images: Some(Arc::new(question_images::SessionImages { database_path })),
    };
    let serving = match BoundServer::bind(BootstrapConfig {
        lock_path: discovery,
        preferred_port,
        overlay,
        services,
    })
    .await
    {
        Ok(server) => {
            // A cancelled start drops the other channels, so this still takes the shutdown path.
            let _ = started.send(RuntimeStarted {
                address: server.address(),
                preflight,
                simulator_control,
                youtube_live,
                round_control,
                voice_announcing: worker.state_stream().announcing(),
                state_stream: worker.state_stream(),
            });
            server
                .serve(async {
                    let _ = stopped.await;
                })
                .await
                .map_err(at("serve Local API"))
        }
        Err(error) => Err(at("bind Local API")(error)),
    };
    let checkpoint = spawn_blocking(move || {
        let mut engine = worker.shutdown().map_err(at("stop local Engine worker"))?;
        if engine
            .session_view()
            .is_some_and(|session| !session.state.is_terminal())
        {
            engine
                .checkpoint_runtime()
                .map_err(at("checkpoint local Engine"))?;
        }
        Ok(())
    })
    .await
    .map_err(at("join Studio shutdown"))
    .and_then(|result| result);
    match (serving, checkpoint) {
        (Err(primary), Err(cleanup)) => Err(RuntimeError::Cleanup {
            primary: Box::new(primary),
            cleanup: Box::new(cleanup),
        }),
        (Err(error), _) | (_, Err(error)) => Err(error),
        (Ok(()), Ok(())) => Ok(()),
    }
}

fn at<E: Error + Send + Sync + 'static>(name: &'static str) -> impl FnOnce(E) -> RuntimeError {
    move |source| RuntimeError::Operation {
        name,
        source: Box::new(source),
    }
}

fn classify_store(error: &PersistenceError) -> StoreFailure {
    match error {
        PersistenceError::GamePackUnavailable => StoreFailure::ContentUnavailable,
        PersistenceError::SessionInUse => StoreFailure::SessionInUse,
        _ => StoreFailure::Other,
    }
}
