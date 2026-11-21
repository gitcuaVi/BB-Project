//! CLI tối thiểu (06.03).
//!
//! ```text
//! event-simulator generate <scenario.json>                    # in timeline JSONL ra stdout
//! event-simulator send <base-url> <scenario.json|fixture.jsonl> [speed-permille|fast]
//! ```
//! `send` cần `LQS_CONTROL_TOKEN` (token control của Local API) trong môi trường. Trong lúc phát,
//! gõ `p` (pause), `r` (resume), `s <ms>` (seek), `x <permille>` (tốc độ), `q` (dừng).
use live_quiz_event_simulator::*;
use std::path::Path;
use tokio::io::{AsyncBufReadExt, BufReader};

const USAGE: &str = "usage:\n  event-simulator generate <scenario.json>\n  event-simulator send <base-url> <scenario.json|fixture.jsonl> [speed-permille|fast]";

fn load_timeline(path: &Path) -> Result<Vec<TimedEvent>, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(path)?;
    if path.extension().is_some_and(|ext| ext == "jsonl") {
        return Ok(load_jsonl(&text)?);
    }
    let scenario: Scenario = serde_json::from_str(&text)?;
    Ok(generate(&scenario)?)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["generate", scenario] => {
            print!("{}", to_jsonl(&load_timeline(Path::new(scenario))?));
            Ok(())
        }
        ["send", base_url, timeline, rest @ ..] if rest.len() <= 1 => {
            let (speed, pacing) = match rest.first() {
                Some(&"fast") => (1000, Pacing::AsFastAsPossible),
                Some(speed) => (speed.parse()?, Pacing::Timeline),
                None => (1000, Pacing::Timeline),
            };
            let player = Player::new(load_timeline(Path::new(timeline))?, speed)
                .map_err(|_| "speed-permille must be 100..=100000")?;
            let sink = HttpSink::from_env(base_url)?;
            let (sender, receiver) = tokio::sync::mpsc::channel(16);
            tokio::spawn(async move {
                let mut lines = BufReader::new(tokio::io::stdin()).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    match parse_control(&line) {
                        Some(control) => {
                            if sender.send(control).await.is_err() {
                                break;
                            }
                        }
                        None => eprintln!("commands: p | r | s <ms> | x <permille> | q"),
                    }
                }
            });
            let summary = play(player, &sink, pacing, receiver).await?;
            print!("{}", summary.render());
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}
