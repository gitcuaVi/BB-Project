//! 15.03a GPU load during the OBS soak, split between OBS and every other program.
use super::{
    TestResult,
    portable::{browser_processes, running_processes},
};
use serde::Deserialize;
use std::{collections::HashMap, fmt, thread, time::Duration};
use sysinfo::Pid;
use tokio::{sync::mpsc, time::timeout};
use wmi::WMIConnection;

const BYTES_PER_MB: f64 = 1_048_576.0;
/// Skipped frames come in bursts of a few seconds, so one reading per probe would miss them.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
/// The first WMI query after a while takes several seconds.
const SAMPLE_TIMEOUT: Duration = Duration::from_secs(20);

/// GPU time that one process has used on one engine since it started using it.
#[derive(Clone, Deserialize)]
#[serde(rename = "Win32_PerfRawData_GPUPerformanceCounters_GPUEngine")]
struct EngineCounter {
    /// `pid_<process id>_<adapter and engine>`
    #[serde(rename = "Name")]
    name: String,
    /// In units of 100 ns, like the timestamp.
    #[serde(rename = "RunningTime")]
    running_time: u64,
    #[serde(rename = "Timestamp_Sys100NS")]
    timestamp: u64,
}

#[derive(Deserialize)]
#[serde(rename = "Win32_PerfRawData_GPUPerformanceCounters_GPUAdapterMemory")]
struct AdapterMemory {
    #[serde(rename = "DedicatedUsage")]
    dedicated_usage: u64,
}

/// Load of one engine by process, in percent.
type EngineLoad = HashMap<u32, f64>;

#[derive(Clone, Debug, PartialEq)]
struct GpuSample {
    /// Load of the busiest engine, which is also what Task Manager shows.
    total: f64,
    /// The part of `total` that belongs to OBS and its browser processes.
    obs: f64,
    /// The program besides OBS with the largest part of `total`.
    other: Option<(String, f64)>,
    memory: u64,
}

/// Samples the GPU on its own thread until it is dropped.
pub(super) struct GpuMonitor {
    samples: mpsc::UnboundedReceiver<Result<GpuSample, String>>,
}

impl GpuMonitor {
    pub(super) fn start(obs_process_id: u32) -> std::io::Result<Self> {
        let (sender, samples) = mpsc::unbounded_channel();
        thread::Builder::new()
            .name("gpu-monitor".into())
            .spawn(move || {
                while !sender.is_closed() {
                    // A failed query must not end a run of several hours: report it, reconnect.
                    if let Err(error) = send_samples(obs_process_id, &sender)
                        && sender.send(Err(error.to_string())).is_err()
                    {
                        return;
                    }
                    thread::sleep(SAMPLE_INTERVAL);
                }
            })?;
        Ok(Self { samples })
    }

    /// Everything measured since the last call. Fails when there was no usable sample.
    pub(super) async fn usage(&mut self) -> TestResult<GpuUsage> {
        let mut last_error = String::from("no sample arrived");
        let first = timeout(SAMPLE_TIMEOUT, async {
            while let Some(sample) = self.samples.recv().await {
                match sample {
                    Ok(sample) => return Some(sample),
                    Err(error) => {
                        eprintln!("A GPU sample failed: {error}");
                        last_error = error;
                    }
                }
            }
            None
        })
        .await
        .ok()
        .flatten()
        .ok_or_else(|| format!("Could not read the GPU load: {last_error}"))?;
        let mut samples = vec![first];
        while let Ok(sample) = self.samples.try_recv() {
            match sample {
                Ok(sample) => samples.push(sample),
                Err(error) => eprintln!("A GPU sample failed: {error}"),
            }
        }
        GpuUsage::summarize(&samples).ok_or_else(|| "No GPU samples".into())
    }
}

