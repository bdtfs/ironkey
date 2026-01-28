//! Output formatting for CLI commands

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Human,
    Json,
}

#[allow(dead_code)]
impl OutputFormat {
    pub fn is_json(&self) -> bool {
        matches!(self, OutputFormat::Json)
    }

    pub fn print<T: Serialize + std::fmt::Display>(&self, value: &T) {
        match self {
            OutputFormat::Human => println!("{}", value),
            OutputFormat::Json => {
                if let Ok(json) = serde_json::to_string_pretty(value) {
                    println!("{}", json);
                }
            }
        }
    }

    pub fn print_json<T: Serialize>(&self, value: &T) {
        if let Ok(json) = serde_json::to_string_pretty(value) {
            match self {
                OutputFormat::Human => println!("{}", json),
                OutputFormat::Json => println!("{}", json),
            }
        }
    }

    pub fn print_message(&self, message: &str) {
        match self {
            OutputFormat::Human => println!("{}", message),
            OutputFormat::Json => {
                println!(r#"{{"message": "{}"}}"#, message);
            }
        }
    }

    pub fn print_success(&self, message: &str) {
        match self {
            OutputFormat::Human => println!("{}", message),
            OutputFormat::Json => {
                println!(r#"{{"success": true, "message": "{}"}}"#, message);
            }
        }
    }
}
