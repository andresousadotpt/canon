use std::fmt::Write;

use sha2::{Digest, Sha256};

pub fn comment_prefix(language: &str) -> Option<&'static str> {
    match language {
        "python" | "ruby" | "shell" | "bash" | "perl" | "r" | "elixir" => Some("#"),
        "rust" | "go" | "typescript" | "javascript" | "java" | "kotlin" | "swift" | "c" | "cpp"
        | "csharp" | "scala" | "dart" | "php" | "zig" => Some("//"),
        "sql" | "lua" | "haskell" => Some("--"),
        _ => None,
    }
}

pub fn pin(id: &str, version: &str, body: &str) -> String {
    let mut hash = String::with_capacity(64);
    for byte in Sha256::digest(body.as_bytes()) {
        let _ = write!(hash, "{byte:02x}");
    }
    format!("catalog: {id}@{version} sha256:{hash}")
}
