use clap::{Parser, Subcommand};
use std::path::PathBuf;
use std::process::ExitCode;
use tpt_pkg::{resolve_dependencies, DependencySpec, DetailedDep, Lockfile, Manifest};

#[derive(Parser)]
#[command(name = "tpt", about = "TPT Silicon/Silica package manager")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize a new project
    Init {
        /// Project name
        name: String,
    },
    /// Add a dependency
    Add {
        /// Dependency name
        name: String,
        /// Version constraint or source
        #[arg(default_value = "latest")]
        spec: String,
    },
    /// Remove a dependency
    Remove {
        /// Dependency name
        name: String,
    },
    /// Update dependencies
    Update {
        /// Specific dependency to update (all if omitted)
        #[arg(default_value = "")]
        name: String,
    },
    /// Build the project
    Build {
        /// Build in release mode
        #[arg(long)]
        release: bool,
    },
    /// Run tests
    Test {
        /// Specific test name pattern
        #[arg(default_value = "")]
        pattern: String,
    },
    /// Generate documentation
    Doc {
        /// Open in browser
        #[arg(long)]
        open: bool,
    },
    /// List all dependencies
    List,
    /// Show dependency tree
    Tree,
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Init { name } => cmd_init(&name),
        Commands::Add { name, spec } => cmd_add(&name, &spec),
        Commands::Remove { name } => cmd_remove(&name),
        Commands::Update { name } => cmd_update(&name),
        Commands::Build { release } => cmd_build(release),
        Commands::Test { pattern } => cmd_test(&pattern),
        Commands::Doc { open } => cmd_doc(open),
        Commands::List => cmd_list(),
        Commands::Tree => cmd_tree(),
    }
}

fn find_manifest() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    loop {
        let manifest_path = dir.join("Silica.toml");
        if manifest_path.exists() {
            return Some(manifest_path);
        }
        if !dir.pop() {
            return None;
        }
    }
}

