use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match hypertube::run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("startup failed: {err}");
            ExitCode::FAILURE
        }
    }
}
