use std::{
    net::SocketAddr,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};

use crate::{
    serve,
    templates::{
        installer::install_template,
        registry::{load_registry, resolve_templates_dir},
    },
};

#[derive(Debug, Parser)]
#[command(name = "lerees", version, about = "Local Dev Productivity Dashboard")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Start backend REST + WebSocket server
    Serve {
        #[arg(long, default_value = "lerees.config.yml")]
        config: PathBuf,
        #[arg(long, default_value = "127.0.0.1:4000")]
        listen: String,
    },
    /// Work with bundled templates
    Templates {
        #[command(subcommand)]
        command: TemplateCommand,
    },
    /// Install a template config to current working directory
    Init {
        template: String,
        #[arg(long)]
        project_name: Option<String>,
        #[arg(long)]
        output: Option<PathBuf>,
    },
}

#[derive(Debug, Subcommand)]
pub enum TemplateCommand {
    /// List available templates
    List,
}

pub async fn run_cli(cli: Cli) -> Result<()> {
    match cli.command.unwrap_or(Commands::Serve {
        config: PathBuf::from("lerees.config.yml"),
        listen: "127.0.0.1:4000".to_string(),
    }) {
        Commands::Serve { config, listen } => {
            let cfg_path = resolve_config_path(&config);
            let addr: SocketAddr = listen.parse().context("invalid listen address")?;
            serve(&cfg_path, addr).await
        }
        Commands::Templates { command } => match command {
            TemplateCommand::List => {
                let template_root = resolve_templates_dir()?;
                let templates = load_registry(&template_root)?;
                if templates.is_empty() {
                    println!("No templates found in {}", template_root.display());
                    return Ok(());
                }

                for template in templates {
                    println!(
                        "{} | {} | recommended={} | tags={}",
                        template.meta.id,
                        template.meta.name,
                        template.meta.recommended,
                        template.meta.tags.join(",")
                    );
                }

                Ok(())
            }
        },
        Commands::Init {
            template,
            project_name,
            output,
        } => {
            let output_dir = output.unwrap_or(std::env::current_dir()?);
            let out_path = install_template(&template, project_name.as_deref(), &output_dir)?;
            println!("Template '{}' installed: {}", template, out_path.display());
            Ok(())
        }
    }
}

fn resolve_config_path(path: &Path) -> PathBuf {
    if path.exists() {
        return path.to_path_buf();
    }

    if path == Path::new("lerees.config.yml") {
        let fallback = PathBuf::from("../lerees.config.yml");
        if fallback.exists() {
            return fallback;
        }
    }

    path.to_path_buf()
}