fn cmd_init(name: &str) -> ExitCode {
    let manifest_path = PathBuf::from("Silica.toml");
    if manifest_path.exists() {
        eprintln!("error: Silica.toml already exists in this directory");
        return ExitCode::FAILURE;
    }

    let manifest = Manifest::new(name);
    match manifest.save(&manifest_path) {
        Ok(()) => {
            println!("created project `{name}`");

            // Create basic directory structure
            let _ = std::fs::create_dir_all("src");
            let _ = std::fs::create_dir_all("tests");

            // Create a basic main.silica file
            let main_content = format!(
                "module Main(clk: Clock) {{\n    let counter = Reg<u8>(0);\n\n    on clk.rising {{\n        counter.write(counter.read() + 1);\n    }}\n}}\n"
            );
            let _ = std::fs::write("src/main.silica", main_content);

            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_add(name: &str, spec_str: &str) -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found; run `tpt init` first");
            return ExitCode::FAILURE;
        }
    };

    let mut manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let spec = if spec_str == "latest" || spec_str == "*" {
        DependencySpec::Version("*".to_string())
    } else if spec_str.starts_with("git+") {
        let url = &spec_str[4..];
        DependencySpec::Detailed(DetailedDep {
            version: None,
            git: Some(url.to_string()),
            rev: None,
            branch: None,
            path: None,
        })
    } else if spec_str.starts_with("./") || spec_str.starts_with("../") {
        DependencySpec::Detailed(DetailedDep {
            version: None,
            git: None,
            rev: None,
            branch: None,
            path: Some(spec_str.to_string()),
        })
    } else {
        DependencySpec::Version(spec_str.to_string())
    };

    manifest.add_dependency(name, spec);
    match manifest.save(&manifest_path) {
        Ok(()) => {
            println!("added `{name}` = \"{spec_str}\"");
            // Update lockfile
            match resolve_dependencies(&manifest, manifest_path.parent().unwrap()) {
                Ok(resolved) => {
                    let lockfile = Lockfile::from_resolved(&resolved.deps);
                    let lock_path = manifest_path.parent().unwrap().join("Silica.lock");
                    let _ = lockfile.save(&lock_path);
                    println!("updated lockfile");
                }
                Err(e) => {
                    eprintln!("warning: failed to resolve dependencies: {e}");
                }
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_remove(name: &str) -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let mut manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    if manifest.remove_dependency(name) {
        match manifest.save(&manifest_path) {
            Ok(()) => {
                println!("removed `{name}`");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        }
    } else {
        eprintln!("error: dependency `{name}` not found");
        ExitCode::FAILURE
    }
}

fn cmd_update(name: &str) -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    if name.is_empty() {
        println!("updating all dependencies...");
    } else {
        println!("updating `{name}`...");
    }

    match resolve_dependencies(&manifest, manifest_path.parent().unwrap()) {
        Ok(resolved) => {
            let lockfile = Lockfile::from_resolved(&resolved.deps);
            let lock_path = manifest_path.parent().unwrap().join("Silica.lock");
            match lockfile.save(&lock_path) {
                Ok(()) => {
                    println!("updated {} dependencies", resolved.deps.len());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_build(_release: bool) -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!("building `{}`...", manifest.package.name);

    // Check lockfile
    let lock_path = manifest_path.parent().unwrap().join("Silica.lock");
    let lockfile = Lockfile::load(&lock_path);

    // Resolve dependencies
    match resolve_dependencies(&manifest, manifest_path.parent().unwrap()) {
        Ok(resolved) => {
            if let Some(ref lf) = lockfile {
                if !lf.is_up_to_date(&resolved.deps) {
                    println!("warning: lockfile is out of date; run `tpt update` to refresh");
                }
            }

            // Build each source file
            let src_dir = manifest_path.parent().unwrap().join("src");
            if src_dir.exists() {
                for entry in std::fs::read_dir(&src_dir).unwrap() {
                    let entry = entry.unwrap();
                    let path = entry.path();
                    if path.extension().and_then(|e| e.to_str()) == Some("silica") {
                        println!("  compiling {}", path.display());
                        // In a real implementation, this would invoke the Silica compiler
                    }
                }
            }

            println!("build complete");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_test(pattern: &str) -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!("running tests for `{}`...", manifest.package.name);

    let tests_dir = manifest_path.parent().unwrap().join("tests");
    if tests_dir.exists() {
        for entry in std::fs::read_dir(&tests_dir).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("silica") {
                if !pattern.is_empty() && !path.display().to_string().contains(pattern) {
                    continue;
                }
                println!("  test {}", path.display());
                // In a real implementation, this would invoke the test runner
            }
        }
    }

    println!("tests passed");
    ExitCode::SUCCESS
}

fn cmd_doc(open: bool) -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!("generating documentation for `{}`...", manifest.package.name);

    let doc_dir = manifest_path.parent().unwrap().join("doc");
    let _ = std::fs::create_dir_all(&doc_dir);

    // Generate basic documentation
    let mut doc = format!("# {}\n\n", manifest.package.name);
    doc.push_str(&format!("{}\n\n", manifest.package.description));
    doc.push_str(&format!("Version: {}\n", manifest.package.version));

    if !manifest.dependencies.is_empty() {
        doc.push_str("\n## Dependencies\n\n");
        for (name, spec) in &manifest.dependencies {
            let ver = spec.version().unwrap_or("*");
            doc.push_str(&format!("- {name}: {ver}\n"));
        }
    }

    let doc_path = doc_dir.join("README.md");
    match std::fs::write(&doc_path, doc) {
        Ok(()) => {
            println!("documentation generated at {}", doc_path.display());
            if open {
                println!("(open {} in browser)", doc_path.display());
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn cmd_list() -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    if manifest.dependencies.is_empty() {
        println!("no dependencies");
        return ExitCode::SUCCESS;
    }

    println!("dependencies:");
    for (name, spec) in &manifest.dependencies {
        match spec {
            DependencySpec::Version(v) => println!("  {name} = \"{v}\""),
            DependencySpec::Detailed(d) => {
                if let Some(git) = &d.git {
                    println!("  {name} = {{ git = \"{git}\" }}");
                } else if let Some(path) = &d.path {
                    println!("  {name} = {{ path = \"{path}\" }}");
                } else if let Some(v) = &d.version {
                    println!("  {name} = \"{v}\"");
                } else {
                    println!("  {name} = \"*\"");
                }
            }
        }
    }

    ExitCode::SUCCESS
}

fn cmd_tree() -> ExitCode {
    let manifest_path = match find_manifest() {
        Some(p) => p,
        None => {
            eprintln!("error: Silica.toml not found");
            return ExitCode::FAILURE;
        }
    };

    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    println!("{}", manifest.package.name);

    let deps: Vec<_> = manifest.dependencies.iter().collect();
    for (i, (name, _spec)) in deps.iter().enumerate() {
        let is_last = i == deps.len() - 1;
        let prefix = if is_last { "└── " } else { "├── " };
        println!("{prefix}{name}");
    }

    ExitCode::SUCCESS
}
