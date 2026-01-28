//! Error handling for CLI with exit codes

use crate::output::OutputFormat;

/// Exit codes per specification:
/// - 0: Success
/// - 1: User error (invalid input, validation failure)
/// - 2: System error (IO, network, internal failure)
pub fn exit_code(error: &anyhow::Error) -> i32 {
    // Check if it's a user error (validation, input)
    let error_str = error.to_string().to_lowercase();
    if error_str.contains("invalid")
        || error_str.contains("not found")
        || error_str.contains("already exists")
        || error_str.contains("mismatch")
        || error_str.contains("locked")
        || error_str.contains("insufficient")
    {
        1 // User error
    } else {
        2 // System error
    }
}

pub fn handle_error(error: &anyhow::Error, format: OutputFormat) {
    match format {
        OutputFormat::Human => {
            eprintln!("Error: {}", error);
            for cause in error.chain().skip(1) {
                eprintln!("  Caused by: {}", cause);
            }
        }
        OutputFormat::Json => {
            let code = exit_code(error);
            eprintln!(
                r#"{{"success": false, "error": "{}", "exit_code": {}}}"#,
                error, code
            );
        }
    }
}
