pub mod api;
pub mod app;
pub mod comments;
pub mod auth;
pub mod config;
pub mod error;
pub mod movies;
pub mod routes;
pub mod state;
pub mod streaming;
pub mod users;

mod server;

pub use server::{StartupError, run};