/// Returns without an error once nobody listens any more.
fn send_samples(
    obs_process_id: u32,
    sender: &mpsc::UnboundedSender<Result<GpuSample, String>>,
) -> TestResult {
    let connection = WMIConnection::new()?;
    let mut previous: Vec<EngineCounter> = connection.query()?;
    loop {
        thread::sleep(SAMPLE_INTERVAL);
        let current: Vec<EngineCounter> = connection.query()?;
        let adapters: Vec<AdapterMemory> = connection.query()?;
        let running = running_processes();
        let obs_ids: Vec<u32> = browser_processes(&running, obs_process_id)
            .map(|process| process.pid().as_u32())
            .chain([obs_process_id])
            .collect();
        let engine = busiest_engine(&previous, &current)?;
        let sample = GpuSample {
            total: engine.values().sum(),
            obs: obs_ids.iter().filter_map(|id| engine.get(id)).sum(),
            other: largest_other(&engine, &obs_ids).map(|(id, load)| {
                let name = running.process(Pid::from_u32(id)).map_or_else(
                    || "unknown".into(),
                    |process| process.name().to_string_lossy().into_owned(),
                );
                (name, load)
            }),
            memory: adapters
                .iter()
                .map(|adapter| adapter.dedicated_usage)
                .max()
                .ok_or("Windows reports no GPU memory")?,
        };
        if sender.send(Ok(sample)).is_err() {
            return Ok(());
        }
        previous = current;
    }
}

/// Compares two readings. A process that appears in only one of them is left out, because its
/// counter covers an unknown part of the time in between.
fn busiest_engine(previous: &[EngineCounter], current: &[EngineCounter]) -> TestResult<EngineLoad> {
    let previous: HashMap<&str, &EngineCounter> = previous
        .iter()
        .map(|counter| (counter.name.as_str(), counter))
        .collect();
    let mut engines: HashMap<&str, EngineLoad> = HashMap::new();
    for counter in current {
        let Some(before) = previous.get(counter.name.as_str()) else {
            continue;
        };
        let (process_id, engine) = split_name(&counter.name)
            .ok_or_else(|| format!("Unexpected GPU counter name {}", counter.name))?;
        let elapsed = counter.timestamp.saturating_sub(before.timestamp);
        if elapsed == 0 {
            return Err("The GPU counters did not advance".into());
        }
        let used = counter.running_time.saturating_sub(before.running_time);
        engines
            .entry(engine)
            .or_default()
            .insert(process_id, 100.0 * used as f64 / elapsed as f64);
    }
    engines
        .into_values()
        .max_by(|left, right| {
            let load = |engine: &EngineLoad| engine.values().sum::<f64>();
            load(left).total_cmp(&load(right))
        })
        .ok_or_else(|| "Windows reports no GPU engines".into())
}

fn split_name(name: &str) -> Option<(u32, &str)> {
    let (process_id, engine) = name.strip_prefix("pid_")?.split_once('_')?;
    Some((process_id.parse().ok()?, engine))
}

fn largest_other(engine: &EngineLoad, obs_ids: &[u32]) -> Option<(u32, f64)> {
    engine
        .iter()
        .map(|(id, load)| (*id, *load))
        .filter(|(id, load)| *load > 0.0 && !obs_ids.contains(id))
        .max_by(|left, right| left.1.total_cmp(&right.1))
}

/// GPU load between two probes.
#[derive(Debug, PartialEq)]
pub(super) struct GpuUsage {
    average: f64,
    average_obs: f64,
    peak: GpuSample,
    memory_peak: u64,
}

impl GpuUsage {
    fn summarize(samples: &[GpuSample]) -> Option<Self> {
        let average = |load: fn(&GpuSample) -> f64| {
            samples.iter().map(load).sum::<f64>() / samples.len() as f64
        };
        Some(Self {
            peak: samples
                .iter()
                .max_by(|left, right| left.total.total_cmp(&right.total))?
                .clone(),
            memory_peak: samples.iter().map(|sample| sample.memory).max()?,
            average: average(|sample| sample.total),
            average_obs: average(|sample| sample.obs),
        })
    }
}

