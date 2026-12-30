#![forbid(unsafe_code)]

mod auth;
mod media;
mod storage;
mod web;

use std::io::{self, BufRead};
use std::{env, error::Error, path::PathBuf};

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() -> Result<(), Box<dyn Error>> {
    let db_path =
        PathBuf::from(env::var_os("CLASSROOM_DB").unwrap_or_else(|| "classroom.db".into()));
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [command, username] if command == "add-teacher" => {
            if !auth::valid_username(username) {
                return Err(
                    "Username must have 3 to 40 lowercase ASCII letters, digits or hyphens".into(),
                );
            }
            let password = rpassword::prompt_password("Password: ")?;
            let confirm = rpassword::prompt_password("Confirm password: ")?;
            add_teacher(&db_path, username, &password, &confirm)?;
            println!("Teacher added.");
        }
        [command, username, mode] if command == "add-teacher" && mode == "--password-stdin" => {
            if !auth::valid_username(username) {
                return Err("Invalid username".into());
            }
            let password = io::stdin()
                .lock()
                .lines()
                .next()
                .transpose()?
                .ok_or("No password")?;
            add_teacher(&db_path, username, &password, &password)?;
            println!("Teacher added.");
        }
        [command] if command == "serve" => {
            let config = web::Config::from_env()?;
            let listener = tokio::net::TcpListener::bind(config.bind).await?;
            let router = web::app(config, storage::open(&db_path)?)?;
            eprintln!("Classroom listening on {}", listener.local_addr()?);
            axum::serve(listener, router).await?;
        }
        [command] if command == "healthcheck" => web::Config::from_env()?.probe()?,
        _ => {
            return Err(
                "Usage: classroom-core serve | healthcheck | add-teacher USERNAME [--password-stdin]".into(),
            );
        }
    }
    Ok(())
}

fn add_teacher(
    path: &std::path::Path,
    username: &str,
    password: &str,
    confirmation: &str,
) -> Result<(), Box<dyn Error>> {
    if password != confirmation
        || !(12..=128).contains(&password.chars().count())
        || password.len() > 512
    {
        return Err("Passwords must match and contain 12 to 128 characters".into());
    }
    let hash = auth::hash_password(password)?;
    storage::add_teacher(&storage::open(path)?, username, &hash)?;
    Ok(())
}
