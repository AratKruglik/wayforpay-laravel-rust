//! Counterpart of `vendor:publish --tag=wayforpay-config` (see ADR 0013).

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use laravel::console::{Console, command};

/// The six variables of `Config/wayforpay.php`, with the defaults of its `env()` calls.
const ENV_VARIABLES: [(&str, &str); 6] = [
    ("WAYFORPAY_MERCHANT_ACCOUNT", ""),
    ("WAYFORPAY_SECRET_KEY", ""),
    ("WAYFORPAY_MERCHANT_DOMAIN", ""),
    ("WAYFORPAY_TIMEOUT", "30"),
    ("WAYFORPAY_HOLD_TIMEOUT", ""),
    ("WAYFORPAY_DEBUG", "false"),
];

/// Add the WayForPay variables to `.env.example`.
#[command("wayforpay:install")]
pub async fn install(console: &mut Console) -> laravel::Result<()> {
    let path = laravel::config().app.base_path.join(".env.example");

    for line in append_missing_variables(&path)? {
        console.line(format!("Added {line} to .env.example"));
    }

    Ok(())
}

fn append_missing_variables(path: &Path) -> io::Result<Vec<String>> {
    let mut contents = match fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };

    let mut added = Vec::new();
    for (name, default) in ENV_VARIABLES {
        let present = contents.lines().any(|line| {
            line.trim_start()
                .strip_prefix(name)
                .is_some_and(|rest| rest.trim_start().starts_with('='))
        });
        if present {
            continue;
        }
        if !contents.is_empty() && !contents.ends_with('\n') {
            contents.push('\n');
        }
        let line = format!("{name}={default}");
        contents.push_str(&line);
        contents.push('\n');
        added.push(line);
    }

    if !added.is_empty() {
        fs::write(path, contents)?;
    }
    Ok(added)
}