impl fmt::Display for GpuUsage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (other, other_load) = self
            .peak
            .other
            .as_ref()
            .map_or(("none", 0.0), |(name, load)| (name.as_str(), *load));
        write!(
            formatter,
            "gpu_avg_percent={:.1} gpu_avg_obs_percent={:.1} gpu_peak_percent={:.1} \
             gpu_peak_obs_percent={:.1} gpu_peak_other_percent={other_load:.1} \
             gpu_peak_other={other:?} gpu_memory_mb={:.0}",
            self.average,
            self.average_obs,
            self.peak.total,
            self.peak.obs,
            self.memory_peak as f64 / BYTES_PER_MB,
        )
    }
}

fn counter(name: &str, running_time: u64, timestamp: u64) -> EngineCounter {
    EngineCounter {
        name: name.into(),
        running_time,
        timestamp,
    }
}

#[test]
fn reports_the_busiest_engine_and_each_process_on_it() -> TestResult {
    let previous = [
        counter("pid_10_luid_0x1_eng_0_engtype_3D", 500, 1_000),
        counter("pid_20_luid_0x1_eng_0_engtype_3D", 0, 1_000),
        counter("pid_20_luid_0x1_eng_1_engtype_Copy", 0, 1_000),
    ];
    let current = [
        counter("pid_10_luid_0x1_eng_0_engtype_3D", 700, 2_000),
        counter("pid_20_luid_0x1_eng_0_engtype_3D", 300, 2_000),
        counter("pid_20_luid_0x1_eng_1_engtype_Copy", 400, 2_000),
    ];
    let engine = busiest_engine(&previous, &current)?;
    assert_eq!(engine, HashMap::from([(10, 20.0), (20, 30.0)]));
    assert_eq!(largest_other(&engine, &[20]), Some((10, 20.0)));
    assert_eq!(largest_other(&engine, &[10, 20]), None);
    Ok(())
}

#[test]
fn leaves_out_a_process_that_appeared_between_two_readings() -> TestResult {
    let previous = [counter("pid_10_luid_0x1_eng_0_engtype_3D", 0, 1_000)];
    let current = [
        counter("pid_10_luid_0x1_eng_0_engtype_3D", 100, 2_000),
        counter("pid_20_luid_0x1_eng_0_engtype_3D", 90_000, 2_000),
    ];
    assert_eq!(
        busiest_engine(&previous, &current)?,
        HashMap::from([(10, 10.0)])
    );
    Ok(())
}

#[test]
fn rejects_readings_that_cannot_give_a_load() {
    let reading = [counter("pid_10_luid_0x1_eng_0_engtype_3D", 0, 1_000)];
    assert!(busiest_engine(&reading, &reading).is_err());
    assert!(busiest_engine(&[], &[]).is_err());
    let unknown = |timestamp| [counter("adapter_0", 0, timestamp)];
    assert!(busiest_engine(&unknown(1), &unknown(2)).is_err());
}

#[test]
fn summary_keeps_the_peak_together_with_the_program_that_caused_it() -> TestResult {
    let quiet = GpuSample {
        total: 10.0,
        obs: 8.0,
        other: Some(("dwm.exe".into(), 2.0)),
        memory: 900 * 1_048_576,
    };
    let busy = GpuSample {
        total: 90.0,
        obs: 10.0,
        other: Some(("Some Game.exe".into(), 75.0)),
        memory: 800 * 1_048_576,
    };
    let usage = GpuUsage::summarize(&[quiet.clone(), busy, quiet]).ok_or("No summary")?;
    assert_eq!(
        usage.to_string(),
        "gpu_avg_percent=36.7 gpu_avg_obs_percent=8.7 gpu_peak_percent=90.0 \
         gpu_peak_obs_percent=10.0 gpu_peak_other_percent=75.0 \
         gpu_peak_other=\"Some Game.exe\" gpu_memory_mb=900"
    );
    assert_eq!(GpuUsage::summarize(&[]), None);
    Ok(())
}
