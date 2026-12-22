//! `live-quiz-dev-pack [--data-root <thư mục>]`
//!
//! Cài bộ câu hỏi mẫu vào hồ sơ Simulator của Studio. Thoát Studio trước khi chạy.

use live_quiz_dev_pack::{default_data_root, install_sample_pack};
use std::{path::PathBuf, process::ExitCode};

const USAGE: &str = "Cách dùng: live-quiz-dev-pack [--data-root <thư mục dữ liệu Studio>]";

fn data_root(mut args: impl Iterator<Item = String>) -> Result<PathBuf, &'static str> {
    match (args.next().as_deref(), args.next(), args.next()) {
        (None, _, _) => default_data_root().ok_or("Không tìm thấy %LOCALAPPDATA%."),
        (Some("--data-root"), Some(path), None) => Ok(PathBuf::from(path)),
        _ => Err(USAGE),
    }
}

fn main() -> ExitCode {
    let root = match data_root(std::env::args().skip(1)) {
        Ok(root) => root,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    match install_sample_pack(&root) {
        Ok(installed) => {
            let state = if installed.was_already_installed {
                "đã có sẵn, chọn lại"
            } else {
                "đã cài và chọn"
            };
            println!(
                "Bộ câu hỏi mẫu \"{}\" {} ({state}).\nCơ sở dữ liệu: {}\nMở Studio với --simulator rồi bấm \"Bắt đầu phiên thử\".",
                installed.title,
                installed.version,
                installed.database.display(),
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
